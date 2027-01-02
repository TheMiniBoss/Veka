//! Throwaway: drives a real window of Veka with a real mouse on a GitHub machine.
#[cfg(not(windows))]
fn main() {}
#[cfg(windows)]
fn main() { live::main() }
#[cfg(windows)]
mod live {
use std::{cell::RefCell, sync::mpsc, thread::sleep, time::Duration};
use veka_app::{App, RawWindowHandle, Window, Size};
use veka_ui::prelude::*;
use veka_ui::run_on_main_thread;
use windows::Win32::{Foundation::*, Graphics::Gdi::ClientToScreen, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};
thread_local! { static PAGE: RefCell<Option<WebPage>> = const { RefCell::new(None) }; static CLICKS: RefCell<u32> = const { RefCell::new(0) }; }

fn main_do<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = mpsc::channel();
    run_on_main_thread(move || { let _ = tx.send(f()); });
    rx.recv_timeout(Duration::from_secs(20)).expect("main thread stuck")
}
fn page<T: Send + 'static>(f: impl FnOnce(&WebPage) -> T + Send + 'static) -> T { main_do(|| PAGE.with(|p| f(p.borrow().as_ref().unwrap()))) }
fn js(s: &str) -> String {
    let (tx, rx) = mpsc::channel();
    let s = s.to_owned();
    page(move |p| p.call_javascript(s, move |r| { let _ = tx.send(format!("{r:?}")); }));
    rx.recv_timeout(Duration::from_secs(20)).unwrap_or("NO ANSWER".into())
}
fn wait(what: &str, secs: u32, f: impl Fn(&WebPage) -> bool + Send + Copy + 'static) {
    for _ in 0..secs * 5 { if page(f) { println!("ok   {what}"); return; } sleep(Duration::from_millis(200)); }
    println!("FAIL {what}: {:?}", page(|p| p.info()));
}
fn hwnd() -> isize { main_do(|| match veka_app::window_handle("live") { Some(RawWindowHandle::Win32(h)) => h.hwnd.get(), _ => 0 }) }
fn to(h: isize, x: i32, y: i32) { unsafe { let mut p = POINT { x, y }; let _ = ClientToScreen(HWND(h as _), &mut p); let _ = SetCursorPos(p.x, p.y); } sleep(Duration::from_millis(150)); }
fn ev(f: MOUSE_EVENT_FLAGS, d: i32) { unsafe { mouse_event(f, 0, 0, d, 0) }; sleep(Duration::from_millis(60)); }
fn click(h: isize, x: i32, y: i32) { to(h, x, y); ev(MOUSEEVENTF_LEFTDOWN, 0); ev(MOUSEEVENTF_LEFTUP, 0); sleep(Duration::from_millis(400)); }
fn key(vk: VIRTUAL_KEY, ctrl: bool) { unsafe { if ctrl { keybd_event(17, 0, KEYBD_EVENT_FLAGS(0), 0); } keybd_event(vk.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0); keybd_event(vk.0 as u8, 0, KEYEVENTF_KEYUP, 0); if ctrl { keybd_event(17, 0, KEYEVENTF_KEYUP, 0); } } sleep(Duration::from_millis(150)); }
fn shot(name: &str) {
    let s = format!("Add-Type -AssemblyName System.Windows.Forms,System.Drawing; $b=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $i=New-Object System.Drawing.Bitmap $b.Width,$b.Height; [System.Drawing.Graphics]::FromImage($i).CopyFromScreen(0,0,0,0,$i.Size); $i.Save('{name}.png')");
    println!("shot {name} {:?}", std::process::Command::new("powershell").args(["-NoProfile", "-Command", &s]).status());
}
const HTML: &str = "<title>t</title><body style='margin:0;background:linear-gradient(#fc8,#8cf);height:3000px;font:30px sans-serif'><p style='margin:0;padding:20px'>Page</p><button id=b style='position:fixed;left:20px;top:100px;width:200px;height:60px;cursor:pointer'>Press</button><input id=i style='position:fixed;left:20px;top:200px;width:200px;height:40px'><script>n={c:0,d:0,m:0,x:[]};b.onclick=e=>{n.c++;n.x=[e.clientX,e.clientY]};b.ondblclick=()=>n.d++;onmousemove=()=>n.m++;oncontextmenu=e=>{n.r=1;e.preventDefault()}</script>";

pub fn main() {
    let ext = std::env::args().nth(1);
    let view = component(|| {
        let page = State::new_with(|| WebPage::with_url("https://example.com/")).get();
        PAGE.with(|p| *p.borrow_mut() = Some(page.clone()));
        let on = State::new(false);
        veka_ui::ZStack![
            WebBrowser(&page).into_element(),
            veka_ui::VStack![ veka_ui::HStack![ Spacer(), Button("Over the page", move || { CLICKS.with(|c| *c.borrow_mut() += 1); on.toggle(); }).padding(60.0) ], Spacer() ],
        ]
    });
    std::thread::spawn(move || { let r = std::panic::catch_unwind(|| script(ext)); println!("script {r:?}"); std::process::exit(r.is_err() as i32) });
    App::new().app_id("veka-web-live").window_with(Window::new("Live").size(Size::new(900.0, 640.0)).id("live"), move || view.clone()).run().unwrap();
}
fn script(ext: Option<String>) {
    sleep(Duration::from_secs(3));
    wait("first page", 60, |p| p.info().is_ready && !p.is_loading());
    println!("info {:?}", page(|p| p.info()));
    let h = hwnd(); println!("hwnd {h}");
    println!("cookie before {}", js("document.cookie"));
    js("document.cookie='kept=yes;max-age=86400;path=/'");
    sleep(Duration::from_secs(1)); shot("1-example");
    println!("extensions {:?}", page(|p| p.profile().extensions()));
    if let Some(e) = ext {
        page(move |p| p.profile().add_extension(e));
        wait("installed", 60, |p| p.profile().extensions().iter().any(|e| e.settings_url.is_some()));
        println!("extensions {:?} {:?}", page(|p| p.profile().extensions()), page(|p| p.profile().error()));
        sleep(Duration::from_secs(8)); page(|p| p.reload()); sleep(Duration::from_secs(3));
    }
    for u in ["https://static.criteo.net/js/ld/ld.js", "https://code.jquery.com/jquery-3.7.1.min.js"] {
        js(&format!("window.r='pending';var s=document.createElement('script');s.src='{u}';s.onload=()=>r='loaded';s.onerror=()=>r='BLOCKED';document.head.append(s);0"));
        sleep(Duration::from_secs(4)); println!("{u} {}", js("r"));
    }
    println!("bad script {}", js("nothing.here"));
    page(|p| p.load_html(HTML)); sleep(Duration::from_secs(2));
    println!("info {:?}", page(|p| p.info()));
    println!("size {} at {}", js("[innerWidth,innerHeight,devicePixelRatio]"), js("JSON.stringify(b.getBoundingClientRect())"));
    let top = 640 - js("innerHeight").trim_matches(|c: char| !c.is_ascii_digit()).parse::<i32>().unwrap_or(590);
    println!("bar {top}");
    click(h, 120, top + 130); println!("after click {}", js("n"));
    to(h, 120, top + 130); for _ in 0..2 { ev(MOUSEEVENTF_LEFTDOWN, 0); ev(MOUSEEVENTF_LEFTUP, 0); } println!("after double {}", js("n"));
    ev(MOUSEEVENTF_RIGHTDOWN, 0); ev(MOUSEEVENTF_RIGHTUP, 0); println!("after right {}", js("n"));
    unsafe { let mut c = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() }; let _ = GetCursorInfo(&mut c); println!("cursor {:?} hand {:?} arrow {:?}", c.hCursor, LoadCursorW(None, IDC_HAND), LoadCursorW(None, IDC_ARROW)); }
    click(h, 120, top + 220); for k in [VK_A, VK_B] { key(k, false); } println!("typed {} focus {}", js("i.value"), js("document.hasFocus()"));
    to(h, 400, top + 300); ev(MOUSEEVENTF_WHEEL, -240); sleep(Duration::from_secs(1)); println!("scrolled {}", js("scrollY")); shot("2-html"); if std::env::var_os("QUICK").is_some() { std::process::exit(0) }
    let before = js("n.c"); click(h, 780, 60 + 20); click(h, 780, 60 + 20);
    println!("veka clicks {} page {} -> {}", main_do(|| CLICKS.with(|c| *c.borrow())), before, js("n.c"));
    click(h, 877, 22); sleep(Duration::from_secs(4)); shot("3-popover");
    println!("picture {}", page(|p| format!("{:?}", p.info().picture)));
    js("document.body.style.background='#111'"); sleep(Duration::from_secs(1)); shot("3b-dark");
    js("document.body.style.background='repeating-linear-gradient(90deg,#000 0 20px,#fff 20px 40px)'"); sleep(Duration::from_secs(1)); shot("3c-stripes");
    js("document.body.style.background='url(data:image/svg+xml;base64,'+btoa('<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"120\" height=\"120\"><rect width=\"120\" height=\"120\" fill=\"#06c\"/><circle cx=\"60\" cy=\"60\" r=\"40\" fill=\"#fc0\"/></svg>')+')'"); sleep(Duration::from_secs(1)); shot("3d-dots");
    js("t=0;a=setInterval(()=>{t+=4;document.body.style.backgroundPosition=t+'px 0'},16)"); sleep(Duration::from_secs(1)); shot("3e-move1"); sleep(Duration::from_millis(700)); shot("3e-move2"); js("clearInterval(a)");
    key(VK_ESCAPE, false); sleep(Duration::from_millis(500));
    click(h, 400, 22); sleep(Duration::from_millis(300)); println!("page focus after bar {}", js("document.hasFocus()"));
    for k in [VK_X, VK_Y] { key(k, false); } println!("input still {}", js("i.value")); shot("4-bar");
    key(VK_A, true); for k in [VK_A, VK_B, VK_O, VK_U, VK_T] { key(k, false); } key(VK_RETURN, false); sleep(Duration::from_secs(4)); println!("url {}", page(|p| p.url()));
    page(|p| p.go_back()); sleep(Duration::from_secs(2)); println!("back {:?}", page(|p| p.info()));
    page(|p| p.load("https://no-such-site.invalid/")); wait("error shown", 15, |p| p.info().error.is_some()); println!("{:?}", page(|p| p.info())); sleep(Duration::from_secs(1)); shot("5-error");
    page(|p| p.load("https://example.com/")); wait("back from the error", 20, |p| p.title() == "Example Domain"); sleep(Duration::from_secs(1)); shot("6-again");
    click(h, 300, 400); println!("mark {}", js("window.mark=1")); key(VK_R, true); sleep(Duration::from_secs(4)); println!("mark after ctrl+R {}", js("typeof window.mark"));
    unsafe { let _ = SetWindowPos(HWND(h as _), None, 40, 40, 700, 500, SWP_NOZORDER); } sleep(Duration::from_secs(1)); println!("resized {}", js("[innerWidth,innerHeight]")); shot("7-resized");
    sleep(Duration::from_secs(2));
}
}
