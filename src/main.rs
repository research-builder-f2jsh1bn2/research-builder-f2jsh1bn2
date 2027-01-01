// Copyright (c) 2026 Kuan Wei (Greg) Soh. All rights reserved.

use dotenvy::dotenv;
use reqwest::blocking::Client;
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::env;
use std::fs;

const SVG_TEMPLATE: &str = include_str!("../assets/stats.template.svg");
const SVG_OUTPUT: &str = "assets/stats.svg";

#[derive(Deserialize, Debug)]
struct GraphQLResponse {
    data: Option<UserData>,
}

#[derive(Deserialize, Debug)]
struct UserData {
    user: User,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
struct User {
    name: Option<String>,
    contributions_collection: ContributionsCollection,
    repositories: RepositoryConnection,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
struct ContributionsCollection {
    total_commit_contributions: u32,
    total_pull_request_contributions: u32,
    total_issue_contributions: u32,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
struct RepositoryConnection {
    total_count: u32,
    nodes: Vec<Repository>,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
struct LanguageCollection {
    edges: Vec<LanguageEdge>,
}

#[derive(Deserialize, Debug)]
struct LanguageEdge {
    size: u64,
    node: Language,
}

#[derive(Deserialize, Debug)]
struct Language {
    name: String,
    color: Option<String>,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
struct Repository {
    stargazer_count: u32,
    languages: LanguageCollection,
}

#[derive(Deserialize, Debug)]
struct CommitSearchResponse {
    items: Vec<CommitItem>,
}

#[derive(Deserialize, Debug)]
struct CommitItem {
    commit: CommitDetail,
    repository: RepoRef,
}

#[derive(Deserialize, Debug)]
struct CommitDetail {
    message: String,
}

#[derive(Deserialize, Debug)]
struct RepoRef {
    name: String,
}
#[derive(Debug)]
struct LanguageStat {
    name: String,
    bytes: u64,
    percentage: f64,
    color: String,
}

const MAX_COMMIT_CHARS: usize = 42;

// First line of a commit message, shortened to fit the stats card
fn commit_headline(message: &str) -> String {
    let line = message.lines().next().unwrap_or("").trim();
    if line.chars().count() > MAX_COMMIT_CHARS {
        let short: String = line.chars().take(MAX_COMMIT_CHARS - 1).collect();
        format!("{}…", short.trim_end())
    } else {
        line.to_string()
    }
}

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

const LANGUAGE_SLOTS: usize = 6;
const COMMIT_SLOTS: usize = 3;
const DONUT_RADIUS: f64 = 70.0;

// One donut arc per language, laid end to end around the circle
fn donut_segments(stats: &[LanguageStat]) -> String {
    let circumference = 2.0 * std::f64::consts::PI * DONUT_RADIUS;
    let mut offset = 0.0;
    let mut segments = String::new();
    for lang in stats {
        let length = lang.percentage / 100.0 * circumference;
        segments.push_str(&format!(
            "<circle cx=\"130\" cy=\"160\" r=\"{DONUT_RADIUS}\" stroke=\"{}\" stroke-dasharray=\"{length:.2} {:.2}\" stroke-dashoffset=\"{:.2}\"/>",
            xml_escape(&lang.color),
            circumference - length,
            -offset
        ));
        offset += length;
    }
    segments
}

// Calculate language statistics
fn calculate_language_stats(user: &User) -> Vec<LanguageStat> {
    let mut totals: HashMap<String, (u64, String)> = HashMap::new();
    let mut grand_total_bytes: u64 = 0;

    for repo in &user.repositories.nodes {
        for edge in &repo.languages.edges {
            let color = edge
                .node
                .color
                .clone()
                .unwrap_or_else(|| "#858585".to_string());
            let entry = totals.entry(edge.node.name.clone()).or_insert((0, color));
            entry.0 += edge.size;
            grand_total_bytes += edge.size;
        }
    }

    let mut stats: Vec<LanguageStat> = totals
        .into_iter()
        .map(|(name, (bytes, color))| {
            let percentage = if grand_total_bytes > 0 {
                (bytes as f64 / grand_total_bytes as f64) * 100.0
            } else {
                0.0
            };
            LanguageStat {
                name,
                bytes,
                percentage,
                color,
            }
        })
        .collect();

    // Sort descending by byte count
    stats.sort_by_key(|a| std::cmp::Reverse(a.bytes));
    stats
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Load variables from .env (ignores error if running in GitHub Actions)
    let _ = dotenv();

    // Accept CUSTOM_TOKEN too, matching the secret name used in the workflow
    let token = env::var("GITHUB_TOKEN")
        .or_else(|_| env::var("CUSTOM_TOKEN"))
        .expect("Set GITHUB_TOKEN (or CUSTOM_TOKEN) in .env to a GitHub personal access token");
    // GITHUB_REPOSITORY_OWNER is set automatically in GitHub Actions
    let username = env::var("GITHUB_USERNAME")
        .or_else(|_| env::var("GITHUB_REPOSITORY_OWNER"))
        .expect("Set GITHUB_USERNAME in .env to your GitHub username");
    let username = username.as_str();

    let query = json!({
        "query": "
            query($login: String!) {
                user(login: $login) {
                    name
                    contributionsCollection {
                        totalCommitContributions
                        totalPullRequestContributions
                        totalIssueContributions
                    }
                    repositories(first: 100, ownerAffiliations: OWNER, isFork: false, privacy: PUBLIC) {
                        totalCount
                        nodes {
                            stargazerCount
                            languages(first: 10, orderBy: {field: SIZE, direction: DESC}) {
                                edges {
                                    size
                                    node {
                                        name
                                        color
                                    }
                                }
                            }
                        }
                    }
                }
            }
        ",
        "variables": { "login": username }
    });

    let client = Client::new();
    let res: GraphQLResponse = client
        .post("https://api.github.com/graphql")
        .header("User-Agent", "rust-github-stats")
        .bearer_auth(&token)
        .json(&query)
        .send()?
        .json()?;

    let Some(data) = res.data else {
        return Err("Failed to fetch user data. Check your token and username.".into());
    };
    let user = data.user;
    let language_stats = calculate_language_stats(&user);
    let language_count = language_stats.len().to_string();
    let top_languages = &language_stats[..language_stats.len().min(LANGUAGE_SLOTS)];
    let mut languages = Vec::new();
    let mut languages_percentage = Vec::new();
    let mut colors = Vec::new();
    for lang in top_languages {
        languages.push(xml_escape(&lang.name));
        languages_percentage.push(format!("{:.1}%", lang.percentage));
        colors.push(xml_escape(&lang.color));
    }
    // Fewer languages than slots: leave the unused slots blank
    languages.resize(LANGUAGE_SLOTS, String::new());
    languages_percentage.resize(LANGUAGE_SLOTS, String::new());
    colors.resize(LANGUAGE_SLOTS, "transparent".to_string());

    let total_stars: u32 = user
        .repositories
        .nodes
        .iter()
        .map(|repo| repo.stargazer_count)
        .sum();
    let stats = user.contributions_collection;
    let contributions = stats.total_commit_contributions
        + stats.total_pull_request_contributions
        + stats.total_issue_contributions;

    println!(
        "User: {:?}",
        user.name.unwrap_or_else(|| username.to_string())
    );
    println!("Repositories: {}", user.repositories.total_count);
    println!("Total Stars: {total_stars}");
    println!("Contributions: {contributions}");

    // GraphQL has no "latest commits across repos" field, so use REST commit search
    let commits: CommitSearchResponse = client
        .get("https://api.github.com/search/commits")
        .query(&[
            ("q", format!("author:{username}").as_str()),
            ("sort", "author-date"),
            ("order", "desc"),
            ("per_page", COMMIT_SLOTS.to_string().as_str()),
        ])
        .header("User-Agent", "rust-github-stats")
        .header("Accept", "application/vnd.github+json")
        .bearer_auth(&token)
        .send()?
        .error_for_status()?
        .json()?;

    println!("Recent commits:");
    let mut commit_lines = Vec::new();
    for item in &commits.items {
        let headline = commit_headline(&item.commit.message);
        println!("- {}: {headline}", item.repository.name);
        commit_lines.push(xml_escape(&headline));
    }
    commit_lines.resize(COMMIT_SLOTS, String::new());

    let mut replacements = vec![
        (
            "repositories".to_string(),
            user.repositories.total_count.to_string(),
        ),
        ("stars".to_string(), total_stars.to_string()),
        ("contributions".to_string(), contributions.to_string()),
        ("language_count".to_string(), language_count),
        ("donut_segments".to_string(), donut_segments(top_languages)),
    ];
    for (i, line) in commit_lines.into_iter().enumerate() {
        replacements.push((format!("commit_{}", i + 1), line));
    }
    for (i, pct) in languages_percentage.into_iter().enumerate() {
        replacements.push((format!("language_{}_percentage", i + 1), pct));
    }
    for (i, name) in languages.into_iter().enumerate() {
        replacements.push((format!("language_{}", i + 1), name));
    }
    for (i, color) in colors.into_iter().enumerate() {
        replacements.push((format!("color_{}", i + 1), color));
    }

    let svg = replacements
        .iter()
        .fold(SVG_TEMPLATE.to_string(), |svg, (key, value)| {
            svg.replace(&format!("{{{{{key}}}}}"), value)
        });
    fs::write(SVG_OUTPUT, svg)?;
    println!("Wrote {SVG_OUTPUT}");

    Ok(())
}

#[cfg(test)]
mod tests;
