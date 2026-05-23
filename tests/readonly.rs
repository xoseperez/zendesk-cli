//! RQ-003: every request the CLI issues is a GET.
//!
//! This is the belt-and-suspenders complement to the structural guarantee
//! (`ZendeskClient` has no non-GET method). Each command is driven against a
//! mock that *only* matches `GET`; the assertion that every mock was hit proves
//! no command silently issued another verb.

use httpmock::prelude::*;
use zendesk::cli::PageArgs;
use zendesk::client::ZendeskClient;
use zendesk::commands::{search, tickets};
use zendesk::config::{Config, Redacted};

fn test_config() -> Config {
    Config {
        subdomain: "acme".to_string(),
        email: "agent@example.com".to_string(),
        token: Redacted::new("SECRET-TOKEN"),
    }
}

fn page() -> PageArgs {
    PageArgs::default()
}

#[test]
fn every_command_issues_only_get() {
    let server = MockServer::start();
    let client = ZendeskClient::new_with_base(server.base_url(), &test_config());

    let body = r#"{"tickets":[],"comments":[],"results":[],"ticket":{},"count":0,"meta":{"has_more":false}}"#;

    // One GET-only mock per endpoint. If any command issued a non-GET request,
    // the corresponding mock would not be hit and `assert()` would fail.
    let endpoints = [
        "/api/v2/tickets.json",
        "/api/v2/tickets/7.json",
        "/api/v2/tickets/7/comments.json",
        "/api/v2/search.json",
    ];
    let mocks: Vec<_> = endpoints
        .iter()
        .map(|path| {
            server.mock(|when, then| {
                when.method(GET).path(*path);
                then.status(200)
                    .header("content-type", "application/json")
                    .body(body);
            })
        })
        .collect();

    tickets::list(&client, &page()).unwrap();
    tickets::get(&client, 7).unwrap();
    tickets::comments(&client, 7, &page()).unwrap();
    search::search(&client, "hello", &page()).unwrap();

    for mock in &mocks {
        mock.assert();
    }
}
