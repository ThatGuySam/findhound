import SwiftUI

/// Every part of the shadcn look on one page, to compare with ui.shadcn.com. Open it with
/// FINDHOUND_VIEW=kit.
struct ShadGallery: View {
    @State private var popups = Popups()
    @State private var labels = Labels()
    @State private var text = ""
    @State private var on = true
    @State private var off = false
    @State private var choice = "Comfortable"
    @State private var tab = "Account"
    @State private var amount = 40.0
    @State private var page = 2
    @State private var menu = CGRect.zero
    @State private var more = CGRect.zero

    var body: some View {
        ScrollView {
            HStack(alignment: .top, spacing: 32) {
                VStack(alignment: .leading, spacing: 32) {
                    buttons
                    badges
                    choices
                    fields
                    floating
                }
                .frame(width: 440, alignment: .leading)
                VStack(alignment: .leading, spacing: 32) {
                    blocks
                    lists
                    waiting
                }
                .frame(width: 440, alignment: .leading)
            }
            .padding(32)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Shad.background)
        .foregroundStyle(Shad.foreground)
        .showsLabels(labels)
        .shadPopups(popups)
        .environment(\.look, Look(shad: true))
    }

    private func part(_ name: String, @ViewBuilder _ content: () -> some View) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(name).font(Shad.xs.weight(.medium)).foregroundStyle(Shad.onMuted)
            content()
        }
    }

    private var buttons: some View {
        part("Button") {
            // All six in one row are wider than the column.
            ForEach([0, 3], id: \.self) { first in
                HStack(spacing: 8) {
                    ForEach(ShadButtonStyle.Variant.allCases[first..<first + 3], id: \.self) { kind in
                        Button(kind.rawValue.capitalized) {}.buttonStyle(.shad(kind, .sm))
                    }
                }
            }
            HStack(spacing: 8) {
                Button("xs") {}.buttonStyle(.shad(.outline, .xs))
                Button("sm") {}.buttonStyle(.shad(.outline, .sm))
                Button("default") {}.buttonStyle(.shad(.outline, .md))
                Button("lg") {}.buttonStyle(.shad(.outline, .lg))
                Button {} label: { Lucide("plus") }.buttonStyle(.shad(.outline, .icon))
                Button("Disabled") {}.buttonStyle(.shad()).disabled(true)
            }
            ShadButtonGroup(parts: [.init(title: "Archive"), .init(title: "Report"), .init(title: "", icon: "ellipsis")])
        }
    }

    private var badges: some View {
        part("Badge and Kbd") {
            HStack(spacing: 8) {
                ForEach(ShadBadge<EmptyView>.Variant.allCases, id: \.self) { kind in
                    ShadBadge(kind.rawValue.capitalized, kind)
                }
            }
            HStack(spacing: 4) { ForEach(["⌘", "⇧", "K"], id: \.self) { ShadKbd($0) } }
        }
    }

    private var choices: some View {
        part("Switch, Checkbox, Radio group, Toggle group, Slider") {
            HStack(spacing: 16) {
                ShadSwitch(on: $on, name: "On")
                ShadSwitch(on: $off, name: "Off")
                ShadSwitch(on: $on, small: true, name: "Small")
                ShadCheckbox(on: $on, name: "Checked")
                ShadCheckbox(on: $off, name: "Not checked")
                ShadCheckbox(on: $off, name: "Invalid", invalid: true)
            }
            ShadRadioGroup(options: ["Default", "Comfortable", "Compact"], value: $choice)
            ShadToggleGroup(options: ["Default", "Comfortable", "Compact"], value: $choice, name: "Density")
            ShadSlider(value: $amount, name: "Amount")
        }
    }

    private var fields: some View {
        part("Input, Input group, Textarea, Select") {
            ShadInput(prompt: "name@example.com", text: $text)
            ShadInput(prompt: "Invalid", text: $text, invalid: true)
            ShadInputGroup(prompt: "Search", text: $text) { Lucide("search") } after: { ShadKbd("⌘K") }
            ShadTextarea(prompt: "Type your message here.", text: $text)
            ShadSelect(
                options: ["Default", "Comfortable", "Compact"].map { .init(name: $0) }, value: choice,
                width: 200, name: "Density"
            ) { choice = $0 }
        }
    }

    private var floating: some View {
        part("Dropdown menu, Popover, Dialog, Sheet, Toast, Tooltip, Hover card") {
            HStack(spacing: 8) {
                Button("Menu") { popups.open(Self.menu(at: menu)) }
                    .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { menu = $0 }
                Button("Popover") {
                    popups.open(
                        Popups.Panel(
                            anchor: more,
                            content: AnyView(
                                VStack(alignment: .leading, spacing: 8) {
                                    Text("Dimensions").font(Shad.sm.weight(.medium))
                                    Text("Set the size of the layer.").font(Shad.sm).foregroundStyle(Shad.onMuted)
                                })))
                }
                .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { more = $0 }
                Button("Dialog") { ask(alert: false) }
                Button("Alert") { ask(alert: true) }
            }
            .buttonStyle(.shad(.outline, .sm))
            HStack(spacing: 8) {
                Button("Sheet") {
                    popups.open(Popups.Sheet(edge: .trailing, content: AnyView(Text("Edit profile").fontWeight(.semibold))))
                }
                Button("Toast") {
                    popups.toast(.init(title: "Event has been created", text: "Sunday at 9:00 AM", icon: "circle-check", action: ("Undo", {})))
                }
                Button("Tooltip") {}.named("Add to library")
                ShadHoverCard {
                    Button("Hover card") {}
                } content: {
                    VStack(alignment: .leading, spacing: 4) {
                        Text("@nextjs").fontWeight(.semibold)
                        Text("The React framework.")
                    }
                    .font(Shad.sm)
                }
            }
            .buttonStyle(.shad(.outline, .sm))
            // The same surfaces at rest, so a picture of this page has them too.
            ShadMenuList(entries: Self.menu(at: .zero).entries, select: false, picked: 2, open: nil, hover: { _, _ in }, choose: { _ in })
                .frame(width: 224)
            ShadTooltip(text: "Add to library")
            ShadToastView(toast: .init(title: "Event has been created", text: "Sunday at 9:00 AM", action: ("Undo", {})))
        }
    }

    static func menu(at anchor: CGRect) -> ShadMenu {
        ShadMenu(
            entries: [
                .label("My account"), .separator,
                .item("Profile", icon: "user", shortcut: "⇧⌘P"),
                .item("Settings", icon: "settings", shortcut: "⌘S"),
                .item("Invite users", icon: "plus", children: [.item("Email"), .item("Message"), .separator, .item("More…")]),
                .separator,
                .item("Delete", icon: "trash-2", destructive: true),
            ], anchor: anchor, width: 224)
    }

    private func ask(alert: Bool) {
        popups.open(
            Popups.Dialog(
                alert: alert,
                content: AnyView(
                    VStack(alignment: .leading, spacing: 16) {
                        VStack(alignment: .leading, spacing: 8) {
                            Text(alert ? "Are you sure?" : "Edit profile").font(Shad.lg.weight(.semibold))
                            Text("This can't be undone.").font(Shad.sm).foregroundStyle(Shad.onMuted)
                        }
                        HStack(spacing: 8) {
                            Spacer()
                            Button("Cancel") { popups.closeDialog() }.buttonStyle(.shad(.outline))
                            Button("Continue") { popups.closeDialog() }.buttonStyle(.shad())
                        }
                    })))
    }

    private var blocks: some View {
        part("Card, Field, Alert, Item, Tabs, Accordion") {
            ShadCard {
                VStack(alignment: .leading, spacing: 6) {
                    Text("Notifications").fontWeight(.semibold)
                    Text("You have 3 unread messages.").font(Shad.sm).foregroundStyle(Shad.onMuted)
                }
                ShadField { Text("Push notifications") } control: { ShadSwitch(on: $on, name: "Push notifications") }
                Button("Mark all as read") {}.buttonStyle(.shad())
            }
            ShadAlert(title: "Heads up!", text: "You can add components to your app.", icon: "terminal")
            ShadAlert(title: "Your session has expired.", text: "Please log in again.", icon: "circle-alert", destructive: true)
            ShadItem(title: "Two-factor authentication", text: "Verify by email or phone.", icon: "info") {
                Button("Enable") {}.buttonStyle(.shad(.outline, .sm))
            }
            ShadTabs(tabs: ["Account", "Password", "Team"], value: $tab)
            ShadTabs(tabs: ["Account", "Password", "Team"], value: $tab, line: true)
            ShadAccordion(
                parts: [
                    ("Is it accessible?", "Yes. VoiceOver reads each question and whether it is open."),
                    ("Is it animated?", "Yes, unless Reduce Motion is on."),
                ], open: 0)
        }
    }

    private var lists: some View {
        part("Breadcrumb, Table, Pagination, Avatar") {
            ShadBreadcrumb(parts: [("Home", {}), ("Components", {}), ("Breadcrumb", {})])
            ShadTable(
                head: ["Invoice", "Status", "Amount"],
                rows: [["INV001", "Paid", "$250.00"], ["INV002", "Pending", "$150.00"], ["INV003", "Unpaid", "$350.00"]])
            ShadPagination(count: 3, page: $page)
            HStack(spacing: 16) {
                ShadAvatar(letters: "AB")
                ShadAvatar.Stack(letters: ["AB", "CD", "EF"])
            }
        }
    }

    private var waiting: some View {
        part("Progress, Skeleton, Spinner, Empty") {
            ShadProgress(value: amount / 100)
            HStack(spacing: 16) {
                ShadSkeleton(width: 48, height: 48, radius: 24)
                VStack(alignment: .leading, spacing: 8) {
                    ShadSkeleton(width: 250)
                    ShadSkeleton(width: 200)
                }
                ShadSpinner()
            }
            ShadEmpty(icon: "inbox", title: "No projects yet", text: "Create your first project to get started.") {
                Button("Create project") {}.buttonStyle(.shad())
            }
            .frame(height: 260)
            .overlay { RoundedRectangle(soft: Shad.Radius.lg).strokeBorder(Shad.border, style: StrokeStyle(dash: [4])) }
        }
    }
}
