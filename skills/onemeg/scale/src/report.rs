//! The scorecard, as text and as JSON.

use crate::budget::{format_size, Budget, Measurement, Verdict};

const CELLS: usize = 20;

pub fn text(m: &Measurement, verdicts: &[Verdict], b: &Budget, notes: &[String], color: bool) -> String {
    let paint = |code: &str, s: &str| if color { format!("\x1b[{code}m{s}\x1b[0m") } else { s.to_string() };
    let mut out = String::new();
    let head = format!("· budget: file {} · memory {} · idle CPU {:.1} %", format_size(b.max_file), format_size(b.max_memory), b.max_cpu);
    out.push_str(&format!("{} {}\n\n", paint("1", "onemeg"), paint("2", &head)));
    for v in verdicts {
        let filled = ((v.ratio * CELLS as f64).round() as usize).min(CELLS);
        // Plain characters only: block glyphs come out uneven in many fonts and on the web.
        let bar = format!("[{}{}{}", "#".repeat(filled), ".".repeat(CELLS - filled), if v.ratio > 1.0 { ">" } else { "]" });
        let (word, code) = if v.pass { ("PASS", "32") } else { ("OVER", "31") };
        out.push_str(&format!("  {}  {:<9} {:>9}  {}  of {}\n", paint(code, word), v.metric, v.value, paint(code, &bar), v.limit));
    }
    let mut facts = Vec::new();
    if m.process_count > 0 {
        facts.push(format!("{} {}", m.process_count, if m.process_count == 1 { "process" } else { "processes" }));
    }
    if let Some(v) = m.resident {
        facts.push(format!("{} in RAM counting shared libraries", format_size(v)));
    }
    if let Some(v) = m.peak {
        facts.push(format!("peak {}", format_size(v)));
    }
    if let Some(v) = m.committed {
        facts.push(format!("committed {}", format_size(v)));
    }
    if let Some(v) = m.startup_ms {
        facts.push(format!("{v} ms to first idle"));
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

pub fn json(m: &Measurement, verdicts: &[Verdict], b: &Budget, notes: &[String], memory_source: &str) -> String {
    let pass = verdicts.iter().all(|v| v.pass);
    let vs: Vec<String> = verdicts
        .iter()
        .map(|v| format!("    {{ \"metric\": \"{}\", \"value\": \"{}\", \"limit\": \"{}\", \"pass\": {} }}", esc(v.metric), esc(&v.value), esc(&v.limit), v.pass))
        .collect();
    let ns: Vec<String> = notes.iter().map(|n| format!("\"{}\"", esc(n))).collect();
    format!(
        "{{\n  \"tool\": \"onemeg\",\n  \"version\": \"{}\",\n  \"pass\": {},\n  \"budget\": {{ \"maxFile\": {}, \"maxMemory\": {}, \"maxCpu\": {}, \"maxStartup\": {} }},\n  \"measured\": {{ \"fileBytes\": {}, \"privateBytes\": {}, \"residentBytes\": {}, \"peakBytes\": {}, \"committedBytes\": {}, \"exact\": {}, \"idleCpuPercent\": {}, \"startupMs\": {}, \"processes\": {} }},\n  \"memorySource\": \"{}\",\n  \"verdicts\": [\n{}\n  ],\n  \"notes\": [{}]\n}}",
        env!("CARGO_PKG_VERSION"),
        pass,
        b.max_file,
        b.max_memory,
        b.max_cpu,
        opt(b.max_startup_ms),
        opt(m.file_bytes),
        opt(m.private),
        opt(m.resident),
        opt(m.peak),
        opt(m.committed),
        m.exact,
        opt(m.cpu_percent.map(|c| format!("{c:.2}"))),
        opt(m.startup_ms),
        m.process_count,
        esc(memory_source),
        vs.join(",\n"),
        ns.join(", "),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::budget::{judge, KB, MB};

    fn sample() -> (Measurement, Budget) {
        let m = Measurement { file_bytes: Some(184 * KB), private: Some(12 * MB), resident: Some(15 * MB), peak: Some(16 * MB), committed: None, exact: true, cpu_percent: Some(0.0), startup_ms: Some(38), process_count: 2 };
        (m, Budget::default())
    }

    #[test]
    fn text_names_what_is_over() {
        let (m, b) = sample();
        let t = text(&m, &judge(&m, &b), &b, &["something to know".into()], false);
        assert!(t.contains("PASS  file"), "{t}");
        assert!(t.contains("OVER  memory"), "{t}");
        assert!(t.contains("2 processes"), "{t}");
        assert!(t.contains("38 ms to first idle"), "{t}");
        assert!(t.contains("note: something to know"), "{t}");
        assert!(t.ends_with("over budget: memory"), "{t}");
        assert!(!t.contains('\x1b'), "no colour codes unless asked");
    }

    #[test]
    fn text_says_under_budget_when_all_pass() {
        let (mut m, b) = sample();
        m.private = Some(2 * MB);
        assert!(text(&m, &judge(&m, &b), &b, &[], false).ends_with("under budget"));
    }

    #[test]
    fn json_has_the_numbers_and_stays_valid_with_quotes() {
        let (m, b) = sample();
        let j = json(&m, &judge(&m, &b), &b, &["a \"quoted\" note".into()], "source");
        assert!(j.contains("\"pass\": false"));
        assert!(j.contains("\"privateBytes\": 12582912"));
        assert!(j.contains("\"committedBytes\": null"));
        assert!(j.contains("a \\\"quoted\\\" note"));
        assert_eq!(j.matches('{').count(), j.matches('}').count());
    }
}
