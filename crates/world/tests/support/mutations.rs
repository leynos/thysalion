//! Single edits of a loadable document, with a representative of every branch.

use serde_json::{Value, json};
use thysalion_world::scene::document::{
    AmbientBand,
    ChunkPayloadDocument,
    PrototypeDocument,
    VoxelRunDocument,
};

/// A supporting stone floor, both payload variants and a prototype chain.
pub fn coverage() -> Option<Value> {
    let mut scene = super::support::minimal_document();
    scene.voxels.first_mut()?.payload = ChunkPayloadDocument::Runs(vec![
        VoxelRunDocument {
            length: 1024,
            index: 1,
        },
        VoxelRunDocument {
            length: 31_744,
            index: 0,
        },
    ]);
    for (name, extends) in [("base", None), ("child", Some("base"))] {
        scene.entities.prototypes.insert(
            name.into(),
            PrototypeDocument {
                extends: extends.map(Into::into),
                concept: Some("thy:Actor".into()),
            },
        );
    }
    let spawn = scene.entities.spawns.first_mut()?;
    spawn.prototype = Some("child".into());
    spawn.concept = Some("thy:Actor".into());
    scene.lighting.ambient_bands.push(AmbientBand {
        name: "day".into(),
        at_centidegrees: 0,
        colour: [1, 2, 3],
    });
    serde_json::to_value(scene).ok()
}

/// Visit compound nodes as well as leaves so tag and key edits remain isolated.
pub fn sites<'a>(node: &'a Value, path: &str, out: &mut Vec<(String, &'a Value)>) {
    out.push((path.to_owned(), node));
    match node {
        Value::Array(values) => {
            for (i, item) in values.iter().enumerate() {
                sites(item, &format!("{path}/{i}"), out);
            }
        }
        Value::Object(map) => {
            for (key, item) in map {
                sites(item, &format!("{path}/{key}"), out);
            }
        }
        _ => {}
    }
}

/// All keys here are fixed identifiers in the coverage document.
fn object_edits(map: &serde_json::Map<String, Value>, out: &mut Vec<Value>) {
    for key in map.keys() {
        let mut shorter = map.clone();
        shorter.remove(key);
        out.push(Value::Object(shorter));
    }
    let mut extra = map.clone();
    extra.insert("unexpected".into(), json!(1));
    out.push(Value::Object(extra));
    if map.contains_key("uniform") || map.contains_key("runs") {
        out.extend([json!({"sparse":1}), json!({"uniform":1,"runs":[]})]);
    }
}

/// Include both sides of each wire width and all narrower local bounds.
pub fn replacements(node: &Value) -> Vec<Value> {
    let mut out = vec![
        Value::Null,
        json!(false),
        json!("unknown"),
        json!(0),
        json!([]),
        json!({}),
    ];
    match node {
        Value::Number(_) => out.extend(
            [
                -2_147_483_649_i64,
                -2_147_483_648,
                -1,
                1,
                2,
                14,
                15,
                16,
                31,
                32,
                33,
                255,
                256,
                65_535,
                65_536,
                2_147_483_647,
                2_147_483_648,
                4_294_967_295,
                4_294_967_296,
            ]
            .into_iter()
            .map(Value::from),
        ),
        Value::Object(map) => object_edits(map, &mut out),
        Value::Array(values) if values.len() == 3 => {
            out.extend([json!([0, 0]), json!([0, 0, 0, 0])]);
        }
        _ => {}
    }
    out.retain(|candidate| candidate != node);
    out
}

/// Resolve local references and expand the two payload branches independently.
/// The schema is a finite tree of sections with no recursive document types.
pub fn leaves(
    root: &Value,
    schema: &Value,
    path: &str,
    paths: &mut std::collections::BTreeSet<String>,
) {
    if let Some(target) = schema
        .get("$ref")
        .and_then(Value::as_str)
        .and_then(|s| s.strip_prefix('#'))
        .and_then(|p| root.pointer(p))
    {
        leaves(root, target, path, paths);
    } else if let Some(branches) = schema.get("oneOf").and_then(Value::as_array) {
        for branch in branches {
            leaves(root, branch, path, paths);
        }
    } else {
        field_leaves(root, schema, path, paths);
    }
}

/// Expand record fields and collapse repeated collection members.
fn field_leaves(
    root: &Value,
    schema: &Value,
    path: &str,
    paths: &mut std::collections::BTreeSet<String>,
) {
    if let Some(fields) = schema.get("properties").and_then(Value::as_object) {
        for (key, child) in fields {
            leaves(root, child, &format!("{path}/{key}"), paths);
        }
    } else if let Some(item) = schema
        .get("items")
        .or_else(|| schema.get("additionalProperties"))
    {
        leaves(root, item, &format!("{path}/*"), paths);
    } else {
        paths.insert(path.into());
    }
}
