//! Other systems: the file can be weighed, the running app cannot yet.

use super::{Proc, Stat};
use std::io;
use std::path::Path;
use std::process::{Child, Command};
use std::time::Duration;

pub struct Launched {
    pub child: Child,
    pub group: u32,
    pub startup: Option<Duration>,
    pub startup_gave_up: bool,
}

fn no() -> io::Error {
    io::Error::new(io::ErrorKind::Unsupported, "measuring a running app is only implemented for Windows and Linux so far; use --file-only here")
}

pub fn launch(_app: &Path, _args: &[String]) -> io::Result<Launched> {
    Err(no())
}

pub fn procs() -> io::Result<Vec<Proc>> {
    Err(no())
}

pub fn stats(_pids: &[u32]) -> Vec<(u32, Stat)> {
    Vec::new()
}

pub fn terminate(_pid: u32) {}

pub const MEMORY_SOURCE: &str = "not measured on this system";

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

/// The command a task is run with.
pub fn shell(command: &str) -> Command {
    let mut c = Command::new("sh");
    c.arg("-c").arg(command);
    c
}

/// Tasks have no process group here; their children are found through their parents.
pub fn task_group(_task: &Child) -> u32 {
    0
}

pub fn cpu_source() -> &'static str {
    "not measured on this system"
}
