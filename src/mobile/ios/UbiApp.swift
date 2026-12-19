import SwiftUI

@main
struct UbiApp: App {
    var body: some Scene {
        WindowGroup { ResultView() }
    }
}

private struct ResultView: View {
    @State private var output = ""
    @State private var failed = false
    @State private var running = true
    @State private var runID = 0

    var body: some View {
        VStack(alignment: .leading, spacing: 24) {
            Text(running ? "Running…" : (failed ? "Runtime error" : "Result"))
                .font(.headline)
                .accessibilityAddTraits(.isHeader)
            ScrollView {
                Text(verbatim: output)
                    .font(.title2)
                    .textSelection(.enabled)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            Button("Run again") {
                running = true
                runID += 1
            }
            .buttonStyle(.borderedProminent)
            .disabled(running)
        }
        .padding(24)
        .task(id: runID) {
            let result = await Task.detached(priority: .userInitiated) { runUbi() }.value
            guard !Task.isCancelled else { return }
            failed = result.failed
            output = result.text
            running = false
        }
    }
}

// The output buffer belongs to the calling thread. Never suspend between calls.
private func runUbi() -> (failed: Bool, text: String) {
    let count = Int(ubi_run())
    let length = abs(count)
    guard length <= 4 * 1024 * 1024 else { return (true, "Output exceeds 4 MiB") }
    let bytes = (0..<length).map { ubi_byte(UInt32($0)) }
    return (count < 0, String(decoding: bytes, as: UTF8.self))
}
