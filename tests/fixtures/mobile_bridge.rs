fn main() {
    let invoke = |handle, event: Value| {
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
    let handle = ubi_ui_create();
    let send = |event| invoke(handle, event);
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
    assert_eq!(open["modal"], "format-list");
    assert!(send(json!({"key":"add","tag":"Activate"}))["error"].is_string());
    let closed = send(json!({"key":"format-option-digital","tag":"Select","value":"forged"}));
    assert_eq!(closed["nodes"]["format-trigger"]["text"], "E-book");
    let full = send(json!({"key":"position","tag":"Select","value":100}));
    assert_eq!(full["nodes"]["add"]["disabled"], true);
    assert!(send(json!({"key":"add","tag":"Activate"}))["error"].is_string());
    assert_eq!(send(Value::Null), full);
    let settings = send(json!({"key":"pages-tab-settings","tag":"Select"}));
    assert_eq!(settings["back"], "pages-tab-book");
    assert!(settings["nodes"].get("name").is_none());
    send(json!({"key":"step-10","tag":"Select"}));
    let saved = send(json!({"tag":"Save"}));
    let fresh = ubi_ui_create();
    assert!(invoke(fresh, json!({"state":{"bad":true}}))["error"].is_string());
    let restored = invoke(fresh, saved);
    assert_eq!(restored["back"], "pages-tab-book");
    let book = invoke(fresh, json!({"key":"pages-tab-book","tag":"Select"}));
    assert!(book["back"].is_null());
    assert_eq!(book["nodes"]["book"]["text"], title);
    assert_eq!(book["nodes"]["add"]["text"], "Add 10%");
    let prompt = invoke(fresh, json!({"key":"reset","tag":"Activate"}));
    assert_eq!(prompt["modal"], "confirm");
    let cancelled = invoke(fresh, json!({"key":"confirm","tag":"Dismiss"}));
    assert_eq!(cancelled["nodes"]["bar"]["progress"], 100);
    unsafe { ubi_ui_destroy(fresh) };
    unsafe { ubi_ui_destroy(handle) };
}
