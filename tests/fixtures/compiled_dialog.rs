#[test]
fn compiled_dialog_restores_focus_on_escape() {
    use platform::{Application, Event, Input, UiKey};
    use serde_json::json;

    let mut app = NativeApplication::from_exports(invoke, None).unwrap();
    let mut input = Input::default();
    input.focused = Some("open".into());
    input.sync(app.view());
    let message = app.view().nodes["open"].activate.clone().unwrap();
    app.dispatch(&Event {
        key: "open".into(),
        value: json!({"tag":"Activate","values":[message]}),
    })
    .unwrap();
    input.sync(app.view());
    assert_eq!(input.focused.as_deref(), Some("close"));
    assert!(app.view().nodes["dialog"].open);
    let escape = input.key(app.view(), UiKey::Escape, true, false).unwrap();
    app.dispatch(&escape).unwrap();
    input.sync(app.view());
    assert!(!app.view().nodes["dialog"].open);
    assert_eq!(input.focused.as_deref(), Some("open"));
}
