// Offline WebKit DOM bridge for the Kotlin sync integration test. No remote navigation.
import AppKit
import WebKit

let app = NSApplication.shared

final class Bridge: NSObject, WKNavigationDelegate {
    private let view = WKWebView(frame: NSRect(x: 0, y: 0, width: 430, height: 900))
    private var ready = false

    func start() throws {
        let fixture = try String(contentsOfFile: "scripts/portal-webkit-fixture.html", encoding: .utf8)
        let pages = try String(contentsOfFile: "app/src/test/resources/portal-pages.json", encoding: .utf8)
        view.navigationDelegate = self
        view.loadHTMLString(fixture.replacingOccurrences(of: "__PAGES__", with: pages),
                            baseURL: URL(string: "http://localhost"))
    }

    func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
                 decisionHandler: @escaping (WKNavigationActionPolicy) -> Void) {
        let url = action.request.url
        let allowed = url?.scheme == "about" || (url?.scheme == "http" && url?.host == "localhost")
        decisionHandler(allowed ? .allow : .cancel)
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        guard !ready else { return }
        ready = true
        print("READY")
        fflush(stdout)
        DispatchQueue.global().async {
            while let line = readLine() {
                guard let input = try? JSONSerialization.jsonObject(with: Data(line.utf8), options: [.fragmentsAllowed]) as? String else { exit(3) }
                // Substitute only the allowlisted origin for this offline fixture.
                let js = input.replacingOccurrences(of: "https://students.cuchd.in", with: "http://localhost")
                let done = DispatchSemaphore(value: 0)
                DispatchQueue.main.async {
                    self.view.evaluateJavaScript(js) { value, error in
                        if let error = error {
                            FileHandle.standardError.write(Data(("WebKit evaluation failed: "+error.localizedDescription+"\n").utf8))
                            exit(4)
                        }
                        guard let encoded = try? JSONSerialization.data(withJSONObject: value ?? NSNull(), options: [.fragmentsAllowed]),
                              let response = String(data: encoded, encoding: .utf8) else { exit(5) }
                        print(response)
                        fflush(stdout)
                        done.signal()
                    }
                }
                done.wait()
            }
            exit(0)
        }
    }
}

let bridge = Bridge()
try bridge.start()
DispatchQueue.main.asyncAfter(deadline: .now() + 180) { exit(6) }
app.run()
