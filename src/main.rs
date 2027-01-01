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

const MAX_COMMIT_CHARS: usize = 45;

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

//Calculate language statistics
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
                    commitComments {
                        totalCount
                    }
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
    let language_map: Vec<LanguageStat> = calculate_language_stats(&user);
    let language_count = language_map.len().to_string();
    let mut languages = Vec::new();
    let mut languages_percentage = Vec::new();
    let mut color = Vec::new();
    for lang in language_map.iter().take(4) {
        languages.push(xml_escape(&lang.name));
        languages_percentage.push(format!("{:.1}%", lang.percentage));
        color.push(lang.color.clone());
    }
    // Fewer than 6 languages: leave the unused slots blank
    languages.resize(6, String::new());
    languages_percentage.resize(6, String::new());
    color.resize(6, "transparent".to_string());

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
            ("per_page", "3"),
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
    commit_lines.resize(3, String::new());

    let svg = SVG_TEMPLATE
        .replace(
            "{{repositories}}",
            &user.repositories.total_count.to_string(),
        )
        .replace("{{stars}}", &total_stars.to_string())
        .replace("{{contributions}}", &contributions.to_string())
        .replace("{{commit_1}}", &commit_lines[0])
        .replace("{{commit_2}}", &commit_lines[1])
        .replace("{{commit_3}}", &commit_lines[2])
        .replace("{{language_count}}", &language_count)
        .replace("{{color_1}}", &color[0])
        .replace("{{color_2}}", &color[1])
        .replace("{{color_3}}", &color[2])
        .replace("{{color_4}}", &color[3])
        .replace("{{color_5}}", &color[4])
        .replace("{{color_6}}", &color[5])
        .replace("{{language_1}}", &languages[0])
        .replace("{{language_2}}", &languages[1])
        .replace("{{language_3}}", &languages[2])
        .replace("{{language_4}}", &languages[3])
        .replace("{{language_5}}", &languages[4])
        .replace("{{language_6}}", &languages[5])
        .replace("{{language_1_percentage}}", &languages_percentage[0])
        .replace("{{language_2_percentage}}", &languages_percentage[1])
        .replace("{{language_3_percentage}}", &languages_percentage[2])
        .replace("{{language_4_percentage}}", &languages_percentage[3])
        .replace("{{language_5_percentage}}", &languages_percentage[4])
        .replace("{{language_6_percentage}}", &languages_percentage[5]);
    fs::write(SVG_OUTPUT, svg)?;
    println!("Wrote {SVG_OUTPUT}");

    Ok(())
}

#[cfg(test)]
mod tests;
