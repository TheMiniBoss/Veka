// Throwaway: does WKWebView run uBlock Origin Lite and keep its cookies? swiftc web.swift -o web && ./web <extension folder>
import AppKit
import WebKit
@available(macOS 15.5, *)
@MainActor final class Spike: NSObject, NSApplicationDelegate {
    var window: NSWindow!
    func applicationDidFinishLaunching(_ n: Notification) { Task { await run(); NSApp.terminate(nil) } }
    func js(_ w: WKWebView, _ s: String) async -> String { do { return "\(try await w.evaluateJavaScript(s) ?? "nil")" } catch { return "error \(error)" } }
    func sleep(_ s: Double) async { try? await Task.sleep(nanoseconds: UInt64(s * 1e9)) }
    func run() async {
        let conf = WKWebViewConfiguration()
        conf.websiteDataStore = WKWebsiteDataStore(forIdentifier: UUID(uuidString: "6F0B3C4E-51A2-4C0E-9B0D-2D7B7C0E5A11")!)
        var ctx: WKWebExtensionContext?
        if CommandLine.arguments.count > 1 {
            let cc = WKWebExtensionController.Configuration(identifier: UUID(uuidString: "6F0B3C4E-51A2-4C0E-9B0D-2D7B7C0E5A12")!)
            cc.defaultWebsiteDataStore = conf.websiteDataStore
            let c = WKWebExtensionController(configuration: cc)
            do {
                let e = try await WKWebExtension(resourceBaseURL: URL(fileURLWithPath: CommandLine.arguments[1]))
                print("extension", e.displayName ?? "?", e.displayVersion ?? "?", "errors", e.errors)
                let x = WKWebExtensionContext(for: e); ctx = x
                x.uniqueIdentifier = "ubol"
                for p in e.requestedPermissions { x.setPermissionStatus(.grantedExplicitly, for: p) }
                for p in e.allRequestedMatchPatterns { x.setPermissionStatus(.grantedExplicitly, for: p) }
                try c.load(x)
                do { try await x.loadBackgroundContent() } catch { print("background", error) }
            } catch { print("load failed", error) }
            conf.webExtensionController = c
        }
        window = NSWindow(contentRect: NSRect(x: 100, y: 100, width: 900, height: 650), styleMask: [.titled], backing: .buffered, defer: false)
        let w = WKWebView(frame: window.contentView!.bounds, configuration: conf)
        window.contentView!.addSubview(w); window.orderFront(nil)
        await sleep(15)
        w.load(URLRequest(url: URL(string: "https://example.com/")!)); await sleep(5)
        print("cookie before:", await js(w, "document.cookie"))
        _ = await js(w, "document.cookie='kept=yes;max-age=86400;path=/';0")
        for u in ["https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js", "https://static.criteo.net/js/ld/ld.js", "https://mc.yandex.ru/metrika/tag.js", "https://cdn.taboola.com/libtrc/msn/loader.js", "https://code.jquery.com/jquery-3.7.1.min.js"] {
            _ = await js(w, "window.r='pending';var s=document.createElement('script');s.src='\(u)';s.onload=()=>r='loaded';s.onerror=()=>r='BLOCKED';document.head.append(s);0")
            await sleep(5); print(u, await js(w, "window.r+String(window.adsbygoogle && window.adsbygoogle.push).slice(0,80)"))
        }
        if let ctx { print("context errors", ctx.errors, "popup", ctx.action(for: nil)?.presentsPopup ?? false) }
        await sleep(2)
    }
}
if #available(macOS 15.5, *) { let d = Spike(); let a = NSApplication.shared; a.setActivationPolicy(.accessory); a.delegate = d; a.run() } else { print("macOS too old") }
