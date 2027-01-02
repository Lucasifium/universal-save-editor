//! What the trees of big saves cost, and what happens to a save too big for the free memory (`base::memory`).

use crate::formats::{decode_with, encode, Content, Options};
use serde_json::Value;

/// Opens `raw`, builds its Values list and changes the last hull, and gives the most bytes held
/// at once for each of its values, not counting the copies of the text itself.
fn cost(raw: &[u8], ext: &str) -> usize {
    let opts = Options { ext: ext.into(), ..Default::default() };
    let (rows, peak) = crate::alloc_count::peak(|| {
        let mut d = decode_with(raw, &opts);
        let first = d.content.clone();
        let model = match &d.content {
            Content::Tree(t) => crate::values_view::build(&t.view, &Default::default(), Some(&t.editable)),
            Content::Json { value, .. } => crate::values_view::build(value, &Default::default(), None),
            _ => panic!("opens as a tree"),
        };
        let last = (0..model.rows.len()).rev().find(|&i| model.rows[i].raw_key().ends_with("hull")).expect("a hull");
        let edit = &model.ptr(last);
        match &mut d.content {
            Content::Tree(t) => drop(t.set(edit, Value::from(7)).expect("can be changed")),
            Content::Json { value, .. } => *value.pointer_mut(edit).expect("is there") = Value::from(7),
            _ => {}
        }
        assert!(encode(&d.layers, &d.content).expect("saves") != raw, "the change is saved");
        assert!(encode(&d.layers, &first).expect("saves") == raw, "the copy kept to compare with stays as it was");
        model.rows.len()
    });
    peak.saturating_sub(3 * raw.len()) / rows
}

/// What the tree of a big save costs must stay within what `text_fits` reckons with.
#[test]
fn a_big_save_costs_no_more_than_the_budget_expects() {
    let mut xml = String::from("<save version=\"1\">");
    for i in 0..20_000 {
        xml.push_str(&format!("<ship id=\"[0x{i:x}]\" class=\"ship_m\" hull=\"{}\"><cargo ware=\"energycells\" amount=\"{}\"/></ship>", i * 3, i % 900));
    }
    xml.push_str("</save>");
    let each = cost(xml.as_bytes(), "xml");
    assert!(each as u64 <= crate::memory::BYTES_PER_VALUE, "XML: {each} bytes for each value");
    println!("XML {each}");

    let ships: Vec<Value> = (0..20_000).map(|i| serde_json::json!({"id": i, "class": "ship_m", "hull": i * 3, "cargo": {"ware": "energycells", "amount": i % 900}})).collect();
    let json = serde_json::json!({ "ships": ships }).to_string();
    let each = cost(json.as_bytes(), "json");
    assert!(each as u64 <= crate::memory::BYTES_PER_VALUE, "JSON: {each} bytes for each value");
    println!("JSON {each}");
}

#[test]
fn a_json_save_too_big_for_the_free_memory_is_shown_as_hex_and_says_why() {
    crate::i18n::set(Some("en"));
    let json = br#"{"a": [1, 2, 3, 4, 5], "b": {"c": 1}}"#;
    let d = crate::memory::with_most_values(3, || decode_with(json, &Options::default()));
    assert!(matches!(d.content, Content::Binary(_)));
    assert!(d.hint.is_some_and(|h| h.contains("too big")));
    assert!(matches!(decode_with(json, &Options::default()).content, Content::Json { .. }));
}

/// An Easy Save 3 file reads as nearly-JSON text too; that reader must not take over.
#[test]
fn a_json_save_too_big_is_not_tried_as_nearly_json() {
    let json = br#"{"Gold": {"__type": "int", "value": 5}, "List": {"__type": "list", "value": [1, 2, 3, 4]}}"#;
    let d = crate::memory::with_most_values(3, || decode_with(json, &Options::default()));
    assert!(matches!(d.content, Content::Binary(_)));
}

/// The limit of when a file was opened holds each time it is read again.
#[test]
fn a_file_reads_again_as_it_did_when_opened() {
    let json = br#"{"a": [1, 2, 3, 4, 5], "b": {"c": 1}}"#;
    let opened = |most| Options { most_values: Some(most), ..Default::default() };
    crate::memory::with_most_values(3, || assert!(matches!(decode_with(json, &opened(100)).content, Content::Json { .. })));
    crate::memory::with_most_values(100, || assert!(matches!(decode_with(json, &opened(3)).content, Content::Binary(_))));
}

#[test]
fn an_xml_save_too_big_for_the_free_memory_is_shown_as_hex_and_says_why() {
    crate::i18n::set(Some("en"));
    let xml = b"<save><a x=\"1\" y=\"2\" z=\"3\"/><b x=\"1\" y=\"2\" z=\"3\"/></save>\n";
    let d = crate::memory::with_most_values(3, || decode_with(xml, &Options::default()));
    assert!(matches!(d.content, Content::Binary(_)));
    assert!(d.hint.is_some_and(|h| h.contains("too big")));
}

/// Calibrates `BYTES_PER_LEAF`: `cargo test --profile tests --lib gvas_memory_cost -- --ignored --nocapture`.
#[test]
#[ignore]
fn gvas_memory_cost() {
    fn rss() -> u64 {
        let s = std::fs::read_to_string("/proc/self/statm").unwrap();
        s.split_whitespace().nth(1).unwrap().parse::<u64>().unwrap() * 4096
    }
    let raw = crate::fmt::gvas::tests::big(2_000_000);
    let before = rss();
    let t = crate::fmt::gvas::parse(&raw).unwrap();
    let after_tree = rss();
    let baseline = t.clone();
    let model = crate::values_view::build(&t.view, &Default::default(), Some(&t.editable));
    let after = rss();
    println!("leaves {} tree {} B/leaf; with copy and list {} B/leaf", 2_000_000, (after_tree - before) / 2_000_000, (after - before) / 2_000_000);
    drop((baseline, model));
}
