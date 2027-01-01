#![cfg(windows)]
use std::sync::mpsc;
use std::time::{Duration, Instant};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::Win32::{
    Foundation::*, Graphics::{Direct3D::*, Direct3D11::*, DirectComposition::*, Dxgi::IDXGIDevice},
    System::{Com::*, LibraryLoader::GetModuleHandleW}, UI::WindowsAndMessaging::*,
};
use windows::core::{BOOL, HSTRING, Interface, PWSTR, w};

extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe { DefWindowProcW(h, m, w, l) } }

fn pump(mut done: impl FnMut() -> bool, secs: u64) -> bool {
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        if done() { return true; }
        let mut m = MSG::default();
        unsafe { while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); } }
        std::thread::sleep(Duration::from_millis(5));
    }
    false
}

fn js(w: &ICoreWebView2, s: &str) -> String {
    let (tx, rx) = mpsc::channel();
    let h = ExecuteScriptCompletedHandler::create(Box::new(move |_, r| { let _ = tx.send(r); Ok(()) }));
    unsafe { w.ExecuteScript(&HSTRING::from(s), &h).unwrap() };
    let mut out = None;
    pump(|| { out = rx.try_recv().ok(); out.is_some() }, 20);
    out.unwrap_or("no answer".into())
}
fn go(w: &ICoreWebView2, url: &str) -> bool {
    let (tx, rx) = mpsc::channel();
    let mut t = 0;
    unsafe {
        w.add_NavigationCompleted(&NavigationCompletedEventHandler::create(Box::new(move |_, a| {
            let mut ok = BOOL(0); a.unwrap().IsSuccess(&mut ok)?; let _ = tx.send(ok.as_bool()); Ok(()) })), &mut t).unwrap();
        w.Navigate(&HSTRING::from(url)).unwrap();
    }
    let mut ok = false;
    pump(|| match rx.try_recv() { Ok(v) => { ok = v; true } _ => false }, 30);
    unsafe { w.remove_NavigationCompleted(t).unwrap() };
    ok
}

fn main() -> windows::core::Result<()> { unsafe {
    let args: Vec<String> = std::env::args().collect();
    CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
    let inst = GetModuleHandleW(None)?;
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: w!("spike"), ..Default::default() });
    let hwnd = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP, w!("spike"), w!("spike"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 50, 50, 900, 700, None, None, Some(inst.into()), None)?;
    let mut d3d = None;
    D3D11CreateDevice(None, D3D_DRIVER_TYPE_WARP, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d3d), None, None)?;
    let dx: IDXGIDevice = d3d.unwrap().cast()?;
    let dc: IDCompositionDevice = DCompositionCreateDevice(&dx)?;
    let target = dc.CreateTargetForHwnd(hwnd, true)?;
    let (root, web) = (dc.CreateVisual()?, dc.CreateVisual()?);
    root.AddVisual(&web, false, None)?;
    target.SetRoot(&root)?; dc.Commit()?;

    let opt = CoreWebView2EnvironmentOptions::default();
    opt.set_are_browser_extensions_enabled(true);
    let opt: ICoreWebView2EnvironmentOptions = opt.into();
    let data = std::env::current_dir().unwrap().join("profile");
    let (tx, rx) = mpsc::channel();
    CreateCoreWebView2EnvironmentWithOptions(None, &HSTRING::from(data.as_path()), &opt,
        &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |r, e| { let _ = tx.send((r, e)); Ok(()) })))?;
    let mut env = None; pump(|| { env = rx.try_recv().ok(); env.is_some() }, 60);
    let (r, env) = env.expect("environment"); r?;
    let env: ICoreWebView2Environment3 = env.unwrap().cast()?;
    let mut v = PWSTR::null(); env.BrowserVersionString(&mut v)?; println!("version {}", v.to_string().unwrap());
    let (tx, rx) = mpsc::channel();
    env.CreateCoreWebView2CompositionController(hwnd, &CreateCoreWebView2CompositionControllerCompletedHandler::create(Box::new(move |r, c| { let _ = tx.send((r, c)); Ok(()) })))?;
    let mut c = None; pump(|| { c = rx.try_recv().ok(); c.is_some() }, 60);
    let (r, comp) = c.expect("controller"); r?;
    let comp = comp.unwrap();
    comp.SetRootVisualTarget(&web)?;
    let ctl: ICoreWebView2Controller = comp.cast()?;
    ctl.SetBounds(RECT { left: 0, top: 0, right: 880, bottom: 650 })?;
    ctl.SetIsVisible(true)?; dc.Commit()?;
    let w = ctl.CoreWebView2()?;
    let p: ICoreWebView2Profile7 = w.cast::<ICoreWebView2_13>()?.Profile()?.cast()?;

    let list = |p: &ICoreWebView2Profile7| -> Vec<(String, String, bool)> {
        let (tx, rx) = mpsc::channel();
        p.GetBrowserExtensions(&ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |_, l| {
            let mut out = vec![];
            if let Some(l) = l { let mut n = 0; l.Count(&mut n)?;
                for i in 0..n { let e = l.GetValueAtIndex(i)?; let (mut id, mut name, mut on) = (PWSTR::null(), PWSTR::null(), BOOL(0));
                    e.Id(&mut id)?; e.Name(&mut name)?; e.IsEnabled(&mut on)?;
                    out.push((id.to_string().unwrap(), name.to_string().unwrap(), on.as_bool())); } }
            let _ = tx.send(out); Ok(()) }))).unwrap();
        let mut o = None; pump(|| { o = rx.try_recv().ok(); o.is_some() }, 20); o.unwrap_or_default()
    };
    println!("extensions at start {:?}", list(&p));
    if let Some(dir) = args.get(1) {
        let (tx, rx) = mpsc::channel();
        p.AddBrowserExtension(&HSTRING::from(dir.as_str()), &ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |r, _| { let _ = tx.send(r); Ok(()) })))?;
        let mut o = None; pump(|| { o = rx.try_recv().ok(); o.is_some() }, 60); println!("add {o:?}");
        pump(|| false, 8);
        println!("extensions now {:?}", list(&p));
    }
    println!("navigated {}", go(&w, "https://example.com/"));
    println!("cookie before {}", js(&w, "document.cookie"));
    js(&w, "document.cookie='kept=yes;max-age=86400;path=/'");
    for u in ["https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js", "https://static.criteo.net/js/ld/ld.js", "https://mc.yandex.ru/metrika/tag.js", "https://cdn.taboola.com/libtrc/msn/loader.js", "https://code.jquery.com/jquery-3.7.1.min.js"] {
        js(&w, &format!("window.r='pending';var s=document.createElement('script');s.src='{u}';s.onload=()=>r='loaded';s.onerror=()=>r='BLOCKED';document.head.append(s);0"));
        let mut r = String::new();
        for _ in 0..20 { pump(|| false, 1); r = js(&w, "window.r"); if !r.contains("pending") { break } }
        println!("{u} {r} {}", js(&w, "window.adsbygoogle ? Object.keys(window.adsbygoogle)+String(window.adsbygoogle.push).slice(0,80) : 0"));
    }
    for (id, ..) in list(&p).iter().filter(|e| e.1.contains("uBlock")) {
        println!("popup {} title {}", go(&w, &format!("chrome-extension://{id}/popup.html")), js(&w, "document.title+'|'+document.body.innerText.slice(0,200)"));
        println!("dashboard {} {}", go(&w, &format!("chrome-extension://{id}/dashboard.html")), js(&w, "document.title+'|'+document.body.innerText.slice(0,200)"));
    }
    ctl.Close()?; pump(|| false, 3);
    Ok(())
} }
