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
    let modal, route, back: String?
    let dark: Bool
    let nodes: [String: Control]
}

private struct Control: Decodable {
    let kind, text, label, value, variant: String
    let checked, disabled, readOnly, caption, activate, toggle, select, dismiss: Bool
    let progress, columns: Int
    let padding, gap, size: CGFloat
    let collapse, width, percent, maxWidth: CGFloat?
    let minWidth, grow: CGFloat
    let center: Bool
    let expanded: Bool?
    let opacity: Double
    let tone: String
    let pressed: Bool
    let children: [String]
    var title: String { text.isEmpty ? label : text }
}

private final class Screen: ObservableObject {
    // Ubi packaged host begin (replace in preview)
    private var handle = ubi_ui_create()
    // UBI_SERVICES
    private let stateKey = "__UBI_STATE_KEY__"
    private var storage: String { "ubi.state." + stateKey }
    @Published private(set) var snapshot: Snapshot?
    @Published var error: String?

    init() {
        if !stateKey.isEmpty, let saved = UserDefaults.standard.data(forKey: storage) {
            receive(request(saved))
            if snapshot != nil { return }
            UserDefaults.standard.set(saved, forKey: storage + ":rejected")
            UserDefaults.standard.removeObject(forKey: storage)
            receive(request(nil))
            if snapshot != nil { error = "Saved state was incompatible. Started fresh." }
        } else {
            receive(request(nil))
        }
    }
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
            receive(request(data))
            if error == nil, snapshot?.modal == nil, !stateKey.isEmpty {
                guard let saved = request(Data(#"{"tag":"Save"}"#.utf8)),
                      let record = try JSONSerialization.jsonObject(with: saved) as? [String: Any],
                      record["state"] != nil else {
                    error = "Could not save application state"
                    return
                }
                UserDefaults.standard.set(saved, forKey: storage)
            }
            // UBI_AFTER_EVENT
        } catch { self.error = error.localizedDescription }
    }

    private func request(_ input: Data?) -> Data? {
        let reply: UnsafePointer<CChar>?
        if let input {
            guard !input.isEmpty, input.count <= 4 * 1024 * 1024 else { return nil }
            reply = input.withUnsafeBytes { (buffer: UnsafeRawBufferPointer) in
                ubi_ui_send(handle, buffer.bindMemory(to: UInt8.self).baseAddress, UInt32(buffer.count))
            }
        } else {
            reply = ubi_ui_send(handle, nil, 0)
        }
        guard let reply else { return nil }
        return Data(bytes: reply, count: strlen(reply))
    }

    private func receive(_ data: Data?) {
        guard let data else { error = "Missing Ubi screen"; return }
        do {
            snapshot = try JSONDecoder().decode(Snapshot.self, from: data)
            error = nil
        } catch {
            let failure = try? JSONDecoder().decode([String: String].self, from: data)
            self.error = failure?["error"] ?? error.localizedDescription
        }
    }
}
    // Ubi packaged host end

private struct UbiWindow: View {
    @StateObject private var screen = Screen()

    var body: some View {
        GeometryReader { geometry in
            VStack(alignment: .leading, spacing: 0) {
                if let back = screen.snapshot?.back {
                    Button { screen.send(back, "Select") } label: {
                        Label("Back", systemImage: "chevron.left").frame(minHeight: 44)
                    }.padding(.horizontal)
                }
                ScrollView {
                    if let error = screen.error {
                        Text(verbatim: error).foregroundColor(.red).padding()
                    }
                    if let snapshot = screen.snapshot {
                        NodeView(screen: screen, key: snapshot.root, viewport: geometry.size.width)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
                .id(screen.snapshot?.route)
                .scrollDismissesKeyboard(.interactively)
            }
        }
        .background(Color(uiColor: .systemGroupedBackground))
        .sheet(isPresented: Binding(get: { screen.snapshot?.modal != nil }, set: { shown in
            if !shown, let key = screen.snapshot?.modal { screen.send(key, "Dismiss") }
        })) {
            GeometryReader { geometry in
                if let key = screen.snapshot?.modal {
                    ScrollView { NodeView(screen: screen, key: key, viewport: geometry.size.width) }
                }
            }.presentationDetents([.medium, .large])
        }
        .preferredColorScheme(screen.snapshot?.dark == true ? .dark : .light)
        // UBI_OPEN_URL
        // UBI_CAMERA_SHEET
    }
}

// Size against the parent proposal so percentages also work inside grid cells.
private struct ControlWidth: Layout {
    let node: Control

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let available = proposal.width ?? .infinity
        let requested = node.width ?? node.percent.flatMap { ratio in proposal.width.map { $0 * ratio } }
        let limit = min(available, node.maxWidth ?? .infinity)
        let width = min(limit, max(node.minWidth, requested ?? available))
        let size = subviews[0].sizeThatFits(ProposedViewSize(width: width.isFinite ? width : nil, height: proposal.height))
        let natural = min(limit, max(node.minWidth, size.width))
        return CGSize(width: width.isFinite && (requested != nil || node.grow > 0) ? width : natural, height: size.height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        subviews[0].place(at: bounds.origin, proposal: ProposedViewSize(bounds.size))
    }
}

private struct NodeView: View {
    @ObservedObject var screen: Screen
    let key: String
    let viewport: CGFloat

    var body: some View {
        if let n = screen.snapshot?.nodes[key] {
            ControlWidth(node: n) { VStack(spacing: 0) { widget(n) } }
                .opacity(n.opacity)
                .accessibilityAddTraits(n.pressed ? .isSelected : [])
                .disabled(n.disabled)
                .accessibilityIdentifier(key)
        }
    }

    private func children(_ n: Control) -> some View {
        ForEach(n.children.filter { $0 != screen.snapshot?.modal && screen.snapshot?.nodes[$0] != nil }, id: \.self) { child in
            NodeView(screen: screen, key: child, viewport: viewport)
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
            let color: Color = n.tone == "Danger" ? .red : n.tone == "Success" ? .green : n.tone == "Warning" ? .orange : .accentColor
            Text(verbatim: n.title).font(.subheadline).foregroundColor(color)
                .padding(.horizontal, 10).padding(.vertical, 5)
                .overlay(Capsule().stroke(color))
        case "Row", "TableRow":
            ViewThatFits(in: .horizontal) {
                HStack(spacing: n.gap) { children(n) }
                VStack(spacing: n.gap) { children(n) }
            }.padding(n.padding)
        case "Flex":
            let minimum = n.children.compactMap { screen.snapshot?.nodes[$0]?.minWidth }.max() ?? 0
            LazyVGrid(columns: [GridItem(.adaptive(minimum: max(112, minimum)), spacing: n.gap)],
                      spacing: n.gap) { children(n) }.padding(n.padding)
        case "Grid":
            let count = viewport <= (n.collapse ?? 0) ? 1 : max(1, n.columns)
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: n.gap), count: count),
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
            if n.kind == "Radio" {
                Button { screen.send(key, "Select") } label: {
                    Label(n.title, systemImage: n.checked ? "circle.inset.filled" : "circle")
                        .frame(minHeight: 44)
                }.accessibilityAddTraits(n.checked ? .isSelected : [])
            } else if n.toggle, let expanded = n.expanded {
                Button { screen.send(key, "Toggle", !n.checked) } label: {
                    Label(n.title, systemImage: expanded ? "chevron.down" : "chevron.right")
                        .frame(minHeight: 44)
                }.accessibilityValue(expanded ? "Expanded" : "Collapsed")
            } else if n.toggle {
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
                if n.variant == "Destructive" {
                    action.buttonStyle(.borderedProminent).tint(.red)
                } else if n.select && n.checked {
                    action.buttonStyle(.borderedProminent).accessibilityAddTraits(.isSelected)
                } else if n.variant == "Primary" {
                    action.buttonStyle(.borderedProminent)
                } else {
                    action.buttonStyle(.bordered)
                }
            } else if !n.children.isEmpty || n.kind == "Window" {
                VStack(alignment: n.center ? .center : .leading, spacing: n.gap) { children(n) }
                    .frame(maxWidth: .infinity, alignment: n.center ? .center : .leading)
                    .padding(n.padding)
            } else {
                Text(verbatim: n.title).font(.system(size: n.size))
            }
        }
    }
}
