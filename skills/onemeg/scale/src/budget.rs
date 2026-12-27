//! Sizes, the budget, the tiny config file, and the verdict.

use std::collections::BTreeMap;

pub const KB: u64 = 1024;
pub const MB: u64 = 1024 * 1024;

/// The same in every class: an app doing nothing must cost nothing, and a window
/// that stops answering is felt the same whatever the app is for.
pub const DEFAULT_MAX_CPU: f64 = 0.5;
pub const DEFAULT_MAX_FREEZE_MS: u64 = 100;
pub const DEFAULT_TASK_TIMEOUT: f64 = 120.0;

/// A weight class: the limits that fit one kind of program. The numbers are round
/// figures with room above the heaviest well-kept program of that kind weighed in CI;
/// the readings and the reasoning are in references/classes.md.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Class {
    pub name: &'static str,
    pub about: &'static str,
    /// Everything the app ships.
    pub max_file: u64,
    /// Private memory while doing nothing, with nothing open.
    pub max_memory: u64,
    /// The most private memory it may hold at any moment, startup and work included.
    pub max_peak: u64,
    /// How much more it may still hold after a task than before it.
    pub max_kept: u64,
    /// Time from launch until the window is ready for input.
    pub max_startup_ms: u64,
}

pub const CLASSES: [Class; 4] = [
    Class { name: "utility", about: "tray tools, scratchpads, single-purpose windows", max_file: MB, max_memory: 10 * MB, max_peak: 20 * MB, max_kept: MB, max_startup_ms: 300 },
    Class { name: "document", about: "editors, viewers, file managers, search tools", max_file: 32 * MB, max_memory: 25 * MB, max_peak: 64 * MB, max_kept: 4 * MB, max_startup_ms: 600 },
    Class { name: "media", about: "picture, audio and video programs", max_file: 96 * MB, max_memory: 25 * MB, max_peak: 150 * MB, max_kept: 8 * MB, max_startup_ms: 600 },
    Class { name: "studio", about: "large editors: drawing, sound, 3D, code", max_file: 750 * MB, max_memory: 300 * MB, max_peak: 750 * MB, max_kept: 32 * MB, max_startup_ms: 1000 },
];
pub const DEFAULT_CLASS: &str = "utility";

pub const DEFAULT_SETTLE: f64 = 5.0;
pub const DEFAULT_SETTLE_MAX: f64 = 30.0;
/// An app using less than this share of one core has finished starting up.
pub const QUIET_CPU_PERCENT: f64 = 1.0;
pub const DEFAULT_SAMPLE: f64 = 5.0;

pub fn class(name: &str) -> Option<&'static Class> {
    CLASSES.iter().find(|c| c.name.eq_ignore_ascii_case(name.trim()))
}

/// "1mb", "512 KB", "2048" -> bytes. 1 MB = 1,048,576 bytes, as Task Manager and Explorer count.
pub fn parse_size(text: &str) -> Result<u64, String> {
    let t = text.trim().to_ascii_lowercase();
    let split = t.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(t.len());
    let (num, unit) = t.split_at(split);
    let n: f64 = num.parse().map_err(|_| format!("not a size: \"{text}\" (try 1mb, 500kb or a number of bytes)"))?;
    let scale = match unit.trim() {
        "" | "b" => 1,
        "k" | "kb" => KB,
        "m" | "mb" => MB,
        "g" | "gb" => 1024 * MB,
        _ => return Err(format!("not a size: \"{text}\" (try 1mb, 500kb or a number of bytes)")),
    };
    Ok((n * scale as f64).round() as u64)
}

pub fn format_size(bytes: u64) -> String {
    if bytes < KB {
        format!("{bytes} B")
    } else if bytes < MB {
        format!("{:.0} KB", bytes as f64 / KB as f64)
    } else if bytes < 100 * MB {
        format!("{:.2} MB", bytes as f64 / MB as f64)
    } else {
        format!("{:.0} MB", bytes as f64 / MB as f64)
    }
}

/// Who set the limits an app is held to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum From {
    /// Nobody: these are the defaults.
    Default,
    File,
    Flags,
}

impl From {
    pub fn name(self) -> &'static str {
        match self {
            From::Default => "default",
            From::File => "onemeg.json",
            From::Flags => "command line",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Budget {
    pub class: &'static str,
    pub from: From,
    /// The limits someone set by hand, which win over the class.
    pub own: Vec<&'static str>,
    pub max_file: u64,
    pub max_memory: u64,
    pub max_peak: u64,
    pub max_kept: u64,
    pub max_cpu: f64,
    pub max_freeze_ms: u64,
    pub max_startup_ms: u64,
}

impl Budget {
    pub fn of(c: &Class) -> Self {
        Budget {
            class: c.name,
            from: From::Default,
            own: Vec::new(),
            max_file: c.max_file,
            max_memory: c.max_memory,
            max_peak: c.max_peak,
            max_kept: c.max_kept,
            max_cpu: DEFAULT_MAX_CPU,
            max_freeze_ms: DEFAULT_MAX_FREEZE_MS,
            max_startup_ms: c.max_startup_ms,
        }
    }
}

/// Setting one limit by hand. It wins over the class, and the scorecard names it.
macro_rules! own_limit {
    ($($setter:ident, $field:ident: $type:ty, $name:literal;)*) => {
        impl Budget {
            $(pub fn $setter(&mut self, limit: $type) {
                self.$field = limit;
                if !self.own.contains(&$name) {
                    self.own.push($name);
                }
            })*
        }
    };
}

own_limit! {
    set_file, max_file: u64, "file";
    set_memory, max_memory: u64, "memory";
    set_peak, max_peak: u64, "peak";
    set_kept, max_kept: u64, "kept";
    set_cpu, max_cpu: f64, "idle CPU";
    set_freeze, max_freeze_ms: u64, "freeze";
    set_startup, max_startup_ms: u64, "startup";
}

impl Default for Budget {
    fn default() -> Self {
        Budget::of(class(DEFAULT_CLASS).expect("the default class exists"))
    }
}

/// What was measured. `None` means not measured on this run.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Measurement {
    pub file_bytes: Option<u64>,
    pub private: Option<u64>,
    pub resident: Option<u64>,
    pub peak: Option<u64>,
    pub committed: Option<u64>,
    pub exact: bool,
    pub cpu_percent: Option<f64>,
    pub startup_ms: Option<u64>,
    pub process_count: usize,
    /// The most private memory seen at any moment of the run.
    pub peak_private: Option<u64>,
    /// Private memory once the app has gone quiet again after the task.
    pub after: Option<u64>,
    /// Private memory still held after the task, beyond what was held before it.
    pub kept: Option<u64>,
    /// The longest a window of the app went without answering.
    pub freeze_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Verdict {
    pub metric: &'static str,
    pub value: String,
    pub limit: String,
    /// How full the budget is: 1.0 is exactly at the limit.
    pub ratio: f64,
    pub pass: bool,
}

/// A limit nothing was held against, and why.
#[derive(Debug, Clone)]
pub struct Skipped {
    pub metric: &'static str,
    pub limit: String,
    pub why: String,
}

/// One verdict per metric that was measured.
pub fn judge(m: &Measurement, b: &Budget) -> Vec<Verdict> {
    let mut out = Vec::new();
    let mut bytes = |metric: &'static str, value: Option<u64>, limit: u64| {
        if let Some(v) = value {
            out.push(Verdict { metric, value: format_size(v), limit: format_size(limit), ratio: v as f64 / limit.max(1) as f64, pass: v <= limit });
        }
    };
    bytes("file", m.file_bytes, b.max_file);
    bytes("memory", m.private, b.max_memory);
    bytes("peak", m.peak_private, b.max_peak);
    bytes("kept", m.kept, b.max_kept);
    if let Some(v) = m.cpu_percent {
        let ratio = if b.max_cpu > 0.0 {
            v / b.max_cpu
        } else if v > 0.0 {
            f64::INFINITY
        } else {
            0.0
        };
        out.push(Verdict { metric: "idle CPU", value: format!("{v:.1} %"), limit: format!("{:.1} %", b.max_cpu), ratio, pass: v <= b.max_cpu });
    }
    let mut millis = |metric: &'static str, value: Option<u64>, limit: u64| {
        if let Some(v) = value {
            out.push(Verdict { metric, value: format!("{v} ms"), limit: format!("{limit} ms"), ratio: v as f64 / limit.max(1) as f64, pass: v <= limit });
        }
    };
    millis("freeze", m.freeze_ms, b.max_freeze_ms);
    millis("startup", m.startup_ms, b.max_startup_ms);
    out
}

/// The lightest class that would pass everything that was measured, so that whoever owns
/// the limits has a real choice. `Err` says why there is none.
pub fn class_that_holds(m: &Measurement) -> Result<&'static str, String> {
    if let Some(c) = CLASSES.iter().find(|c| judge(m, &Budget::of(c)).iter().all(|v| v.pass)) {
        return Ok(c.name);
    }
    let roomiest = &CLASSES[CLASSES.len() - 1];
    let over: Vec<&str> = judge(m, &Budget::of(roomiest)).iter().filter(|v| !v.pass).map(|v| v.metric).collect();
    let everywhere = over.iter().all(|o| matches!(*o, "idle CPU" | "freeze"));
    Err(if everywhere { format!("no class allows this much {}", over.join(" and ")) } else { format!("no class; {} would need its own limit", over.join(", ")) })
}

/// The numbers of an earlier run, from the JSON this program saved: every reading in
/// "measured" by its name there. Refuses a report that can't be compared with this one.
pub fn read_report(text: &str, memory_source: &str) -> Result<BTreeMap<String, f64>, String> {
    let field = |name: &str| text.split_once(&format!("\n  \"{name}\": ")).map(|(_, rest)| rest);
    if !field("tool").is_some_and(|t| t.starts_with("\"onemeg\"")) {
        return Err("it is not a report saved by onemeg".into());
    }
    if !field("memorySource").is_some_and(|t| t.starts_with(&format!("\"{memory_source}\""))) {
        return Err("its memory was counted by another system, so the numbers can't be compared".into());
    }
    let measured = field("measured").and_then(|t| t.strip_prefix('{')).and_then(|t| t.split_once('}')).ok_or("it has no readings in it")?.0;
    // Readings that were not taken are null, and `exact` is a yes or no: neither is a number.
    Ok(measured
        .split(',')
        .filter_map(|pair| {
            let (key, value) = pair.split_once(':')?;
            Some((key.trim().trim_matches('"').to_string(), value.trim().parse().ok()?))
        })
        .collect())
}

/// A flat JSON object of strings and numbers: all `onemeg.json` needs.
pub fn parse_flat_json(text: &str) -> Result<BTreeMap<String, String>, String> {
    // Editors and shells on Windows like to put a byte-order mark in front.
    let chars: Vec<char> = text.trim_start_matches('\u{feff}').chars().collect();
    let mut i = 0;
    let ws = |i: &mut usize| {
        while *i < chars.len() && chars[*i].is_whitespace() {
            *i += 1
        }
    };
    let string = |i: &mut usize| -> Result<String, String> {
        let mut s = String::new();
        *i += 1;
        while *i < chars.len() && chars[*i] != '"' {
            if chars[*i] != '\\' {
                s.push(chars[*i]);
                *i += 1;
                continue;
            }
            let escape = chars.get(*i + 1).copied();
            *i += 2;
            s.push(match escape {
                Some(c @ ('"' | '\\' | '/')) => c,
                Some('n') => '\n',
                Some('t') => '\t',
                Some('r') => '\r',
                Some('u') => {
                    let hex: String = chars.iter().skip(*i).take(4).collect();
                    *i += 4;
                    u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32).ok_or(format!("\\u{hex} is not a character"))?
                }
                Some(c) => return Err(format!("\\{c} means nothing in JSON (a backslash in a path is written \\\\)")),
                None => return Err("unterminated string".into()),
            });
        }
        if *i >= chars.len() {
            return Err("unterminated string".into());
        }
        *i += 1;
        Ok(s)
    };
    let mut map = BTreeMap::new();
    ws(&mut i);
    if chars.get(i) != Some(&'{') {
        return Err("expected an object: { ... }".into());
    }
    i += 1;
    loop {
        ws(&mut i);
        match chars.get(i) {
            Some('}') if map.is_empty() => break,
            Some('"') => {}
            _ => return Err("expected a \"key\"".into()),
        }
        let key = string(&mut i)?;
        ws(&mut i);
        if chars.get(i) != Some(&':') {
            return Err(format!("expected ':' after \"{key}\""));
        }
        i += 1;
        ws(&mut i);
        let value = match chars.get(i) {
            Some('"') => string(&mut i)?,
            Some(c) if c.is_ascii_digit() || *c == '-' || *c == '.' => {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_alphanumeric() || matches!(chars[i], '.' | '-' | '+')) {
                    i += 1;
                }
                chars[start..i].iter().collect()
            }
            _ => return Err(format!("\"{key}\" must be a string or a number")),
        };
        map.insert(key, value);
        ws(&mut i);
        match chars.get(i) {
            Some(',') => i += 1,
            Some('}') => break,
            _ => return Err("expected ',' or '}'".into()),
        }
    }
    i += 1;
    ws(&mut i);
    if i < chars.len() {
        return Err("there is something after the closing '}'".into());
    }
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_use_binary_units() {
        assert_eq!(parse_size("2048").unwrap(), 2048);
        assert_eq!(parse_size("1mb").unwrap(), 1_048_576);
        assert_eq!(parse_size("1 MB").unwrap(), 1_048_576);
        assert_eq!(parse_size("500kb").unwrap(), 512_000);
        assert_eq!(parse_size("1.5m").unwrap(), 1_572_864);
        assert!(parse_size("big").is_err());
        assert!(parse_size("10 parsecs").is_err());
    }

    #[test]
    fn sizes_print_like_task_manager() {
        assert_eq!(format_size(900), "900 B");
        assert_eq!(format_size(184 * KB), "184 KB");
        assert_eq!(format_size(2_424_832), "2.31 MB");
        assert_eq!(format_size(300 * MB), "300 MB");
    }

    fn measured() -> Measurement {
        Measurement { file_bytes: Some(200 * KB), private: Some(3 * MB), cpu_percent: Some(0.0), process_count: 1, exact: true, ..Default::default() }
    }

    #[test]
    fn everything_under_budget_passes() {
        let v = judge(&measured(), &Budget::default());
        assert_eq!(v.iter().map(|x| x.metric).collect::<Vec<_>>(), vec!["file", "memory", "idle CPU"]);
        assert!(v.iter().all(|x| x.pass));
    }

    #[test]
    fn each_metric_can_fail_on_its_own() {
        let b = Budget::default();
        let over = |m: Measurement| judge(&m, &b).into_iter().filter(|v| !v.pass).map(|v| v.metric).collect::<Vec<_>>();
        assert_eq!(over(Measurement { file_bytes: Some(MB + 1), ..measured() }), vec!["file"]);
        assert_eq!(over(Measurement { private: Some(11 * MB), ..measured() }), vec!["memory"]);
        assert_eq!(over(Measurement { peak_private: Some(21 * MB), ..measured() }), vec!["peak"]);
        assert_eq!(over(Measurement { kept: Some(2 * MB), ..measured() }), vec!["kept"]);
        assert_eq!(over(Measurement { cpu_percent: Some(3.0), ..measured() }), vec!["idle CPU"]);
        assert_eq!(over(Measurement { freeze_ms: Some(101), ..measured() }), vec!["freeze"]);
        assert_eq!(over(Measurement { startup_ms: Some(301), ..measured() }), vec!["startup"]);
        assert!(over(Measurement { file_bytes: Some(MB), ..measured() }).is_empty(), "exactly at the limit is a pass");
    }

    #[test]
    fn unmeasured_metrics_are_not_judged() {
        let m = Measurement { file_bytes: Some(10), ..Default::default() };
        assert_eq!(judge(&m, &Budget::default()).len(), 1);
    }

    #[test]
    fn classes_get_roomier_in_order_and_can_be_looked_up() {
        assert_eq!(class("Document").unwrap().name, "document");
        assert!(class("heavyweight").is_none());
        for pair in CLASSES.windows(2) {
            assert!(pair[0].max_file < pair[1].max_file && pair[0].max_memory <= pair[1].max_memory && pair[0].max_peak < pair[1].max_peak && pair[0].max_kept < pair[1].max_kept);
        }
        assert_eq!(Budget::default().class, "utility");
        assert_eq!(Budget::of(class("media").unwrap()).max_peak, 150 * MB);
    }

    #[test]
    fn flat_json() {
        let m = parse_flat_json(r#" { "maxFile": "1mb", "maxCpu": 0.5, "settle":3 } "#).unwrap();
        assert_eq!(m["maxFile"], "1mb");
        assert_eq!(m["maxCpu"], "0.5");
        assert_eq!(m["settle"], "3");
        assert!(parse_flat_json("{}").unwrap().is_empty());
        assert!(parse_flat_json(r#"{ "a": { "b": 1 } }"#).is_err());
        assert!(parse_flat_json("maxFile: 1mb").is_err());
        assert!(parse_flat_json(r#"{ "a": "x" "#).is_err());
        assert!(parse_flat_json(r#"{ "a": 1 } and more"#).is_err());
        assert!(parse_flat_json(r#"{ "a": 1, }"#).is_err());
        assert_eq!(parse_flat_json("\u{feff}{ \"a\": 1 }").unwrap()["a"], "1", "a byte-order mark is not a mistake");
    }

    #[test]
    fn strings_in_json_keep_their_backslashes_and_quotes() {
        let m = parse_flat_json(r#"{ "task": "\"C:\\my apps\\work.cmd\" \u0041\n" }"#).unwrap();
        assert_eq!(m["task"], "\"C:\\my apps\\work.cmd\" A\n");
        assert!(parse_flat_json(r#"{ "task": "C:\my" }"#).unwrap_err().contains("backslash"));
        assert!(parse_flat_json(r#"{ "task": "\uZZZZ" }"#).is_err());
        assert!(parse_flat_json("{ \"task\": \"\\").is_err());
    }

    #[test]
    fn the_lightest_class_that_holds_an_app_is_found() {
        assert_eq!(class_that_holds(&measured()), Ok("utility"));
        assert_eq!(class_that_holds(&Measurement { private: Some(11 * MB), ..measured() }), Ok("document"));
        assert_eq!(class_that_holds(&Measurement { peak_private: Some(65 * MB), ..measured() }), Ok("media"));
        assert!(class_that_holds(&Measurement { file_bytes: Some(9000 * MB), ..measured() }).unwrap_err().contains("file would need its own limit"));
        assert!(class_that_holds(&Measurement { freeze_ms: Some(900), ..measured() }).unwrap_err().contains("no class allows this much freeze"));
    }
}
