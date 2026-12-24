//! Sizes, the budget, the tiny config file, and the verdict.

use std::collections::BTreeMap;

pub const KB: u64 = 1024;
pub const MB: u64 = 1024 * 1024;

pub const DEFAULT_MAX_FILE: u64 = MB;
/// Between native windows (1 to 8 MB in CI) and browser-based ones (about 60 MB).
/// See references/toolkits.md.
pub const DEFAULT_MAX_MEMORY: u64 = 10 * MB;
pub const DEFAULT_MAX_CPU: f64 = 0.5;
pub const DEFAULT_SETTLE: f64 = 5.0;
pub const DEFAULT_SETTLE_MAX: f64 = 30.0;
/// An app using less than this share of one core has finished starting up.
pub const QUIET_CPU_PERCENT: f64 = 1.0;
pub const DEFAULT_SAMPLE: f64 = 5.0;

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

#[derive(Debug, Clone, PartialEq)]
pub struct Budget {
    pub max_file: u64,
    pub max_memory: u64,
    pub max_cpu: f64,
    pub max_startup_ms: Option<u64>,
}

impl Default for Budget {
    fn default() -> Self {
        Budget { max_file: DEFAULT_MAX_FILE, max_memory: DEFAULT_MAX_MEMORY, max_cpu: DEFAULT_MAX_CPU, max_startup_ms: None }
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

/// One verdict per measured metric that has a limit.
pub fn judge(m: &Measurement, b: &Budget) -> Vec<Verdict> {
    let mut out = Vec::new();
    if let Some(v) = m.file_bytes {
        out.push(Verdict { metric: "file", value: format_size(v), limit: format_size(b.max_file), ratio: v as f64 / b.max_file.max(1) as f64, pass: v <= b.max_file });
    }
    if let Some(v) = m.private {
        out.push(Verdict { metric: "memory", value: format_size(v), limit: format_size(b.max_memory), ratio: v as f64 / b.max_memory.max(1) as f64, pass: v <= b.max_memory });
    }
    if let Some(v) = m.cpu_percent {
        let ratio = if b.max_cpu > 0.0 { v / b.max_cpu } else if v > 0.0 { f64::INFINITY } else { 0.0 };
        out.push(Verdict { metric: "idle CPU", value: format!("{v:.1} %"), limit: format!("{:.1} %", b.max_cpu), ratio, pass: v <= b.max_cpu });
    }
    if let (Some(v), Some(max)) = (m.startup_ms, b.max_startup_ms) {
        out.push(Verdict { metric: "startup", value: format!("{v} ms"), limit: format!("{max} ms"), ratio: v as f64 / max.max(1) as f64, pass: v <= max });
    }
    out
}

/// A flat JSON object of strings and numbers: all `onemeg.json` needs.
pub fn parse_flat_json(text: &str) -> Result<BTreeMap<String, String>, String> {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    let ws = |i: &mut usize| while *i < chars.len() && chars[*i].is_whitespace() { *i += 1 };
    let string = |i: &mut usize| -> Result<String, String> {
        let mut s = String::new();
        *i += 1;
        while *i < chars.len() && chars[*i] != '"' {
            if chars[*i] == '\\' && *i + 1 < chars.len() {
                *i += 1;
            }
            s.push(chars[*i]);
            *i += 1;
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
            Some('}') => break,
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
        Measurement { file_bytes: Some(200 * KB), private: Some(3 * MB), cpu_percent: Some(0.0), startup_ms: Some(40), process_count: 1, exact: true, ..Default::default() }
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
        assert_eq!(over(Measurement { cpu_percent: Some(3.0), ..measured() }), vec!["idle CPU"]);
        assert!(over(Measurement { file_bytes: Some(MB), ..measured() }).is_empty(), "exactly at the limit is a pass");
    }

    #[test]
    fn startup_is_only_judged_when_a_limit_is_set() {
        let b = Budget { max_startup_ms: Some(30), ..Budget::default() };
        let v = judge(&measured(), &b);
        let s = v.iter().find(|x| x.metric == "startup").unwrap();
        assert!(!s.pass);
    }

    #[test]
    fn unmeasured_metrics_are_not_judged() {
        let m = Measurement { file_bytes: Some(10), ..Default::default() };
        assert_eq!(judge(&m, &Budget::default()).len(), 1);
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
    }
}
