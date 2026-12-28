//! Check publication order directly in the text, before map parsing can sort it.

#[path = "../src/scene/schema/canonical.rs"]
mod canonical;

use canonical::render_canonical;
use proptest::prelude::*;
use rstest::rstest;
use serde_json::{Value, json};

/// Track one previous key per open object in the pretty-printed JSON.
fn sorted_objects(text: &str) -> Option<usize> {
    let mut previous = Vec::new();
    let mut objects = 0;
    for line in text.lines().map(str::trim) {
        objects += usize::from(scan_line(line, &mut previous)?);
    }
    previous.is_empty().then_some(objects)
}

/// Return whether a new object opened after checking the parent key.
fn scan_line<'a>(line: &'a str, previous: &mut Vec<&'a str>) -> Option<bool> {
    if let Some((key, _)) = line.split_once("\": ") {
        let last = previous.last_mut()?;
        (*last < key).then_some(())?;
        *last = key;
    }
    let opens = line.ends_with('{');
    if opens {
        previous.push("");
    }
    if line.starts_with('}') {
        previous.pop()?;
    }
    Some(opens)
}

/// Round-trip bytes and check the trailing newline separately from ordering.
fn check_rendering(value: &Value) -> proptest::test_runner::TestCaseResult {
    let text = render_canonical(value)?;
    prop_assert!(text.ends_with("}\n"), "expected exactly one final newline");
    prop_assert!(sorted_objects(&text).is_some(), "descending keys in {text}");
    let parsed: Value = serde_json::from_str(&text)?;
    prop_assert_eq!(&parsed, value, "preserve all properties and values");
    prop_assert_eq!(&text, &render_canonical(&parsed)?, "round-trip bytes");
    Ok(())
}

#[rstest]
#[case(json!({"z":1,"a":2}))]
#[case(json!({"b":{"d":0,"c":1},"a":null}))]
#[case(json!({"array":[{"y":0,"x":1},{"z":null,"a":[]}]}))]
fn canonical_examples(#[case] value: Value) -> proptest::test_runner::TestCaseResult {
    check_rendering(&value)
}

#[test]
fn published_order_is_observable() {
    assert_eq!(sorted_objects("{\n  \"z\": 0,\n  \"a\": 1\n}"), None);
    let text = thysalion_world::scene::schema::render_scene_document_schema().expect("render");
    assert!(
        sorted_objects(&text).is_some_and(|count| count > 20),
        "scan nested definitions"
    );
    let parsed = serde_json::from_str(&text).expect("parse emitted schema");
    assert_eq!(
        text,
        render_canonical(&parsed).expect("render parsed schema")
    );
}

/// Grow up to three layers of objects with at most six distinct keys each.
fn objects() -> impl Strategy<Value = Value> {
    let leaf = any::<i32>().prop_map(Value::from);
    let nest = |inner| {
        prop::collection::btree_map("[a-z]{1,6}", inner, 0..=6)
            .prop_map(|entries| Value::Object(entries.into_iter().collect()))
    };
    nest(leaf.prop_recursive(2, 36, 6, nest).boxed())
}

proptest! {
    #[test]
    fn canonical_nested_objects(value in objects()) {
        check_rendering(&value)?;
    }
}
