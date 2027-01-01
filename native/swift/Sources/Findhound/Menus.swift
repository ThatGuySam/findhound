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

    /// In the window, from its top left.
    var frame: CGRect {
        guard let view, let height = view.window?.contentView?.bounds.height else { return .zero }
        let box = view.convert(view.bounds, to: nil)
        return CGRect(x: box.minX, y: height - box.maxY, width: box.width, height: box.height)
    }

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

    /// The same menu in the shadcn look, for ⌘K and a right click.
    func actionsMenu(row: Int, at anchor: CGRect, side: VerticalEdge = .bottom, align: HorizontalAlignment = .leading) {
        guard phase == .results, hits.indices.contains(row), !hits[row].actions.isEmpty else { return }
        let (item, number) = (hits[row], now.number)
        var entries: [ShadMenu.Entry] = [.label("Actions")]
        for (i, action) in item.actions.enumerated() {
            entries.append(.item(action.title(for: item), image: icons.image(action.icon), shortcut: "\(i + 1)") { [weak self] in
                self?.open(number: number, row: row, action: i)
            })
        }
        if item.readable && !chatApps.isEmpty {
            let apps = chatApps.map { app in
                ShadMenu.Entry.item(app.name, image: icons.image(app.icon)) { [weak self] in
                    self?.start(app, with: Background(number: number, rows: [row]))
                }
            }
            entries += [.separator, .item("New chat about this in", children: apps)]
        }
        if item.readable && preview == nil {
            entries += [
                .separator,
                .item("Preview", shortcut: "P") { [weak self] in self?.show(number: number, row: row, item: item) },
            ]
        }
        labels.leave()
        popups.open(ShadMenu(entries: entries, anchor: anchor, side: side, align: align, width: 224))
    }

    func showRecent(at anchor: Anchor) {
        recent { [weak self] rows in
            MainActor.assumeIsolated {
                if let self, self.look.shad {
                    var entries: [ShadMenu.Entry] = [.label(rows.isEmpty ? "No recent searches" : "Recent searches")]
                    for row in rows {
                        entries.append(.item(row.label, icon: "search") { [weak self] in
                            self?.query = row.query
                            SearchField.focus(selecting: false)
                        })
                    }
                    self.labels.leave()
                    return self.popups.open(ShadMenu(entries: entries, anchor: anchor.frame, align: .trailing, width: 224))
                }
                let menu = NSMenu()
                menu.autoenablesItems = false
                menu.addItem(.sectionHeader(title: rows.isEmpty ? "No recent searches" : "Recent searches"))
                for row in rows {
                    menu.addItem(MenuItem(row.label) {
                        self?.query = row.query
                        SearchField.focus(selecting: false)
                    })
                }
                anchor.open(menu)
            }
        }
    }
}
