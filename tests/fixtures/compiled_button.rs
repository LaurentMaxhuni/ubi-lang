// Append to the generated button desktop project's src/main.rs for cargo test.
#[test]
fn compiled_button_dispatches_only_its_registered_message() {
    use platform::{Application, Event};
    use serde_json::json;

    let mut app = NativeApplication::from_exports(invoke, None).unwrap();
    assert_eq!(app.model(), &json!(0));
    let button = &app.view().nodes["demo"];
    assert_eq!(button.content, "Count: 0");
    let action = button.activate.clone().unwrap();
    let activate = |message: Value| Event {
        key: "demo".into(),
        value: json!({"tag":"Activate", "values":[message]}),
    };
    assert!(app
        .dispatch(&activate(json!({"tag":"Toggle","values":[]})))
        .is_err());
    assert_eq!(app.model(), &json!(0));
    app.dispatch(&activate(action)).unwrap();
    assert_eq!(app.model(), &json!(1));
    assert_eq!(app.view().nodes["demo"].content, "Count: 1");
}
