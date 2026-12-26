//! Linux: everything comes from /proc.

use super::{Proc, Stat};
use std::fs;
use std::io;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

extern "C" {
    fn sysconf(name: i32) -> i64;
    fn kill(pid: i32, sig: i32) -> i32;
}

const SC_CLK_TCK: i32 = 2;
const SC_PAGESIZE: i32 = 30;
const SIGKILL: i32 = 9;

pub struct Launched {
    pub child: Child,
    pub group: u32,
    pub startup: Option<Duration>,
    pub startup_gave_up: bool,
}

/// Start the app in a process group of its own so its whole family can be found later.
pub fn launch(app: &Path, args: &[String]) -> io::Result<Launched> {
    let child = Command::new(app)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()?;
    let group = child.id();
    Ok(Launched { child, group, startup: None, startup_gave_up: false })
}

struct StatLine {
    state: char,
    ppid: u32,
    group: u32,
    ticks: u64,
    /// Clock ticks after boot at which the process started.
    started: u64,
}

fn stat_line(pid: u32) -> Option<StatLine> {
    let text = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // "pid (name) S ppid pgrp ..." and the name may contain spaces and brackets.
    let rest = &text[text.rfind(')')? + 1..];
    let f: Vec<&str> = rest.split_whitespace().collect();
    Some(StatLine {
        state: f.first()?.chars().next()?,
        ppid: f.get(1)?.parse().ok()?,
        group: f.get(2)?.parse().ok()?,
        ticks: f.get(11)?.parse::<u64>().ok()? + f.get(12)?.parse::<u64>().ok()?,
        started: f.get(19).and_then(|v| v.parse().ok()).unwrap_or(0),
    })
}

pub fn procs() -> io::Result<Vec<Proc>> {
    let mut out = Vec::new();
    for entry in fs::read_dir("/proc")? {
        let Ok(entry) = entry else { continue };
        let Some(pid) = entry.file_name().to_str().and_then(|s| s.parse::<u32>().ok()) else { continue };
        let Some(line) = stat_line(pid) else { continue };
        if line.state == 'Z' || line.state == 'X' {
            continue; // exited, waiting to be collected
        }
        out.push(Proc { pid, ppid: line.ppid, group: line.group, started: line.started });
    }
    Ok(out)
}

fn kb_field(text: &str, key: &str) -> Option<u64> {
    text.lines()
        .find(|l| l.starts_with(key))
        .and_then(|l| l[key.len()..].split_whitespace().next())
        .and_then(|n| n.parse::<u64>().ok())
        .map(|kb| kb * 1024)
}

fn stat(pid: u32) -> Option<Stat> {
    let line = stat_line(pid)?;
    let tick = unsafe { sysconf(SC_CLK_TCK) }.max(1) as u64;
    let cpu = Duration::from_millis(line.ticks * 1000 / tick);
    let status = fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
    let peak = kb_field(&status, "VmHWM:");

    if let Ok(rollup) = fs::read_to_string(format!("/proc/{pid}/smaps_rollup")) {
        let field = |k| kb_field(&rollup, k).unwrap_or(0);
        let private = field("Private_Clean:") + field("Private_Dirty:") + field("Private_Hugetlb:") + field("Swap:");
        let resident = field("Rss:");
        return Some(Stat { private, resident, peak: peak.unwrap_or(resident), committed: None, exact: true, cpu, cycles: None, core_cycles: None });
    }
    // Older kernels: resident minus shared is close, but counts shared file pages differently.
    let statm = fs::read_to_string(format!("/proc/{pid}/statm")).ok()?;
    let n: Vec<u64> = statm.split_whitespace().filter_map(|s| s.parse().ok()).collect();
    let page = unsafe { sysconf(SC_PAGESIZE) }.max(1) as u64;
    let resident = n.get(1)? * page;
    let private = resident.saturating_sub(n.get(2)? * page);
    Some(Stat { private, resident, peak: peak.unwrap_or(resident), committed: None, exact: false, cpu, cycles: None, core_cycles: None })
}

pub fn stats(pids: &[u32]) -> Vec<(u32, Stat)> {
    pids.iter().filter_map(|&pid| stat(pid).map(|s| (pid, s))).collect()
}

pub fn terminate(pid: u32) {
    unsafe {
        kill(pid as i32, SIGKILL);
    }
}

pub const MEMORY_SOURCE: &str = "private pages in RAM plus swap, from /proc/<pid>/smaps_rollup";

/// Windows cannot be asked here, so freezes are not timed.
pub const SEES_WINDOWS: bool = false;

/// There is no window to wait for, so startup is not timed.
pub const TIMES_STARTUP: bool = false;

pub fn windows_of(_pids: &[u32]) -> Vec<usize> {
    Vec::new()
}

pub fn ping(_window: usize, _give_up: Duration) -> Option<Duration> {
    None
}

/// The command a task is run with, in a process group of its own so that everything
/// it starts can be found and stopped with it.
pub fn shell(command: &str) -> Command {
    let mut c = Command::new("sh");
    c.arg("-c").arg(command).process_group(0);
    c
}

/// The process group a task started by `shell` runs in.
pub fn task_group(task: &Child) -> u32 {
    task.id()
}

pub fn cpu_source() -> &'static str {
    "clock ticks of 10 ms, from /proc/<pid>/stat"
}
