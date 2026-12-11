//! F4-SC-23: secretos por entropía a través del motor.

use debtscope_core::Confidence;
use debtscope_secrets::{RULES, scan_text};

fn random(length: usize, seed: usize) -> String {
    let alphabet: Vec<char> = "aB3dE5gH7jK9mN1pQ3sT5vW7yZ2bD4fH6kM8nP0rS"
        .chars()
        .collect();
    (0..length)
        .map(|i| alphabet[(i * 7 + 3 + seed) % alphabet.len()])
        .collect()
}

#[test]
fn req_15_a_random_value_gives_a_medium_or_a_low_finding_masked_with_only_its_length() {
    let text = format!(
        "api_key = \"{}\"\ndb_password: \"{}\"\n",
        random(32, 0),
        random(12, 1)
    );
    let result = scan_text("config.py", &text);
    let found: Vec<_> = result
        .findings
        .iter()
        .map(|f| (f.line, f.rule, f.confidence, f.masked.as_str().to_string()))
        .collect();
    assert_eq!(
        found,
        [
            (1, "entropy_secret", Confidence::Medium, "…[32]".to_string()),
            (2, "entropy_secret", Confidence::Low, "…[12]".to_string()),
        ]
    );
}

#[test]
fn req_15_references_placeholders_and_repeated_characters_give_nothing() {
    let text = "password = \"${DB_PASSWORD}\"\ntoken = os.environ[\"TOKEN\"]\nsecret = \"changeme\"\nkey = \"aaaaaaaaaaaaaaaa\"\n";
    assert!(scan_text("a.py", text).findings.is_empty());
}

#[test]
fn req_15_monkey_does_not_count_and_apikey_does() {
    let value = random(24, 2);
    assert!(
        scan_text("a", &format!("monkey = \"{value}\""))
            .findings
            .is_empty()
    );
    assert_eq!(
        scan_text("a", &format!("apiKey = \"{value}\""))
            .findings
            .len(),
        1
    );
    assert_eq!(
        scan_text("a", &format!("db_password = \"{value}\""))
            .findings
            .len(),
        1
    );
}

#[test]
fn req_15_a_line_with_a_fixed_format_key_is_reported_once() {
    let rule = &RULES[1];
    let sample: Vec<char> = rule.sample.chars().collect();
    let body: String = (0..rule.length)
        .map(|i| sample[(i * 7 + 3) % sample.len()])
        .collect();
    let result = scan_text("a", &format!("token = \"ghp_{body}\"\n"));
    assert_eq!(result.findings.len(), 1);
    assert_eq!(result.findings[0].rule, "github_token");
}

#[test]
fn req_15_the_inline_suppression_and_a_private_key_block_apply_to_entropy_too() {
    let value = random(32, 3);
    let suppressed = scan_text("a", &format!("api_key = \"{value}\" # debtscope:ignore\n"));
    assert!(suppressed.findings.is_empty());
    assert_eq!(suppressed.suppressed, 1);
    let inside = format!(
        "-----BEGIN PRIVATE KEY-----\n{}\napi_key = \"{value}\"\n-----END PRIVATE KEY-----\n",
        "Ab1+".repeat(20)
    );
    let found = scan_text("a", &inside);
    assert_eq!(found.findings.len(), 1);
    assert_eq!(found.findings[0].rule, "private_key");
}

#[test]
fn req_15_an_enormous_line_is_not_evaluated_by_entropy() {
    let value = random(32, 4);
    let long = format!("api_key = \"{value}\" {}", "x".repeat(20_000));
    assert!(scan_text("a", &long).findings.is_empty());
    let started = std::time::Instant::now();
    let big = format!(
        "{}\n",
        format!("api_key = \"{value}\"").repeat(1_000_000 / 40)
    );
    let _ = scan_text("a", &big);
    assert!(started.elapsed() < std::time::Duration::from_secs(10));
}
