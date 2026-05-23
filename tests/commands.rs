//! RQ-002 / RQ-005: each subcommand works against mocked responses, returns the
//! `{data, pagination, meta}` envelope with raw `data` preserved, exposes opaque
//! (never-URL) pagination tokens, and renders a table under `--format table`.

use httpmock::prelude::*;
use zendesk::cli::{OutputFormat, PageArgs};
use zendesk::client::ZendeskClient;
use zendesk::commands::{search, tickets};
use zendesk::config::{Config, Redacted};
use zendesk::output;

fn client(server: &MockServer) -> ZendeskClient {
    let config = Config {
        subdomain: "acme".to_string(),
        email: "agent@example.com".to_string(),
        token: Redacted::new("SECRET"),
    };
    ZendeskClient::new_with_base(server.base_url(), &config)
}

#[test]
fn tickets_list_builds_envelope_with_opaque_cursor() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(GET).path("/api/v2/tickets.json");
        then.status(200).header("content-type", "application/json").body(
            r#"{
                "tickets":[{"id":1,"subject":"Help","status":"open","requester_id":42,"updated_at":"2026-01-01T00:00:00Z"}],
                "count":1,
                "meta":{"has_more":true,"after_cursor":"CURSOR_ABC","before_cursor":"CURSOR_XYZ"},
                "links":{"next":"https://acme.zendesk.com/api/v2/tickets.json?page[after]=CURSOR_ABC"}
            }"#,
        );
    });

    let env = tickets::list(&client(&server), &PageArgs::default()).unwrap();

    // data preserved unmodified (array of raw tickets).
    assert_eq!(env.data[0]["subject"], "Help");
    // pagination token is the opaque cursor, never the links.next URL.
    assert_eq!(env.pagination.next.as_deref(), Some("CURSOR_ABC"));
    assert_eq!(env.pagination.prev.as_deref(), Some("CURSOR_XYZ"));
    assert!(!env.pagination.next.unwrap().contains("http"));
    assert_eq!(env.meta["count"], 1);
}

#[test]
fn tickets_get_single_resource_no_pagination() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(GET).path("/api/v2/tickets/99.json");
        then.status(200)
            .header("content-type", "application/json")
            .body(r#"{"ticket":{"id":99,"subject":"One"}}"#);
    });

    let env = tickets::get(&client(&server), 99).unwrap();
    assert_eq!(env.data["id"], 99);
    assert_eq!(env.pagination.next, None);
    assert_eq!(env.pagination.prev, None);
}

#[test]
fn tickets_comments_envelope() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(GET).path("/api/v2/tickets/5/comments.json");
        then.status(200).header("content-type", "application/json").body(
            r#"{"comments":[{"id":11,"author_id":3,"public":true,"created_at":"2026-01-02T00:00:00Z","body":"hi"}],"count":1,"meta":{"has_more":false}}"#,
        );
    });

    let env = tickets::comments(&client(&server), 5, &PageArgs::default()).unwrap();
    assert_eq!(env.data[0]["id"], 11);
    assert_eq!(env.pagination.next, None);
}

#[test]
fn search_uses_offset_pagination_with_page_number_token() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(GET).path("/api/v2/search.json");
        then.status(200)
            .header("content-type", "application/json")
            .body(
                r#"{
                "results":[{"id":1,"type":"ticket"}],
                "count":1234,
                "next_page":"https://acme.zendesk.com/api/v2/search.json?query=x&page=2",
                "previous_page":null
            }"#,
            );
    });

    let env = search::search(&client(&server), "x", &PageArgs::default()).unwrap();
    assert_eq!(env.data[0]["type"], "ticket");
    // Opaque token is the page number, not the URL.
    assert_eq!(env.pagination.next.as_deref(), Some("2"));
    assert!(!env.pagination.next.unwrap().contains("http"));
    assert_eq!(env.meta["count"], 1234);
    assert_eq!(env.meta["result_ceiling"], 1000);
}

#[test]
fn per_page_is_clamped_to_100() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(GET)
            .path("/api/v2/tickets.json")
            .query_param("page[size]", "100");
        then.status(200)
            .header("content-type", "application/json")
            .body(r#"{"tickets":[],"meta":{"has_more":false}}"#);
    });

    let page = PageArgs {
        per_page: Some(5000),
        cursor: None,
    };
    let env = tickets::list(&client(&server), &page).unwrap();
    mock.assert();
    assert_eq!(env.pagination.per_page, Some(100));
}

#[test]
fn table_format_renders_columns() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(GET).path("/api/v2/tickets.json");
        then.status(200).header("content-type", "application/json").body(
            r#"{"tickets":[{"id":1,"subject":"Help","status":"open"}],"meta":{"has_more":false}}"#,
        );
    });

    let env = tickets::list(&client(&server), &PageArgs::default()).unwrap();
    let table = output::render(&env, OutputFormat::Table);
    assert!(table.contains("id"));
    assert!(table.contains("subject"));
    assert!(table.contains("Help"));

    // JSON form is the stable envelope.
    let json = output::render(&env, OutputFormat::Json);
    assert!(json.contains("\"data\""));
    assert!(json.contains("\"pagination\""));
    assert!(json.contains("\"meta\""));
}
