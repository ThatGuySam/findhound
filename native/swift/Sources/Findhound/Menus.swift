import AppKit
import SwiftUI

/// A menu item that runs a closure.
final class MenuItem: NSMenuItem {
    private let run: () -> Void

    init(_ title: String, key: String = "", run: @escaping () -> Void) {
        self.run = run
        super.init(title: title, action: #selector(pick), keyEquivalent: key)
        target = self
    }
    required init(coder: NSCoder) { fatalError() }
    @objc private func pick() { run() }
}

/// Marks a place in the window where a menu can open. Standard menus bring arrow keys,
/// typing to select and VoiceOver along.
@MainActor final class Anchor {
    weak var view: NSView?

    func open(_ menu: NSMenu, above: Bool = false) {
        guard let view else { return }
        let gap: CGFloat = 6
        let top = above ? view.bounds.maxY + gap + menu.size.height : view.bounds.minY - gap
        menu.popUp(
            positioning: nil, at: NSPoint(x: view.bounds.maxX - menu.size.width, y: top), in: view)
    }
}

struct AnchorView: NSViewRepresentable {
    let anchor: Anchor
    func makeNSView(context: Context) -> NSView {
        let view = NSView()
        anchor.view = view
        return view
    }
    func updateNSView(_ view: NSView, context: Context) { anchor.view = view }
}

extension Model {
    func actionsMenu() -> NSMenu? {
        guard phase == .results, let item = current, !item.actions.isEmpty else { return nil }
        let (number, row) = (now.number, picked)
        let menu = NSMenu()
        menu.autoenablesItems = false
        for (i, action) in item.actions.enumerated() {
            let entry = MenuItem(action.title(for: item), key: "\(i + 1)") { [weak self] in
                self?.open(number: number, row: row, action: i)
            }
            menu.addItem(entry)
        }
        return menu
    }

    func showRecent(at anchor: Anchor) {
        recent { rows in
            MainActor.assumeIsolated {
                let menu = NSMenu()
                menu.autoenablesItems = false
                menu.addItem(.sectionHeader(title: rows.isEmpty ? "No recent searches" : "Recent searches"))
                for row in rows {
                    menu.addItem(MenuItem(row.label) { [weak self] in
                        self?.query = row.query
                        SearchField.focus(selecting: false)
                    })
                }
                anchor.open(menu)
            }
        }
    }
}
