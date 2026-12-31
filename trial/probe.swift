// Ask macOS, without a prompt, whether this app may control Finder.
import AppKit
let target = NSAppleEventDescriptor(bundleIdentifier: "com.apple.finder")
let answer = AEDeterminePermissionToAutomateTarget(target.aeDesc, typeWildCard, typeWildCard, false)
try! "\(answer)".write(toFile: CommandLine.arguments[1], atomically: true, encoding: .utf8)
