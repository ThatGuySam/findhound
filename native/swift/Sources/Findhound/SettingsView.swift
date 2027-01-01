import SwiftUI

/// The rows come from native/settings.py. This page only draws them, as standard controls.
struct SettingsView: View {
    let model: Model
    /// Menus that open above this window in the shadcn look.
    @State private var popups = Popups()

    private struct Part: Identifiable {
        let id: Int
        var head: Setting?
        var rows: [Setting] = []
    }

    private var parts: [Part] {
        var out: [Part] = []
        for row in model.settings {
            if row.kind == "section" || row.kind == "error" {
                out.append(Part(id: out.count, head: row))
            } else if out.isEmpty {
                out.append(Part(id: 0, rows: [row]))
            } else {
                out[out.count - 1].rows.append(row)
            }
        }
        return out
    }

    var body: some View {
        Group {
            if model.settings.isEmpty {
                if model.settingsFailed {
                    ContentUnavailableView {
                        Label("Settings aren’t available", systemImage: "gearshape")
                    } actions: {
                        Button("Try Again") { model.loadSettings() }
                    }
                } else {
                    ProgressView().controlSize(.small)
                }
            } else {
                if model.look.shad { cards } else { form }
            }
        }
        .frame(width: 500)
        .frame(minHeight: 420, idealHeight: 560, maxHeight: .infinity)
        .background { if model.look.shad { Shad.background.ignoresSafeArea() } }
        .shadPopups(popups)
        .environment(\.look, model.look)
        .onAppear { model.loadSettings() }
    }

    // MARK: The shadcn look

    private var cards: some View {
        ScrollView {
            VStack(spacing: 16) {
                ForEach(parts) { part in
                    ShadCard(spacing: 16) {
                        if let head = part.head {
                            VStack(alignment: .leading, spacing: 6) {
                                Text(head.label).font(Shad.sm.weight(.semibold))
                                if !head.detail.isEmpty {
                                    Text(head.detail)
                                        .font(Shad.sm)
                                        .lineSpacing(3)
                                        .foregroundStyle(head.kind == "error" ? Shad.destructive : Shad.onMuted)
                                        .fixedSize(horizontal: false, vertical: true)
                                }
                            }
                        }
                        VStack(spacing: 12) {
                            ForEach(Array(part.rows.enumerated()), id: \.offset) { i, row in
                                if i > 0 { ShadSeparator() }
                                field(row)
                            }
                        }
                    }
                }
            }
            .padding(20)
        }
        .id(model.iconsLoaded)
    }

    @ViewBuilder private func field(_ row: Setting) -> some View {
        ShadField {
            HStack(spacing: 8) {
                if row.kind == "switch", let image = model.icons.app(row.icon(0)) { image }
                Text(row.label).fixedSize(horizontal: false, vertical: true)
            }
        } control: {
            switch row.kind {
            case "choice" where row.name == "kit":
                ShadToggleGroup(
                    options: row.options, value: Binding(get: { row.value }, set: { model.set(row, to: $0) }),
                    size: .sm, name: row.label)
            case "choice":
                ShadSelect(
                    options: row.options.enumerated().map { i, option in
                        .init(name: option, image: model.icons.app(row.icon(i)), asks: option.hasSuffix("…"))
                    },
                    value: row.value, size: .sm, name: row.label
                ) { model.set(row, to: $0) }
            case "switch":
                ShadSwitch(
                    on: Binding(get: { row.value == "on" }, set: { model.set(row, to: $0 ? "on" : "off") }),
                    name: row.label)
            default:
                if model.applying == row.id {
                    ShadSpinner()
                } else if let label = row.options.first {
                    Button(label) { model.set(row, to: "") }
                        .buttonStyle(.shad(.outline, .sm))
                        .disabled(model.applying != nil)
                }
            }
        }
    }

    // MARK: The Swift look

    private var form: some View {
        Form {
            ForEach(parts) { part in
                Section {
                    ForEach(Array(part.rows.enumerated()), id: \.offset) { _, row in control(row) }
                } header: {
                    if let head = part.head { Text(head.label) }
                } footer: {
                    if let head = part.head, !head.detail.isEmpty {
                        Text(head.detail)
                            .foregroundStyle(head.kind == "error" ? AnyShapeStyle(.red) : AnyShapeStyle(.secondary))
                            .multilineTextAlignment(.leading)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(.horizontal, 10)
                    }
                }
            }
        }
        .formStyle(.grouped)
        .id(model.iconsLoaded)
    }

    @ViewBuilder private func control(_ row: Setting) -> some View {
        switch row.kind {
        case "choice":
            // More… and Other app… ask for something else, so they never stay chosen.
            let real = row.options.enumerated().filter { !$0.element.hasSuffix("…") }
            let asks = row.options.filter { $0.hasSuffix("…") }
            Picker(row.label, selection: Binding(get: { row.value }, set: { model.set(row, to: $0) })) {
                ForEach(real, id: \.element) { i, option in
                    Label {
                        Text(option)
                    } icon: {
                        if let image = model.icons.app(row.icon(i)) {
                            image
                        } else if !row.icon(i).isEmpty {
                            Image(systemName: "globe")
                        }
                    }
                    .tag(option)
                }
                if !asks.isEmpty {
                    Divider()
                    ForEach(asks, id: \.self) { Text($0).tag($0) }
                }
            }
        case "switch":
            Toggle(isOn: Binding(get: { row.value == "on" }, set: { model.set(row, to: $0 ? "on" : "off") })) {
                HStack(spacing: 8) {
                    if let image = model.icons.app(row.icon(0)) { image }
                    Text(row.label)
                }
            }
        case "button":
            LabeledContent(row.label) {
                if model.applying == row.id {
                    ProgressView().controlSize(.small).accessibilityLabel("Working")
                } else if let label = row.options.first {
                    Button(label) { model.set(row, to: "") }.disabled(model.applying != nil)
                }
            }
        default:
            Text(row.label)
        }
    }
}
