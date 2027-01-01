// Copyright (c) 2026 Kuan Wei (Greg) Soh. All rights reserved.

use super::*;

// Build a User from a JSON array of repositories
fn user_from_json(repos: &str) -> User {
    let json = format!(
        r#"{{
            "name": "Test",
            "contributionsCollection": {{
                "totalCommitContributions": 0,
                "totalPullRequestContributions": 0,
                "totalIssueContributions": 0
            }},
            "repositories": {{ "totalCount": 0, "nodes": {repos} }}
        }}"#
    );
    serde_json::from_str(&json).expect("fixture should deserialize")
}

// JSON for one repository with the given (language, bytes, color) edges
fn repo(langs: &[(&str, u64, Option<&str>)]) -> String {
    let edges: Vec<String> = langs
        .iter()
        .map(|(name, size, color)| {
            let color = color.map_or("null".to_string(), |c| format!("\"{c}\""));
            format!(r#"{{"size": {size}, "node": {{"name": "{name}", "color": {color}}}}}"#)
        })
        .collect();
    format!(
        r#"{{"stargazerCount": 0, "languages": {{"edges": [{}]}}}}"#,
        edges.join(",")
    )
}

#[test]
fn headline_keeps_first_line_trimmed() {
    assert_eq!(
        commit_headline("  add tests  \n\nlong body here"),
        "add tests"
    );
}

#[test]
fn headline_exactly_max_chars_not_truncated() {
    let msg = "a".repeat(MAX_COMMIT_CHARS);
    assert_eq!(commit_headline(&msg), msg);
}

#[test]
fn headline_over_max_chars_truncated_with_ellipsis() {
    let msg = "a".repeat(MAX_COMMIT_CHARS + 1);
    let expected = format!("{}…", "a".repeat(MAX_COMMIT_CHARS - 1));
    assert_eq!(commit_headline(&msg), expected);
}

#[test]
fn headline_truncates_multibyte_on_char_boundary() {
    let msg = "🦀".repeat(MAX_COMMIT_CHARS + 10);
    let expected = format!("{}…", "🦀".repeat(MAX_COMMIT_CHARS - 1));
    assert_eq!(commit_headline(&msg), expected);
}

#[test]
fn headline_empty_message() {
    assert_eq!(commit_headline(""), "");
}

// xml_escape

#[test]
fn escapes_special_characters() {
    assert_eq!(
        xml_escape(r#"a & b < c > d "e""#),
        "a &amp; b &lt; c &gt; d &quot;e&quot;"
    );
}

#[test]
fn escapes_ampersand_without_double_escaping() {
    assert_eq!(xml_escape("<&>"), "&lt;&amp;&gt;");
}

// calculate_language_stats

#[test]
fn language_stats_sums_same_language_across_repos() {
    let repos = format!(
        "[{}, {}]",
        repo(&[("Rust", 100, Some("#dea584"))]),
        repo(&[("Rust", 50, Some("#dea584"))]),
    );
    let stats = calculate_language_stats(&user_from_json(&repos));
    assert_eq!(stats.len(), 1);
    assert_eq!(stats[0].bytes, 150);
}

#[test]
fn language_stats_sorted_by_bytes_descending() {
    let repos = format!(
        "[{}, {}]",
        repo(&[
            ("Rust", 100, Some("#dea584")),
            ("Python", 50, Some("#3572A5"))
        ]),
        repo(&[
            ("Python", 200, Some("#3572A5")),
            ("C++", 10, Some("#f34b7d"))
        ]),
    );
    let stats = calculate_language_stats(&user_from_json(&repos));
    let names: Vec<&str> = stats.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Python", "Rust", "C++"]);
}

#[test]
fn language_stats_percentages_sum_to_100() {
    let repos = format!(
        "[{}]",
        repo(&[("Rust", 1, None), ("Python", 2, None), ("C++", 7, None)])
    );
    let stats = calculate_language_stats(&user_from_json(&repos));
    let total: f64 = stats.iter().map(|s| s.percentage).sum();
    assert!((total - 100.0).abs() < 1e-9, "total was {total}");
}

#[test]
fn language_stats_missing_color_uses_fallback() {
    let repos = format!("[{}]", repo(&[("Obscure", 10, None)]));
    let stats = calculate_language_stats(&user_from_json(&repos));
    assert_eq!(stats[0].color, "#858585");
}

#[test]
fn language_stats_no_repos_is_empty() {
    assert!(calculate_language_stats(&user_from_json("[]")).is_empty());
}
