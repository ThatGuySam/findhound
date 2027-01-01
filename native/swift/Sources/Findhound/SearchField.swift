import AppKit
import SwiftUI

/// The search box. SwiftUI's own keeps the arrow keys to itself, so the list could not
/// move while someone types.
struct SearchField: NSViewRepresentable {
    @Binding var text: String
    let model: Model
    @Environment(\.look) private var look

    func makeNSView(context: Context) -> NSTextField {
        let field = Field()
        dress(field)
        field.isBordered = false
        field.drawsBackground = false
        field.focusRingType = .none
        field.usesSingleLineMode = true
        field.lineBreakMode = .byTruncatingTail
        field.cell?.isScrollable = true
        field.delegate = context.coordinator
        field.stringValue = text
        field.setAccessibilityLabel("Search")
        field.setContentHuggingPriority(.defaultLow, for: .horizontal)
        field.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        Field.current = field
        return field
    }

    private func dress(_ field: NSTextField) {
        let font = NSFont.systemFont(ofSize: look.shad ? 16 : 18, weight: .regular)
        if field.font == font && field.placeholderAttributedString != nil { return }
        let hint = look.shad ? NSColor(Shad.onMuted) : .placeholderTextColor
        field.font = font
        field.textColor = look.shad ? NSColor(Shad.foreground) : .labelColor
        field.placeholderAttributedString = NSAttributedString(
            string: "Search conversations, projects and files", attributes: [.font: font, .foregroundColor: hint])
    }

    func updateNSView(_ field: NSTextField, context: Context) {
        dress(field)
        guard field.stringValue != text else { return }
        field.stringValue = text
        field.currentEditor()?.selectedRange = NSRange(location: (text as NSString).length, length: 0)
    }

    func makeCoordinator() -> Coordinator { Coordinator(self) }

    @MainActor static func focus(selecting: Bool = true) {
        guard let field = Field.current, let window = field.window else { return }
        window.makeFirstResponder(field)
        if selecting { field.currentEditor()?.selectAll(nil) }
    }

    final class Field: NSTextField {
        weak static var current: Field?

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            window?.initialFirstResponder = self
        }
    }

    final class Coordinator: NSObject, NSTextFieldDelegate {
        let parent: SearchField
        init(_ parent: SearchField) { self.parent = parent }

        func controlTextDidChange(_ note: Notification) {
            guard let field = note.object as? NSTextField else { return }
            parent.text = field.stringValue
        }

        func control(_ control: NSControl, textView: NSTextView, doCommandBy key: Selector) -> Bool {
            MainActor.assumeIsolated { handle(key) }
        }

        @MainActor private var atEnd: Bool {
            guard let editor = Field.current?.currentEditor() else { return false }
            return editor.selectedRange == NSRange(location: (editor.string as NSString).length, length: 0)
        }

        @MainActor private func handle(_ key: Selector) -> Bool {
            let model = parent.model
            switch key {
            case #selector(NSResponder.moveUp(_:)): model.move(-1)
            case #selector(NSResponder.moveDown(_:)): model.move(1)
            case #selector(NSResponder.pageUp(_:)), #selector(NSResponder.scrollPageUp(_:)): model.page(-8)
            case #selector(NSResponder.pageDown(_:)), #selector(NSResponder.scrollPageDown(_:)): model.page(8)
            case #selector(NSResponder.moveToBeginningOfDocument(_:)): model.page(-1000)
            case #selector(NSResponder.moveToEndOfDocument(_:)): model.page(1000)
            case #selector(NSResponder.insertTab(_:)) where model.canComplete: model.enter(0)
            case #selector(NSResponder.insertNewline(_:)): model.enter(0)
            // At the end of the words there is nothing to move over.
            case #selector(NSResponder.moveRight(_:)) where atEnd && model.preview == nil: model.showPicked()
            // Option-Return.
            case #selector(NSResponder.insertNewlineIgnoringFieldEditor(_:)): model.enter(1)
            case #selector(NSResponder.cancelOperation(_:)):
                if model.preview != nil { model.closePreview() } else if model.query.isEmpty { NSApp.hide(nil) } else { model.query = "" }
            default: return false
            }
            return true
        }
    }
}
