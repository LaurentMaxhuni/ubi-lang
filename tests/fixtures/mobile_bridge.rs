fn main() {
    let handle = ubi_ui_create();
    let send = |event: Value| {
        let bytes = if event.is_null() {
            Vec::new()
        } else {
            serde_json::to_vec(&event).unwrap()
        };
        let ptr = if bytes.is_empty() {
            std::ptr::null()
        } else {
            bytes.as_ptr()
        };
        unsafe {
            let reply = ubi_ui_send(handle, ptr, bytes.len() as u32);
            serde_json::from_slice::<Value>(std::ffi::CStr::from_ptr(reply).to_bytes()).unwrap()
        }
    };
    let first = send(Value::Null);
    assert_eq!(first["nodes"]["bar"]["progress"], 35);
    assert!(first["nodes"].get("format-option-digital").is_none());
    for event in [
        json!({"key":"format-option-digital","tag":"Select"}),
        json!({"key":"name","tag":"Input","value":42}),
        json!({"key":"name","tag":"Activate"}),
        json!({"key":"position","tag":"Select","value":101}),
    ] {
        assert!(send(event)["error"].is_string());
        assert_eq!(send(Value::Null), first);
    }
    let title = "λ💧\0Ubi";
    let edited = send(json!({"key":"name","tag":"Input","value":title}));
    assert_eq!(edited["nodes"]["book"]["text"], title);
    let open = send(json!({"key":"format-trigger","tag":"Activate"}));
    assert_eq!(open["nodes"]["format-option-digital"]["text"], "E-book");
    let closed = send(json!({"key":"format-option-digital","tag":"Select","value":"forged"}));
    assert_eq!(closed["nodes"]["format-trigger"]["text"], "E-book");
    let full = send(json!({"key":"position","tag":"Select","value":100}));
    assert_eq!(full["nodes"]["add"]["disabled"], true);
    assert!(send(json!({"key":"add","tag":"Activate"}))["error"].is_string());
    assert_eq!(send(Value::Null), full);
    unsafe { ubi_ui_destroy(handle) };
}
