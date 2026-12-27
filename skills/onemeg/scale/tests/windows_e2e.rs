//! End-to-end on Windows, using programs every Windows has. Runs in CI on a Windows machine.
//!
//! Tests that are not about idle CPU pass a roomy `--max-cpu`: they sample for a second
//! or two, and a console program doing a little real work must not fail them.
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
    let out = scale(&["weigh", &ping, "--settle", "1", "--max-cpu", "100", "--sample", "2", "--max-memory", "64mb", "--json", "--", "-n", "60", "127.0.0.1"]);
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
    let out = scale(&["weigh", &cmd, "--settle", "1", "--max-cpu", "100", "--sample", "1", "--max-memory", "64mb", "--json", "--", "/c", "ping -n 60 127.0.0.1"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{text}{}", String::from_utf8_lossy(&out.stderr));
    assert!(field(&text, "processes") >= 2.0, "cmd and ping at least: {text}");
}

#[test]
fn a_program_that_exits_is_an_error_not_a_pass() {
    let cmd = system32("cmd.exe");
    let out = scale(&["weigh", &cmd, "--settle", "1", "--max-cpu", "100", "--sample", "1", "--", "/c", "exit 3"]);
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

/// The stand-in window app from examples/stall.rs, which cargo builds alongside the tests.
fn stall() -> String {
    let exe = std::path::Path::new(env!("CARGO_BIN_EXE_onemeg")).parent().unwrap().join("examples").join("stall.exe");
    assert!(exe.exists(), "{} was not built", exe.display());
    exe.to_string_lossy().into_owned()
}

const WAIT: &str = "ping -n 4 127.0.0.1 >nul";

#[test]
fn a_window_that_answers_at_once_has_no_freeze_to_speak_of() {
    let out = scale(&["weigh", &stall(), "--settle", "1", "--max-cpu", "100", "--settle-max", "1", "--sample", "1", "--task", WAIT, "--max-file", "64mb", "--max-freeze", "300", "--json", "--", "0"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{text}{}", String::from_utf8_lossy(&out.stderr));
    // Well under the 600 ms the other test stalls for; a busy test machine adds a little.
    assert!(field(&text, "freezeMs") < 300.0, "{text}");
    assert!(field(&text, "startupMs") < 5000.0, "a window app has a startup time: {text}");
    assert!(field(&text, "keptBytes") < MB, "{text}");
    assert!(field(&text, "peakPrivateBytes") >= field(&text, "privateBytes"), "{text}");
}

#[test]
fn a_window_that_stops_answering_is_timed_and_fails() {
    let out = scale(&["weigh", &stall(), "--settle", "1", "--max-cpu", "100", "--settle-max", "1", "--sample", "1", "--task", WAIT, "--max-file", "64mb", "--json", "--", "600"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{text}{}", String::from_utf8_lossy(&out.stderr));
    let freeze = field(&text, "freezeMs");
    assert!(freeze > 400.0 && freeze < 2000.0, "it stalls for 600 ms at a time: {text}");
    let over: Vec<&str> = text.lines().filter(|l| l.contains("\"pass\": false") && l.contains("metric")).collect();
    assert_eq!(over.len(), 1, "{text}");
    assert!(over[0].contains("\"freeze\""), "{text}");
    // the human can allow it
    let out = scale(&["weigh", &stall(), "--settle", "1", "--max-cpu", "100", "--settle-max", "1", "--sample", "1", "--max-freeze", "3000", "--max-file", "64mb", "--json", "--", "600"]);
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stdout));
}

#[test]
fn the_task_sees_the_app_and_a_failing_task_is_an_error() {
    let ping = system32("ping.exe");
    let out =
        scale(&["weigh", &ping, "--settle", "1", "--max-cpu", "100", "--sample", "1", "--max-memory", "64mb", "--task", "if \"%ONEMEG_PID%\"==\"\" exit 9", "--json", "--", "-n", "60", "127.0.0.1"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{text}{}", String::from_utf8_lossy(&out.stderr));
    assert!(text.contains("\"freezeMs\": null"), "a console program has no window: {text}");
    let out = scale(&["weigh", &ping, "--settle", "1", "--max-cpu", "100", "--sample", "1", "--max-memory", "64mb", "--task", "exit 4", "--", "-n", "60", "127.0.0.1"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("the task failed"));
}

#[test]
fn a_task_that_is_stopped_takes_everything_it_started_with_it() {
    // cmd stays as the parent of this ping. Left running, the ping would hold the scale's
    // output open for a minute and a half, so the scale has to come back long before that.
    let ping = system32("ping.exe");
    let started = std::time::Instant::now();
    let out = scale(&[
        "weigh",
        &ping,
        "--settle",
        "1",
        "--max-cpu",
        "100",
        "--sample",
        "1",
        "--max-memory",
        "64mb",
        "--task",
        "ping -n 90 127.0.0.1 >nul",
        "--task-timeout",
        "1",
        "--",
        "-n",
        "60",
        "127.0.0.1",
    ]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("still running after 1 s"));
    assert!(started.elapsed().as_secs() < 40, "the scale waited for a task it had stopped");
}

#[test]
fn an_idle_window_reads_as_idle_and_a_spinning_one_as_about_a_core() {
    // No --max-cpu here: this is the test of the idle CPU reading. Nothing may touch the
    // window while it is sampled, so an app that does nothing reads as nothing.
    let out = scale(&["weigh", &stall(), "--settle-max", "2", "--sample", "3", "--max-file", "64mb", "--json", "--", "0"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{text}{}", String::from_utf8_lossy(&out.stderr));
    assert!(field(&text, "idleCpuPercent") < 0.2, "{text}");
    assert!(text.contains("\"cpuSource\": \"processor cycles"), "{text}");
    assert!(field(&text, "freezeMs") < 300.0, "an app is listened to for freezes even without a task: {text}");

    // One thread running flat out is one core: this checks that the app's cycles are set
    // against the right number of cycles for a core.
    let out = scale(&["weigh", &stall(), "--settle", "1", "--settle-max", "1", "--sample", "3", "--max-file", "64mb", "--json", "--", "0", "spin"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{text}{}", String::from_utf8_lossy(&out.stderr));
    let cpu = field(&text, "idleCpuPercent");
    assert!(cpu > 70.0 && cpu < 130.0, "{text}");
    let over: Vec<&str> = text.lines().filter(|l| l.contains("\"pass\": false") && l.contains("metric")).collect();
    assert_eq!(over.len(), 1, "{text}");
    assert!(over[0].contains("\"idle CPU\""), "{text}");
}

#[test]
fn a_slow_first_start_is_tried_again_and_the_fastest_start_counts() {
    let marker = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("slowfirst-marker");
    let _ = std::fs::remove_file(&marker);
    let marker = marker.to_string_lossy().into_owned();
    let out = scale(&["weigh", &stall(), "--settle", "1", "--max-cpu", "100", "--settle-max", "1", "--sample", "1", "--max-file", "64mb", "--json", "--", "0", "slowfirst", &marker]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{text}{}", String::from_utf8_lossy(&out.stderr));
    assert!(field(&text, "startupMs") < 300.0, "{text}");
    assert!(text.contains("started 2 times"), "{text}");

    // A program that is slow every time is still over: here the limit is one no start can meet.
    let out = scale(&["weigh", &stall(), "--settle", "1", "--max-cpu", "100", "--settle-max", "1", "--sample", "1", "--max-file", "64mb", "--max-startup", "0", "--json", "--", "0"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{text}{}", String::from_utf8_lossy(&out.stderr));
    assert!(text.contains("started 3 times"), "{text}");
    let over: Vec<&str> = text.lines().filter(|l| l.contains("\"pass\": false") && l.contains("metric")).collect();
    assert_eq!(over.len(), 1, "{text}");
    assert!(over[0].contains("\"startup\""), "{text}");
}

#[test]
fn a_helper_the_task_leaves_running_is_stopped_and_the_scorecard_says_so() {
    // A copy of the stand-in app under a name of its own: finding it running afterwards
    // can only mean the task's helper was left behind.
    let helper = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("leftbehind.exe");
    std::fs::copy(stall(), &helper).unwrap();
    // `start` returns at once, so the task ends well with the helper still open.
    let task = format!("start \"\" \"{}\" 0", helper.display());
    let out = scale(&["weigh", &stall(), "--settle", "1", "--max-cpu", "100", "--settle-max", "1", "--sample", "1", "--task", &task, "--max-file", "64mb", "--json", "--", "0"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{text}{}", String::from_utf8_lossy(&out.stderr));
    assert!(text.contains("the task left ") && text.contains("running when it ended"), "{text}");
    let list = Command::new(system32("tasklist.exe")).args(["/FI", "IMAGENAME eq leftbehind.exe", "/NH"]).output().unwrap();
    let list = String::from_utf8_lossy(&list.stdout).to_lowercase();
    assert!(!list.contains("leftbehind.exe"), "the task's helper was left running: {list}");
}

#[test]
fn what_was_not_checked_is_named_with_the_reason() {
    // A console program has no window, so neither freeze nor startup can be timed for it.
    let ping = system32("ping.exe");
    let out = scale(&["weigh", &ping, "--settle", "1", "--max-cpu", "100", "--sample", "1", "--max-memory", "64mb", "--json", "--", "-n", "60", "127.0.0.1"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{text}{}", String::from_utf8_lossy(&out.stderr));
    let at = text.find("\"notChecked\"").unwrap_or_else(|| panic!("no notChecked in {text}"));
    let list = &text[at..];
    assert!(list.contains("\"kept\"") && list.contains("--task"), "{list}");
    assert!(list.contains("\"freeze\"") && list.contains("the app showed no window"), "{list}");
    assert!(list.contains("\"startup\"") && list.contains("the app has no window to wait for"), "{list}");
    // A window app with a task has every limit held against it.
    let out = scale(&["weigh", &stall(), "--settle", "1", "--max-cpu", "100", "--settle-max", "1", "--sample", "1", "--task", WAIT, "--max-file", "64mb", "--json", "--", "0"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("\"notChecked\": []"), "{text}");
}
