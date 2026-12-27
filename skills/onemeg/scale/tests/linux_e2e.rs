//! End-to-end on Linux: the real scale weighing small stand-in apps.
#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;

const MB: u64 = 1024 * 1024;

fn helper() -> &'static PathBuf {
    static H: OnceLock<PathBuf> = OnceLock::new();
    H.get_or_init(|| {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
        let out = dir.join("helper");
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/helper.c");
        let status = Command::new("cc").arg("-O1").arg("-o").arg(&out).arg(&src).status().expect("a C compiler is needed for these tests");
        assert!(status.success());
        out
    })
}

fn scale(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_onemeg")).args(args).current_dir(env!("CARGO_TARGET_TMPDIR")).env("NO_COLOR", "1").output().unwrap()
}

fn weigh(extra: &[&str], app_args: &[&str]) -> (i32, String, String) {
    let h = helper().to_str().unwrap();
    let mut args = vec!["weigh", h, "--settle", "0.6", "--settle-max", "0.6", "--sample", "1", "--json"];
    args.extend_from_slice(extra);
    args.push("--");
    args.extend_from_slice(app_args);
    let out = scale(&args);
    (out.status.code().unwrap(), String::from_utf8_lossy(&out.stdout).into(), String::from_utf8_lossy(&out.stderr).into())
}

fn field(json: &str, key: &str) -> f64 {
    let at = json.find(&format!("\"{key}\":")).unwrap_or_else(|| panic!("no {key} in {json}"));
    let rest = json[at + key.len() + 3..].trim_start();
    let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap();
    rest[..end].parse().unwrap()
}

#[test]
fn a_quiet_small_app_passes() {
    let (code, out, err) = weigh(&[], &["hog", "1"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(field(&out, "privateBytes") < 3.0 * MB as f64, "{out}");
    assert!(field(&out, "idleCpuPercent") < 0.5, "{out}");
    assert_eq!(field(&out, "processes"), 1.0);
    assert!(out.contains("\"pass\": true"));
}

#[test]
fn held_memory_is_measured_and_fails_the_budget() {
    let (code, out, _) = weigh(&[], &["hog", "20"]);
    assert_eq!(code, 1, "{out}");
    let private = field(&out, "privateBytes");
    assert!(private > 19.0 * MB as f64 && private < 24.0 * MB as f64, "{private}");
    assert!(out.contains("\"metric\": \"memory\""));
    // the human can allow it
    let (code, _, _) = weigh(&["--max-memory", "32mb"], &["hog", "20"]);
    assert_eq!(code, 0);
}

#[test]
fn a_busy_app_fails_on_idle_cpu() {
    let (code, out, _) = weigh(&[], &["spin"]);
    assert_eq!(code, 1, "{out}");
    assert!(field(&out, "idleCpuPercent") > 50.0, "{out}");
}

#[test]
fn an_app_still_starting_up_is_given_time_to_go_quiet() {
    // Busy for three seconds, then idle: the minimum wait alone would catch it mid-startup.
    let started = std::time::Instant::now();
    let (code, out, err) = weigh(&["--settle-max", "20"], &["warmup", "3"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(field(&out, "idleCpuPercent") < 0.5, "{out}");
    assert!(started.elapsed().as_secs_f64() > 3.0, "it has to have waited for the warm-up to end");
    assert!(started.elapsed().as_secs_f64() < 12.0, "and stopped waiting soon after it went quiet");
    assert!(!out.contains("still busy"), "{out}");
}

#[test]
fn an_app_that_never_goes_quiet_is_weighed_anyway_and_says_so() {
    let (code, out, _) = weigh(&["--settle-max", "2"], &["spin"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("still busy after 2 s"), "{out}");
}

#[test]
fn child_processes_are_weighed_too() {
    let (code, out, _) = weigh(&[], &["family", "20"]);
    assert_eq!(code, 1, "{out}");
    assert_eq!(field(&out, "processes"), 2.0);
    assert!(field(&out, "privateBytes") > 19.0 * MB as f64);
}

// Review Focus 4
#[test]
fn an_app_that_exits_is_an_error_not_a_pass() {
    let (code, out, err) = weigh(&[], &["quit"]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(err.contains("exited"), "{err}");
    assert!(out.is_empty(), "no scorecard for something that was never weighed");
}

// Review Focus 5
#[test]
fn a_launcher_that_leaves_is_followed_to_its_child() {
    let (code, out, err) = weigh(&[], &["launcher", "20"]);
    assert_eq!(code, 1, "{out}{err}");
    assert_eq!(field(&out, "processes"), 1.0);
    assert!(field(&out, "privateBytes") > 19.0 * MB as f64);
}

#[test]
fn nothing_is_left_running_afterwards() {
    let marker = format!("{}", std::process::id() as u64 * 1000 + 7);
    let _ = weigh(&[], &["family", marker.as_str()]); // "marker MB" overflows malloc harmlessly; it tags the command line
    let ps = Command::new("ps").args(["-eo", "args"]).output().unwrap();
    assert!(!String::from_utf8_lossy(&ps.stdout).contains(&marker), "helper still running");
}

// Review Focus 5
#[test]
fn paths_with_spaces_and_app_arguments() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("my apps");
    std::fs::create_dir_all(&dir).unwrap();
    let app = dir.join("little app");
    std::fs::copy(helper(), &app).unwrap();
    let record = dir.join("got.txt");
    let _ = std::fs::remove_file(&record);
    let out = scale(&["weigh", app.to_str().unwrap(), "--settle", "0.5", "--sample", "0.5", "--", "args", record.to_str().unwrap(), "--json", "two words"]);
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(std::fs::read_to_string(&record).unwrap(), "--json\ntwo words\n");
    assert!(String::from_utf8_lossy(&out.stdout).contains("under budget"));
}

#[test]
fn file_only_weighs_without_starting_anything() {
    let h = helper().to_str().unwrap();
    let out = scale(&["weigh", h, "--file-only", "--max-file", "1kb"]);
    assert_eq!(out.status.code(), Some(1));
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("OVER  file"), "{text}");
    assert!(!text.contains("  memory"), "{text}");
    let ok = scale(&["weigh", h, "--file-only"]);
    assert_eq!(ok.status.code(), Some(0));
}

#[test]
fn ship_counts_the_whole_folder() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("bundle");
    std::fs::create_dir_all(dir.join("data")).unwrap();
    std::fs::write(dir.join("app.bin"), vec![0u8; 300_000]).unwrap();
    std::fs::write(dir.join("data/big.dat"), vec![0u8; 900_000]).unwrap();
    let out = scale(&["weigh", dir.join("app.bin").to_str().unwrap(), "--ship", dir.to_str().unwrap(), "--file-only", "--json"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(field(&String::from_utf8_lossy(&out.stdout), "fileBytes"), 1_200_000.0);
}

#[test]
fn attach_to_a_running_app_and_leave_it_alone() {
    let mut child = Command::new(helper()).args(["hog", "1"]).spawn().unwrap();
    let pid = child.id().to_string();
    let out = scale(&["weigh", "--pid", &pid, "--settle", "0.2", "--sample", "0.5", "--json"]);
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(String::from_utf8_lossy(&out.stdout).contains("\"fileBytes\": null"));
    assert!(child.try_wait().unwrap().is_none(), "attached app must still be running");
    child.kill().unwrap();
    child.wait().unwrap();
    let gone = scale(&["weigh", "--pid", &pid, "--settle", "0", "--sample", "0.2"]);
    assert_eq!(gone.status.code(), Some(2));
}

#[test]
fn usage_errors_and_missing_apps_exit_2() {
    assert_eq!(scale(&[]).status.code(), Some(2));
    assert_eq!(scale(&["weigh", "/no/such/app"]).status.code(), Some(2));
    assert_eq!(scale(&["weigh", helper().to_str().unwrap(), "--max-file", "lots"]).status.code(), Some(2));
    assert_eq!(scale(&["--help"]).status.code(), Some(0));
}

#[test]
fn onemeg_json_sets_the_budget_and_a_broken_one_is_an_error() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("with-config");
    std::fs::create_dir_all(&dir).unwrap();
    let run = |args: &[&str]| Command::new(env!("CARGO_BIN_EXE_onemeg")).args(args).current_dir(&dir).output().unwrap();
    let h = helper().to_str().unwrap();
    std::fs::write(dir.join("onemeg.json"), r#"{ "maxFile": "1kb" }"#).unwrap();
    assert_eq!(run(&["weigh", h, "--file-only"]).status.code(), Some(1));
    assert_eq!(run(&["weigh", h, "--file-only", "--max-file", "1mb"]).status.code(), Some(0));
    std::fs::write(dir.join("onemeg.json"), "{ maxFile: ").unwrap();
    assert_eq!(run(&["weigh", h, "--file-only"]).status.code(), Some(2));
}

const POKE: &str = "kill -USR1 $ONEMEG_PID && sleep 0.8";

#[test]
fn without_a_task_only_the_peak_is_added() {
    let (code, out, err) = weigh(&[], &["hog", "2"]);
    assert_eq!(code, 0, "{out}{err}");
    let peak = field(&out, "peakPrivateBytes");
    assert!(peak >= field(&out, "privateBytes") && peak < 4.0 * MB as f64, "{out}");
    assert!(out.contains("\"keptBytes\": null") && out.contains("\"freezeMs\": null"), "{out}");
    let judged = &out[..out.find("\"notChecked\"").unwrap()];
    assert!(judged.contains("\"metric\": \"peak\"") && !judged.contains("\"metric\": \"kept\""), "{out}");
}

#[test]
fn memory_taken_for_a_task_and_given_back_shows_as_peak_not_as_kept() {
    let (code, out, err) = weigh(&["--task", POKE, "--max-peak", "64mb"], &["burst", "30"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(field(&out, "peakPrivateBytes") > 29.0 * MB as f64, "{out}");
    assert!(field(&out, "privateBytes") < 3.0 * MB as f64, "{out}");
    assert!(field(&out, "keptBytes") < 0.5 * MB as f64, "{out}");
    assert!(field(&out, "afterTaskBytes") < 3.0 * MB as f64, "{out}");
}

#[test]
fn a_peak_over_the_class_fails_even_when_the_app_is_small_at_rest() {
    let (code, out, _) = weigh(&["--task", POKE], &["burst", "30"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("{ \"metric\": \"peak\"") && out.contains("\"metric\": \"memory\", \"value\""), "{out}");
    let over: Vec<&str> = out.lines().filter(|l| l.contains("\"pass\": false") && l.contains("metric")).collect();
    assert_eq!(over.len(), 1, "only the peak is over: {out}");
    assert!(over[0].contains("\"peak\""), "{out}");
}

#[test]
fn memory_not_given_back_after_the_task_is_kept_and_fails() {
    let (code, out, _) = weigh(&["--task", POKE, "--max-peak", "64mb"], &["leak", "8"]);
    assert_eq!(code, 1, "{out}");
    let kept = field(&out, "keptBytes");
    assert!(kept > 7.5 * MB as f64 && kept < 9.0 * MB as f64, "{out}");
    // the idle reading was taken before the task, so it is still the small one
    assert!(field(&out, "privateBytes") < 3.0 * MB as f64, "{out}");
    let over: Vec<&str> = out.lines().filter(|l| l.contains("\"pass\": false") && l.contains("metric")).collect();
    assert_eq!(over.len(), 1, "{out}");
    assert!(over[0].contains("\"kept\""), "{out}");
    // the human can allow it
    let (code, out, _) = weigh(&["--task", POKE, "--max-peak", "64mb", "--max-kept", "16mb"], &["leak", "8"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_roomier_class_lets_a_bigger_app_pass() {
    let (code, out, _) = weigh(&[], &["hog", "20"]);
    assert_eq!(code, 1, "{out}");
    let (code, out, _) = weigh(&["--class", "document"], &["hog", "20"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("\"class\": \"document\""), "{out}");
    let (code, _, err) = weigh(&["--class", "heavyweight"], &["hog", "1"]);
    assert_eq!(code, 2);
    assert!(err.contains("utility, document, media, studio"), "{err}");
}

#[test]
fn a_task_that_fails_runs_too_long_or_kills_the_app_is_an_error_not_a_reading() {
    let (code, _, err) = weigh(&["--task", "exit 4"], &["hog", "1"]);
    assert_eq!(code, 2);
    assert!(err.contains("the task failed"), "{err}");
    let (code, _, err) = weigh(&["--task", "sleep 30", "--task-timeout", "1"], &["hog", "1"]);
    assert_eq!(code, 2);
    assert!(err.contains("still running after 1 s"), "{err}");
    let (code, _, err) = weigh(&["--task", POKE], &["diehard"]);
    assert_eq!(code, 2);
    assert!(err.contains("exited while the task was running"), "{err}");
}

#[test]
fn the_task_and_class_can_come_from_the_config_file() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("with-config");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("onemeg.json"), r#"{ "class": "document", "task": "kill -USR1 $ONEMEG_PID && sleep 0.8", "settle": 0.6, "settleMax": 0.6, "sample": 1 }"#).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_onemeg")).args(["weigh", helper().to_str().unwrap(), "--json", "--", "burst", "30"]).current_dir(&dir).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{text}{}", String::from_utf8_lossy(&out.stderr));
    assert!(text.contains("\"class\": \"document\""), "{text}");
    assert!(field(&text, "peakPrivateBytes") > 29.0 * MB as f64, "{text}");
}

#[test]
fn the_classes_command_prints_the_table() {
    let out = scale(&["classes"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0));
    assert!(text.contains("utility") && text.contains("document") && text.contains("media"), "{text}");
}

fn running(needle: &str) -> bool {
    std::fs::read_dir("/proc").unwrap().flatten().any(|e| std::fs::read(e.path().join("cmdline")).map(|c| String::from_utf8_lossy(&c).replace('\0', " ").contains(needle)).unwrap_or(false))
}

#[test]
fn a_task_that_is_stopped_takes_everything_it_started_with_it() {
    // The shell stays as the parent, so each sleep is a child of the task, not the task
    // itself. A child left behind would also hold the scale's output open, so the scale
    // has to come back long before the sleep would end.
    let started = std::time::Instant::now();
    let (code, _, err) = weigh(&["--task", "sleep 97.31; true", "--task-timeout", "1"], &["hog", "1"]);
    assert_eq!(code, 2);
    assert!(err.contains("still running after 1 s"), "{err}");
    assert!(!running("sleep 97.31"), "the task's child was left running");
    // the same when the app dies under the task
    let (code, _, err) = weigh(&["--task", "kill -USR1 $ONEMEG_PID; sleep 97.32; true"], &["diehard"]);
    assert_eq!(code, 2, "{err}");
    assert!(!running("sleep 97.32"), "the task's child was left running");
    assert!(started.elapsed().as_secs() < 40, "the scale waited for a task it had stopped");
}

#[test]
fn a_helper_the_task_leaves_running_is_stopped_and_the_scorecard_says_so() {
    // The task ends well, but leaves a sleep in the background. Left alone it could go on
    // working the app, and it would outlive the scale.
    let started = std::time::Instant::now();
    let (code, out, err) = weigh(&["--task", "sleep 97.41 & true"], &["hog", "1"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("the task left 1 process running"), "{out}");
    assert!(!running("sleep 97.41"), "the task's helper was left running");
    assert!(started.elapsed().as_secs() < 40, "the scale waited for the helper");
    // a task that cleans up after itself gets no such note
    let (code, out, err) = weigh(&["--task", "sleep 0.2"], &["hog", "1"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("left"), "{out}");
}

#[test]
fn a_config_file_that_is_there_but_cannot_be_read_is_an_error() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("with-unreadable-config");
    // A folder where the file should be: it exists, and reading it fails.
    std::fs::create_dir_all(dir.join("onemeg.json")).unwrap();
    let h = helper().to_str().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_onemeg")).args(["weigh", h, "--file-only"]).current_dir(&dir).output().unwrap();
    assert_eq!(out.status.code(), Some(2), "{}", String::from_utf8_lossy(&out.stdout));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("onemeg.json") && err.contains("could not be read"), "{err}");
}

#[test]
fn readings_that_were_not_taken_are_named_with_the_reason() {
    // Linux has no way yet to time a window, so two of the class's limits go unchecked.
    let (code, out, err) = weigh(&["--task", POKE], &["burst", "4"]);
    assert_eq!(code, 0, "{out}{err}");
    let at = out.find("\"notChecked\"").unwrap_or_else(|| panic!("no notChecked in {out}"));
    let list = &out[at..out[at..].find(']').map(|e| at + e).unwrap()];
    assert!(list.contains("\"startup\"") && list.contains("\"freeze\""), "{list}");
    assert!(list.contains("300 ms") && list.contains("100 ms"), "the limits that went unchecked: {list}");
    assert!(!list.contains("\"kept\""), "kept was measured: {list}");
    // without a task, kept joins them
    let (_, out, _) = weigh(&[], &["hog", "1"]);
    let at = out.find("\"notChecked\"").unwrap();
    assert!(out[at..].contains("\"kept\"") && out[at..].contains("--task"), "{out}");
    // and the scorecard for people says it too
    let h = helper().to_str().unwrap();
    let text = scale(&["weigh", h, "--settle", "0.6", "--settle-max", "0.6", "--sample", "1", "--", "hog", "1"]);
    let text = String::from_utf8_lossy(&text.stdout).into_owned();
    assert!(text.contains("not checked: kept") && text.contains("not checked: freeze, startup"), "{text}");
    // only the file: nothing else was looked at, and it says so once
    let text = scale(&["weigh", h, "--file-only"]);
    let text = String::from_utf8_lossy(&text.stdout).into_owned();
    assert!(text.contains("not checked: memory, peak, kept, idle CPU, freeze, startup"), "{text}");
}

#[test]
fn a_saved_result_can_be_compared_with() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("compare");
    std::fs::create_dir_all(&dir).unwrap();
    let saved = dir.join("last.json");
    let saved = saved.to_str().unwrap();
    let (code, _, err) = weigh(&["--save", saved], &["hog", "2"]);
    assert_eq!(code, 0, "{err}");
    let run = |file: &str, mb: &str| {
        let out = Command::new(env!("CARGO_BIN_EXE_onemeg"))
            .args(["weigh", helper().to_str().unwrap(), "--settle", "0.6", "--settle-max", "0.6", "--sample", "1", "--compare", file, "--", "hog", mb])
            .output()
            .unwrap();
        (out.status.code(), String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned())
    };
    let (code, text, _) = run(saved, "6");
    assert_eq!(code, Some(0), "{text}");
    let line = |name: &str| text.lines().find(|l| l.contains(name)).unwrap().to_string();
    assert!(line("file").ends_with("same"), "{text}");
    let gained = line("memory").rsplit('+').next().unwrap().to_string();
    assert!(gained.starts_with("3.9") || gained.starts_with("4.0"), "{text}");
    let (code, _, err) = run("/no/such/file", "1");
    assert!(code == Some(2) && err.contains("--compare"), "{err}");
}

#[test]
fn settings_that_cannot_work_are_errors_not_crashes() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("bad-settings");
    std::fs::create_dir_all(&dir).unwrap();
    for json in [r#"{ "settle": -1 }"#, r#"{ "sample": 0 }"#, r#"{ "class": "utility" } more"#, r#"{ "maxCpu": "nan" }"#] {
        std::fs::write(dir.join("onemeg.json"), json).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_onemeg")).args(["weigh", "/bin/sleep", "--", "5"]).current_dir(&dir).output().unwrap();
        assert_eq!(out.status.code(), Some(2), "{json}: {}", String::from_utf8_lossy(&out.stderr));
    }
}
