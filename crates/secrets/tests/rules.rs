//! F4-SC-16 y F4-SC-18: por cada regla, un positivo y varios negativos, con las claves
//! fabricadas por partes (ninguna es un literal con forma de clave).

use debtscope_core::Confidence;
use debtscope_secrets::{PRIVATE_KEY_RULE, RULES, Rule, scan_text};

/// Un cuerpo de `length` caracteres de la clase de la regla, sin repeticiones evidentes.
fn body(rule: &Rule, length: usize) -> String {
    let sample: Vec<char> = rule.sample.chars().collect();
    (0..length)
        .map(|i| sample[(i * 7 + 3) % sample.len()])
        .collect()
}

fn key(rule: &Rule, prefix: &str) -> String {
    format!("{prefix}{}", body(rule, rule.length))
}

fn rules_found(text: &str) -> Vec<&'static str> {
    scan_text("a.txt", text)
        .findings
        .iter()
        .map(|finding| finding.rule)
        .collect()
}

#[test]
fn req_15_every_rule_compiles_has_a_prefix_and_a_confidence() {
    assert_eq!(RULES.len(), 8);
    for rule in RULES {
        assert!(!rule.prefixes.is_empty(), "{}", rule.id);
        assert!(
            rule.prefixes
                .iter()
                .all(|p| p.len() == rule.prefixes[0].len())
        );
        assert!(rule.length >= 16, "{}", rule.id);
        assert_eq!(rule.confidence, Confidence::High, "{}", rule.id);
        assert!(!rule.sample.is_empty());
        // La clase y la muestra coinciden: la clave fabricada es del formato.
        let found = rules_found(&key(rule, rule.prefixes[0]));
        assert_eq!(found, [rule.id], "{}", rule.id);
    }
    let ids: std::collections::BTreeSet<_> = RULES.iter().map(|r| r.id).collect();
    assert_eq!(ids.len(), RULES.len(), "ids repetidos");
}

#[test]
fn req_15_every_prefix_of_every_rule_is_found_with_its_prefix_and_length_masked() {
    for rule in RULES {
        for prefix in rule.prefixes {
            let text = format!("token = \"{}\"\n", key(rule, prefix));
            let result = scan_text("src/a.txt", &text);
            assert_eq!(result.findings.len(), 1, "{prefix}");
            let finding = &result.findings[0];
            assert_eq!((finding.rule, finding.line), (rule.id, 1));
            assert_eq!(
                finding.masked.as_str(),
                format!("{prefix}…[{}]", prefix.len() + rule.length)
            );
            assert_eq!(finding.path, "src/a.txt");
            // Nada del cuerpo sale en el enmascarado.
            let secret = body(rule, rule.length);
            assert!(!finding.masked.as_str().contains(&secret[..8]), "{prefix}");
        }
    }
}

#[test]
fn req_15_one_character_less_is_not_a_finding() {
    for rule in RULES {
        for prefix in rule.prefixes {
            let short = format!("{prefix}{}", body(rule, rule.length - 1));
            assert!(rules_found(&short).is_empty(), "{prefix}: {short}");
        }
    }
}

#[test]
fn req_15_one_more_character_glued_to_letters_or_digits_is_not_a_finding() {
    for rule in RULES {
        for prefix in rule.prefixes {
            for glued in ['a', 'Z', '7'] {
                let longer = format!("{}{glued}", key(rule, prefix));
                let found = rules_found(&longer);
                // Las de longitud mínima admiten más caracteres: son la misma clave.
                if rule.at_least {
                    assert_eq!(found, [rule.id], "{prefix}{glued}");
                } else {
                    assert!(found.is_empty(), "{prefix}{glued}: {longer}");
                }
            }
        }
    }
}

#[test]
fn req_15_the_lowercase_or_uppercase_flipped_prefix_is_not_a_finding() {
    for rule in RULES {
        for prefix in rule.prefixes {
            let flipped: String = prefix
                .chars()
                .map(|c| {
                    if c.is_ascii_lowercase() {
                        c.to_ascii_uppercase()
                    } else {
                        c.to_ascii_lowercase()
                    }
                })
                .collect();
            let text = format!("{flipped}{}", body(rule, rule.length));
            assert!(rules_found(&text).is_empty(), "{flipped}");
        }
    }
}

#[test]
fn req_15_a_key_inside_a_longer_word_is_not_a_finding() {
    for rule in RULES {
        for prefix in rule.prefixes {
            for before in ["a", "Z", "7", "_"] {
                let text = format!("{before}{}", key(rule, prefix));
                assert!(rules_found(&text).is_empty(), "{before}{prefix}");
            }
        }
    }
}

#[test]
fn req_15_a_key_next_to_punctuation_quotes_or_spaces_is_a_finding() {
    let rule = &RULES[1];
    let key = key(rule, "ghp_");
    for (before, after) in [
        ("", ""),
        ("\"", "\""),
        ("'", "'"),
        ("=", ""),
        (" ", " "),
        ("token:", ","),
        ("(", ")"),
        ("é", ""),
        ("", "\n"),
        ("", "\r\n"),
        ("-", ""),
    ] {
        assert_eq!(
            rules_found(&format!("{before}{key}{after}")),
            ["github_token"],
            "{before:?} {after:?}"
        );
    }
}

#[test]
fn req_15_variable_length_rules_take_the_whole_run_and_report_its_length() {
    for rule in RULES.iter().filter(|r| r.at_least) {
        let prefix = rule.prefixes[0];
        let long = format!("{prefix}{}", body(rule, rule.length + 30));
        let result = scan_text("a", &long);
        assert_eq!(result.findings.len(), 1, "{}", rule.id);
        assert_eq!(
            result.findings[0].masked.as_str(),
            format!("{prefix}…[{}]", prefix.len() + rule.length + 30)
        );
    }
}

#[test]
fn req_15_placeholders_are_not_findings() {
    let aws = &RULES[0];
    let github = &RULES[1];
    for text in [
        "AKIAIOSFODNN7EXAMPLE".to_string(),
        format!("AKIA{}", "A".repeat(16)),
        format!("ghp_{}", "x".repeat(36)),
        format!("ghp_{}", "0".repeat(36)),
        format!("ghp_{}changeme", body(github, 28)),
        format!("ghp_{}dummy", body(github, 31)),
        format!("AKIA{}EXAMPLE", body(aws, 9)),
    ] {
        assert!(rules_found(&text).is_empty(), "{text}");
    }
}

#[test]
fn req_15_several_keys_are_reported_in_line_order_with_their_lines() {
    let github = &RULES[1];
    let npm = &RULES[6];
    let text = format!(
        "first\n{}\n\nthird {} and {}\n",
        key(npm, "npm_"),
        key(github, "ghp_"),
        key(github, "gho_")
    );
    let result = scan_text("p", &text);
    let found: Vec<_> = result.findings.iter().map(|f| (f.line, f.rule)).collect();
    assert_eq!(
        found,
        [(2, "npm_token"), (4, "github_token"), (4, "github_token")]
    );
    assert_eq!(result.suppressed, 0);
}

#[test]
fn req_15_the_line_number_counts_crlf_and_a_missing_final_newline() {
    let key = key(&RULES[6], "npm_");
    for (text, line) in [
        (key.to_string(), 1),
        (format!("a\r\nb\r\n{key}"), 3),
        (format!("\n\n\n{key}\n"), 4),
        (format!("a\rb\n{key}"), 2),
    ] {
        let result = scan_text("p", &text);
        assert_eq!(result.findings[0].line, line, "{text:?}");
    }
}

/// Un bloque con `kind` y `lines` líneas base64 de 64 caracteres.
fn block(kind: &str, lines: usize, end: bool) -> String {
    let line: String = (0..64)
        .map(|i| {
            "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/".as_bytes()
                [(i * 5 + 1) % 64] as char
        })
        .collect();
    let mut text = format!("-----BEGIN {kind}PRIVATE KEY-----\n");
    for _ in 0..lines {
        text.push_str(&line);
        text.push('\n');
    }
    if end {
        text.push_str(&format!("-----END {kind}PRIVATE KEY-----\n"));
    }
    text
}

#[test]
fn req_15_a_private_key_block_is_one_finding_on_its_header_line() {
    let text = format!("intro\n{}outro\n", block("RSA ", 25, true));
    let result = scan_text("id_rsa", &text);
    assert_eq!(result.findings.len(), 1);
    let finding = &result.findings[0];
    assert_eq!((finding.rule, finding.line), (PRIVATE_KEY_RULE, 2));
    assert_eq!(finding.confidence, Confidence::High);
    assert_eq!(finding.masked.as_str(), "RSA PRIVATE KEY block…[26 lines]");
}

#[test]
fn req_15_every_kind_of_header_is_recognized() {
    for (kind, mask) in [
        ("RSA ", "RSA PRIVATE KEY block…[3 lines]"),
        ("EC ", "EC PRIVATE KEY block…[3 lines]"),
        ("DSA ", "DSA PRIVATE KEY block…[3 lines]"),
        ("OPENSSH ", "OPENSSH PRIVATE KEY block…[3 lines]"),
        ("PGP ", "PGP PRIVATE KEY block…[3 lines]"),
        ("ENCRYPTED ", "ENCRYPTED PRIVATE KEY block…[3 lines]"),
        ("", "PRIVATE KEY block…[3 lines]"),
    ] {
        let result = scan_text("k", &block(kind, 2, true));
        assert_eq!(result.findings.len(), 1, "{kind}");
        assert_eq!(result.findings[0].masked.as_str(), mask);
    }
    assert!(rules_found("-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----").is_empty());
    assert!(rules_found("-----BEGIN PUBLIC KEY-----\nMIIB\n-----END PUBLIC KEY-----").is_empty());
}

#[test]
fn req_15_quoting_the_header_in_a_sentence_is_not_a_finding() {
    for text in [
        "Los archivos empiezan por -----BEGIN RSA PRIVATE KEY----- y acaban en otra línea.\n"
            .to_string(),
        "-----BEGIN RSA PRIVATE KEY-----\n".to_string(),
        "-----BEGIN RSA PRIVATE KEY-----\n-----END RSA PRIVATE KEY-----\n".to_string(),
        format!(
            "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----",
            "A".repeat(39)
        ),
        "-----BEGIN PRIVATE KEY-----\nthis is only text with spaces and more words here\n"
            .to_string(),
    ] {
        assert!(rules_found(&text).is_empty(), "{text}");
    }
}

#[test]
fn req_15_the_body_threshold_is_forty_base64_characters() {
    let exactly = format!(
        "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----",
        "Ab1+".repeat(10)
    );
    assert_eq!(rules_found(&exactly), [PRIVATE_KEY_RULE]);
    // Repartidos en varias líneas también suman.
    let split = format!(
        "-----BEGIN PRIVATE KEY-----\n{}\n{}\n",
        "A".repeat(20),
        "b".repeat(20)
    );
    assert_eq!(rules_found(&split), [PRIVATE_KEY_RULE]);
}

#[test]
fn req_15_a_block_without_end_runs_to_the_end_of_the_text() {
    let result = scan_text("k", &block("EC ", 4, false));
    assert_eq!(
        result.findings[0].masked.as_str(),
        "EC PRIVATE KEY block…[5 lines]"
    );
    let no_newline = block("EC ", 4, false);
    let trimmed = no_newline.trim_end();
    let result = scan_text("k", trimmed);
    assert_eq!(
        result.findings[0].masked.as_str(),
        "EC PRIVATE KEY block…[5 lines]"
    );
}

#[test]
fn req_15_two_blocks_are_two_findings_and_a_key_inside_a_block_is_not_another() {
    let github = &RULES[1];
    let two = format!("{}\n{}", block("RSA ", 3, true), block("EC ", 3, true));
    let found: Vec<_> = scan_text("k", &two)
        .findings
        .iter()
        .map(|f| f.line)
        .collect();
    assert_eq!(found, [1, 7]);

    let inside = format!(
        "-----BEGIN PRIVATE KEY-----\n{}\n{}\n-----END PRIVATE KEY-----\n",
        key(github, "ghp_"),
        "Ab1+".repeat(20)
    );
    assert_eq!(rules_found(&inside), [PRIVATE_KEY_RULE]);
}

#[test]
fn req_15_an_encrypted_pem_header_line_before_the_body_does_not_break_the_block() {
    let text = format!(
        "-----BEGIN RSA PRIVATE KEY-----\nProc-Type: 4,ENCRYPTED\nDEK-Info: AES-128-CBC,0123\n\n{}\n-----END RSA PRIVATE KEY-----\n",
        "Ab1+".repeat(20)
    );
    let result = scan_text("k", &text);
    assert_eq!(
        result.findings[0].masked.as_str(),
        "RSA PRIVATE KEY block…[5 lines]"
    );
}

#[test]
fn req_15_a_json_key_on_one_line_with_escaped_newlines_is_found() {
    let body = "Ab1+".repeat(20);
    let text = format!(
        "{{\"private_key\": \"-----BEGIN PRIVATE KEY-----\\n{body}\\n-----END PRIVATE KEY-----\\n\"}}"
    );
    let result = scan_text("sa.json", &text);
    assert_eq!(result.findings.len(), 1);
    assert_eq!(
        result.findings[0].masked.as_str(),
        "PRIVATE KEY block…[1 lines]"
    );
}

#[test]
fn req_15_quoted_or_commented_body_lines_count_as_the_body() {
    let chunk = "Ab1+".repeat(10);
    for text in [
        format!(
            "-----BEGIN PRIVATE KEY-----\n\"{chunk}\" +\n\"{chunk}\"\n-----END PRIVATE KEY-----"
        ),
        format!("-----BEGIN PRIVATE KEY-----\n// {chunk}\n// {chunk}\n-----END PRIVATE KEY-----"),
        format!("-----BEGIN PRIVATE KEY-----\n# {chunk}\n# {chunk}\n-----END PRIVATE KEY-----"),
        format!("-----BEGIN PRIVATE KEY-----\n'{chunk}',\n'{chunk}',\n-----END PRIVATE KEY-----"),
    ] {
        assert_eq!(rules_found(&text), [PRIVATE_KEY_RULE], "{text}");
    }
}

#[test]
fn req_15_a_quoted_header_without_end_does_not_swallow_the_real_key_after_it() {
    let real = block("RSA ", 5, true);
    let text = format!("Usa la cabecera -----BEGIN RSA PRIVATE KEY-----\n\n{real}");
    let result = scan_text("doc.md", &text);
    assert_eq!(result.findings.len(), 1);
    assert_eq!(result.findings[0].line, 3);
    assert_eq!(
        result.findings[0].masked.as_str(),
        "RSA PRIVATE KEY block…[6 lines]"
    );
}

#[test]
fn req_15_a_cut_key_followed_by_another_header_ends_at_that_header() {
    let line = "Ab1+".repeat(20);
    let text = format!(
        "-----BEGIN PRIVATE KEY-----\n{line}\n-----BEGIN PRIVATE KEY-----\n{line}\n-----END PRIVATE KEY-----\n"
    );
    let result = scan_text("k", &text);
    let lines: Vec<_> = result
        .findings
        .iter()
        .map(|f| (f.line, f.masked.as_str()))
        .collect();
    assert_eq!(
        lines,
        [
            (1, "PRIVATE KEY block…[2 lines]"),
            (3, "PRIVATE KEY block…[2 lines]")
        ]
    );
}
