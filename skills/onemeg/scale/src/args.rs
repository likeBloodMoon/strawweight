//! Command line.

use crate::budget::{self, Budget, From};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub const USAGE: &str = "usage: onemeg weigh <app> [options] [-- <arguments for the app>]
       onemeg classes

weigh starts the app, lets it settle, then weighs it and everything it started.
Given a task, it also weighs the app at work. Exits 1 when it is over budget.
classes prints the weight classes and their limits.

  <app>                  the program to weigh
  --ship <folder>        count every file in this folder as the shipped size
                         (use when the app needs more than its one file)
  --file-only            weigh the file, do not start the app
  --pid <id>             weigh an app that is already running

  --class <name>         the weight class to judge against: utility (default),
                         document, media or studio. Each sets every limit below.
  --task <command>       after the idle reading, run this command to make the app
                         work, then weigh what it peaked at and what it kept.
                         The command sees the app's process id in ONEMEG_PID.

  --max-file <size>      shipped size allowed
  --max-memory <size>    idle memory allowed
  --max-peak <size>      most memory allowed at any moment
  --max-kept <size>      extra memory allowed to remain after the task
  --max-cpu <percent>    idle CPU allowed, of one core (default 0.5)
  --max-freeze <ms>      longest the window may go without answering
                         (default 100, Windows only)
  --max-startup <ms>     time from launch to a window ready for input
                         (Windows only)

  --settle <seconds>     wait at least this long before measuring (default 5)
  --settle-max <seconds> keep waiting while the app is still busy, up to
                         this long in total           (default 30)
  --sample <seconds>     how long to measure          (default 5)
  --task-timeout <seconds> give up on the task after this long (default 120)
  --keep                 leave the app running afterwards
  --save <file>          also write the result to a file, as JSON
  --compare <file>       show what each reading gained since a saved result
  --json                 print the result as JSON
  -h, --help             this text
  -v, --version          version

The class, single limits and the task can also live in onemeg.json in the
folder you run from:
{ \"class\": \"document\", \"maxMemory\": \"30mb\", \"task\": \"scripts/open-big-file.cmd\" }
Flags win over the file. A single limit wins over the class. Raising the idle
memory raises the peak by as much, unless the peak is set too.";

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
    pub class: Option<String>,
    pub task: Option<String>,
    pub task_timeout: Option<f64>,
    pub max_peak: Option<u64>,
    pub max_kept: Option<u64>,
    pub max_freeze_ms: Option<u64>,
    pub save: Option<PathBuf>,
    pub compare: Option<PathBuf>,
}

#[derive(Debug, PartialEq)]
pub enum Command {
    Weigh(Box<Args>),
    Classes,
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
        Some("classes") => return Ok(Command::Classes),
        Some("weigh") => {}
        Some(other) => return Err(format!("unknown command \"{other}\" (the command is: onemeg weigh <app>)")),
    }
    let mut a = Args::default();
    while let Some(arg) = it.next() {
        let (flag, inline) = match arg.split_once('=') {
            Some((f, v)) if f.starts_with("--") => (f, Some(v.to_string())),
            _ => (arg.as_str(), None),
        };
        let mut value = |name: &str| -> Result<String, String> { inline.clone().or_else(|| it.next().cloned()).ok_or_else(|| format!("{name} needs a value")) };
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
            "--max-peak" => a.max_peak = Some(budget::parse_size(&value("--max-peak")?)?),
            "--max-kept" => a.max_kept = Some(budget::parse_size(&value("--max-kept")?)?),
            "--max-freeze" => a.max_freeze_ms = Some(number("--max-freeze", &value("--max-freeze")?)?),
            "--save" => a.save = Some(PathBuf::from(value("--save")?)),
            "--compare" => a.compare = Some(PathBuf::from(value("--compare")?)),
            "--class" => a.class = Some(value("--class")?),
            "--task" => a.task = Some(value("--task")?),
            "--task-timeout" => a.task_timeout = Some(number("--task-timeout", &value("--task-timeout")?)?),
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
    Ok(Command::Weigh(Box::new(a)))
}

/// How long to wait and how long to measure, in seconds, and the task to run in between.
#[derive(Debug, Clone, PartialEq)]
pub struct Timing {
    /// Wait at least this long after starting the app.
    pub settle: f64,
    /// Keep waiting while the app is still busy, up to this long in total.
    pub settle_max: f64,
    pub sample: f64,
    /// A command that makes the app work, run after the idle reading.
    pub task: Option<String>,
    pub task_timeout: f64,
}

fn unknown_class(name: &str) -> String {
    let names: Vec<&str> = budget::CLASSES.iter().map(|c| c.name).collect();
    format!("there is no class \"{name}\" (the classes are: {})", names.join(", "))
}

/// A length of time in seconds that can really be waited for.
fn seconds(name: &str, v: f64) -> Result<f64, String> {
    if (0.0..=86_400.0).contains(&v) {
        Ok(v)
    } else {
        Err(format!("{name} must be from 0 to 86400 seconds, got {v}"))
    }
}

/// The class first, then single limits from onemeg.json, then flags.
pub fn resolve(a: &Args, config: &BTreeMap<String, String>) -> Result<(Budget, Timing), String> {
    let class_name = a.class.clone().or_else(|| config.get("class").cloned()).unwrap_or_else(|| budget::DEFAULT_CLASS.to_string());
    let class = budget::class(&class_name).ok_or_else(|| unknown_class(&class_name))?;
    let mut b = Budget::of(class);
    let mut t = Timing { settle: budget::DEFAULT_SETTLE, settle_max: budget::DEFAULT_SETTLE_MAX, sample: budget::DEFAULT_SAMPLE, task: None, task_timeout: budget::DEFAULT_TASK_TIMEOUT };
    if config.contains_key("class") {
        b.from = From::File;
    }
    for (key, value) in config {
        let unreadable = || format!("onemeg.json: \"{key}\" has a value that cannot be read: {value}");
        let size = || budget::parse_size(value).map_err(|_| unreadable());
        let float = || value.parse::<f64>().map_err(|_| unreadable());
        let whole = || value.parse::<u64>().map_err(|_| unreadable());
        match key.as_str() {
            "class" => {}
            "task" => t.task = Some(value.clone()),
            "taskTimeout" => t.task_timeout = float()?,
            "settle" => t.settle = float()?,
            "settleMax" => t.settle_max = float()?,
            "sample" => t.sample = float()?,
            "maxFile" => b.set_file(size()?),
            "maxMemory" => b.set_memory(size()?),
            "maxPeak" => b.set_peak(size()?),
            "maxKept" => b.set_kept(size()?),
            "maxCpu" => b.set_cpu(float()?),
            "maxFreeze" => b.set_freeze(whole()?),
            "maxStartup" => b.set_startup(whole()?),
            other => return Err(format!("onemeg.json: unknown setting \"{other}\"")),
        }
    }
    if !b.own.is_empty() {
        b.from = From::File;
    }
    // Which flags were given, whether or not the file had set the same limit already.
    let flags = [a.max_file.is_some(), a.max_memory.is_some(), a.max_peak.is_some(), a.max_kept.is_some(), a.max_cpu.is_some(), a.max_freeze_ms.is_some(), a.max_startup_ms.is_some()];
    if a.class.is_some() || flags.contains(&true) {
        b.from = From::Flags;
    }
    a.max_file.into_iter().for_each(|v| b.set_file(v));
    a.max_memory.into_iter().for_each(|v| b.set_memory(v));
    a.max_peak.into_iter().for_each(|v| b.set_peak(v));
    a.max_kept.into_iter().for_each(|v| b.set_kept(v));
    a.max_cpu.into_iter().for_each(|v| b.set_cpu(v));
    a.max_freeze_ms.into_iter().for_each(|v| b.set_freeze(v));
    a.max_startup_ms.into_iter().for_each(|v| b.set_startup(v));
    if !(b.max_cpu.is_finite() && b.max_cpu >= 0.0) {
        return Err(format!("the idle CPU limit must be zero or more percent, got {}", b.max_cpu));
    }
    // More room at rest and the same peak would leave less room to work in than before.
    if !b.own.contains(&"peak") {
        b.max_peak = b.max_peak.saturating_add(b.max_memory.saturating_sub(class.max_memory));
    }
    // An app cannot peak below what it holds at rest.
    b.max_peak = b.max_peak.max(b.max_memory);

    t.settle = seconds("the time to settle", a.settle.unwrap_or(t.settle))?;
    // Never less than the minimum wait.
    t.settle_max = seconds("the longest time to settle", a.settle_max.unwrap_or(t.settle_max))?.max(t.settle);
    t.sample = seconds("the time to sample", a.sample.unwrap_or(t.sample))?;
    if t.sample == 0.0 {
        return Err("the time to sample must be more than zero seconds".into());
    }
    t.task_timeout = seconds("the task timeout", a.task_timeout.unwrap_or(t.task_timeout))?;
    if let Some(task) = &a.task {
        t.task = Some(task.clone());
    }
    Ok((b, t))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }
    fn weigh(s: &str) -> Args {
        match parse(&argv(s)).unwrap() {
            Command::Weigh(a) => *a,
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
        assert_eq!(b.max_startup_ms, 300);
        assert_eq!((t.settle, t.settle_max, t.sample), (1.0, budget::DEFAULT_SETTLE_MAX, budget::DEFAULT_SAMPLE));
        let (_, t) = resolve(&weigh("weigh a --settle 8 --settle-max 2"), &BTreeMap::new()).unwrap();
        assert_eq!(t.settle_max, 8.0, "the longest wait is never shorter than the minimum");
        assert!(resolve(&weigh("weigh a"), &budget::parse_flat_json(r#"{ "maxFiel": "2mb" }"#).unwrap()).is_err());
    }

    #[test]
    fn the_class_sets_every_limit_and_single_limits_win_over_it() {
        let (b, _) = resolve(&weigh("weigh a"), &BTreeMap::new()).unwrap();
        assert_eq!((b.class, b.max_memory), ("utility", 10 * budget::MB));
        let config = budget::parse_flat_json(r#"{ "class": "document", "maxKept": "1mb", "task": "do-work" }"#).unwrap();
        let (b, t) = resolve(&weigh("weigh a"), &config).unwrap();
        let doc = budget::class("document").unwrap();
        assert_eq!((b.class, b.max_memory, b.max_peak, b.max_kept), ("document", doc.max_memory, doc.max_peak, budget::MB));
        assert_eq!(t.task.as_deref(), Some("do-work"));
        let (b, t) = resolve(&weigh("weigh a --class media --max-peak 300mb --task other"), &config).unwrap();
        assert_eq!((b.class, b.max_peak), ("media", 300 * budget::MB));
        assert_eq!(t.task.as_deref(), Some("other"));
        assert!(resolve(&weigh("weigh a --class heavyweight"), &BTreeMap::new()).unwrap_err().contains("utility, document, media, studio"));
    }

    fn from_file(json: &str) -> Result<(Budget, Timing), String> {
        resolve(&weigh("weigh a"), &budget::parse_flat_json(json).unwrap())
    }

    #[test]
    fn raising_the_memory_at_rest_raises_the_peak_with_it() {
        let utility = budget::class("utility").unwrap();
        let (b, _) = from_file(r#"{ "maxMemory": "200mb" }"#).unwrap();
        assert_eq!(b.max_peak, 200 * budget::MB + (utility.max_peak - utility.max_memory));
        let (b, _) = from_file(r#"{ "maxMemory": "200mb", "maxPeak": "300mb" }"#).unwrap();
        assert_eq!(b.max_peak, 300 * budget::MB, "a peak someone set is theirs");
        let (b, _) = from_file(r#"{ "maxMemory": "5mb" }"#).unwrap();
        assert_eq!(b.max_peak, utility.max_peak, "less at rest does not take away room to work");
        let (b, _) = from_file(r#"{ "maxMemory": "200mb", "maxPeak": "50mb" }"#).unwrap();
        assert_eq!(b.max_peak, 200 * budget::MB, "never below what is allowed at rest");
        let (b, _) = resolve(&weigh("weigh a --max-memory 18446744073709551615"), &BTreeMap::new()).unwrap();
        assert_eq!(b.max_peak, u64::MAX, "as good as no limit, and not a crash");
    }

    #[test]
    fn who_set_the_limits_is_remembered() {
        let of = |line: &str, json: &str| {
            let (b, _) = resolve(&weigh(line), &budget::parse_flat_json(json).unwrap()).unwrap();
            (b.from, b.own)
        };
        assert_eq!(of("weigh a", "{}"), (From::Default, vec![]));
        assert_eq!(of("weigh a", r#"{ "task": "x" }"#), (From::Default, vec![]), "a task is not a limit");
        assert_eq!(of("weigh a", r#"{ "class": "media" }"#), (From::File, vec![]));
        assert_eq!(of("weigh a", r#"{ "maxKept": "2mb" }"#), (From::File, vec!["kept"]));
        assert_eq!(of("weigh a --class media", "{}"), (From::Flags, vec![]));
        assert_eq!(of("weigh a --max-kept 3mb --max-file 2mb", r#"{ "maxKept": "2mb" }"#), (From::Flags, vec!["kept", "file"]));
    }

    #[test]
    fn times_and_shares_that_make_no_sense_are_errors() {
        for json in [r#"{ "settle": -1 }"#, r#"{ "sample": 0 }"#, r#"{ "taskTimeout": -5 }"#, r#"{ "settleMax": 1e300 }"#, r#"{ "maxCpu": -1 }"#, r#"{ "maxFreeze": 1.5 }"#] {
            assert!(from_file(json).is_err(), "{json}");
        }
        for line in ["weigh a --settle -1", "weigh a --settle nan", "weigh a --sample 0", "weigh a --task-timeout -1", "weigh a --max-cpu nan", "weigh a --max-cpu inf"] {
            assert!(resolve(&weigh(line), &BTreeMap::new()).is_err(), "{line}");
        }
    }
}
