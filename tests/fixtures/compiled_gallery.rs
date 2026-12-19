#[test]
fn compiled_gallery_updates_controls_and_preserves_state_on_invalid_events() {
    use platform::{Application, Event};
    use serde_json::json;

    let mut app = NativeApplication::from_exports(invoke, None).unwrap();
    let increment = Event {
        key: "increment".into(),
        value: json!({"tag":"Activate","values":[app.view().nodes["increment"].activate]}),
    };
    app.dispatch(&increment).unwrap();
    assert_eq!(app.model()["count"], 1);
    for (key, tag, value) in [
        ("enabled", "Toggle", json!(false)),
        ("notify", "Toggle", json!(true)),
        ("name", "Input", json!("Orbit λ💧")),
        ("level", "Select", json!("77")),
    ] {
        let node = &app.view().nodes[key];
        let message = match tag {
            "Toggle" => &node.toggle,
            "Input" => &node.input,
            _ => &node.change,
        };
        let event = Event {
            key: key.into(),
            value: json!({"tag":tag,"values":[message.as_ref().unwrap(),value]}),
        };
        app.dispatch(&event).unwrap();
    }
    assert_eq!(app.model()["level"], 77);
    assert_eq!(app.model()["notifications"], true);
    assert_eq!(app.model()["name"], "Orbit λ💧");
    assert!(app.view().nodes["increment"].disabled);
    let before = app.model().clone();
    assert!(app.dispatch(&increment).is_err());
    let malformed = Event {
        key: "name".into(),
        value: json!({"tag":"Input","values":[app.view().nodes["name"].input,123]}),
    };
    assert!(app.dispatch(&malformed).is_err());
    assert_eq!(app.model(), &before);
}
