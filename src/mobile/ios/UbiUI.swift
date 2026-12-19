import Foundation
import SwiftUI

@main
struct UbiApp: App {
    var body: some Scene {
        WindowGroup { UbiWindow() }
    }
}

private struct Snapshot: Decodable {
    let root: String
    let dark: Bool
    let nodes: [String: Control]
}

private struct Control: Decodable {
    let kind, text, label, value, variant: String
    let checked, disabled, readOnly, caption, activate, toggle, select, dismiss: Bool
    let progress, columns: Int
    let padding, gap, size: CGFloat
    let children: [String]
    var title: String { text.isEmpty ? label : text }
}

private final class Screen: ObservableObject {
    private let handle = ubi_ui_create()
    @Published private(set) var snapshot: Snapshot?
    @Published var error: String?

    init() { receive(ubi_ui_send(handle, nil, 0)) }
    deinit { ubi_ui_destroy(handle) }

    func send(_ key: String, _ tag: String, _ value: Any? = nil) {
        var event: [String: Any] = ["key": key, "tag": tag]
        if let value { event["value"] = value }
        do {
            let data = try JSONSerialization.data(withJSONObject: event)
            guard data.count <= 4 * 1024 * 1024 else {
                error = "Event exceeds 4 MiB"
                return
            }
            data.withUnsafeBytes { (buffer: UnsafeRawBufferPointer) in
                receive(ubi_ui_send(handle, buffer.bindMemory(to: UInt8.self).baseAddress, UInt32(buffer.count)))
            }
        } catch { self.error = error.localizedDescription }
    }

    private func receive(_ reply: UnsafePointer<CChar>?) {
        guard let reply else { error = "Missing Ubi screen"; return }
        let data = Data(bytes: reply, count: strlen(reply))
        do {
            snapshot = try JSONDecoder().decode(Snapshot.self, from: data)
            error = nil
        } catch {
            let failure = try? JSONDecoder().decode([String: String].self, from: data)
            self.error = failure?["error"] ?? error.localizedDescription
        }
    }
}

private struct UbiWindow: View {
    @StateObject private var screen = Screen()

    var body: some View {
        ScrollView {
            if let error = screen.error {
                Text(verbatim: error).foregroundColor(.red).padding()
            }
            if let snapshot = screen.snapshot {
                NodeView(screen: screen, key: snapshot.root)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .scrollDismissesKeyboard(.interactively)
        .background(Color(uiColor: .systemGroupedBackground))
        .preferredColorScheme(screen.snapshot?.dark == true ? .dark : .light)
    }
}

private struct NodeView: View {
    @ObservedObject var screen: Screen
    let key: String

    var body: some View {
        if let n = screen.snapshot?.nodes[key] {
            widget(n)
                .disabled(n.disabled)
                .accessibilityIdentifier(key)
        }
    }

    private func children(_ n: Control) -> some View {
        ForEach(n.children, id: \.self) { child in
            NodeView(screen: screen, key: child)
        }
    }

    private func field(_ n: Control) -> Binding<String> {
        Binding(get: { screen.snapshot?.nodes[key]?.value ?? n.value },
                set: { screen.send(key, "Input", $0) })
    }

    @ViewBuilder private func widget(_ n: Control) -> some View {
        switch n.kind {
        case "Separator":
            Divider()
        case "Slider":
            Slider(value: Binding(get: { Double(n.progress) },
                                  set: { screen.send(key, "Select", Int($0.rounded())) }),
                   in: 0...100, step: 1)
                .accessibilityLabel(Text(verbatim: n.label))
                .frame(minHeight: 44)
        case "ProgressBar":
            ProgressView(value: Double(n.progress), total: 100)
                .accessibilityLabel(Text(verbatim: n.label))
        case "TextInput", "PasswordInput", "NumberInput", "TextArea":
            VStack(alignment: .leading, spacing: 6) {
                if n.caption { Text(verbatim: n.label).font(.caption) }
                Group {
                    if n.kind == "PasswordInput" {
                        SecureField(n.title, text: field(n))
                    } else if n.kind == "TextArea" {
                        TextField(n.title, text: field(n), axis: .vertical)
                    } else {
                        TextField(n.title, text: field(n))
                            .keyboardType(n.kind == "NumberInput" ? .numbersAndPunctuation : .default)
                    }
                }
                .textFieldStyle(.roundedBorder)
                .accessibilityLabel(Text(verbatim: n.label))
                .disabled(n.readOnly)
            }
        case "Heading":
            Text(verbatim: n.title)
                .font(.system(size: max(20, n.size), weight: .bold))
                .accessibilityAddTraits(.isHeader)
        case "Badge":
            Text(verbatim: n.title).font(.subheadline).foregroundColor(.accentColor)
        case "Row", "TableRow":
            HStack(spacing: n.gap) { children(n) }.padding(n.padding)
        case "Grid":
            LazyVGrid(columns: Array(repeating: GridItem(.flexible()), count: max(1, n.columns)),
                      spacing: n.gap) { children(n) }.padding(n.padding)
        case "Card", "Overlay":
            VStack(alignment: .leading, spacing: n.gap) {
                children(n)
                if n.dismiss {
                    Button("Dismiss") { screen.send(key, "Dismiss") }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(n.padding)
            .background(Color(uiColor: .secondarySystemGroupedBackground),
                        in: RoundedRectangle(cornerRadius: 18))
        default:
            if n.toggle {
                let checked = Binding(get: { n.checked }, set: { screen.send(key, "Toggle", $0) })
                if n.kind == "Checkbox" {
                    Button { checked.wrappedValue.toggle() } label: {
                        Label(n.title, systemImage: n.checked ? "checkmark.square.fill" : "square")
                            .frame(minHeight: 44)
                    }
                    .accessibilityValue(n.checked ? "Checked" : "Unchecked")
                } else {
                    Toggle(n.title, isOn: checked)
                }
            } else if n.activate || n.select {
                let action = Button {
                    screen.send(key, n.select ? "Select" : "Activate")
                } label: {
                    Text(verbatim: n.title).frame(maxWidth: .infinity, minHeight: 32)
                }
                if n.select ? n.checked : n.variant == "Primary" {
                    action.buttonStyle(.borderedProminent)
                } else {
                    action.buttonStyle(.bordered)
                }
            } else if !n.children.isEmpty || n.kind == "Window" {
                VStack(alignment: .leading, spacing: n.gap) { children(n) }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(n.padding)
            } else {
                Text(verbatim: n.title).font(.system(size: n.size))
            }
        }
    }
}
