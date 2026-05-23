//! zendesk-cli — a lean, read-only Zendesk CLI for AI agents.
//!
//! Read-only is enforced *structurally*: [`client::ZendeskClient`] exposes only
//! `get()`, so a mutating call cannot be written. Only the API token is secret
//! (see [`config::Redacted`]); errors are sanitized in [`error`].

pub mod cli;
pub mod client;
pub mod commands;
pub mod config;
pub mod error;
pub mod output;
pub mod pagination;

use clap::Parser;

use crate::cli::{Cli, Commands, TicketsAction};
use crate::client::ZendeskClient;
use crate::config::Config;
use crate::error::ZendeskError;
use crate::output::Envelope;

/// Parse arguments, load config, dispatch, and print the rendered envelope.
pub fn run() -> Result<(), ZendeskError> {
    let cli = Cli::parse();
    let config_path = cli.config.clone().unwrap_or_else(Config::default_path);
    let config = Config::load(&config_path)?;
    let client = ZendeskClient::new(&config);

    let envelope = dispatch(&client, &cli.command)?;
    println!("{}", output::render(&envelope, cli.format));
    Ok(())
}

fn dispatch(client: &ZendeskClient, command: &Commands) -> Result<Envelope, ZendeskError> {
    match command {
        Commands::Tickets { action } => match action {
            TicketsAction::List { page } => commands::tickets::list(client, page),
            TicketsAction::Get { id } => commands::tickets::get(client, *id),
            TicketsAction::Comments { id, page } => commands::tickets::comments(client, *id, page),
        },
        Commands::Search { query, page } => commands::search::search(client, query, page),
    }
}
