//! End-to-end tests of the CLI binary: exit codes, JSON output and parity with the engine's registry.

use std::process::Command;

fn cli(args: &[&str]) -> (i32, String, String) {
    let store = tempfile::tempdir().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_repixel-cli")).arg("--ai-store").arg(store.path().join("connections.json")).args(args).output().unwrap();
    (out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned())
}

#[test]
fn commands_lists_exactly_the_engine_registry() {
    let (code, out, _) = cli(&["--json", "commands"]);
    assert_eq!(code, 0);
    let listed: Vec<serde_json::Value> = serde_json::from_str(&out).unwrap();
    let ids: Vec<&str> = listed.iter().filter_map(|c| c["id"].as_str()).collect();
    let registry: Vec<&str> = repixel_engine::COMMANDS.iter().map(|c| c.id).collect();
    assert_eq!(ids, registry);
}

#[test]
fn a_session_runs_commands_in_order() {
    let (code, out, err) =
        cli(&["--json", "run", r#"{"command":"enhance.set_scale","args":{"request":{"kind":"factor","factor":2}}}"#, r#"{"command":"image.list"}"#]);
    assert_eq!(code, 0, "{err}");
    let lines: Vec<serde_json::Value> = out.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(lines[0]["result"], "done");
    assert_eq!(lines[1]["result"], "images");
}

#[test]
fn a_refused_command_fails_the_process() {
    // No decoder in this build: file.open must fail, never report success.
    let (code, out, err) = cli(&["--json", "run", r#"{"command":"file.open","args":{"paths":["photo.jpg"]}}"#]);
    assert_eq!(code, 1);
    assert!(err.contains("file.open is not available"), "{err}");
    assert!(out.contains(r#""result":"error""#), "{out}");
}

#[test]
fn malformed_json_and_unknown_commands_fail() {
    assert_eq!(cli(&["run", "{"]).0, 1);
    assert_eq!(cli(&["run", r#"{"command":"enhance.run"}"#]).0, 1);
}

#[test]
fn models_status_reports_upscaling_unavailable_with_a_reason() {
    let (code, out, _) = cli(&["--json", "models", "status"]);
    assert_eq!(code, 0);
    let v: serde_json::Value = serde_json::from_str(out.trim()).unwrap();
    assert_eq!(v["upscale"]["status"], "unavailable");
    assert!(!v["upscale"]["reason"].as_str().unwrap_or("").is_empty());
}

#[test]
fn bad_arguments_exit_with_two() {
    assert_eq!(cli(&["no-such-subcommand"]).0, 2);
}
