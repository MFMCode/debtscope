//! `redact`: la última barrera antes de escribir una salida (REQ-15.4).

use std::borrow::Cow;

use debtscope_secrets::{RULES, redact, scan_text};
use proptest::prelude::*;

fn key(index: usize, seed: usize) -> String {
    let rule = &RULES[index];
    let sample: Vec<char> = rule.sample.chars().collect();
    let body: String = (0..rule.length)
        .map(|i| sample[(i * 7 + 3 + seed) % sample.len()])
        .collect();
    format!("{}{body}", rule.prefixes[0])
}

#[test]
fn req_15_a_key_is_replaced_by_its_prefix_and_length_in_any_context() {
    for (index, rule) in RULES.iter().enumerate() {
        let key = key(index, 0);
        let masked = format!("{}…[{}]", rule.prefixes[0], key.len());
        for (before, after) in [
            ("", ""),
            ("src/", ".txt"),
            ("\"", "\""),
            ("TODO: remove ", " now"),
            ("{\"path\": \"", "/a.rs\"}"),
            ("name=", "\n"),
        ] {
            let text = format!("{before}{key}{after}");
            let redacted = redact(&text);
            assert_eq!(redacted, format!("{before}{masked}{after}"), "{}", rule.id);
        }
    }
}

#[test]
fn req_15_text_without_keys_is_returned_untouched_and_borrowed() {
    for text in [
        "",
        "plain text",
        "ghp_short",
        "AKIAIOSFODNN7EXAMPLE",
        "é\n\r\n",
    ] {
        assert!(matches!(redact(text), Cow::Borrowed(_)), "{text}");
        assert_eq!(redact(text), text);
    }
}

#[test]
fn req_15_several_keys_in_one_text_are_all_replaced() {
    let (a, b) = (key(1, 0), key(6, 1));
    let text = format!("{a} {b} {a}");
    let redacted = redact(&text);
    assert_eq!(
        redacted,
        format!("ghp_…[{}] npm_…[{}] ghp_…[{}]", a.len(), b.len(), a.len())
    );
}

#[test]
fn req_15_a_key_inside_a_longer_word_is_hidden_even_if_it_is_not_reported() {
    let key = key(6, 0);
    let text = format!("x{key}");
    assert_eq!(redact(&text), format!("xnpm_…[{}]", key.len()));
}

proptest! {
    #[test]
    fn req_15_redacting_twice_changes_nothing_and_leaves_no_key(
        parts in proptest::collection::vec(
            prop_oneof![
                Just("ghp_".to_string()), Just("npm_".to_string()), Just("AKIA".to_string()),
                "[A-Za-z0-9_-]{0,50}", Just(" ".to_string()), Just("\n".to_string()), "\\PC{0,5}"
            ],
            0..30
        )
    ) {
        let text = parts.concat();
        let once = redact(&text).into_owned();
        prop_assert_eq!(redact(&once).into_owned(), once.clone());
        prop_assert!(scan_text("p", &once).findings.is_empty());
    }
}

#[test]
fn req_15_redaction_hides_a_key_even_glued_to_other_characters() {
    let key = key(1, 0);
    let longer = format!("{key}abc123XYZ");
    assert_eq!(redact(&longer), format!("ghp_…[{}]", longer.len()));
    for text in [
        format!("my_{key}"),
        format!("n{key}"),
        format!("\\n{key}"),
        format!("%3D{key}"),
    ] {
        let redacted = redact(&text);
        assert!(!redacted.contains(&key[8..]), "{text}: {redacted}");
        assert!(redacted.contains("ghp_…["), "{text}: {redacted}");
    }
    let aws = key_of(0);
    let glued = format!("x{aws}yy");
    assert!(!redact(&glued).contains(&aws[8..]));
}

fn key_of(index: usize) -> String {
    key(index, 3)
}
