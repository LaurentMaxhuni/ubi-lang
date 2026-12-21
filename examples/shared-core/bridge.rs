mod ubi;

// Scores are 1..=6. Reserve zero for a Ubi runtime fault.
#[no_mangle]
pub extern "C" fn ubi_priority(days: i32, important: u8) -> i32 {
    ubi::ubi_priorityScore(days, important != 0).unwrap_or(0)
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_dev_ubi_shared_Priority_nativeScore(
    _env: *mut std::ffi::c_void,
    _receiver: *mut std::ffi::c_void,
    days: i32,
    important: u8,
) -> i32 {
    ubi_priority(days, important)
}
