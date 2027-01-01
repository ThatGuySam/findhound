import SwiftUI

/// The rows come from native/settings.py. This page only draws them, as standard controls.
struct SettingsView: View {
    let model: Model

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
                form
            }
        }
        .frame(width: 500)
        .frame(minHeight: 420, idealHeight: 560, maxHeight: .infinity)
        .onAppear { model.loadSettings() }
    }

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
                        if let image = model.icons.app(row.icon(i)) { image } else { Image(systemName: "globe") }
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
