// Test target: a window with one NSSecureTextField (or NSTextField with --plain).
// Prints the field's value when Return is pressed, or after a timeout.
import AppKit
import Carbon

let plain = CommandLine.arguments.contains("--plain")
let timeout = 12.0

final class D: NSObject, NSApplicationDelegate, NSTextFieldDelegate {
    var win: NSWindow!
    var field: NSTextField!
    func applicationDidFinishLaunching(_ n: Notification) {
        win = NSWindow(contentRect: NSRect(x: 300, y: 300, width: 360, height: 80), styleMask: [.titled], backing: .buffered, defer: false)
        win.title = "spike1 target"
        field = plain ? NSTextField(frame: NSRect(x: 20, y: 25, width: 320, height: 24)) : NSSecureTextField(frame: NSRect(x: 20, y: 25, width: 320, height: 24))
        field.target = self
        field.action = #selector(done)
        win.contentView!.addSubview(field)
        win.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
        win.makeFirstResponder(field)
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.0) {
            print("READY secureInput=\(IsSecureEventInputEnabled())"); fflush(stdout)
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + timeout) { self.finish("timeout") }
    }
    @objc func done() { finish("return") }
    func finish(_ why: String) {
        print("RESULT[\(why)] secureInput=\(IsSecureEventInputEnabled()) value=<\(field.stringValue)>"); fflush(stdout)
        exit(0)
    }
}
let app = NSApplication.shared
app.setActivationPolicy(.regular)
let d = D()
app.delegate = d
app.run()
