// Gallonbook sync server
// Copyright (C) 2026 Joel Stain Lobo
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License as published by the
// Free Software Foundation, either version 3 of the License, or (at your
// option) any later version. See LICENSE in this directory.

//! `gallonbook-sync`: self-hosted relay that lets several Gallonbook devices
//! (the office desktop, a cellar tablet) share one book.

mod app;

use anyhow::{Context, Result};
use app::{AppState, Db};
use clap::{Parser, Subcommand};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

fn version() -> &'static str {
    Box::leak(
        format!(
            "{} (build {}, {}, {})",
            env!("CARGO_PKG_VERSION"),
            env!("GALLONBOOK_BUILD_NUMBER"),
            env!("GALLONBOOK_GIT_SHA"),
            env!("GALLONBOOK_BUILD_DATE")
        )
        .into_boxed_str(),
    )
}

#[derive(Parser)]
#[command(name = "gallonbook-sync", version = version(), about = "Self-hosted sync server for Gallonbook")]
struct Cli {
    /// SQLite database file.
    #[arg(
        long,
        global = true,
        env = "GALLONBOOK_SYNC_DB",
        default_value = "gallonbook-sync.db"
    )]
    db: PathBuf,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run the server.
    Serve {
        #[arg(long, env = "GALLONBOOK_SYNC_LISTEN", default_value = "127.0.0.1:8787")]
        listen: SocketAddr,
        /// Ensure these tokens exist at startup, as `book:token[,book:token]`
        /// (handy for containers). Prefer `token create` for long-lived setups.
        #[arg(long, env = "GALLONBOOK_SYNC_BOOTSTRAP", hide_env_values = true)]
        bootstrap: Option<String>,
    },
    /// Manage access tokens.
    Token {
        #[command(subcommand)]
        command: TokenCommand,
    },
    /// Show books and event counts.
    Stats,
}

#[derive(Subcommand)]
enum TokenCommand {
    /// Create a token for a book and print it once.
    Create {
        #[arg(long)]
        book: String,
        #[arg(long, default_value = "")]
        label: String,
    },
    List,
    Revoke {
        id: String,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Serve { listen, bootstrap } => {
            tracing_subscriber::fmt()
                .with_env_filter(
                    tracing_subscriber::EnvFilter::try_from_default_env()
                        .unwrap_or_else(|_| "info,tower_http=info".into()),
                )
                .init();
            let db = Db::open(&cli.db).with_context(|| format!("opening {}", cli.db.display()))?;
            if let Some(spec) = bootstrap {
                for (i, pair) in spec.split(',').filter(|s| !s.trim().is_empty()).enumerate() {
                    let (book, token) = pair
                        .trim()
                        .split_once(':')
                        .context("GALLONBOOK_SYNC_BOOTSTRAP entries look like book:token")?;
                    db.insert_token(&format!("bootstrap-{i}"), book, "bootstrap", token)?;
                }
            }
            let state = AppState {
                db: Arc::new(Mutex::new(db)),
                version: env!("CARGO_PKG_VERSION").into(),
                build: env!("GALLONBOOK_BUILD_NUMBER").into(),
            };
            let rt = tokio::runtime::Runtime::new()?;
            rt.block_on(async move {
                let listener = tokio::net::TcpListener::bind(listen).await?;
                tracing::info!("gallonbook-sync {} listening on {listen}", version());
                axum::serve(listener, app::router(state))
                    .with_graceful_shutdown(async {
                        let ctrl_c = tokio::signal::ctrl_c();
                        #[cfg(unix)]
                        {
                            let mut term = tokio::signal::unix::signal(
                                tokio::signal::unix::SignalKind::terminate(),
                            )
                            .expect("signal handler");
                            tokio::select! {
                                _ = ctrl_c => {},
                                _ = term.recv() => {},
                            }
                        }
                        #[cfg(not(unix))]
                        {
                            let _ = ctrl_c.await;
                        }
                    })
                    .await?;
                anyhow::Ok(())
            })?;
        }
        Command::Token { command } => {
            let db = Db::open(&cli.db)?;
            match command {
                TokenCommand::Create { book, label } => {
                    let (id, token) = db.create_token(&book, &label)?;
                    println!("token id: {id}");
                    println!("book:     {book}");
                    println!("token:    {token}");
                    eprintln!("Store the token now; only its hash is kept.");
                }
                TokenCommand::List => {
                    for t in db.list_tokens()? {
                        println!(
                            "{}  {:<24} {:<20} created {}  last used {}{}",
                            t.id,
                            t.book,
                            t.label,
                            t.created_at,
                            t.last_used.unwrap_or_else(|| "never".into()),
                            if t.revoked { "  REVOKED" } else { "" }
                        );
                    }
                }
                TokenCommand::Revoke { id } => {
                    if db.revoke_token(&id)? {
                        println!("revoked {id}");
                    } else {
                        anyhow::bail!("no token {id}");
                    }
                }
            }
        }
        Command::Stats => {
            let db = Db::open(&cli.db)?;
            for (book, count, head) in db.stats()? {
                println!("{book:<24} {count:>8} events  head {head}");
            }
        }
    }
    Ok(())
}
