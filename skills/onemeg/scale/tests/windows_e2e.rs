//! End-to-end on Windows, using programs every Windows has. Runs in CI on a Windows machine.
#![cfg(windows)]

use std::process::{Command, Output};

const MB: f64 = 1024.0 * 1024.0;

fn system32(name: &str) -> String {
    format!("{}\\System32\\{name}", std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()))
}

fn scale(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_onemeg")).args(args).current_dir(env!("CARGO_TARGET_TMPDIR")).env("NO_COLOR", "1").output().unwrap()
}

fn field(json: &str, key: &str) -> f64 {
    let at = json.find(&format!("\"{key}\":")).unwrap_or_else(|| panic!("no {key} in {json}"));
    let rest = json[at + key.len() + 3..].trim_start();
    let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap();
    rest[..end].parse().unwrap()
}

#[test]
fn a_waiting_console_program_is_weighed_with_task_manager_numbers() {
    let ping = system32("ping.exe");
    let out = scale(&["weigh", &ping, "--settle", "1", "--sample", "2", "--max-memory", "64mb", "--json", "--", "-n", "60", "127.0.0.1"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{text}{}", String::from_utf8_lossy(&out.stderr));
    let private = field(&text, "privateBytes");
    assert!(private > 0.1 * MB && private < 64.0 * MB, "{text}");
    assert!(field(&text, "residentBytes") >= private, "{text}");
    assert!(field(&text, "committedBytes") > 0.0, "{text}");
    assert!(text.contains("\"exact\": true"), "private working set should be available: {text}");
    assert!(field(&text, "idleCpuPercent") < 20.0, "{text}");
}

#[test]
fn a_program_started_through_a_launcher_is_followed() {
    let cmd = system32("cmd.exe");
    let out = scale(&["weigh", &cmd, "--settle", "1", "--sample", "1", "--max-memory", "64mb", "--json", "--", "/c", "ping -n 60 127.0.0.1"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{text}{}", String::from_utf8_lossy(&out.stderr));
    assert!(field(&text, "processes") >= 2.0, "cmd and ping at least: {text}");
}

#[test]
fn a_program_that_exits_is_an_error_not_a_pass() {
    let cmd = system32("cmd.exe");
    let out = scale(&["weigh", &cmd, "--settle", "1", "--sample", "1", "--", "/c", "exit 3"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("exited"));
}

#[test]
fn file_only_and_usage_errors() {
    let cmd = system32("cmd.exe");
    assert_eq!(scale(&["weigh", &cmd, "--file-only", "--max-file", "64mb"]).status.code(), Some(0));
    assert_eq!(scale(&["weigh", &cmd, "--file-only", "--max-file", "1kb"]).status.code(), Some(1));
    assert_eq!(scale(&["weigh", "C:\\no\\such\\app.exe"]).status.code(), Some(2));
}
