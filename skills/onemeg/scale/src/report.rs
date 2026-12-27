//! The scorecard, as text and as JSON.

use crate::budget::{class_that_holds, format_size, Budget, From, Measurement, Skipped, Verdict, CLASSES, DEFAULT_CLASS, DEFAULT_MAX_CPU, DEFAULT_MAX_FREEZE_MS};
use std::collections::BTreeMap;

const CELLS: usize = 20;

/// The readings of an earlier run, by their names in the JSON.
pub type Before = BTreeMap<String, f64>;

/// How far a reading has moved since the earlier run, in words, or nothing to say.
fn change(metric: &str, m: &Measurement, before: &Before) -> Option<String> {
    let bytes = |name: &str, now: Option<u64>| {
        let (now, was) = (now?, *before.get(name)? as u64);
        Some(if now == was { "same".to_string() } else { format!("{}{}", if now > was { "+" } else { "-" }, format_size(now.abs_diff(was))) })
    };
    let number = |name: &str, now: Option<f64>, unit: &str, digits: usize| {
        let moved = format!("{:+.digits$}", now? - before.get(name)?);
        Some(if moved.trim_matches(['+', '-', '0', '.']).is_empty() { "same".to_string() } else { format!("{moved} {unit}") })
    };
    match metric {
        "file" => bytes("fileBytes", m.file_bytes),
        "memory" => bytes("privateBytes", m.private),
        "peak" => bytes("peakPrivateBytes", m.peak_private),
        "kept" => bytes("keptBytes", m.kept),
        "idle CPU" => number("idleCpuPercent", m.cpu_percent, "%", 1),
        "freeze" => number("freezeMs", m.freeze_ms.map(|v| v as f64), "ms", 0),
        "startup" => number("startupMs", m.startup_ms.map(|v| v as f64), "ms", 0),
        _ => None,
    }
}

/// Which limits these are and who set them.
fn limits(b: &Budget) -> String {
    let own = if b.own.is_empty() { String::new() } else { format!(", own limit for {}", b.own.join(", ")) };
    format!("· {} class{}{own}", b.class, if b.from == From::Default { " (default, nobody chose)" } else { "" })
}

pub fn text(verdicts: &[Verdict], skipped: &[Skipped], m: &Measurement, b: &Budget, notes: &[String], before: Option<&Before>, color: bool) -> String {
    let paint = |code: &str, s: &str| if color { format!("\x1b[{code}m{s}\x1b[0m") } else { s.to_string() };
    let mut out = String::new();
    out.push_str(&format!("{} {}\n\n", paint("1", "onemeg"), paint("2", &limits(b))));
    for v in verdicts {
        let filled = ((v.ratio * CELLS as f64).round() as usize).min(CELLS);
        // Plain characters only: block glyphs come out uneven in many fonts and on the web.
        let bar = format!("[{}{}{}", "#".repeat(filled), ".".repeat(CELLS - filled), if v.ratio > 1.0 { ">" } else { "]" });
        let (word, code) = if v.pass { ("PASS", "32") } else { ("OVER", "31") };
        let moved = before.map(|old| format!("{:<8}  {}", v.limit, change(v.metric, m, old).unwrap_or_else(|| "not weighed last time".into())));
        out.push_str(&format!("  {}  {:<9} {:>9}  {}  of {}\n", paint(code, word), v.metric, v.value, paint(code, &bar), moved.as_ref().unwrap_or(&v.limit)));
    }
    // One line for each reason, so a pass is never read as covering what was not looked at.
    let mut reasons: Vec<&str> = Vec::new();
    for k in skipped {
        if !reasons.contains(&k.why.as_str()) {
            reasons.push(&k.why);
        }
    }
    for (i, why) in reasons.iter().enumerate() {
        let names: Vec<&str> = skipped.iter().filter(|k| k.why == *why).map(|k| k.metric).collect();
        out.push_str(&format!("{}  {}  {}\n", if i == 0 { "\n" } else { "" }, paint("2", "----"), paint("2", &format!("not checked: {} ({why})", names.join(", ")))));
    }
    let mut facts = Vec::new();
    if m.process_count > 0 {
        facts.push(format!("{} {}", m.process_count, if m.process_count == 1 { "process" } else { "processes" }));
    }
    if let Some(v) = m.resident {
        facts.push(format!("{} in RAM counting shared libraries", format_size(v)));
    }
    if let Some(v) = m.after {
        facts.push(format!("{} after the task", format_size(v)));
    }
    if let Some(v) = m.committed {
        facts.push(format!("committed {}", format_size(v)));
    }
    if !facts.is_empty() {
        out.push_str(&format!("\n        {}\n", paint("2", &facts.join(" · "))));
    }
    for n in notes {
        out.push_str(&format!("        {}\n", paint("2", &format!("note: {n}"))));
    }
    let over: Vec<&str> = verdicts.iter().filter(|v| !v.pass).map(|v| v.metric).collect();
    out.push('\n');
    if over.is_empty() {
        out.push_str(&paint("32", "under budget"));
    } else {
        let fits = match class_that_holds(m) {
            Ok(class) => format!("fits: {class} class, if whoever owns the limit wants that"),
            Err(why) => format!("fits: {why}"),
        };
        out.push_str(&format!("        {}\n\n", paint("2", &fits)));
        out.push_str(&paint("31", &format!("over budget: {}", over.join(", "))));
    }
    out
}

fn esc(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o
}

fn opt<T: std::fmt::Display>(v: Option<T>) -> String {
    v.map(|x| x.to_string()).unwrap_or_else(|| "null".into())
}

pub fn json(m: &Measurement, verdicts: &[Verdict], skipped: &[Skipped], b: &Budget, notes: &[String], memory_source: &str, cpu_source: &str) -> String {
    let pass = verdicts.iter().all(|v| v.pass);
    let vs: Vec<String> =
        verdicts.iter().map(|v| format!("    {{ \"metric\": \"{}\", \"value\": \"{}\", \"limit\": \"{}\", \"pass\": {} }}", esc(v.metric), esc(&v.value), esc(&v.limit), v.pass)).collect();
    let ns: Vec<String> = notes.iter().map(|n| format!("\"{}\"", esc(n))).collect();
    let ks: Vec<String> = skipped.iter().map(|k| format!("    {{ \"metric\": \"{}\", \"limit\": \"{}\", \"why\": \"{}\" }}", esc(k.metric), esc(&k.limit), esc(&k.why))).collect();
    let not_checked = if ks.is_empty() { "[]".to_string() } else { format!("[\n{}\n  ]", ks.join(",\n")) };
    let budget = format!(
        "{{ \"class\": \"{}\", \"from\": \"{}\", \"own\": [{}], \"maxFile\": {}, \"maxMemory\": {}, \"maxPeak\": {}, \"maxKept\": {}, \"maxCpu\": {}, \"maxFreeze\": {}, \"maxStartup\": {} }}",
        esc(b.class),
        b.from.name(),
        b.own.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(", "),
        b.max_file,
        b.max_memory,
        b.max_peak,
        b.max_kept,
        b.max_cpu,
        b.max_freeze_ms,
        b.max_startup_ms
    );
    let measured = format!(
        "{{ \"fileBytes\": {}, \"privateBytes\": {}, \"residentBytes\": {}, \"peakBytes\": {}, \"committedBytes\": {}, \"exact\": {}, \"idleCpuPercent\": {}, \"startupMs\": {}, \"processes\": {}, \"peakPrivateBytes\": {}, \"afterTaskBytes\": {}, \"keptBytes\": {}, \"freezeMs\": {} }}",
        opt(m.file_bytes),
        opt(m.private),
        opt(m.resident),
        opt(m.peak),
        opt(m.committed),
        m.exact,
        opt(m.cpu_percent.map(|c| format!("{c:.2}"))),
        opt(m.startup_ms),
        m.process_count,
        opt(m.peak_private),
        opt(m.after),
        opt(m.kept),
        opt(m.freeze_ms),
    );
    format!(
        "{{\n  \"tool\": \"onemeg\",\n  \"version\": \"{}\",\n  \"pass\": {},\n  \"fits\": {},\n  \"budget\": {},\n  \"measured\": {},\n  \"memorySource\": \"{}\",\n  \"cpuSource\": \"{}\",\n  \"verdicts\": [\n{}\n  ],\n  \"notChecked\": {},\n  \"notes\": [{}]\n}}",
        env!("CARGO_PKG_VERSION"),
        pass,
        class_that_holds(m).map_or("null".into(), |c| format!("\"{c}\"")),
        budget,
        measured,
        esc(memory_source),
        esc(cpu_source),
        vs.join(",\n"),
        not_checked,
        ns.join(", "),
    )
}

/// The weight classes as a table, for `onemeg classes`.
pub fn classes() -> String {
    let mut out = format!("{:<9} {:>8} {:>9} {:>8} {:>8} {:>8}   {}\n", "class", "file", "at rest", "peak", "kept", "startup", "for");
    for c in CLASSES {
        out.push_str(&format!(
            "{:<9} {:>8} {:>9} {:>8} {:>8} {:>8}   {}{}\n",
            c.name,
            format_size(c.max_file),
            format_size(c.max_memory),
            format_size(c.max_peak),
            format_size(c.max_kept),
            format!("{} ms", c.max_startup_ms),
            c.about,
            if c.name == DEFAULT_CLASS { " (default)" } else { "" },
        ));
    }
    out.push_str(&format!(
        "\nIn every class: idle CPU {DEFAULT_MAX_CPU:.1} % of one core, and no freeze longer than {DEFAULT_MAX_FREEZE_MS} ms.\nPick a class with --class <name> or \"class\" in onemeg.json. A single limit\n(--max-memory 30mb, \"maxMemory\": \"30mb\") wins over the class."
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::budget::{judge, KB, MB};

    fn sample() -> (Measurement, Budget) {
        let m = Measurement {
            file_bytes: Some(184 * KB),
            private: Some(12 * MB),
            resident: Some(15 * MB),
            peak: Some(16 * MB),
            committed: None,
            exact: true,
            cpu_percent: Some(0.0),
            startup_ms: Some(38),
            process_count: 2,
            ..Default::default()
        };
        (m, Budget::default())
    }

    #[test]
    fn text_names_what_is_over() {
        let (m, b) = sample();
        let skipped = [
            Skipped { metric: "kept", limit: "1.00 MB".into(), why: "no --task was given, so the app was weighed at rest only".into() },
            Skipped { metric: "freeze", limit: "100 ms".into(), why: "the app showed no window".into() },
        ];
        let t = text(&judge(&m, &b), &skipped, &m, &b, &["something to know".into()], None, false);
        assert!(t.contains("PASS  file"), "{t}");
        assert!(t.contains("OVER  memory"), "{t}");
        assert!(t.contains("2 processes"), "{t}");
        assert!(t.contains("PASS  startup       38 ms"), "{t}");
        assert!(t.contains("note: something to know"), "{t}");
        assert!(t.ends_with("over budget: memory"), "{t}");
        assert!(!t.contains('\x1b'), "no colour codes unless asked");
        assert!(t.starts_with("onemeg · utility class (default, nobody chose)\n"), "{t}");
        assert!(t.contains("fits: document class, if whoever owns the limit wants that"), "{t}");
        assert!(t.contains("----  not checked: kept (no --task was given, so the app was weighed at rest only)"), "{t}");
        assert!(t.contains("----  not checked: freeze (the app showed no window)"), "{t}");
    }

    #[test]
    fn limits_skipped_for_one_reason_share_a_line() {
        let (m, b) = sample();
        let why = "timing a window is not built for this system yet";
        let skipped = [Skipped { metric: "freeze", limit: "100 ms".into(), why: why.into() }, Skipped { metric: "startup", limit: "300 ms".into(), why: why.into() }];
        let t = text(&judge(&m, &b), &skipped, &m, &b, &[], None, false);
        assert_eq!(t.matches("not checked").count(), 1, "{t}");
        assert!(t.contains("not checked: freeze, startup (timing a window"), "{t}");
        let j = json(&m, &judge(&m, &b), &skipped, &b, &[], "source", "ticks");
        assert!(j.contains("{ \"metric\": \"startup\", \"limit\": \"300 ms\", \"why\": \"timing a window is not built for this system yet\" }"), "{j}");
        assert_eq!(j.matches('[').count(), j.matches(']').count());
    }

    #[test]
    fn text_shows_the_work_readings_when_a_task_ran() {
        let (mut m, b) = sample();
        m.private = Some(2 * MB);
        m.peak_private = Some(9 * MB);
        m.after = Some(5 * MB);
        m.kept = Some(3 * MB);
        m.freeze_ms = Some(40);
        let t = text(&judge(&m, &b), &[], &m, &b, &[], None, false);
        assert!(t.contains("PASS  peak"), "{t}");
        assert!(t.contains("OVER  kept"), "{t}");
        assert!(t.contains("PASS  freeze"), "{t}");
        assert!(t.contains("5.00 MB after the task"), "{t}");
        assert!(!t.contains("not checked"), "{t}");
        assert!(t.ends_with("over budget: kept"), "{t}");
    }

    #[test]
    fn the_class_table_lists_every_class() {
        let t = classes();
        for c in CLASSES {
            assert!(t.contains(c.name), "{t}");
        }
        assert!(t.contains("(default)"), "{t}");
    }

    #[test]
    fn text_says_under_budget_when_all_pass() {
        let (mut m, b) = sample();
        m.private = Some(2 * MB);
        assert!(text(&judge(&m, &b), &[], &m, &b, &[], None, false).ends_with("under budget"));
    }

    #[test]
    fn json_has_the_numbers_and_stays_valid_with_quotes() {
        let (m, b) = sample();
        let j = json(&m, &judge(&m, &b), &[], &b, &["a \"quoted\" note".into()], "source", "ticks");
        assert!(j.contains("\"pass\": false"));
        assert!(j.contains("\"privateBytes\": 12582912"));
        assert!(j.contains("\"committedBytes\": null"));
        assert!(j.contains("\"class\": \"utility\""), "{j}");
        assert!(j.contains("\"keptBytes\": null") && j.contains("\"freezeMs\": null"), "{j}");
        assert!(j.contains("a \\\"quoted\\\" note"));
        assert!(j.contains("\"notChecked\": []"), "{j}");
        assert_eq!(j.matches('{').count(), j.matches('}').count());
    }

    #[test]
    fn limits_set_by_hand_are_named() {
        let (m, mut b) = sample();
        b.from = From::File;
        assert!(text(&[], &[], &m, &b, &[], None, false).starts_with("onemeg · utility class\n"));
        b.set_memory(50 * MB);
        b.set_kept(9 * MB);
        assert!(text(&[], &[], &m, &b, &[], None, false).starts_with("onemeg · utility class, own limit for memory, kept\n"));
        let j = json(&m, &[], &[], &b, &[], "source", "ticks");
        assert!(j.contains("\"from\": \"onemeg.json\", \"own\": [\"memory\", \"kept\"]"), "{j}");
    }

    #[test]
    fn a_saved_report_can_be_read_back_and_compared_with() {
        let (mut m, b) = sample();
        m.freeze_ms = Some(40);
        let saved = json(&m, &judge(&m, &b), &[], &b, &["a note with \"measured\": { in it".into()], "source", "ticks");
        let before = crate::budget::read_report(&saved, "source").unwrap();
        assert_eq!(before["privateBytes"], (12 * MB) as f64);
        assert!(!before.contains_key("keptBytes") && !before.contains_key("exact"));
        m.private = Some(13 * MB);
        m.kept = Some(MB);
        m.freeze_ms = Some(31);
        let t = text(&judge(&m, &b), &[], &m, &b, &[], Some(&before), false);
        assert!(t.contains("of 10.00 MB  +1.00 MB\n"), "{t}");
        assert!(t.contains("of 1.00 MB   same\n"), "the file: {t}");
        assert!(t.contains("of 1.00 MB   not weighed last time\n"), "kept: {t}");
        assert!(t.contains("of 100 ms    -9 ms\n"), "{t}");
        assert!(crate::budget::read_report(&saved, "another source").unwrap_err().contains("another system"));
        assert!(crate::budget::read_report("{}", "source").is_err());
    }
}
