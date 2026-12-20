
    @Published var cameraVisible = false
    private var pending: String?
    private var locator: Locator?

    private func action(_ key: String) -> String? {
        switch key {
        // UBI_ACTIONS
        default: return nil
        }
    }
    func openRoute(_ url: URL) {
        guard url.scheme == "__UBI_SCHEME__", url.host == "open", (2...3).contains(url.pathComponents.count),
              snapshot?.modal == nil else { return }
        func route(_ path: String) -> String? {
            switch path {
            // UBI_ROUTES
            default: return nil
            }
        }
        if let key = route(url.pathComponents[1]), let tab = snapshot?.nodes[key], tab.kind == "Tab", !tab.disabled {
            send(key, "Select")
            if url.pathComponents.count == 3, snapshot?.route == key {
                send(key, "Route", url.lastPathComponent)
            }
        }
    }

    private func finish(_ result: String) {
        guard let key = pending else { return }
        pending = nil
        locator = nil
        if snapshot?.nodes[key] != nil && snapshot?.modal == nil { send(key, "Input", result) }
    }

    private func file(_ name: String) throws -> URL {
        let dir = try FileManager.default.url(for: .applicationSupportDirectory, in: .userDomainMask,
                                              appropriateFor: nil, create: true)
        return dir.appendingPathComponent(name)
    }

    private func startAction(_ key: String) {
        guard let op = action(key), snapshot?.nodes[key] != nil, snapshot?.modal == nil else { return }
        guard pending == nil else { send(key, "Input", "Another request is in progress."); return }
        pending = key
        do {
            switch op {
            case "backup":
                guard let data = request(Data(#"{"tag":"Save"}"#.utf8)),
                      let record = try JSONSerialization.jsonObject(with: data) as? [String: Any],
                      record["state"] != nil else { finish("Save failed."); return }
                try data.write(to: file(storage + ".json"), options: [.atomic, .completeFileProtection])
                finish("Local snapshot saved.")
            case "restore", "restoreAuto":
                let name = (op == "restoreAuto" ? "auto-" : "") + storage + ".json"
                let data = try Data(contentsOf: file(name), options: .mappedIfSafe)
                let old = handle
                handle = ubi_ui_create()
                guard let bytes = request(data), let restored = try? JSONDecoder().decode(Snapshot.self, from: bytes),
                      restored.modal == nil else {
                    ubi_ui_destroy(handle)
                    handle = old
                    finish("Snapshot incompatible.")
                    return
                }
                ubi_ui_destroy(old)
                snapshot = restored
                if !stateKey.isEmpty { UserDefaults.standard.set(data, forKey: storage) }
                finish("Snapshot restored.")
            case "camera":
                if UIImagePickerController.isSourceTypeAvailable(.camera) { cameraVisible = true }
                else { finish("Camera unavailable.") }
            case "location":
                locator = Locator { [weak self] text in self?.finish(text) }
                locator?.start()
            case "notify":
                Task { @MainActor in
                    do {
                        let center = UNUserNotificationCenter.current()
                        guard try await center.requestAuthorization(options: [.alert, .sound]) else {
                            finish("Permission denied."); return
                        }
                        let content = UNMutableNotificationContent()
                        content.title = "Ubi"
                        content.body = "Notifications are enabled."
                        let trigger = UNTimeIntervalNotificationTrigger(timeInterval: 5, repeats: false)
                        try await center.add(UNNotificationRequest(identifier: "ubi", content: content, trigger: trigger))
                        finish("Notification scheduled in five seconds.")
                    } catch { finish("Notification unavailable.") }
                }
            default:
                guard let url = URL(string: op) else { finish("Invalid URL."); return }
                Task { @MainActor in
                    let session = URLSession(configuration: .ephemeral, delegate: NoRedirect(), delegateQueue: nil)
                    defer { session.invalidateAndCancel() }
                    do {
                        let (stream, response) = try await session.bytes(for: URLRequest(url: url, timeoutInterval: 10))
                        guard let status = (response as? HTTPURLResponse)?.statusCode else { finish("Invalid response."); return }
                        guard (200...299).contains(status) else { finish("HTTP \(status)"); return }
                        var data = Data()
                        for try await byte in stream {
                            guard data.count < 16384 else { finish("Response exceeds 16 KiB."); return }
                            data.append(byte)
                        }
                        finish(String(decoding: data, as: UTF8.self))
                    } catch { finish("Request failed. Check your connection and retry.") }
                }
            }
        } catch { finish("Snapshot unavailable.") }
    }

    private final class NoRedirect: NSObject, URLSessionTaskDelegate {
        func urlSession(_ session: URLSession, task: URLSessionTask, willPerformHTTPRedirection response: HTTPURLResponse,
                        newRequest request: URLRequest, completionHandler: @escaping (URLRequest?) -> Void) {
            completionHandler(nil)
        }
    }

    private final class Locator: NSObject, CLLocationManagerDelegate {
        let manager = CLLocationManager()
        let complete: (String) -> Void
        init(_ callback: @escaping (String) -> Void) { complete = callback; super.init() }
        func start() {
            manager.desiredAccuracy = kCLLocationAccuracyKilometer
            manager.delegate = self
            if manager.authorizationStatus == .notDetermined { manager.requestWhenInUseAuthorization() }
            else { locationManagerDidChangeAuthorization(manager) }
        }
        func locationManagerDidChangeAuthorization(_ manager: CLLocationManager) {
            switch manager.authorizationStatus {
            case .authorizedAlways, .authorizedWhenInUse: manager.requestLocation()
            case .denied, .restricted: complete("Permission denied.")
            default: break
            }
        }
        func locationManager(_ manager: CLLocationManager, didUpdateLocations locations: [CLLocation]) {
            guard let point = locations.last?.coordinate else { complete("Location unavailable."); return }
            complete(String(format: "Approximate: %.2f, %.2f", point.latitude, point.longitude))
        }
        func locationManager(_ manager: CLLocationManager, didFailWithError error: Error) { complete("Location unavailable.") }
    }

    func cancelCamera() {
        if let key = pending, action(key) == "camera" { finish("Camera cancelled.") }
    }
    struct CameraCapture: UIViewControllerRepresentable {
        let screen: Screen
        func makeCoordinator() -> Coordinator { Coordinator(screen) }
        func makeUIViewController(context: Context) -> UIImagePickerController {
            let picker = UIImagePickerController()
            picker.sourceType = .camera
            picker.delegate = context.coordinator
            return picker
        }
        func updateUIViewController(_ picker: UIImagePickerController, context: Context) {}
        final class Coordinator: NSObject, UINavigationControllerDelegate, UIImagePickerControllerDelegate {
            let screen: Screen
            init(_ screen: Screen) { self.screen = screen; super.init() }
            func imagePickerControllerDidCancel(_ picker: UIImagePickerController) { screen.cameraVisible = false }
            func imagePickerController(_ picker: UIImagePickerController,
                   didFinishPickingMediaWithInfo info: [UIImagePickerController.InfoKey: Any]) {
                defer { screen.cameraVisible = false }
                guard let jpeg = (info[.originalImage] as? UIImage)?.jpegData(compressionQuality: 0.85) else {
                    screen.finish("Missing photo."); return
                }
                do {
                    try jpeg.write(to: screen.file("capture.jpg"), options: [.atomic, .completeFileProtection])
                    screen.finish("Photo saved privately.")
                } catch { screen.finish("Photo could not be saved.") }
            }
        }
    }
