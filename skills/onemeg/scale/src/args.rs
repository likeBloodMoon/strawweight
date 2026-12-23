//! Command line.

use crate::budget::{self, Budget};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub const USAGE: &str = "usage: onemeg weigh <app> [options] [-- <arguments for the app>]

Starts the app, lets it settle, then weighs it and everything it started.
Exits 1 when it is over budget.

  <app>                  the program to weigh
  --ship <folder>        count every file in this folder as the shipped size
                         (use when the app needs more than its one file)
  --file-only            weigh the file, do not start the app
  --pid <id>             weigh an app that is already running

  --max-file <size>      shipped size allowed         (default 1mb)
  --max-memory <size>    idle memory allowed          (default 10mb)
  --max-cpu <percent>    idle CPU allowed, of one core (default 0.5)
  --max-startup <ms>     time to first idle allowed   (default: reported only)

  --settle <seconds>     wait at least this long before measuring (default 5)
  --settle-max <seconds> keep waiting while the app is still busy, up to
                         this long in total           (default 30)
  --sample <seconds>     how long to measure          (default 5)
  --keep                 leave the app running afterwards
  --json                 print the result as JSON
  -h, --help             this text
  -v, --version          version

Budgets can also live in onemeg.json in the folder you run from:
{ \"maxFile\": \"1mb\", \"maxMemory\": \"10mb\", \"maxCpu\": 0.5, \"maxStartup\": 300 }
Flags win over the file.";

#[derive(Debug, Default, PartialEq)]
pub struct Args {
    pub app: Option<PathBuf>,
    pub app_args: Vec<String>,
    pub ship: Option<PathBuf>,
    pub pid: Option<u32>,
    pub file_only: bool,
    pub keep: bool,
    pub json: bool,
    pub settle: Option<f64>,
    pub settle_max: Option<f64>,
    pub sample: Option<f64>,
    pub max_file: Option<u64>,
    pub max_memory: Option<u64>,
    pub max_cpu: Option<f64>,
    pub max_startup_ms: Option<u64>,
}

#[derive(Debug, PartialEq)]
pub enum Command {
    Weigh(Args),
    Help,
    Version,
}

fn number<T: std::str::FromStr>(flag: &str, text: &str) -> Result<T, String> {
    text.parse::<T>().map_err(|_| format!("{flag} needs a number, got \"{text}\""))
}

pub fn parse(argv: &[String]) -> Result<Command, String> {
    let mut it = argv.iter();
    match it.next().map(String::as_str) {
        None => return Err("nothing to weigh".into()),
        Some("-h" | "--help" | "help") => return Ok(Command::Help),
        Some("-v" | "--version") => return Ok(Command::Version),
        Some("weigh") => {}
        Some(other) => return Err(format!("unknown command \"{other}\" (the command is: onemeg weigh <app>)")),
    }
    let mut a = Args::default();
    while let Some(arg) = it.next() {
        let (flag, inline) = match arg.split_once('=') {
            Some((f, v)) if f.starts_with("--") => (f, Some(v.to_string())),
            _ => (arg.as_str(), None),
        };
        let mut value = |name: &str| -> Result<String, String> {
            inline.clone().or_else(|| it.next().cloned()).ok_or_else(|| format!("{name} needs a value"))
        };
        match flag {
            "--" => {
                a.app_args = it.cloned().collect();
                break;
            }
            "-h" | "--help" => return Ok(Command::Help),
            "-v" | "--version" => return Ok(Command::Version),
            "--file-only" => a.file_only = true,
            "--keep" => a.keep = true,
            "--json" => a.json = true,
            "--ship" => a.ship = Some(PathBuf::from(value("--ship")?)),
            "--pid" => a.pid = Some(number("--pid", &value("--pid")?)?),
            "--settle" => a.settle = Some(number("--settle", &value("--settle")?)?),
            "--settle-max" => a.settle_max = Some(number("--settle-max", &value("--settle-max")?)?),
            "--sample" => a.sample = Some(number("--sample", &value("--sample")?)?),
            "--max-file" => a.max_file = Some(budget::parse_size(&value("--max-file")?)?),
            "--max-memory" => a.max_memory = Some(budget::parse_size(&value("--max-memory")?)?),
            "--max-cpu" => a.max_cpu = Some(number("--max-cpu", &value("--max-cpu")?)?),
            "--max-startup" => a.max_startup_ms = Some(number("--max-startup", &value("--max-startup")?)?),
            f if f.starts_with('-') => return Err(format!("unknown option {f}")),
            _ if a.app.is_none() => a.app = Some(PathBuf::from(arg)),
            _ => return Err(format!("one app at a time (put the app's own arguments after --): \"{arg}\"")),
        }
    }
    if a.app.is_none() && a.pid.is_none() {
        return Err("nothing to weigh".into());
    }
    if a.file_only && a.app.is_none() && a.ship.is_none() {
        return Err("--file-only needs the app's path".into());
    }
    for (name, v) in [("--settle", a.settle), ("--settle-max", a.settle_max), ("--sample", a.sample)] {
        if let Some(v) = v {
            if !(v.is_finite() && v >= 0.0) {
                return Err(format!("{name} must be zero or more seconds"));
            }
        }
    }
    if a.sample == Some(0.0) {
        return Err("--sample must be more than zero seconds".into());
    }
    Ok(Command::Weigh(a))
}

/// How long to wait and how long to measure, in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Timing {
    /// Wait at least this long after starting the app.
    pub settle: f64,
    /// Keep waiting while the app is still busy, up to this long in total.
    pub settle_max: f64,
    pub sample: f64,
}

/// Defaults, then onemeg.json, then flags.
pub fn resolve(a: &Args, config: &BTreeMap<String, String>) -> Result<(Budget, Timing), String> {
    let mut b = Budget::default();
    let mut settle = budget::DEFAULT_SETTLE;
    let mut settle_max = budget::DEFAULT_SETTLE_MAX;
    let mut sample = budget::DEFAULT_SAMPLE;
    for (key, value) in config {
        let bad = |_| format!("onemeg.json: \"{key}\" has a value that cannot be read: {value}");
        match key.as_str() {
            "maxFile" => b.max_file = budget::parse_size(value).map_err(bad)?,
            "maxMemory" => b.max_memory = budget::parse_size(value).map_err(bad)?,
            "maxCpu" => b.max_cpu = value.parse().map_err(|_| bad(String::new()))?,
            "maxStartup" => b.max_startup_ms = Some(value.parse().map_err(|_| bad(String::new()))?),
            "settle" => settle = value.parse().map_err(|_| bad(String::new()))?,
            "settleMax" => settle_max = value.parse().map_err(|_| bad(String::new()))?,
            "sample" => sample = value.parse().map_err(|_| bad(String::new()))?,
            other => return Err(format!("onemeg.json: unknown setting \"{other}\"")),
        }
    }
    if let Some(v) = a.max_file { b.max_file = v }
    if let Some(v) = a.max_memory { b.max_memory = v }
    if let Some(v) = a.max_cpu { b.max_cpu = v }
    if a.max_startup_ms.is_some() { b.max_startup_ms = a.max_startup_ms }
    let settle = a.settle.unwrap_or(settle);
    // Never less than the minimum wait.
    let settle_max = a.settle_max.unwrap_or(settle_max).max(settle);
    Ok((b, Timing { settle, settle_max, sample: a.sample.unwrap_or(sample) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }
    fn weigh(s: &str) -> Args {
        match parse(&argv(s)).unwrap() {
            Command::Weigh(a) => a,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn app_and_flags() {
        let a = weigh("weigh app.exe --max-memory 5mb --max-file=800kb --settle 2 --json");
        assert_eq!(a.app, Some(PathBuf::from("app.exe")));
        assert_eq!(a.max_memory, Some(5 * budget::MB));
        assert_eq!(a.max_file, Some(800 * budget::KB));
        assert_eq!(a.settle, Some(2.0));
        assert!(a.json);
    }

    #[test]
    fn everything_after_double_dash_goes_to_the_app() {
        let a = weigh("weigh app.exe --keep -- --json --pid 5 file.txt");
        assert!(a.keep && !a.json && a.pid.is_none());
        assert_eq!(a.app_args, vec!["--json", "--pid", "5", "file.txt"]);
    }

    #[test]
    fn help_version_and_mistakes() {
        assert_eq!(parse(&argv("--help")).unwrap(), Command::Help);
        assert_eq!(parse(&argv("weigh app --help")).unwrap(), Command::Help);
        assert_eq!(parse(&argv("-v")).unwrap(), Command::Version);
        assert!(parse(&[]).is_err());
        assert!(parse(&argv("weigh")).is_err());
        assert!(parse(&argv("app.exe")).is_err());
        assert!(parse(&argv("weigh a b")).is_err());
        assert!(parse(&argv("weigh a --max-file")).is_err());
        assert!(parse(&argv("weigh a --max-file lots")).is_err());
        assert!(parse(&argv("weigh a --frobnicate")).is_err());
        assert!(parse(&argv("weigh a --sample 0")).is_err());
        assert!(parse(&argv("weigh --file-only")).is_err());
    }

    #[test]
    fn pid_alone_is_enough() {
        let a = weigh("weigh --pid 4242");
        assert_eq!(a.pid, Some(4242));
        assert_eq!(a.app, None);
    }

    #[test]
    fn flags_win_over_the_config_file() {
        let config = budget::parse_flat_json(r#"{ "maxFile": "2mb", "maxMemory": "20mb", "maxStartup": 300, "settle": 1 }"#).unwrap();
        let (b, t) = resolve(&weigh("weigh a --max-memory 5mb"), &config).unwrap();
        assert_eq!(b.max_file, 2 * budget::MB);
        assert_eq!(b.max_memory, 5 * budget::MB);
        assert_eq!(b.max_startup_ms, Some(300));
        assert_eq!((t.settle, t.settle_max, t.sample), (1.0, budget::DEFAULT_SETTLE_MAX, budget::DEFAULT_SAMPLE));
        let (_, t) = resolve(&weigh("weigh a --settle 8 --settle-max 2"), &BTreeMap::new()).unwrap();
        assert_eq!(t.settle_max, 8.0, "the longest wait is never shorter than the minimum");
        assert!(resolve(&weigh("weigh a"), &budget::parse_flat_json(r#"{ "maxFiel": "2mb" }"#).unwrap()).is_err());
    }
}
