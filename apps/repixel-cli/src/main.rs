//! `repixel-cli`: RePixel without a window.
//!
//! It builds the same [`Engine`] as the desktop app, with the same services, and runs registered commands on
//! it, so a script gets exactly the desktop app's behaviour. It never initialises the interface and needs no
//! graphical session. Only implemented commands are offered; `repixel-cli commands` lists them.
//!
//! Exit codes: 0 success, 1 a command was refused or failed, 2 the arguments were invalid.

#![forbid(unsafe_code)]
// No panic path in production code: malformed input reports an error (Craft house rules).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use clap::{Parser, Subcommand};
use repixel_engine::{COMMANDS, Command, Engine, Services};
use repixel_inference::Inference;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "repixel-cli", version, about = "RePixel without a window: the desktop app's engine and commands from the command line")]
struct Cli {
    /// Print results as JSON (one object per command) instead of text.
    #[arg(long, global = true)]
    json: bool,
    /// Use this shared AI store file instead of the standard one (an isolated session, a test).
    #[arg(long, global = true, value_name = "FILE")]
    ai_store: Option<PathBuf>,
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// List the registered commands, their kind and their arguments.
    Commands,
    /// AI model state.
    Models {
        #[command(subcommand)]
        command: ModelsCmd,
    },
    /// Open image files and report what their headers say (size, format, depth, colour model, file size).
    Inspect {
        #[arg(required = true, value_name = "FILE")]
        files: Vec<PathBuf>,
    },
    /// Run engine commands, given in their JSON form, in order in one session.
    Run {
        /// Commands such as '{"command":"enhance.set_scale","args":{"request":{"kind":"factor","factor":2}}}'.
        #[arg(required = true, value_name = "JSON")]
        commands: Vec<String>,
    },
}

#[derive(Subcommand)]
enum ModelsCmd {
    /// Whether AI upscaling can run, and why not when it cannot.
    Status,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let services = match services(cli.ai_store.as_deref()) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("repixel-cli: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut engine = Engine::new(services);
    let commands = match cli.command {
        Cmd::Commands => {
            print_commands(cli.json);
            return ExitCode::SUCCESS;
        }
        Cmd::Models { command: ModelsCmd::Status } => vec![Ok(Command::ModelsStatus)],
        Cmd::Inspect { files } => vec![Ok(Command::FileOpen { paths: files })],
        Cmd::Run { commands } => commands.iter().map(|c| Command::from_json(c)).collect(),
    };
    run_all(&mut engine, commands, cli.json)
}

/// The services this build has: the shared codecs and the shared AI client, as the desktop app has them.
fn services(ai_store: Option<&std::path::Path>) -> Result<Services, String> {
    let inference = match ai_store {
        Some(path) => Inference::with_store(path),
        None => Inference::standard(),
    }
    .map_err(|e| e.to_string())?;
    Ok(Services::standard(Some(inference)))
}

/// Runs each command in order and stops at the first that fails.
fn run_all(engine: &mut Engine, commands: Vec<Result<Command, repixel_engine::EngineError>>, json: bool) -> ExitCode {
    for command in commands {
        let result = command.and_then(|c| engine.execute(c));
        match result {
            Ok(outcome) => {
                if json {
                    println!("{}", serde_json::to_string(&outcome).unwrap_or_else(|e| format!(r#"{{"result":"error","message":"{e}"}}"#)));
                } else {
                    println!("{}", text(&outcome));
                }
            }
            Err(e) => {
                if json {
                    println!("{}", serde_json::json!({ "result": "error", "message": e.to_string() }));
                }
                eprintln!("repixel-cli: {e}");
                return ExitCode::FAILURE;
            }
        }
    }
    ExitCode::SUCCESS
}

fn print_commands(json: bool) {
    if json {
        println!("{}", serde_json::to_string_pretty(COMMANDS).unwrap_or_default());
        return;
    }
    for c in COMMANDS {
        let kind = match c.kind {
            repixel_engine::CommandKind::Query => "query",
            repixel_engine::CommandKind::Change => "change",
        };
        println!("{:<22} {:<7} {}", c.id, kind, c.summary);
        if let Some(args) = c.args {
            println!("{:<30} args: {args}", "");
        }
    }
}

/// One line about an image: id, name, size, format, depth, colour model, alpha, file size.
fn describe(i: &repixel_engine::ImageSummary) -> String {
    let mut parts = vec![format!("{} {} {}x{} {}", i.id, i.name, i.width, i.height, i.format)];
    if let Some(bits) = i.bits_per_sample {
        parts.push(format!("{bits}-bit"));
    }
    if let Some(model) = &i.color_model {
        parts.push(model.clone());
    }
    if i.has_alpha == Some(true) {
        parts.push("alpha".to_owned());
    }
    parts.push(format!("{} bytes", i.file_bytes));
    parts.join(" ")
}

fn text(outcome: &repixel_engine::Outcome) -> String {
    use repixel_engine::{Availability, Outcome};
    match outcome {
        Outcome::Done => "ok".to_owned(),
        Outcome::Opened { images, skipped } => {
            images.iter().map(describe).chain(skipped.iter().map(|s| format!("skipped {}: {}", s.name, s.reason))).collect::<Vec<_>>().join("\n")
        }
        Outcome::Image { image } => describe(image),
        Outcome::Images { images, selected } => {
            if images.is_empty() {
                return "no images".to_owned();
            }
            images
                .iter()
                .map(|i| format!("{} {} {} {}x{} {}", if Some(i.id) == *selected { "*" } else { " " }, i.id, i.name, i.width, i.height, i.format))
                .collect::<Vec<_>>()
                .join("\n")
        }
        Outcome::OutputSize { source, target } => format!("{source} -> {target}"),
        Outcome::ModelsStatus { upscale: Availability::Ready { connection, model } } => format!("upscale: ready ({model} on {connection})"),
        Outcome::ModelsStatus { upscale: Availability::Unavailable { reason } } => format!("upscale: unavailable: {reason}"),
    }
}
