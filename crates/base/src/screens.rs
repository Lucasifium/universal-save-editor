//! Whether a save has a dedicated editor. Those are part of the program, which depends on the
//! readers, so it hands over its answer here (`formats::decode_with` of the program does).

use serde_json::Value;
use std::sync::OnceLock;

static DETECT: OnceLock<fn(&str, &Value) -> bool> = OnceLock::new();

pub fn install(detect: fn(&str, &Value) -> bool) {
    let _ = DETECT.set(detect);
}

/// Whether a save read as `kind`, with these values, has a dedicated editor.
pub fn any(kind: &str, root: &Value) -> bool {
    DETECT.get().is_some_and(|f| f(kind, root))
}
