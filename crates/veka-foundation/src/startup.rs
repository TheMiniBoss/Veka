//! Startup trace: `VEKA_STARTUP_TRACE=1` prints, on the error output, how long each step of a launch
//! took since the first mark (the start of `main`). Off, a mark costs one relaxed atomic load.
//!
//! ```text
//! [veka startup]    0.0 ms  main
//! [veka startup]   41.3 ms  window created
//! [veka startup]  212.8 ms  gpu device
//! ```

use std::sync::OnceLock;
use std::time::Instant;

fn origin() -> Option<&'static Instant> {
    static ORIGIN: OnceLock<Option<Instant>> = OnceLock::new();
    ORIGIN
        .get_or_init(|| {
            std::env::var_os("VEKA_STARTUP_TRACE")
                .is_some_and(|v| v != "0")
                .then(Instant::now)
        })
        .as_ref()
}

/// Whether `VEKA_STARTUP_TRACE` is on.
pub fn enabled() -> bool {
    origin().is_some()
}

/// Prints `step` with the time since the first mark, when the trace is on.
pub fn mark(step: &str) {
    if let Some(origin) = origin() {
        let ms = origin.elapsed().as_secs_f64() * 1000.0;
        let thread = std::thread::current();
        match thread.name() {
            Some("main") | None => eprintln!("[veka startup] {ms:8.1} ms  {step}"),
            Some(name) => eprintln!("[veka startup] {ms:8.1} ms  {step} ({name})"),
        }
    }
}

/// Like [`mark`], once per process for each `step` (a first frame, a first window).
pub fn mark_once(step: &'static str) {
    use std::sync::Mutex;
    static SEEN: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    if enabled()
        && let Ok(mut seen) = SEEN.lock()
        && !seen.contains(&step)
    {
        seen.push(step);
        drop(seen);
        mark(step);
    }
}
