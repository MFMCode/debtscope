//! Propiedades y entrada hostil (REQ-15.5): el motor no entra en pánico, los números de
//! línea son válidos y el tiempo no se dispara con líneas enormes ni con el peor caso.

use std::time::{Duration, Instant};

use debtscope_secrets::{RULES, scan_text};
use proptest::prelude::*;

fn within(seconds: u64, text: &str) -> debtscope_secrets::ScanResult {
    let started = Instant::now();
    let result = scan_text("a.txt", text);
    assert!(
        started.elapsed() < Duration::from_secs(seconds),
        "{:?}",
        started.elapsed()
    );
    result
}

fn check_lines(text: &str) {
    let result = scan_text("a.txt", text);
    let total = text.split('\n').count() as u32;
    for finding in &result.findings {
        assert!((1..=total).contains(&finding.line), "{}", finding.line);
        assert!(finding.masked.as_str().contains('…'));
    }
}

proptest! {
    #[test]
    fn req_15_scan_text_never_panics_and_its_lines_are_valid(text in "\\PC{0,400}") {
        check_lines(&text);
    }

    #[test]
    fn req_15_scan_text_survives_text_made_of_prefixes_and_key_characters(
        parts in proptest::collection::vec(
            prop_oneof![
                Just("ghp_".to_string()), Just("AKIA".to_string()), Just("xoxb-".to_string()),
                Just("-----BEGIN RSA PRIVATE KEY-----".to_string()), Just("-----END".to_string()),
                Just("\n".to_string()), Just("\r\n".to_string()), Just("debtscope:ignore".to_string()),
                "[A-Za-z0-9+/=_-]{0,50}", "é{0,3}"
            ],
            0..40
        )
    ) {
        check_lines(&parts.concat());
    }
}

#[test]
fn req_15_a_one_mebibyte_line_and_the_worst_cases_finish_fast() {
    let mib = 1024 * 1024;
    let mut texts = vec![
        "a".repeat(mib),
        "A".repeat(mib),
        "9".repeat(mib),
        "-".repeat(mib),
        "_".repeat(mib),
    ];
    for rule in RULES {
        let prefix = rule.prefixes[0];
        texts.push(prefix.repeat(mib / prefix.len()));
        texts.push(format!("{prefix}{}", "a".repeat(mib)));
        texts.push(format!("{}{}", prefix, "-".repeat(mib)));
        texts.push(format!("{prefix}{}{prefix}", "A".repeat(mib / 2)).repeat(2));
    }
    texts.push("-----BEGIN RSA PRIVATE KEY-----\n".repeat(mib / 32));
    texts.push(format!("-----BEGIN PRIVATE KEY-----{}", "A".repeat(mib)));
    texts.push("-----BEGIN PRIVATE KEY-----\n-----END PRIVATE KEY-----\n".repeat(mib / 54));
    texts.push("\n".repeat(mib));
    texts.push("a\n".repeat(mib / 2));
    for text in &texts {
        let _ = within(10, text);
    }
}

#[test]
fn req_15_a_long_run_of_one_key_is_one_finding_not_millions() {
    let rule = RULES.iter().find(|r| r.id == "pypi_token").unwrap();
    let text = format!("{}{}", rule.prefixes[0], "aB3d-".repeat(200_000));
    let result = within(10, &text);
    assert_eq!(result.findings.len(), 1);
}

#[test]
fn req_15_many_keys_on_one_enormous_line_are_all_found_in_order() {
    let rule = &RULES[6];
    let body = |i: usize| -> String {
        let sample: Vec<char> = rule.sample.chars().collect();
        (0..rule.length)
            .map(|k| sample[(k * 7 + 3 + i) % sample.len()])
            .collect()
    };
    let line: String = (0..5_000).map(|i| format!("npm_{} ", body(i))).collect();
    let result = within(10, &line);
    assert_eq!(result.findings.len(), 5_000);
    assert!(result.findings.iter().all(|f| f.line == 1));
}

#[test]
fn req_15_many_findings_and_many_empty_lines_or_one_line_with_many_keys_stay_linear() {
    let rule = &RULES[0];
    let sample: Vec<char> = rule.sample.chars().collect();
    let key = |i: usize| -> String {
        let body: String = (0..rule.length)
            .map(|k| sample[(k * 7 + 3 + i) % sample.len()])
            .collect();
        format!("AKIA{body}")
    };
    let many_lines: String = (0..25_000)
        .map(|i| format!("{}\n", key(i)))
        .collect::<String>()
        + &"\n".repeat(500_000);
    assert_eq!(within(10, &many_lines).findings.len(), 25_000);
    let one_line: String = (0..40_000).map(|i| format!("{} ", key(i))).collect();
    let marked = format!("{one_line} debtscope:ignore");
    let result = within(10, &marked);
    assert_eq!(result.suppressed, 40_000);
    let headers = "-----BEGIN RSA PRIVATE KEY-----\n".repeat(30_000);
    assert!(within(10, &headers).findings.is_empty());
}
