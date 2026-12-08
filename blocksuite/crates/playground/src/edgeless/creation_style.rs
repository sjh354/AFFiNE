//! Default properties of new Edgeless elements: writing them into the document, and
//! remembering the properties that canvas edits change.

use std::collections::BTreeSet;

use blocksuite_playground_doc::{DocResult, read::PageSnapshot, session::PageDocSession};
use serde_json::{Map, Value};
use y_octo::SessionValue;

use crate::PlaygroundView;

use super::{
    EdgelessDefaults, EdgelessPropsKey, find_block, find_surface_element,
    paste_convert::json_to_any,
};

/// Write the properties of `key` that differ from what the surface element spec writes, in
/// the open transaction. Fields in `skip` are already set by the spec.
pub(super) fn style_surface_element(
    page: &mut PageDocSession,
    defaults: &EdgelessDefaults,
    key: EdgelessPropsKey,
    skip: &[&str],
    (surface_id, id): (&str, &str),
    now_ms: u64,
) -> DocResult {
    for (path, value) in defaults.creation_overrides(key, skip) {
        if let [field] = path.as_slice() {
            page.set_surface_element_field(
                surface_id,
                id,
                field.as_str(),
                SessionValue::Any(json_to_any(&value)),
                now_ms,
            )?;
        }
    }
    Ok(())
}

/// Write the `prop:*` values of `key` that differ from what the block spec writes, in the
/// open transaction. A note's `edgeless.style` fields go into its nested `Y.Map`.
pub(super) fn style_block(
    page: &mut PageDocSession,
    defaults: &EdgelessDefaults,
    key: EdgelessPropsKey,
    id: &str,
    now_ms: u64,
) -> DocResult {
    for (path, value) in defaults.creation_overrides(key, &[]) {
        match path.as_slice() {
            [field] => {
                page.set_block_prop(id, format!("prop:{field}"), block_value(&value), now_ms)?;
            }
            [first, rest @ ..] if first == "edgeless" => {
                let rest: Vec<&str> = rest.iter().map(String::as_str).collect();
                page.set_note_edgeless_prop(id, &rest, block_value(&value), now_ms)?;
            }
            _ => {}
        }
    }
    Ok(())
}

/// A block property value as BlockSuite `native2Y` stores it: objects become `Y.Map`s.
fn block_value(value: &Value) -> SessionValue {
    match value {
        Value::Object(map) => SessionValue::Map(
            map.iter()
                .map(|(key, value)| (key.clone(), block_value(value)))
                .collect(),
        ),
        other => SessionValue::Any(json_to_any(other)),
    }
}

/// The model type, wire properties (without the `prop:` prefix for blocks) of `id`.
fn model_props(snapshot: &PageSnapshot, id: &str) -> Option<(String, Map<String, Value>)> {
    if let Some((_, element)) = find_surface_element(snapshot, id) {
        let model = element.props.get("type")?.as_str()?.to_owned();
        let props = element
            .props
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        return Some((model, props));
    }
    let block = find_block(snapshot, id)?;
    let props = block
        .props
        .iter()
        .filter_map(|(k, v)| Some((k.strip_prefix("prop:")?.to_owned(), v.clone())))
        .collect();
    Some((block.flavour.clone(), props))
}

/// The leaves of `new` that differ from `old`. Plain objects (a note's `edgeless`) compare
/// field by field; a `{ dark, light }` color is one leaf.
fn changed(old: Option<&Value>, new: &Value) -> Option<Value> {
    match (old, new) {
        (Some(Value::Object(old)), Value::Object(fields))
            if !(fields.contains_key("dark") && fields.contains_key("light")) =>
        {
            let leaves: Map<String, Value> = fields
                .iter()
                .filter_map(|(key, value)| Some((key.clone(), changed(old.get(key), value)?)))
                .collect();
            (!leaves.is_empty()).then_some(Value::Object(leaves))
        }
        (old, new) => (old != Some(new)).then(|| new.clone()),
    }
}

/// The style properties that changed on `ids` between two snapshots, by props key, like
/// `crud.updateElement` hands them to `recordLastProps`.
fn changed_props(
    before: &PageSnapshot,
    after: &PageSnapshot,
    ids: &BTreeSet<String>,
    defaults: &EdgelessDefaults,
) -> Vec<(EdgelessPropsKey, Value)> {
    let mut out = Vec::new();
    for id in ids {
        let (Some((_, old)), Some((model, new))) =
            (model_props(before, id), model_props(after, id))
        else {
            continue;
        };
        let radius = new.get("radius").and_then(Value::as_f64).unwrap_or(0.0);
        let shape_type = new.get("shapeType").and_then(Value::as_str);
        let Some(key) = EdgelessPropsKey::for_model(&model, shape_type, radius) else {
            continue;
        };
        let Value::Object(group) = defaults.group_json(key) else {
            continue;
        };
        let patch: Map<String, Value> = group
            .keys()
            .filter_map(|field| Some((field.clone(), changed(old.get(field), new.get(field)?)?)))
            .collect();
        if !patch.is_empty() {
            out.push((key, Value::Object(patch)));
        }
    }
    out
}

impl PlaygroundView {
    /// Replace the persisted default properties of new Edgeless elements. Properties changed
    /// on the canvas in this session keep precedence; the settings are never written back.
    pub fn set_edgeless_defaults(&mut self, defaults: EdgelessDefaults) {
        self.edgeless.authoring.props.set_settings(defaults);
    }

    /// The persisted default properties of new Edgeless elements.
    pub fn edgeless_defaults(&self) -> &EdgelessDefaults {
        self.edgeless.authoring.props.settings()
    }

    /// Remember in this session the style properties that an edit of the selected elements
    /// changed since `before`.
    pub(super) fn record_edgeless_style_edit(&mut self, before: Option<&PageSnapshot>) {
        let (Some(before), Some(after)) = (before, self.snapshot.clone()) else {
            return;
        };
        let changes = changed_props(
            before,
            &after,
            &self.edgeless.authoring.selection,
            self.edgeless.authoring.props.resolved(),
        );
        for (key, patch) in changes {
            self.edgeless.authoring.props.record(key, patch);
        }
    }
}
