enum Priority {
    static func score(days: Int32, important: Bool) -> Int32? {
        let value = ubi_priority(days, important ? 1 : 0)
        return (1...6).contains(value) ? value : nil
    }
}
