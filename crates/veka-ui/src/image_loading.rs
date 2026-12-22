//! Loading images from a web address, for `AsyncImage`: the core asks a fetching function, as it asks
//! [`open_url`](crate::open_url) to open a link. The app plugs in the system's (`NSURLSession` on macOS,
//! `WinHTTP` on Windows), a host (Unreal, Unity) can plug in its own, and a test answers the requests by
//! hand ([`take_image_requests`]).
//!
//! The fetching function gets an [`ImageRequest`]: it may answer it on any thread, later
//! ([`ImageRequest::finish`] with the bytes, [`ImageRequest::fail`] with an error). The image is
//! decoded on that thread, then handed to the views at their next frame.
//!
//! The loaded images stay in memory, up to a size ([`set_image_cache_limit`], 64 MB at first), and
//! every view of the same address shares them: a second `AsyncImage` of the same address shows it at
//! once, without downloading it again.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use veka_anima::Animation;
use veka_graphics::Image as ImageData;

use crate::shared::ObservationRegistrar;

/// The function that fetches the images: it answers each request, now or later, on any thread.
pub type ImageFetchFn = Rc<dyn Fn(ImageRequest)>;

/// Wakes the app from another thread, when an image arrived.
pub type ImageWaker = Arc<dyn Fn() + Send + Sync>;

/// What a view knows of an image address.
#[derive(Clone)]
pub enum ImageLoad {
    /// Not there yet: it is being fetched.
    Loading,
    /// Fetched and decoded.
    Loaded(ImageData),
    /// It could not be fetched or decoded: why.
    Failed(String),
}

impl std::fmt::Debug for ImageLoad {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImageLoad::Loading => write!(f, "Loading"),
            ImageLoad::Loaded(i) => write!(f, "Loaded({}×{})", i.width, i.height),
            ImageLoad::Failed(e) => write!(f, "Failed({e:?})"),
        }
    }
}

/// Where the answers of one thread's requests wait for its next frame.
#[derive(Default)]
struct Inbox {
    done: Mutex<Vec<(String, Result<ImageData, String>)>>,
    waker: Mutex<Option<ImageWaker>>,
}

impl Inbox {
    fn deliver(&self, url: String, result: Result<ImageData, String>) {
        if let Ok(mut d) = self.done.lock() {
            d.push((url, result));
        }
        let waker = self.waker.lock().ok().and_then(|w| w.clone());
        if let Some(wake) = waker {
            wake();
        }
    }
}

/// One image to fetch. Answer it once, on any thread: dropping it unanswered fails it.
pub struct ImageRequest {
    url: String,
    inbox: Option<Arc<Inbox>>,
}

impl std::fmt::Debug for ImageRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ImageRequest({:?})", self.url)
    }
}

impl ImageRequest {
    /// The address to fetch.
    pub fn url(&self) -> &str {
        &self.url
    }

    /// The bytes of the image (PNG or JPEG): they are decoded here, on the calling thread.
    pub fn finish(self, bytes: &[u8]) {
        let result = ImageData::decode(bytes);
        self.answer(result);
    }

    /// An image already decoded.
    pub fn finish_image(self, image: ImageData) {
        self.answer(Ok(image));
    }

    /// It could not be fetched: why (shown to nobody, given to the `AsyncImage` phases).
    pub fn fail(self, error: impl Into<String>) {
        self.answer(Err(error.into()));
    }

    fn answer(mut self, result: Result<ImageData, String>) {
        if let Some(inbox) = self.inbox.take() {
            inbox.deliver(std::mem::take(&mut self.url), result);
        }
    }
}

impl Drop for ImageRequest {
    fn drop(&mut self) {
        if let Some(inbox) = self.inbox.take() {
            inbox.deliver(
                std::mem::take(&mut self.url),
                Err("the request was dropped".into()),
            );
        }
    }
}

enum Slot {
    Loading,
    Loaded(ImageData),
    Failed(String),
}

struct Entry {
    slot: Slot,
    /// The views that read it, evaluated again when it arrives.
    readers: ObservationRegistrar,
    /// The animation of its arrival, asked by a view (`.animation(…)` of `AsyncImage`).
    animation: Option<Animation>,
    /// When it was last read, to forget the oldest first.
    used: u64,
}

struct Cache {
    entries: HashMap<String, Entry>,
    inbox: Arc<Inbox>,
    fetch: Option<ImageFetchFn>,
    /// The requests made while no function is plugged in, for the tests.
    asked: Vec<ImageRequest>,
    limit: usize,
    clock: u64,
}

impl Cache {
    fn bytes(&self) -> usize {
        self.entries
            .values()
            .map(|e| match &e.slot {
                Slot::Loaded(i) => image_bytes(i),
                _ => 0,
            })
            .sum()
    }

    /// Forgets the images read the longest ago until the cache fits its limit.
    fn trim(&mut self) {
        let mut total = self.bytes();
        while total > self.limit {
            let oldest = self
                .entries
                .iter()
                .filter(|(_, e)| matches!(e.slot, Slot::Loaded(_)))
                .min_by_key(|(_, e)| e.used)
                .map(|(k, _)| k.clone());
            let Some(key) = oldest else { break };
            if let Some(Entry {
                slot: Slot::Loaded(i),
                ..
            }) = self.entries.remove(&key)
            {
                total -= image_bytes(&i);
            }
        }
    }
}

fn image_bytes(i: &ImageData) -> usize {
    i.width as usize * i.height as usize * 4
}

/// 64 MB: a few hundred thumbnails, or a few dozen large photos.
const DEFAULT_LIMIT: usize = 64 * 1024 * 1024;

thread_local! {
    static CACHE: RefCell<Cache> = RefCell::new(Cache {
        entries: HashMap::new(),
        inbox: Arc::new(Inbox::default()),
        fetch: None,
        asked: Vec::new(),
        limit: DEFAULT_LIMIT,
        clock: 0,
    });
}

/// Plugs in the function that fetches the images on this thread (`None`: none, the requests are kept
/// for [`take_image_requests`]).
pub fn set_image_fetcher(f: Option<ImageFetchFn>) {
    CACHE.with(|c| c.borrow_mut().fetch = f);
}

/// The function that wakes the app when an image arrived on another thread (the platform's waker).
pub fn set_image_waker(waker: Option<ImageWaker>) {
    CACHE.with(|c| {
        if let Ok(mut w) = c.borrow().inbox.waker.lock() {
            *w = waker;
        }
    });
}

/// The requests made on this thread while no fetching function was plugged in (the oldest first):
/// a test answers them.
pub fn take_image_requests() -> Vec<ImageRequest> {
    CACHE.with(|c| std::mem::take(&mut c.borrow_mut().asked))
}

/// The most memory the loaded images may take, in bytes: beyond, the ones read the longest ago are
/// forgotten (and fetched again if a view shows them again).
pub fn set_image_cache_limit(bytes: usize) {
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        c.limit = bytes;
        c.trim();
    });
}

/// The memory the loaded images take now, in bytes.
pub fn image_cache_size() -> usize {
    CACHE.with(|c| c.borrow().bytes())
}

/// Forgets every loaded image and every failure: the views fetch them again.
pub fn clear_image_cache() {
    let readers: Vec<ObservationRegistrar> = CACHE.with(|c| {
        let mut c = c.borrow_mut();
        let keys: Vec<String> = c
            .entries
            .iter()
            .filter(|(_, e)| !matches!(e.slot, Slot::Loading))
            .map(|(k, _)| k.clone())
            .collect();
        keys.into_iter()
            .filter_map(|k| c.entries.remove(&k).map(|e| e.readers))
            .collect()
    });
    for r in readers {
        r.changed(None);
    }
}

/// Forgets the image of `url` (loaded or failed): the views that show it fetch it again.
pub fn reload_image(url: &str) {
    let readers = CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.entries
            .get(url)
            .is_some_and(|e| !matches!(e.slot, Slot::Loading))
        {
            c.entries.remove(url).map(|e| e.readers)
        } else {
            None
        }
    });
    if let Some(r) = readers {
        r.changed(None);
    }
}

/// The image of `url`: from the cache, or fetched now (the view being evaluated is evaluated again
/// when it arrives, with `animation` if given).
pub fn load_image(url: &str, animation: Option<Animation>) -> ImageLoad {
    let (load, request) = CACHE.with(|c| {
        let mut c = c.borrow_mut();
        c.clock += 1;
        let now = c.clock;
        let mut request = None;
        if !c.entries.contains_key(url) {
            c.entries.insert(
                url.to_owned(),
                Entry {
                    slot: Slot::Loading,
                    readers: ObservationRegistrar::new(),
                    animation: None,
                    used: now,
                },
            );
            request = Some(ImageRequest {
                url: url.to_owned(),
                inbox: Some(c.inbox.clone()),
            });
        }
        let e = c.entries.get_mut(url).expect("just inserted");
        e.used = now;
        e.readers.access(None);
        if animation.is_some() {
            e.animation = animation;
        }
        let load = match &e.slot {
            Slot::Loading => ImageLoad::Loading,
            Slot::Loaded(i) => ImageLoad::Loaded(i.clone()),
            Slot::Failed(m) => ImageLoad::Failed(m.clone()),
        };
        (load, request.map(|r| (r, c.fetch.clone())))
    });
    // Outside the borrow: the function may answer at once.
    if let Some((request, fetch)) = request {
        match fetch {
            Some(f) => f(request),
            None => CACHE.with(|c| c.borrow_mut().asked.push(request)),
        }
    }
    if matches!(load, ImageLoad::Loading) {
        // An answer given at once is already waiting.
        pump_image_loads();
        if let Some(ready) = peek(url) {
            return ready;
        }
    }
    load
}

/// Starts fetching `url` without a view (an image shown soon).
pub fn prefetch_image(url: &str) {
    let fresh = CACHE.with(|c| !c.borrow().entries.contains_key(url));
    if fresh {
        let _ = load_image(url, None);
    }
}

fn peek(url: &str) -> Option<ImageLoad> {
    CACHE.with(|c| match c.borrow().entries.get(url).map(|e| &e.slot) {
        Some(Slot::Loaded(i)) => Some(ImageLoad::Loaded(i.clone())),
        Some(Slot::Failed(m)) => Some(ImageLoad::Failed(m.clone())),
        _ => None,
    })
}

/// Whether images arrived since the last frame.
pub(crate) fn has_image_arrivals() -> bool {
    CACHE.with(|c| {
        c.borrow()
            .inbox
            .done
            .lock()
            .map(|d| !d.is_empty())
            .unwrap_or(false)
    })
}

/// Hands the images that arrived to their views (each frame does it). True when some arrived.
pub fn pump_image_loads() -> bool {
    let done = CACHE.with(|c| {
        c.borrow()
            .inbox
            .done
            .lock()
            .map(|mut d| std::mem::take(&mut *d))
            .unwrap_or_default()
    });
    if done.is_empty() {
        return false;
    }
    let mut woken = Vec::new();
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        for (url, result) in done {
            let Some(e) = c.entries.get_mut(&url) else {
                continue;
            };
            e.slot = match result {
                Ok(i) => Slot::Loaded(i),
                Err(m) => Slot::Failed(m),
            };
            woken.push((std::mem::take(&mut e.readers), e.animation));
        }
        c.trim();
    });
    for (readers, animation) in woken {
        match animation {
            Some(a) => crate::state::with_animation(a, || readers.changed(None)),
            None => readers.changed(None),
        }
    }
    true
}
