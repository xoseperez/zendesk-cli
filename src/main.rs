//! Thin binary entry point: run the CLI, map any error to a sanitized stderr
//! line and a nonzero exit code. `ZendeskError`'s `Display` carries no token or
//! request material, so this is safe (RQ-006).

fn main() {
    if let Err(err) = zendesk::run() {
        eprintln!("error: {err}");
        std::process::exit(1);
    }
}
