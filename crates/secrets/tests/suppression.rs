//! Supresión con `debtscope:ignore` en la línea del hallazgo o en la anterior (REQ-15.3).

use debtscope_secrets::{RULES, scan_text};

fn key() -> String {
    let rule = &RULES[6];
    let sample: Vec<char> = rule.sample.chars().collect();
    let body: String = (0..rule.length)
        .map(|i| sample[(i * 7 + 3) % sample.len()])
        .collect();
    format!("npm_{body}")
}

#[test]
fn req_15_the_marker_on_the_same_or_the_previous_line_suppresses_and_counts() {
    let k = key();
    let text = format!(
        "a = \"{k}\" # debtscope:ignore\n# debtscope:ignore\nb = \"{k}\"\nc = \"{k}\"\n\nd = \"{k}\"\n"
    );
    let result = scan_text("x", &text);
    let lines: Vec<_> = result.findings.iter().map(|f| f.line).collect();
    // La línea 4 está pegada a la 3, que no lleva marca; la 3 queda cubierta por la 2.
    assert_eq!(lines, [4, 6]);
    assert_eq!(result.suppressed, 2);
}

#[test]
fn req_15_the_marker_two_lines_above_or_below_does_not_suppress() {
    let k = key();
    for text in [
        format!("# debtscope:ignore\n\na = \"{k}\"\n"),
        format!("a = \"{k}\"\n# debtscope:ignore\n"),
    ] {
        let result = scan_text("x", &text);
        assert_eq!(result.findings.len(), 1, "{text}");
        assert_eq!(result.suppressed, 0);
    }
}

#[test]
fn req_15_a_private_key_block_is_suppressed_from_the_line_above_its_header() {
    let body = "Ab1+".repeat(20);
    let text = format!(
        "# debtscope:ignore\n-----BEGIN PRIVATE KEY-----\n{body}\n-----END PRIVATE KEY-----\n"
    );
    let result = scan_text("x", &text);
    assert!(result.findings.is_empty());
    assert_eq!(result.suppressed, 1);
}

#[test]
fn req_15_the_marker_on_the_first_line_works_and_crlf_is_handled() {
    let k = key();
    let result = scan_text("x", &format!("{k} debtscope:ignore\r\nb\r\n"));
    assert!(result.findings.is_empty());
    assert_eq!(result.suppressed, 1);
    let result = scan_text("x", &format!("# debtscope:ignore\r\n{k}\r\n"));
    assert_eq!(result.suppressed, 1);
}
