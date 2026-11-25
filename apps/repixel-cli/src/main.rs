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

use clap::{Parser, Subcommand, ValueEnum};
use repixel_core::{ExportFormat, ExportSpec, JobId, JobState, JpegQuality, ScaleRequest, SourceDetail, UpscaleModel};
use repixel_engine::{COMMANDS, Command, Engine, JobEntry, Outcome, Services};
use repixel_inference::Inference;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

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
    /// Enlarge images with the AI model and write each result beside its source (or into --out). Never replaces
    /// a file: an existing name gets a number.
    Upscale {
        #[arg(required = true, value_name = "FILE")]
        files: Vec<PathBuf>,
        /// Enlarge by this factor (the default is 4).
        #[arg(long, conflicts_with_all = ["width", "height"])]
        scale: Option<f64>,
        /// Make the result this wide, keeping the proportions.
        #[arg(long, conflicts_with = "height")]
        width: Option<u32>,
        /// Make the result this tall, keeping the proportions.
        #[arg(long)]
        height: Option<u32>,
        /// Write the results into this folder instead of beside their sources.
        #[arg(long, value_name = "DIR")]
        out: Option<PathBuf>,
        /// The file format.
        #[arg(long, value_enum, default_value_t = Format::Png)]
        format: Format,
        /// JPEG quality, 1 to 100.
        #[arg(long, default_value_t = 92)]
        quality: u8,
        /// Added to each source's name.
        #[arg(long, default_value = "-repixel")]
        suffix: String,
        /// The model: general (small and fast, for slightly soft photos) or web-photo (downscaled, recompressed
        /// web photos; needs a graphics card).
        #[arg(long, value_enum, default_value_t = ModelArg::General)]
        model: ModelArg,
        /// The picture's real detail: auto (shrink a picture that was enlarged before), full (as it is), or 2, 3, 4
        /// (shrink by that much first).
        #[arg(long, default_value = "auto", value_parser = parse_detail)]
        detail: SourceDetail,
    },
    /// Run engine commands, given in their JSON form, in order in one session. A command that starts a background
    /// job (enhance.run, export.run) is waited for before the next one runs.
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
    /// Make a weights file the upscale model: the publisher's .pth checkpoint (converted to safetensors in the
    /// shared models folder, never executed) or a converted .safetensors.
    Install {
        #[arg(value_name = "FILE")]
        file: PathBuf,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum ModelArg {
    General,
    WebPhoto,
}

impl From<ModelArg> for UpscaleModel {
    fn from(m: ModelArg) -> Self {
        match m {
            ModelArg::General => UpscaleModel::General,
            ModelArg::WebPhoto => UpscaleModel::WebPhoto,
        }
    }
}

fn parse_detail(text: &str) -> Result<SourceDetail, String> {
    match text {
        "auto" => Ok(SourceDetail::Auto),
        "full" => Ok(SourceDetail::Full),
        n => n.parse::<u32>().ok().and_then(|k| SourceDetail::shrink(k).ok()).ok_or_else(|| "use auto, full, 2, 3 or 4".to_owned()),
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    Png,
    Jpeg,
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
        Cmd::Models { command: ModelsCmd::Install { file } } => vec![Ok(Command::ModelsInstall { path: file })],
        Cmd::Inspect { files } => vec![Ok(Command::FileOpen { paths: files })],
        Cmd::Upscale { files, scale, width, height, out, format, quality, suffix, model, detail } => {
            let request = match (scale, width, height) {
                (_, Some(width), _) => ScaleRequest::Width { width },
                (_, _, Some(height)) => ScaleRequest::Height { height },
                (Some(factor), ..) => ScaleRequest::Factor { factor },
                _ => ScaleRequest::default(),
            };
            let format = match format {
                Format::Png => ExportFormat::Png,
                Format::Jpeg => match JpegQuality::new(quality) {
                    Ok(quality) => ExportFormat::Jpeg { quality },
                    Err(e) => {
                        eprintln!("repixel-cli: {e}");
                        return ExitCode::from(2);
                    }
                },
            };
            let setup = vec![Command::EnhanceSetScale { request }, Command::EnhanceSetModel { model: model.into() }, Command::EnhanceSetDetail { detail }];
            return upscale(&mut engine, files, setup, ExportSpec { format, suffix }, out, cli.json);
        }
        Cmd::Run { commands } => commands.iter().map(|c| Command::from_json(c)).collect(),
    };
    run_all(&mut engine, commands, cli.json)
}

/// Opens `files`, then enlarges and exports each in turn, stopping at the first failure.
fn upscale(engine: &mut Engine, files: Vec<PathBuf>, setup: Vec<Command>, spec: ExportSpec, out: Option<PathBuf>, json: bool) -> ExitCode {
    let mut commands = vec![Ok(Command::FileOpen { paths: files })];
    commands.extend(setup.into_iter().map(Ok));
    let status = run_all(engine, std::mem::take(&mut commands), json);
    if status != ExitCode::SUCCESS {
        return status;
    }
    let ids: Vec<_> = engine.state().images.iter().map(|i| i.id).collect();
    for id in ids {
        commands.push(Ok(Command::EnhanceRun { id: Some(id), save: None }));
        commands.push(Ok(Command::ExportRun { id: Some(id), spec: spec.clone(), folder: out.clone() }));
    }
    run_all(engine, commands, json)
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

/// Runs each command in order and stops at the first that fails. A job a command starts is waited for, with its
/// progress on standard error, and reported when it ends.
fn run_all(engine: &mut Engine, commands: Vec<Result<Command, repixel_engine::EngineError>>, json: bool) -> ExitCode {
    for command in commands {
        let before = engine.state().jobs.len();
        let result = command.and_then(|c| engine.execute(c));
        // Every job the command caused (an enhancement, a batch, the saves they queue as they finish) is waited for
        // and reported, so the process never ends with work still running.
        let result = match result {
            Ok(outcome @ (Outcome::Started { .. } | Outcome::Jobs { .. })) if engine.state().jobs.len() > before => {
                let jobs = finish_jobs(engine, before, json);
                if jobs.iter().any(|j| j.state != JobState::Finished) {
                    let ended = Outcome::Jobs { jobs };
                    if json {
                        println!("{}", serde_json::to_string(&ended).unwrap_or_default());
                    }
                    eprintln!("repixel-cli: {}", text(&ended));
                    return ExitCode::FAILURE;
                }
                let _ = outcome;
                Ok(Outcome::Jobs { jobs })
            }
            other => other,
        };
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

/// Waits until every job from index `from` on has ended (jobs queued meanwhile included) and returns them.
fn finish_jobs(engine: &mut Engine, from: usize, json: bool) -> Vec<JobEntry> {
    loop {
        engine.poll();
        let next = engine.state().jobs.iter().skip(from).find(|j| !j.state.is_final()).map(|j| j.id);
        match next {
            Some(id) => {
                let _ = follow(engine, id, json);
            }
            None => return engine.state().jobs.iter().skip(from).cloned().collect(),
        }
    }
}

/// Waits for `job` to end, showing its progress on standard error (not with `--json`).
fn follow(engine: &mut Engine, job: JobId, json: bool) -> Option<JobEntry> {
    let mut shown = None;
    loop {
        engine.poll();
        let entry = engine.state().job(job)?.clone();
        if entry.state.is_final() {
            if shown.is_some() && !json {
                eprintln!();
            }
            return Some(entry);
        }
        if let JobState::Running { done, total } = entry.state
            && total > 0
            && shown != Some(done)
            && !json
        {
            eprint!("\r{} {}: tile {done} of {total}", entry.id, entry.name);
            let _ = std::io::stderr().flush();
            shown = Some(done);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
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
    use repixel_engine::Outcome;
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
        Outcome::ModelsStatus { upscale, web_photo } => format!("upscale: {}\nweb photo: {}", availability(upscale), availability(web_photo)),
        Outcome::Started { job } => describe_job(job),
        Outcome::Jobs { jobs } if jobs.is_empty() => "no jobs".to_owned(),
        Outcome::Jobs { jobs } => jobs.iter().map(describe_job).collect::<Vec<_>>().join("\n"),
        Outcome::Installed { model, bound: true, .. } => format!("installed {model}; upscaling uses it"),
        Outcome::Installed { model, bound: false, .. } => format!("installed {model}; upscaling keeps the model already chosen"),
    }
}

/// "ready (Real-ESRGAN General v3 (4×), runs on Metal GPU)" or "unavailable: why".
fn availability(a: &repixel_engine::Availability) -> String {
    match a {
        repixel_engine::Availability::Ready { connection, model, devices } => {
            let place = if connection == model || connection.starts_with(model.as_str()) { String::new() } else { format!(" on {connection}") };
            let devices = devices.as_ref().map(|d| format!(", runs on {d}")).unwrap_or_default();
            format!("ready ({model}{place}{devices})")
        }
        repixel_engine::Availability::Unavailable { reason } => format!("unavailable: {reason}"),
    }
}

/// One line about a job: id, kind, image, state, and what an export wrote.
fn describe_job(job: &JobEntry) -> String {
    let kind = match job.kind {
        repixel_engine::JobKind::Enhance => "enhance",
        repixel_engine::JobKind::Export => "export",
    };
    let state = match &job.state {
        JobState::Queued => "queued".to_owned(),
        JobState::Running { done, total } => format!("running, tile {done} of {total}"),
        JobState::Finished => match (&job.output, job.output_bytes) {
            (Some(name), Some(bytes)) => format!("wrote {name} ({bytes} bytes)"),
            _ => "finished".to_owned(),
        },
        JobState::Failed { message } => format!("failed: {message}"),
        JobState::Cancelled => "cancelled".to_owned(),
    };
    let mut line = format!("{} {kind} {}: {state}", job.id, job.name);
    for warning in &job.warnings {
        line.push_str(&format!("\n  note: {warning}"));
    }
    line
}
