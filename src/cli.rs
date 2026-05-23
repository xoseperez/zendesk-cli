//! Command-line surface (clap derive).
//!
//! `zendesk-cli [--config <path>] [--format json|table] <command>`
//!
//! Note there is intentionally no `config`/`show-config` subcommand — nothing
//! echoes the resolved credentials (RQ-007).

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};

#[derive(Parser, Debug)]
#[command(
    name = "zendesk-cli",
    version,
    about = "Read-only Zendesk CLI for AI agents"
)]
pub struct Cli {
    /// Override the config file location (default: XDG config dir).
    #[arg(long, global = true)]
    pub config: Option<PathBuf>,

    /// Output format.
    #[arg(long, value_enum, global = true, default_value_t = OutputFormat::Json)]
    pub format: OutputFormat,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Read tickets.
    Tickets {
        #[command(subcommand)]
        action: TicketsAction,
    },
    /// Unified Zendesk search.
    Search {
        /// Search query (e.g. `"type:ticket status:open"`).
        query: String,
        #[command(flatten)]
        page: PageArgs,
    },
}

#[derive(Subcommand, Debug)]
pub enum TicketsAction {
    /// List tickets (one page; advance with --cursor).
    List {
        #[command(flatten)]
        page: PageArgs,
    },
    /// Fetch a single ticket by id.
    Get { id: u64 },
    /// Read a ticket's comments (one page; advance with --cursor).
    Comments {
        id: u64,
        #[command(flatten)]
        page: PageArgs,
    },
}

/// Pagination flags shared by the paginated commands.
///
/// `--cursor` is the opaque token copied from a prior response's
/// `pagination.next`. Its internal meaning differs per endpoint (cursor for CBP
/// endpoints, page number for search) but the agent treats it as opaque.
#[derive(Args, Debug, Default)]
pub struct PageArgs {
    /// Page size (clamped to Zendesk's max of 100).
    #[arg(long)]
    pub per_page: Option<u32>,

    /// Opaque continuation token from a prior response's `pagination.next`.
    #[arg(long)]
    pub cursor: Option<String>,
}

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputFormat {
    Json,
    Table,
}
