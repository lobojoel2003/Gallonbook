//! `gallonbook` — command-line companion to the desktop app.

mod serve;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand, ValueEnum};
use gallonbook_core::model::{Address, Frequency, Winery};
use gallonbook_core::report::Period;
use gallonbook_core::{Book, api, build_info, demo, pdf, sync};
use std::io::{BufRead, Write};
use std::path::PathBuf;

/// The same identifier the desktop app uses, so both open the same book.
pub const APP_ID: &str = "io.github.lobojoel2003.gallonbook";

#[derive(Parser)]
#[command(
    name = "gallonbook",
    version = build_info_version(),
    about = "Cellar log and TTB Form 5120.17 worksheet for small wineries",
    long_about = None
)]
struct Cli {
    /// Book file. Defaults to the desktop app's book.
    #[arg(long, short, global = true, env = "GALLONBOOK_BOOK")]
    book: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

fn build_info_version() -> &'static str {
    Box::leak(build_info::long_version().into_boxed_str())
}

#[derive(Clone, Copy, ValueEnum)]
enum FrequencyArg {
    Annual,
    Quarterly,
    Monthly,
}

impl From<FrequencyArg> for Frequency {
    fn from(f: FrequencyArg) -> Self {
        match f {
            FrequencyArg::Annual => Frequency::Annual,
            FrequencyArg::Quarterly => Frequency::Quarterly,
            FrequencyArg::Monthly => Frequency::Monthly,
        }
    }
}

#[derive(Subcommand)]
enum Command {
    /// Create a book for a winery.
    Init {
        /// Operating name of the bonded winery.
        #[arg(long)]
        name: String,
        /// TTB registry number, e.g. BW-CA-12345.
        #[arg(long, default_value = "")]
        registry: String,
        #[arg(long, default_value = "")]
        ein: String,
        #[arg(long, value_enum, default_value = "annual")]
        frequency: FrequencyArg,
    },
    /// Load the fictional demo winery into an empty book.
    Demo,
    /// Print Form 5120.17 Part I for a period, or write the PDF worksheet.
    Report {
        /// `2026`, `2026-Q3` or `2026-07`. Defaults to the current period.
        period: Option<String>,
        /// Write the PDF worksheet here.
        #[arg(long)]
        pdf: Option<PathBuf>,
        /// Print the report as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Serve the app over HTTP (for tablets on the cellar Wi-Fi).
    Serve {
        #[arg(long, default_value = "127.0.0.1:7878", env = "GALLONBOOK_LISTEN")]
        listen: String,
        /// Require this bearer token. Mandatory when listening beyond localhost.
        #[arg(long, env = "GALLONBOOK_TOKEN", hide_env_values = true)]
        token: Option<String>,
        /// Serve the web UI from this directory instead of the embedded copy.
        #[arg(long)]
        ui: Option<PathBuf>,
    },
    /// Sync with a Gallonbook sync server. Pass --url, --book-id and --token
    /// once to configure it.
    Sync {
        #[arg(long)]
        url: Option<String>,
        #[arg(long)]
        book_id: Option<String>,
        #[arg(long, env = "GALLONBOOK_SYNC_TOKEN", hide_env_values = true)]
        token: Option<String>,
    },
    /// Call any API method with JSON parameters (for scripting).
    Call {
        method: String,
        #[arg(default_value = "null")]
        params: String,
    },
    /// Write every event as JSON lines (a complete backup).
    Export {
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Read events from a JSON-lines backup and merge them into the book.
    Import { file: PathBuf },
    /// Print version and build details.
    Version,
}

/// Where the desktop app keeps its book on this platform.
pub fn default_book_path() -> PathBuf {
    let base = if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
    };
    base.unwrap_or_else(|| PathBuf::from("."))
        .join(APP_ID)
        .join("book.gallonbook")
}

fn open(path: &Option<PathBuf>) -> Result<Book> {
    let path = path.clone().unwrap_or_else(default_book_path);
    Book::open(&path).with_context(|| format!("opening {}", path.display()))
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Version => {
            let b = build_info::get();
            println!("gallonbook {}", b.version);
            println!("build      {}", b.build);
            println!("commit     {}", b.commit);
            println!("date       {}", b.date);
            println!("channel    {}", b.channel);
            println!(
                "book       {}",
                cli.book.clone().unwrap_or_else(default_book_path).display()
            );
        }
        Command::Init {
            name,
            registry,
            ein,
            frequency,
        } => {
            let mut book = open(&cli.book)?;
            if book.is_initialized()? {
                bail!("this book already belongs to {}", book.winery()?.name);
            }
            book.save_winery(Winery {
                name,
                registry_number: registry,
                ein,
                address: Address::default(),
                report_frequency: frequency.into(),
                ..Winery::default()
            })?;
            println!(
                "Created {}",
                book.path()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default()
            );
        }
        Command::Demo => {
            let mut book = open(&cli.book)?;
            if book.event_count()?.0 > 0 {
                bail!(
                    "the demo can only be loaded into an empty book; pass --book demo.gallonbook"
                );
            }
            let year = demo::seed(&mut book)?;
            println!(
                "Loaded the Juniper Ridge Cellars demo ({} and {} vintages) into {}",
                year - 1,
                year,
                book.path()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default()
            );
        }
        Command::Report {
            period,
            pdf: pdf_path,
            json,
        } => {
            let book = open(&cli.book)?;
            let period = match period {
                Some(p) => Period::parse(&p)?,
                None => Period::containing(
                    chrono::Local::now().date_naive(),
                    book.winery()?.report_frequency,
                ),
            };
            let report = book.report(&period)?;
            if let Some(path) = pdf_path {
                std::fs::write(&path, pdf::render(&report))?;
                eprintln!("Wrote {}", path.display());
            } else if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                print_report(&report);
            }
            if !report.is_balanced() {
                std::process::exit(2);
            }
        }
        Command::Serve { listen, token, ui } => {
            let book = open(&cli.book)?;
            serve::run(book, &listen, token, ui)?;
        }
        Command::Sync {
            url,
            book_id,
            token,
        } => {
            let mut book = open(&cli.book)?;
            if url.is_some() || book_id.is_some() || token.is_some() {
                let current = sync::status(&book)?;
                sync::configure(
                    &book,
                    &sync::SyncConfig {
                        url: url.unwrap_or(current.url),
                        book: book_id.unwrap_or(current.book),
                        token: token.unwrap_or_default(),
                    },
                )?;
            }
            let r = sync::run(&mut book)?;
            println!(
                "Pushed {} event(s), pulled {} event(s); server head {}",
                r.pushed, r.pulled, r.head
            );
        }
        Command::Call { method, params } => {
            let mut book = open(&cli.book)?;
            let params: serde_json::Value =
                serde_json::from_str(&params).context("params must be JSON")?;
            match api::call(&mut book, &method, params) {
                Ok(v) => println!("{}", serde_json::to_string_pretty(&v)?),
                Err(e) => {
                    eprintln!("{}", serde_json::to_string_pretty(&api::error_json(&e))?);
                    std::process::exit(1);
                }
            }
        }
        Command::Export { out } => {
            let book = open(&cli.book)?;
            let mut w: Box<dyn Write> = match out {
                Some(p) => Box::new(std::io::BufWriter::new(std::fs::File::create(p)?)),
                None => Box::new(std::io::stdout().lock()),
            };
            let mut after = 0;
            loop {
                let batch = book.events_after(after, 1000)?;
                if batch.is_empty() {
                    break;
                }
                for (seq, e) in batch {
                    after = seq;
                    serde_json::to_writer(&mut w, &e)?;
                    writeln!(w)?;
                }
            }
            w.flush()?;
        }
        Command::Import { file } => {
            let mut book = open(&cli.book)?;
            let reader = std::io::BufReader::new(std::fs::File::open(&file)?);
            let mut events = Vec::new();
            for (i, line) in reader.lines().enumerate() {
                let line = line?;
                if line.trim().is_empty() {
                    continue;
                }
                let e: gallonbook_core::model::Event =
                    serde_json::from_str(&line).with_context(|| format!("line {}", i + 1))?;
                events.push(e);
            }
            let added = book.ingest(&events)?;
            println!("Imported {added} new event(s) of {}", events.len());
        }
    }
    Ok(())
}

fn print_report(r: &gallonbook_core::report::Report) {
    println!("{} — {}", r.form, r.form_title);
    println!(
        "{} · {} · {}",
        r.winery.name, r.winery.registry_number, r.period.label
    );
    println!(
        "Period {} to {}, due {}",
        r.period.start, r.period.end, r.period.due
    );
    for s in &r.sections {
        println!();
        println!("{}", s.title);
        print!("{:>4}  {:<38}", "Line", "Description");
        for c in &r.columns {
            print!("{:>11}", format!("({})", c.letter));
        }
        println!();
        for l in &s.lines {
            let label = if l.kind == "write_in" && l.label.is_empty() {
                "(write-in)".to_string()
            } else {
                l.label.clone()
            };
            let label: String = label.chars().take(38).collect();
            print!("{:>4}  {:<38}", l.number, label);
            for v in l.values {
                if v == 0 {
                    print!("{:>11}", "");
                } else {
                    print!("{:>11}", r.precision.format_units(v));
                }
            }
            println!();
        }
    }
    println!();
    for c in &r.checks {
        let mark = match c.level.as_str() {
            "ok" => "ok  ",
            "warn" => "warn",
            _ => "ERR ",
        };
        println!("[{mark}] {}", c.message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_path_uses_app_id() {
        assert!(default_book_path().to_string_lossy().contains(APP_ID));
    }
}
