//! Other systems: the file can be weighed, the running app cannot yet.

use super::{Proc, Stat};
use std::io;
use std::path::Path;
use std::process::Child;
use std::time::Duration;

pub struct Launched {
    pub child: Child,
    pub group: u32,
    pub startup: Option<Duration>,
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
