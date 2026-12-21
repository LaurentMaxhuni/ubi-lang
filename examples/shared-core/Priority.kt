package dev.ubi.shared

object Priority {
    init { System.loadLibrary("priority") }

    private external fun nativeScore(days: Int, important: Boolean): Int

    fun score(days: Int, important: Boolean): Int =
        nativeScore(days, important).also { check(it in 1..6) }
}
