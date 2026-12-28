    @Published private(set) var snapshot: Snapshot?
    @Published var error: String?
    private var revision = 0
    private var queue: [[String:Any]] = []
    private var pending = false
    private var timer: Timer?
    private let session = URLSession(configuration: .ephemeral)

    init() {
        poll()
        timer = Timer.scheduledTimer(withTimeInterval: 0.35, repeats: true) { [weak self] _ in self?.poll() }
    }
    deinit {
        timer?.invalidate()
        session.invalidateAndCancel()
    }

    func send(_ key: String, _ tag: String, _ value: Any? = nil) {
        var event: [String:Any] = ["key":key, "tag":tag]
        if let value { event["value"] = value }
        queue.append(["revision":revision, "event":event])
        poll()
    }

    private func poll() {
        guard !pending else { return }
        let body: [String:Any] = queue.isEmpty ? ["revision":revision] : queue.removeFirst()
        var request = URLRequest(url: URL(string:"__URL__")!, timeoutInterval: 4)
        request.httpMethod = "POST"
        request.setValue("__SESSION__", forHTTPHeaderField: "X-Ubi-Preview")
        do { request.httpBody = try JSONSerialization.data(withJSONObject:body) }
        catch { self.error = error.localizedDescription; return }
        pending = true
        session.dataTask(with: request) { [weak self] data, response, failure in
            DispatchQueue.main.async {
                guard let self else { return }
                self.pending = false
                defer { if !self.queue.isEmpty { self.poll() } }
                if let failure {
                    self.error = failure.localizedDescription
                    self.revision = 0
                    return
                }
                if (response as? HTTPURLResponse)?.statusCode == 204 { return }
                do {
                    struct Reply: Decodable { let revision: Int?; let screen: Snapshot?; let error: String? }
                    let reply = try JSONDecoder().decode(Reply.self, from: data ?? Data())
                    if let snapshot = reply.screen, let revision = reply.revision {
                        self.snapshot = snapshot
                        self.revision = revision
                    }
                    self.error = reply.error
                } catch { self.error = error.localizedDescription }
            }
        }.resume()
    }
}
