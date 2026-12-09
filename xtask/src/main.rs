//! `cargo xtask <command>`: RePixel's developer gate.
//!
//! - `ci`: everything below in order, stopping at the first failure (craft-xtask's step runner).
//! - `egui-fork`: every egui package in Cargo.lock comes from the fork and commit the framework is built with.
//! - `layers`: the dependency layering of docs/architecture.md.
//! - `icon [--frame] PICTURE [FILE]`: fits PICTURE (a PNG) into the macOS app-icon shape as
//!   `assets/app-icon/repixel-1024.png` (or FILE); `--frame` when the picture's tile sits in a frame of one colour.
//!   Without FILE it then writes the Windows icon too, as `ico` does. Not part of `ci`.
//! - `ico`: the Windows icon, `assets/app-icon/repixel.ico`, from `assets/app-icon/repixel-1024.png`. Not part of
//!   `ci`, which checks that the committed one is up to date.

mod ico;
mod icon;
mod layers;

use craft_xtask::runner::{self, RunOptions, Step, TestMode};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let arg = std::env::args().nth(1);
    let result = match arg.as_deref() {
        Some("ci") => ci(),
        Some("egui-fork") => egui_fork(&root_or_exit()),
        Some("layers") => layers(&root_or_exit()),
        Some("icon") => fit_icon(&root_or_exit()),
        Some("ico") => windows_icon(&root_or_exit()),
        _ => Err("usage: cargo xtask <ci | egui-fork | layers | icon [--frame] PICTURE [FILE] | ico>".to_owned()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("xtask: {e}");
            ExitCode::FAILURE
        }
    }
}

fn root_or_exit() -> PathBuf {
    runner::root(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap_or_else(|e| {
        eprintln!("xtask: {e}");
        std::process::exit(1)
    })
}

fn fit_icon(root: &Path) -> Result<(), String> {
    let (flags, paths): (Vec<_>, Vec<_>) = std::env::args_os().skip(2).partition(|a| a == "--frame");
    let mut paths = paths.into_iter().map(PathBuf::from);
    let picture = paths.next().ok_or("usage: cargo xtask icon [--frame] PICTURE [FILE]")?;
    let file = paths.next();
    let out = file.clone().unwrap_or_else(|| root.join("assets/app-icon/repixel-1024.png"));
    icon::write(&picture, &out, !flags.is_empty())?;
    println!("icon: wrote {}", out.display());
    if file.is_none() {
        windows_icon(root)?;
    }
    Ok(())
}

fn windows_icon(root: &Path) -> Result<(), String> {
    let out = root.join("assets/app-icon/repixel.ico");
    ico::write(&root.join("assets/app-icon/repixel-1024.png"), &out)?;
    println!("ico: wrote {}", out.display());
    Ok(())
}

fn ci() -> Result<(), String> {
    let root = runner::root(Path::new(env!("CARGO_MANIFEST_DIR"))).map_err(|e| e.to_string())?;
    let mut steps = vec![
        Step::new("fmt", |log| {
            let mut c = runner::cargo(&root);
            c.args(["fmt", "--all", "--", "--check"]);
            runner::run(c, log.command("cargo fmt --all -- --check"))
        }),
        Step::new("clippy", |log| {
            let mut c = runner::cargo(&root);
            c.args(["clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"]);
            runner::run(c, log.command("cargo clippy --workspace --all-targets --locked -- -D warnings"))
        }),
        Step::new("test", |log| {
            let (c, label) = runner::nextest_or_test(&root, "xtask", TestMode::CargoTest, &["--locked"])?;
            runner::run(c, log.command(&label))
        }),
        Step::new("xtask-test", |log| {
            let mut c = runner::cargo(&root);
            c.args(["test", "-p", "xtask", "--bins"]);
            runner::run(c, log.command("cargo test -p xtask --bins"))
        }),
        Step::new("egui-fork", |_| egui_fork(&root)),
        Step::new("layers", |_| layers(&root)),
    ];
    runner::run_steps(&mut steps, &RunOptions::default()).map(drop).map_err(|e| e.to_string())
}

fn egui_fork(root: &Path) -> Result<(), String> {
    let lock = std::fs::read_to_string(root.join("Cargo.lock")).map_err(|e| format!("Cargo.lock: {e}"))?;
    craft::egui_fork::check_lockfile(&lock)?;
    println!("egui-fork: every egui package comes from {} at {}", craft::egui_fork::GIT, craft::egui_fork::REV);
    Ok(())
}

fn layers(root: &Path) -> Result<(), String> {
    let out = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned()))
        .current_dir(root)
        .args(["metadata", "--no-deps", "--format-version", "1"])
        .output()
        .map_err(|e| format!("cargo metadata: {e}"))?;
    if !out.status.success() {
        return Err(format!("cargo metadata failed: {}", String::from_utf8_lossy(&out.stderr)));
    }
    let metadata: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|e| format!("cargo metadata output: {e}"))?;
    let crates = layers::from_metadata(&metadata)?;
    let problems = layers::check(&crates);
    if problems.is_empty() {
        println!("layers: {} workspace crates obey the layering", crates.len());
        Ok(())
    } else {
        Err(format!("layering violations:\n  {}", problems.join("\n  ")))
    }
}
