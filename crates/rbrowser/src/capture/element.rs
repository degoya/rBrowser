//! The clip of an element shot (`super::cdp`, RB-050-03): the node a selector names in the main
//! frame (`DOM.querySelector`) or the one the user picked, its border box from
//! `DOM.getBoxModel` plus the padding, moved into the page by the layout viewport's offset.

use std::sync::Arc;

use rb_engine::EngineError;
use serde_json::{Value, json};

use super::cdp::{Clip, number};
use crate::cdp::CdpRouter;

/// The clip of an element: the bounding box of its border quad (viewport coordinates) moved by
/// the page offset of the layout viewport, `padding` on every side. A box that would start
/// left of or above the page is moved in, never shrunk, so the image keeps its size.
pub fn element_clip(quad: &[f64], padding: u32, page: (f64, f64), scale: f64) -> Option<Clip> {
    if quad.len() != 8 || quad.iter().any(|value| !value.is_finite()) {
        return None;
    }
    let xs = [quad[0], quad[2], quad[4], quad[6]];
    let ys = [quad[1], quad[3], quad[5], quad[7]];
    let left = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let right = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let top = ys.iter().copied().fold(f64::INFINITY, f64::min);
    let bottom = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let padding = f64::from(padding);
    Some(Clip {
        x: (left + page.0 - padding).max(0.0),
        y: (top + page.1 - padding).max(0.0),
        width: right - left + 2.0 * padding,
        height: bottom - top + 2.0 * padding,
        scale,
    })
}

/// The node `selector` names in the main frame.
pub(super) async fn query(
    cdp: &Arc<CdpRouter>,
    session: Option<&str>,
    selector: &str,
) -> Result<i64, EngineError> {
    let document = cdp
        .call("DOM.getDocument", json!({ "depth": 0 }), session)
        .await?;
    let root = document
        .pointer("/root/nodeId")
        .and_then(Value::as_i64)
        .ok_or_else(|| EngineError::Invalid("DOM.getDocument gave no root".to_owned()))?;
    let found = cdp
        .call(
            "DOM.querySelector",
            json!({ "nodeId": root, "selector": selector }),
            session,
        )
        .await?;
    match found.get("nodeId").and_then(Value::as_i64) {
        Some(node) if node > 0 => Ok(node),
        _ => Err(EngineError::Invalid(format!(
            "no element matches {selector}"
        ))),
    }
}

/// The clip of the element whose `DOM.getBoxModel` answer is `model`, in a page whose
/// `Page.getLayoutMetrics` answer is `metrics`.
pub(super) fn element(
    metrics: &Value,
    model: &Value,
    padding: u32,
    scale: f64,
) -> Result<Clip, EngineError> {
    let quad: Vec<f64> = model
        .pointer("/model/border")
        .and_then(Value::as_array)
        .map(|values| values.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_default();
    let page = (
        number(metrics, "/cssLayoutViewport/pageX")?,
        number(metrics, "/cssLayoutViewport/pageY")?,
    );
    element_clip(&quad, padding, page, scale)
        .ok_or_else(|| EngineError::Invalid("the element has no box".to_owned()))
}
