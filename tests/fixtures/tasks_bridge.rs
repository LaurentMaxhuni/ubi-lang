fn main() {
    let mut screen = unsafe { Box::from_raw(ubi_ui_create()) };
    let mut send = |value: Value| -> Value {
        let data = serde_json::to_vec(&value).unwrap();
        let reply = screen
            .render((!value.is_null()).then_some(data.as_slice()))
            .unwrap();
        serde_json::from_slice(reply.as_bytes()).unwrap()
    };
    send(Value::Null);
    send(json!({"key":"draft","tag":"Input","value":"Test the deep link"}));
    send(json!({"key":"add","tag":"Activate"}));
    let detail = send(json!({"key":"pages-tab-inbox","tag":"Route","value":"1"}));
    assert_eq!(detail["modal"], "detail");
    assert_eq!(
        detail["nodes"]["detail-title"]["text"],
        "Test the deep link"
    );
    send(json!({"key":"detail","tag":"Dismiss"}));
    send(json!({"key":"pages-tab-tools","tag":"Select"}));
    let prompt = send(json!({"key":"restore","tag":"Activate"}));
    assert_eq!(prompt["modal"], "confirm");
    let confirmed = send(json!({"key":"restore","tag":"Activate"}));
    assert!(confirmed["modal"].is_null());
    let reply = send(json!({"key":"restore","tag":"Input","value":"Snapshot restored."}));
    assert_eq!(reply["nodes"]["result"]["text"], "Snapshot restored.");
    for (key, value) in [
        ("pages-tab-tools", "../1"),
        ("pages-tab-done", "1"),
        ("pages-tab-tools", ""),
    ] {
        let event = json!({"key":key,"tag":"Route","value":value});
        assert!(screen.render(Some(event.to_string().as_bytes())).is_err());
    }
}
