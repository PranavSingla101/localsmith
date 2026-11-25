// Two small programs of ours: one waits for an Apple event of our own made-up kind, the other sends it. Never asks for consent.
// Outside a sandbox macOS answers -1744 ("would need consent"), so nothing is ever delivered without your click.
import AppKit
let a = CommandLine.arguments, kind: AEEventClass = 0x4C53_4D21, ping: AEEventID = 0x7069_6E67
let handler: AEEventHandlerUPP = { _, _, _ in print("DELIVERED"); fflush(stdout); return 0 }
switch a[1] {
case "ready": print("READY")
case "receive":
    AEInstallEventHandler(kind, ping, handler, nil, false)
    NSApplication.shared.setActivationPolicy(.prohibited); print("WAITING"); fflush(stdout); NSApplication.shared.run()
case "send":
    let e = NSAppleEventDescriptor(eventClass: kind, eventID: ping, targetDescriptor: NSAppleEventDescriptor(processIdentifier: pid_t(a[2])!), returnID: -1, transactionID: 0)
    var reply = AppleEvent()
    let sent = AESendMessage(e.aeDesc, &reply, AESendMode(kAEWaitReply) | 0x0002_0000, 180)                       // 0x20000: do not ask for consent
    print("AE \(sent != 0 ? Int32(sent) : NSAppleEventDescriptor(aeDescNoCopy: &reply).paramDescriptor(forKeyword: 0x6572_726E)?.int32Value ?? 0)")
default: exit(2)
}
