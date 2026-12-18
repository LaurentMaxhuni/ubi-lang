use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

use web_export::sources;
#[allow(dead_code)]
#[path = "../ubi-ui/tools/web_export.rs"]
mod web_export;

#[test]
fn all_web_examples_match_native_initial_views_and_controlled_event_transitions() {
    let output = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!("ui-web-test-{}", std::process::id()));
    let catalog: Vec<Value> = serde_json::from_str(include_str!("../ubi-ui/catalog.json")).unwrap();
    let started = Instant::now();
    assert_eq!(web_export::export(&output).unwrap(), catalog.len() + 1);
    let manifest: Vec<Value> =
        serde_json::from_slice(&std::fs::read(output.join("manifest.json")).unwrap()).unwrap();
    let app_slug = |app: &Value| app["slug"].as_str().unwrap().to_owned();
    let expected: BTreeSet<_> = catalog
        .iter()
        .map(app_slug)
        .chain(["gallery".into()])
        .collect();
    let actual: BTreeSet<_> = manifest.iter().map(app_slug).collect();
    assert_eq!(expected.len(), catalog.len() + 1, "duplicate catalog slug");
    assert_eq!(manifest.len(), actual.len(), "duplicate exported app slug");
    assert_eq!(
        actual, expected,
        "all catalog apps and the gallery must be tested"
    );
    println!(
        "Exported {} Ubi apps in {:.1?}",
        manifest.len(),
        started.elapsed()
    );

    // ESM imports stay cached until Node exits. A fresh process per batch
    // bounds the number of compiler-generated modules kept in one heap.
    const APPS_PER_BATCH: usize = 8;
    let mut events = 0;
    for (index, apps) in manifest.chunks(APPS_PER_BATCH).enumerate() {
        let started = Instant::now();
        let name = format!("batch {}", index + 1);
        let slugs: Vec<_> = apps.iter().map(app_slug).collect();
        println!("Checking {name}: {}", slugs.join(", "));
        let fixtures: Vec<_> = apps.iter().map(native_fixture).collect();
        let expected_events: usize = fixtures
            .iter()
            .map(|fixture| fixture["cases"].as_array().unwrap().len())
            .sum();
        let (app_count, event_count) = verify_web_batch(&output, &name, &fixtures);
        assert_eq!(app_count, apps.len(), "{name} application coverage");
        assert_eq!(event_count, expected_events, "{name} event coverage");
        events += event_count;
        println!(
            "Checked {name}: {app_count} apps, {event_count} events in {:.1?}",
            started.elapsed()
        );
    }
    assert!(events >= 30, "representative controlled event coverage");
    println!(
        "{} real Ubi browser apps match native execution; {events} event transitions",
        manifest.len()
    );
}

fn native_fixture(app: &Value) -> Value {
    let source = app["source"].as_str().unwrap();
    let compiler = sources::compiler(source).unwrap();
    let runtime = compiler.runtime().unwrap();
    let initial = runtime.invoke(source, "init", &[]).unwrap();
    let view = runtime
        .invoke(source, "view", std::slice::from_ref(&initial))
        .unwrap();
    let mut cases = Vec::new();
    for node in view["nodes"].as_array().unwrap() {
        let props = node["props"].as_array().unwrap();
        let property = |tag: &str| {
            props
                .iter()
                .find(|p| p["tag"] == tag)
                .map(|p| p["values"][0].clone())
        };
        if property("Disabled") == Some(json!(true)) || property("Busy") == Some(json!(true)) {
            continue;
        }
        for prop in props {
            let (tag, payload) = match prop["tag"].as_str().unwrap() {
                "Activate" => ("Activate", None),
                "Toggle" => (
                    "Toggle",
                    Some(json!(
                        property("Checked").or_else(|| property("Selected")) != Some(json!(true))
                    )),
                ),
                "Input" if property("ReadOnly") != Some(json!(true)) => (
                    "Input",
                    Some(json!(if node["kind"]["tag"] == "NumberInput" {
                        "9"
                    } else {
                        "Hello 🦀"
                    })),
                ),
                "Change" => (
                    "Select",
                    Some(property("Option").unwrap_or_else(|| json!("73"))),
                ),
                _ => continue,
            };
            let mut values = vec![prop["values"][0].clone()];
            values.extend(payload);
            let event = json!({"tag":tag,"values":values});
            let model = runtime
                .invoke(source, "update", &[initial.clone(), event.clone()])
                .unwrap();
            let next = runtime
                .invoke(source, "view", std::slice::from_ref(&model))
                .unwrap();
            cases.push(json!({"event":event,"model":model,"view":next}));
        }
    }
    json!({"slug":app["slug"],"module":app["module"],"initial":initial,"view":view,"cases":cases})
}

fn verify_web_batch(output: &Path, name: &str, fixtures: &[Value]) -> (usize, usize) {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("ubi-ui/tools/verify_web.mjs");
    let fixture_path = output.join("fixtures.json");
    std::fs::write(&fixture_path, serde_json::to_vec(fixtures).unwrap()).unwrap();
    let result = Command::new("node")
        .arg(script)
        .arg(output)
        .arg(&fixture_path)
        .output()
        .expect("Node is required to verify the browser backend");
    assert!(
        result.status.success(),
        "{name} failed ({})\n{}\n{}",
        result.status,
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    serde_json::from_slice(&result.stdout).unwrap_or_else(|error| {
        panic!(
            "{name} returned invalid coverage: {error}; {}",
            String::from_utf8_lossy(&result.stdout)
        )
    })
}
