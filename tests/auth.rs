//! RQ-001: the CLI authenticates with `Authorization: Basic
//! base64("{email}/token:{token}")` built from the config.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use httpmock::prelude::*;
use zendesk::cli::PageArgs;
use zendesk::client::ZendeskClient;
use zendesk::commands::tickets;
use zendesk::config::{Config, Redacted};

#[test]
fn sends_expected_basic_auth_header() {
    let email = "agent@example.com";
    let token = "API-TOKEN-123";
    let expected = format!(
        "Basic {}",
        STANDARD.encode(format!("{email}/token:{token}"))
    );

    let server = MockServer::start();
    // The mock only matches when the exact Authorization header is present, so
    // a hit proves the header value.
    let mock = server.mock(|when, then| {
        when.method(GET)
            .path("/api/v2/tickets.json")
            .header("authorization", &expected);
        then.status(200)
            .header("content-type", "application/json")
            .body(r#"{"tickets":[],"meta":{"has_more":false}}"#);
    });

    let config = Config {
        subdomain: "acme".to_string(),
        email: email.to_string(),
        token: Redacted::new(token),
    };
    let client = ZendeskClient::new_with_base(server.base_url(), &config);

    tickets::list(&client, &PageArgs::default()).unwrap();

    mock.assert();
}
