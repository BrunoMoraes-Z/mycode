//! The isolated build's MCP failure toast setting and subscription usage displays.

use crate::support::{self, DIRECTORY, Fake, list};

use std::sync::Arc;
use std::time::Duration;

use opencode_tui::Deps;
use serde_json::{Value, json};

fn mount(
    config: Value,
    reply: impl Fn(&support::Seen) -> Option<support::Reply> + Send + Sync + 'static,
) -> support::Harness {
    let fake = Fake::new(move |seen| reply(seen).unwrap_or_else(|| support::base(seen, DIRECTORY)));
    let deps = Deps { config: support::config(support::decode(&config.to_string())), ..support::deps(Arc::new(fake)) };
    support::mount(170, 30, deps)
}

fn failed_server(config: Value) -> support::Harness {
    let h = mount(config, |seen| {
        (seen.method == "GET" && seen.path == "/api/mcp").then(|| {
            let servers = json!([{ "name": "linear", "status": { "status": "failed", "error": "spawn ENOENT" } }]);
            (200, list(DIRECTORY, servers))
        })
    });
    h.wait_for("linear");
    h
}

#[test]
fn a_failed_mcp_server_shows_no_toast_by_default() {
    let h = failed_server(json!({ "animations": false }));
    h.app.wait_until(Duration::from_millis(200), || false);
    let screen = h.app.text();
    assert!(!screen.contains("MCP server failed"), "{screen}");
}

#[test]
fn a_failed_mcp_server_toasts_with_the_setting_on() {
    let h = failed_server(json!({ "animations": false, "mcp_failure_toast": true }));
    let screen = h.wait_for("MCP server failed: linear");
    assert!(screen.contains("Run /mcps to view details."), "{screen}");
    assert!(screen.contains("Open MCP servers"), "{screen}");
}

#[test]
fn an_mcp_server_that_needs_auth_toasts_with_the_setting_off() {
    let h = mount(json!({ "animations": false }), |seen| {
        (seen.method == "GET" && seen.path == "/api/mcp").then(|| {
            let servers =
                json!([{ "name": "sentry", "status": { "status": "needs_auth", "error": "Authentication" } }]);
            (200, list(DIRECTORY, servers))
        })
    });
    h.wait_for("MCP server needs authentication");
}

fn limits() -> Value {
    json!({
        "budgets": [],
        "subscriptions": [
            {
                "providerID": "github-copilot", "name": "GitHub Copilot", "plan": "individual",
                "meters": [{
                    "id": "premium_interactions", "label": "AI credits", "percent": 3.2, "limited": false,
                    "used": 795.7, "total": 25000, "unit": "AI credits", "overage": true,
                }],
            },
            {
                "providerID": "openai", "name": "ChatGPT Plus", "plan": "plus",
                "meters": [
                    { "id": "primary", "label": "5h", "percent": 3, "limited": false, "overage": false },
                    { "id": "secondary", "label": "Week", "percent": 17, "limited": false, "overage": false },
                ],
            },
        ],
    })
}

/// A session on `provider`'s model, whose server answers the limits above.
fn subscribed(provider: &'static str, config: Value) -> support::Harness {
    let session = support::merge(
        support::session("ses_a", "Fix the parser"),
        json!({ "agent": "build", "model": { "providerID": provider, "id": "m" } }),
    );
    mount(config, move |seen| match (seen.method.as_str(), seen.path.as_str()) {
        ("GET", "/api/session") => Some((200, json!({ "data": [session.clone()], "cursor": {} }))),
        ("GET", "/api/session/ses_a") => Some((200, json!({ "data": session.clone() }))),
        ("GET", "/api/model") => Some((
            200,
            list(
                DIRECTORY,
                json!([
                    support::model("github-copilot", "m", "Copilot M"),
                    support::model("openai", "m", "OpenAI M"),
                    support::model("p", "m", "Model M"),
                ]),
            ),
        )),
        ("GET", "/api/experimental/usage/limits") => Some((200, list(DIRECTORY, limits()))),
        _ => None,
    })
}

#[test]
fn a_copilot_model_shows_its_credits_in_the_sidebar_and_the_footer() {
    let h = subscribed("github-copilot", json!({ "animations": false }));
    let screen = h.wait_for("GitHub Copilot AI credits 3%");
    assert!(screen.contains("AI credits: 3% used · 796 / 25,000 AI"), "{screen}");
}

#[test]
fn an_openai_model_shows_its_windows_in_the_footer() {
    let h = subscribed("openai", json!({ "animations": false }));
    let screen = h.wait_for("ChatGPT Plus 5h 3% · Week 17%");
    assert!(screen.contains("Week: 17% used"), "{screen}");
}

#[test]
fn the_footer_setting_hides_only_the_footer() {
    let config = json!({ "animations": false, "subscription_usage": { "openai": { "footer": false } } });
    let h = subscribed("openai", config);
    let screen = h.wait_for("Week: 17% used");
    assert!(!screen.contains("ChatGPT Plus 5h"), "{screen}");
}

#[test]
fn another_providers_model_shows_no_subscription() {
    let h = subscribed("p", json!({ "animations": false }));
    h.wait_for("Fix the parser");
    h.app.wait_until(Duration::from_millis(200), || false);
    let screen = h.app.text();
    assert!(!screen.contains("GitHub Copilot") && !screen.contains("ChatGPT"), "{screen}");
}
