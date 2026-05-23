//! RQ-006 / RQ-007: the API token (and the encoded auth header) never appears
//! in stdout or stderr — across a successful command, an HTTP error, and a
//! connection error. Subdomain/email are non-secret and may appear in `data`.
//!
//! This is a black-box test: it runs the real built binary as a subprocess and
//! captures its output, so it exercises the actual error-formatting paths.

use std::io::Write;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use httpmock::prelude::*;

const TOKEN: &str = "SUPERSECRETTOKEN123";
const SUBDOMAIN: &str = "acme";
const EMAIL: &str = "agent@example.com";

fn write_config() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "zendesk-redaction-{}-{nanos}.toml",
        std::process::id()
    ));
    let mut f = std::fs::File::create(&path).unwrap();
    write!(
        f,
        "subdomain = \"{SUBDOMAIN}\"\nemail = \"{EMAIL}\"\ntoken = \"{TOKEN}\"\n"
    )
    .unwrap();
    path
}

fn run(base_url: &str, config: &Path) -> (String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_zendesk-cli"))
        .args(["tickets", "list", "--config"])
        .arg(config)
        .env("ZENDESK_BASE_URL", base_url)
        .output()
        .expect("failed to run binary");
    (
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn assert_no_secret(stdout: &str, stderr: &str) {
    let auth = format!(
        "Basic {}",
        STANDARD.encode(format!("{EMAIL}/token:{TOKEN}"))
    );
    let encoded = STANDARD.encode(format!("{EMAIL}/token:{TOKEN}"));
    for (name, stream) in [("stdout", stdout), ("stderr", stderr)] {
        assert!(
            !stream.contains(TOKEN),
            "raw token leaked into {name}: {stream}"
        );
        assert!(
            !stream.contains(&auth),
            "auth header leaked into {name}: {stream}"
        );
        assert!(
            !stream.contains(&encoded),
            "encoded creds leaked into {name}: {stream}"
        );
    }
}

#[test]
fn token_absent_on_successful_command() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(GET).path("/api/v2/tickets.json");
        // Body deliberately carries subdomain-bearing url fields (non-secret).
        then.status(200).header("content-type", "application/json").body(
            r#"{"tickets":[{"id":1,"url":"https://acme.zendesk.com/api/v2/tickets/1.json","via":{"source":{"from":{"address":"agent@example.com"}}}}],"meta":{"has_more":false}}"#,
        );
    });

    let config = write_config();
    let (stdout, stderr) = run(&server.base_url(), &config);

    assert_no_secret(&stdout, &stderr);
    // Non-secret operational data is allowed (and expected) in the output.
    assert!(stdout.contains(SUBDOMAIN));
    let _ = std::fs::remove_file(config);
}

#[test]
fn token_absent_on_http_error() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(GET).path("/api/v2/tickets.json");
        then.status(500)
            .header("content-type", "application/json")
            .body(r#"{"error":"InternalServerError"}"#);
    });

    let config = write_config();
    let (stdout, stderr) = run(&server.base_url(), &config);

    assert_no_secret(&stdout, &stderr);
    assert!(
        stderr.contains("500"),
        "expected sanitized HTTP 500 message, got: {stderr}"
    );
    let _ = std::fs::remove_file(config);
}

#[test]
fn token_absent_on_connection_error() {
    // Bind then drop to obtain a port that is (almost certainly) closed.
    let port = {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let base = format!("http://127.0.0.1:{port}");

    let config = write_config();
    let (stdout, stderr) = run(&base, &config);

    assert_no_secret(&stdout, &stderr);
    let _ = std::fs::remove_file(config);
}
