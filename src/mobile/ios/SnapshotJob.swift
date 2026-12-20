import BackgroundTasks

private enum SnapshotJob {
    static let identifier = "__UBI_SCHEME__.snapshot"
    static func schedule() {
        let request = BGAppRefreshTaskRequest(identifier: identifier)
        request.earliestBeginDate = Date(timeIntervalSinceNow: 6 * 3600)
        do { try BGTaskScheduler.shared.submit(request) }
        catch { NSLog("Ubi snapshot scheduling unavailable") }
    }

    static func register() {
        let registered = BGTaskScheduler.shared.register(forTaskWithIdentifier: identifier, using: nil) { task in
            schedule()
            let work = BlockOperation()
            work.addExecutionBlock { [weak work] in
                do {
                    let key = "ubi.state.__UBI_STATE_KEY__"
                    if let data = UserDefaults.standard.data(forKey: key) {
                        guard data.count <= 4194304,
                              let object = try JSONSerialization.jsonObject(with: data) as? [String: Any],
                              object["state"] != nil else { throw CocoaError(.fileReadCorruptFile) }
                        let dir = try FileManager.default.url(for: .applicationSupportDirectory, in: .userDomainMask,
                                                              appropriateFor: nil, create: true)
                        guard work?.isCancelled == false else { return }
                        try data.write(to: dir.appendingPathComponent("auto-" + key + ".json"),
                                       options: [.atomic, .completeFileProtection])
                    }
                } catch { work?.cancel() }
            }
            task.expirationHandler = { work.cancel() }
            work.completionBlock = { [weak work] in
                let success = work?.isCancelled == false
                task.expirationHandler = nil
                task.setTaskCompleted(success: success)
            }
            queue.addOperation(work)
        }
        if registered {
            BGTaskScheduler.shared.getPendingTaskRequests { pending in
                if !pending.contains(where: { $0.identifier == identifier }) { schedule() }
            }
        }
    }
    static let queue = OperationQueue()
}
