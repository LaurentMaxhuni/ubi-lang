#[test]
fn compiled_select_rejects_disabled_and_commits_daily() {
    use platform::{Application, Event, Input};
    use serde_json::json;

    let mut app = NativeApplication::from_exports(invoke, None).unwrap();
    let mut input = Input::default();
    input.focused = Some("frequency-trigger".into());
    input.sync(app.view());
    let request = app.view().nodes["frequency-trigger"]
        .activate
        .clone()
        .unwrap();
    app.dispatch(&Event {
        key: "frequency-trigger".into(),
        value: json!({"tag":"Activate","values":[request]}),
    })
    .unwrap();
    input.sync(app.view());
    assert_eq!(input.focused.as_deref(), Some("frequency-option-weekly"));
    for (value, valid) in [("never", false), ("daily", true)] {
        let key = format!("frequency-option-{value}");
        let change = app.view().nodes[&key].change.clone().unwrap();
        let result = app.dispatch(&Event {
            key,
            value: json!({"tag":"Select","values":[change,value]}),
        });
        assert_eq!(result.is_ok(), valid);
        if !valid {
            assert_eq!(app.model(), &json!({"selected":"weekly","open":true}));
        }
    }
    assert_eq!(app.model(), &json!({"selected":"daily","open":false}));
    assert!(app.view().nodes["frequency-option-daily"].checked);
    input.sync(app.view());
    assert_eq!(input.focused.as_deref(), Some("frequency-trigger"));
}
