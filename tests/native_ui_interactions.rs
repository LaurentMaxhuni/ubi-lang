#![cfg(feature = "native-ui")]

use serde_json::json;
use ubi_lang::ui::NativeApplication;
use ubi_ui_platform::{Application, Event, Input, Layout, TextMeasure, UiKey};

#[path = "../ubi-ui/tools/sources.rs"]
mod sources;

fn example(slug: &str) -> NativeApplication {
    let source = format!("examples/components/{slug}.ubi");
    let compiler = sources::compiler(&source).unwrap();
    NativeApplication::new(compiler.runtime().unwrap(), source).unwrap()
}

fn activate(app: &mut NativeApplication, key: &str) {
    let message = app.view().nodes[key].activate.clone().unwrap();
    app.dispatch(&Event {
        key: key.into(),
        value: json!({"tag":"Activate","values":[message]}),
    })
    .unwrap();
}

struct Text;

#[test]
fn task_state_survives_restart_and_rejects_bad_files() {
    let source = "examples/tasks.ubi";
    let compiler = sources::compiler(source).unwrap();
    let dir = std::env::temp_dir().join(format!("ubi-tasks-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("tasks.json");
    let load = || {
        NativeApplication::new(compiler.runtime().unwrap(), source)
            .unwrap()
            .with_state_file(file.clone())
    };
    let mut app = load().unwrap();
    let binding = app.view().nodes["draft"].input.clone().unwrap();
    app.dispatch(&Event {
        key: "draft".into(),
        value: json!({"tag":"Input","values":[binding,"  Off grid  "]}),
    })
    .unwrap();
    activate(&mut app, "add");
    let mut app = load().unwrap();
    assert_eq!(app.view().nodes["check-1"].content, "Off grid");
    activate(&mut app, "delete-1");
    assert!(load().unwrap().view().nodes.contains_key("empty"));
    std::fs::write(&file, b"{").unwrap();
    assert!(load().is_err());
    assert_eq!(std::fs::read(&file).unwrap(), b"{");
    std::fs::remove_file(file).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
impl TextMeasure for Text {
    fn measure(&mut self, text: &str, size: f32, max_width: f32) -> (f32, f32) {
        ((text.len() as f32 * size * 0.5).min(max_width), size * 1.5)
    }
}

#[test]
fn compiled_dialog_enters_modal_focus_and_restores_the_source_trigger() {
    let mut app = example("dialog");
    let mut input = Input::default();
    input.focused = Some("open".into());
    input.sync(app.view());
    activate(&mut app, "open");
    input.sync(app.view());
    assert_eq!(input.focused.as_deref(), Some("close"));
    let close = input.key(app.view(), UiKey::Escape, true, false).unwrap();
    app.dispatch(&close).unwrap();
    input.sync(app.view());
    assert!(!app.view().nodes["dialog"].open);
    assert_eq!(input.focused.as_deref(), Some("open"));
}

#[test]
fn compiled_select_rejects_disabled_options_and_commits_typed_selection() {
    let mut app = example("select");
    let mut input = Input::default();
    input.focused = Some("frequency-trigger".into());
    input.sync(app.view());
    activate(&mut app, "frequency-trigger");
    input.sync(app.view());
    assert_eq!(input.focused.as_deref(), Some("frequency-option-weekly"));
    let before = app.model().clone();
    for (key, value, valid) in [
        ("frequency-option-never", "never", false),
        ("frequency-option-weekly", "weekly", true),
    ] {
        let message = app.view().nodes[key].change.clone().unwrap();
        let result = app.dispatch(&Event {
            key: key.into(),
            value: json!({"tag":"Select","values":[message,value]}),
        });
        assert_eq!(result.is_ok(), valid);
        if !valid {
            assert_eq!(app.model(), &before);
        }
    }
    assert!(app.view().nodes["frequency-option-weekly"].checked);
    assert!(!app.view().nodes["frequency-list"].open);
    input.sync(app.view());
    assert_eq!(input.focused.as_deref(), Some("frequency-trigger"));
}

#[test]
fn compiled_host_requests_use_registered_messages_and_reject_forged_actions() {
    for (slug, key, binding) in [
        ("tooltip", "help-tip", "request"),
        ("rotating-text", "tagline-phrases", "advance"),
    ] {
        let mut app = example(slug);
        let node = &app.view().nodes[key];
        let message = if binding == "request" {
            node.open_request.clone().unwrap()
        } else {
            node.advance.clone().unwrap()
        };
        let before = app.model().clone();
        assert!(app
            .dispatch(&Event {
                key: key.into(),
                value: json!({"tag":"Activate","values":[{"tag":"Forged","values":[]}]}),
            })
            .is_err());
        assert_eq!(app.model(), &before);
        app.dispatch(&Event {
            key: key.into(),
            value: json!({"tag":"Activate","values":[message]}),
        })
        .unwrap();
        assert_ne!(app.model(), &before, "{slug}");
    }
}

#[test]
fn compiled_combobox_navigates_filtered_options_without_moving_query_focus() {
    let mut app = example("combobox");
    let mut input = Input::default();
    input.focused = Some("theme-input".into());
    input.sync(app.view());
    let query = input.text(app.view(), "paper").unwrap();
    app.dispatch(&query).unwrap();
    input.sync(app.view());
    let caret = input.caret;
    assert!(input.key(app.view(), UiKey::Down, true, false).is_none());
    assert_eq!(input.focused.as_deref(), Some("theme-input"));
    assert_eq!(input.caret, caret);
    assert!(input.key(app.view(), UiKey::Enter, true, false).is_none());
    let choose = input.key(app.view(), UiKey::Enter, false, false).unwrap();
    assert_eq!(choose.key, "theme-option-paper");
    app.dispatch(&choose).unwrap();
    input.sync(app.view());
    assert_eq!(app.model()["selected"], "paper");
    assert_eq!(input.focused.as_deref(), Some("theme-input"));
}

#[test]
fn compiled_carousel_excludes_inactive_slides_from_geometry_and_semantics() {
    let mut app = example("carousel");
    let mut layout = Layout::default();
    for selected in 0..3 {
        let scene = layout.compute(app.view(), 640.0, 480.0, &mut Text).unwrap();
        let accessible = scene.accessibility(app.view(), None);
        for (index, key) in ["item-a", "item-b", "item-c"].iter().enumerate() {
            assert_eq!(scene.boxes.contains_key(*key), index == selected, "{key}");
            assert_eq!(
                accessible.iter().any(|node| node.key == *key),
                index == selected,
                "{key}"
            );
        }
        if selected < 2 {
            activate(&mut app, "highlights-next");
        }
    }
    assert!(app.view().nodes["highlights-next"].disabled);
}

#[test]
fn native_style_survives_reducer_updates() {
    let source = "examples/components/button.ubi";
    let compiler = sources::compiler(source).unwrap();
    let style = "space-grotesk:17:12:0:dark:76ffdb:000000:232323:454545:111111:f3f3f3"
        .parse()
        .unwrap();
    let mut app =
        NativeApplication::new_styled(compiler.runtime().unwrap(), source, Some(style)).unwrap();
    for count in 0..=1 {
        let view = app.view();
        let button = &view.nodes["demo"];
        assert_eq!(button.content, format!("Count: {count}"));
        assert_eq!(button.style.padding, 12.0);
        assert_eq!(button.style.font_size, 17.0);
        assert_eq!(view.nodes["app"].theme.as_deref(), Some("Dark"));
        if count == 0 {
            activate(&mut app, "demo");
        }
    }
}

fn press(app: &mut NativeApplication, input: &mut Input, key: UiKey) {
    for down in [true, false] {
        if let Some(event) = input.key(app.view(), key, down, false) {
            app.dispatch(&event).unwrap();
            input.sync(app.view());
        }
    }
}

#[test]
fn keyboard_activation_updates_button_and_toggles_once_per_press() {
    for slug in ["button", "checkbox", "switch"] {
        let mut app = example(slug);
        let mut input = Input::default();
        input.sync(app.view());
        press(&mut app, &mut input, UiKey::Tab);
        for (count, key) in [(1, UiKey::Space), (2, UiKey::Enter)] {
            assert_eq!(input.focused.as_deref(), Some("demo"), "{slug}");
            press(&mut app, &mut input, key);
            let control = &app.view().nodes["demo"];
            if slug == "button" {
                assert_eq!(app.model(), &json!(count));
                assert_eq!(control.content, format!("Count: {count}"));
            } else {
                assert_eq!(app.model(), &json!(count == 1), "{slug}");
                assert_eq!(control.checked, count == 1, "{slug}");
            }
        }
    }
}

#[test]
fn controlled_input_edits_unicode_at_the_caret() {
    let mut app = example("input");
    let mut input = Input::default();
    input.sync(app.view());
    for key in [UiKey::Tab, UiKey::Home, UiKey::Right] {
        press(&mut app, &mut input, key);
    }
    let edit = input.text(app.view(), "λ💧").unwrap();
    app.dispatch(&edit).unwrap();
    input.sync(app.view());
    assert_eq!(app.model(), &json!("Oλ💧rbit"));
    assert_eq!(input.caret, 3);
    press(&mut app, &mut input, UiKey::Backspace);
    assert_eq!(app.view().nodes["demo"].value, "Oλrbit");
    assert_eq!(input.caret, 2);
    assert!(input.text(app.view(), "\n").is_none());
    press(&mut app, &mut input, UiKey::Delete);
    assert_eq!(app.model(), &json!("Oλbit"));
    assert_eq!(input.focused.as_deref(), Some("demo"));
}

#[test]
fn select_trigger_opens_dismisses_and_restores_focus_after_keyboard_selection() {
    let mut app = example("select");
    let mut input = Input::default();
    input.sync(app.view());
    press(&mut app, &mut input, UiKey::Tab);
    for (open, dismiss) in [(UiKey::Down, UiKey::Space), (UiKey::Up, UiKey::Enter)] {
        assert_eq!(input.focused.as_deref(), Some("frequency-trigger"));
        press(&mut app, &mut input, open);
        assert!(app.view().nodes["frequency-list"].open);
        assert_eq!(input.focused.as_deref(), Some("frequency-option-weekly"));
        press(&mut app, &mut input, UiKey::Tab);
        assert_eq!(input.focused.as_deref(), Some("frequency-trigger"));
        press(&mut app, &mut input, dismiss);
        assert!(!app.view().nodes["frequency-list"].open);
        assert_eq!(app.model()["selected"], "weekly");
    }
    press(&mut app, &mut input, UiKey::Down);
    press(&mut app, &mut input, UiKey::Down);
    assert_eq!(input.focused.as_deref(), Some("frequency-option-daily"));
    press(&mut app, &mut input, UiKey::Enter);
    assert_eq!(app.model()["selected"], "daily");
    assert_eq!(app.view().nodes["frequency-trigger"].content, "Daily");
    assert!(!app.view().nodes["frequency-list"].open);
    assert_eq!(input.focused.as_deref(), Some("frequency-trigger"));
}

#[test]
fn dropdown_trigger_opens_with_arrow_keys_and_restores_focus_on_cancel() {
    let mut app = example("dropdown-menu");
    let mut input = Input::default();
    input.sync(app.view());
    press(&mut app, &mut input, UiKey::Tab);
    for key in [UiKey::Down, UiKey::Up] {
        assert_eq!(input.focused.as_deref(), Some("actions-trigger"));
        press(&mut app, &mut input, key);
        assert!(app.view().nodes["actions-menu"].open);
        assert_eq!(input.focused.as_deref(), Some("actions-item-rename"));
        press(&mut app, &mut input, UiKey::Escape);
        assert!(!app.view().nodes["actions-menu"].open);
    }
    assert_eq!(input.focused.as_deref(), Some("actions-trigger"));
}

#[test]
fn compiled_calendar_preserves_the_selected_leap_day_across_month_navigation() {
    let mut app = example("calendar");
    assert_eq!(app.view().nodes["calendar-month"].content, "February 2028");
    assert!(app.view().nodes.contains_key("calendar-blank-0"));
    assert!(!app.view().nodes.contains_key("calendar-blank-1"));
    let day = "calendar-2028-02-29";
    let mut layout = Layout::default();
    let scene = layout.compute(app.view(), 320.0, 650.0, &mut Text).unwrap();
    let day_bounds = scene.boxes[day].bounds;
    assert!(day_bounds.x >= 0.0 && day_bounds.x + day_bounds.width <= 321.0);
    activate(&mut app, day);
    assert_eq!(app.model()["selected"], "2028-02-29");
    assert!(app.view().nodes[day].checked);
    activate(&mut app, "calendar-next");
    assert_eq!(app.view().nodes["calendar-month"].content, "March 2028");
    assert!(!app.view().nodes.contains_key(day));
    activate(&mut app, "calendar-previous");
    assert!(app.view().nodes[day].checked);
    activate(&mut app, "calendar-previous");
    activate(&mut app, "calendar-previous");
    assert_eq!(app.view().nodes["calendar-month"].content, "December 2027");
}
