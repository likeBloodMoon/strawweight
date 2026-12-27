//! onemeg: a scale for desktop apps. Starts the app, lets it settle, weighs the file,
//! the idle memory of everything it started and the CPU it burns doing nothing. Given a
//! task, it also weighs the app at work: the most it held, what it kept afterwards and
//! how long its window stopped answering.

mod args;
mod budget;
mod report;
mod sys;

use args::{Args, Command};
use budget::Measurement;
use std::collections::BTreeMap;
use std::io::IsTerminal;
use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, Instant};

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    match args::parse(&argv) {
        Ok(Command::Help) => {
            println!("{}", args::USAGE);
            ExitCode::SUCCESS
        }
        Ok(Command::Classes) => {
            println!("{}", report::classes());
            ExitCode::SUCCESS
        }
        Ok(Command::Version) => {
            println!("{}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Ok(Command::Weigh(a)) => match weigh(&a) {
            Ok(pass) => ExitCode::from(if pass { 0 } else { 1 }),
            Err(msg) => {
                eprintln!("onemeg: {msg}");
                ExitCode::from(2)
            }
        },
        Err(msg) => {
            eprintln!("onemeg: {msg}\n\n{}   (--help for all options)", args::USAGE.lines().next().unwrap_or(""));
            ExitCode::from(2)
        }
    }
}

fn folder_size(dir: &Path) -> std::io::Result<u64> {
    let mut total = 0;
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let meta = entry.metadata()?;
        total += if meta.is_dir() { folder_size(&entry.path())? } else { meta.len() };
    }
    Ok(total)
}

fn shipped_size(a: &Args) -> Result<Option<u64>, String> {
    if let Some(dir) = &a.ship {
        if !dir.is_dir() {
            return Err(format!("--ship: {} is not a folder", dir.display()));
        }
        return folder_size(dir).map(Some).map_err(|e| format!("could not read {}: {e}", dir.display()));
    }
    match &a.app {
        Some(app) => match std::fs::metadata(app) {
            Ok(meta) if meta.is_file() => Ok(Some(meta.len())),
            Ok(_) => Err(format!("{} is not a file (for an app that ships as a folder, add --ship <folder>)", app.display())),
            Err(e) => Err(format!("could not find {}: {e}", app.display())),
        },
        None => Ok(None),
    }
}

fn read_config() -> Result<BTreeMap<String, String>, String> {
    match std::fs::read_to_string("onemeg.json") {
        Ok(text) => budget::parse_flat_json(&text).map_err(|e| format!("onemeg.json is not valid: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        // It is there, so someone set limits in it. Weighing with the defaults instead
        // would pass or fail an app against limits nobody chose.
        Err(e) => Err(format!("onemeg.json could not be read: {e}")),
    }
}

fn median(mut v: Vec<u64>) -> u64 {
    v.sort_unstable();
    v[v.len() / 2]
}

fn weigh(a: &Args) -> Result<bool, String> {
    let (budget, timing) = args::resolve(a, &read_config()?)?;
    // Read it before weighing: a wrong file should not cost a minute first, and the same
    // file may be written again at the end.
    let before = match &a.compare {
        Some(file) => {
            let text = std::fs::read_to_string(file).map_err(|e| format!("--compare: could not read {}: {e}", file.display()))?;
            Some(budget::read_report(&text, sys::MEMORY_SOURCE).map_err(|e| format!("--compare: {}: {e}", file.display()))?)
        }
        None => None,
    };
    let mut m = Measurement { file_bytes: shipped_size(a)?, exact: true, ..Default::default() };
    let mut notes = Vec::new();

    if !a.file_only {
        measure_running(a, &timing, budget.max_startup_ms, &mut m, &mut notes)?;
    }

    let verdicts = budget::judge(&m, &budget);
    let skipped = not_checked(a, &timing, &m, &budget);
    let json = report::json(&m, &verdicts, &skipped, &budget, &notes, sys::MEMORY_SOURCE, sys::cpu_source());
    if let Some(file) = &a.save {
        std::fs::write(file, format!("{json}\n")).map_err(|e| format!("--save: could not write {}: {e}", file.display()))?;
    }
    if a.json {
        println!("{json}");
    } else {
        let color = std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none();
        println!("{}", report::text(&verdicts, &skipped, &m, &budget, &notes, before.as_ref(), color));
    }
    Ok(verdicts.iter().all(|v| v.pass))
}

/// The limits of the class that nothing was held against, each with the reason. A pass
/// says nothing about these, so the scorecard has to.
fn not_checked(a: &Args, timing: &args::Timing, m: &Measurement, b: &budget::Budget) -> Vec<budget::Skipped> {
    let mut out = Vec::new();
    let mut skip = |metric: &'static str, limit: String, why: &str| out.push(budget::Skipped { metric, limit, why: why.to_string() });
    let size = budget::format_size;
    if m.file_bytes.is_none() {
        skip("file", size(b.max_file), "no file was named; --ship <folder> weighs what the app ships as");
    }
    if a.file_only {
        let why = "only the file was weighed";
        skip("memory", size(b.max_memory), why);
        skip("peak", size(b.max_peak), why);
        skip("kept", size(b.max_kept), why);
        skip("idle CPU", format!("{:.1} %", b.max_cpu), why);
        skip("freeze", format!("{} ms", b.max_freeze_ms), why);
        skip("startup", format!("{} ms", b.max_startup_ms), why);
        return out;
    }
    let cannot = "this system cannot measure it";
    if m.private.is_none() {
        skip("memory", size(b.max_memory), cannot);
    }
    if m.peak_private.is_none() {
        skip("peak", size(b.max_peak), cannot);
    }
    if m.kept.is_none() {
        skip("kept", size(b.max_kept), if timing.task.is_none() { "no --task was given, so the app was weighed at rest only" } else { cannot });
    }
    if m.cpu_percent.is_none() {
        skip("idle CPU", format!("{:.1} %", b.max_cpu), cannot);
    }
    let no_timing = "timing a window is not built for this system yet";
    if m.freeze_ms.is_none() {
        skip("freeze", format!("{} ms", b.max_freeze_ms), if sys::SEES_WINDOWS { "the app showed no window" } else { no_timing });
    }
    if m.startup_ms.is_none() {
        let why = if a.pid.is_some() {
            "the app was already running"
        } else if sys::TIMES_STARTUP {
            "the app has no window to wait for"
        } else {
            no_timing
        };
        skip("startup", format!("{} ms", b.max_startup_ms), why);
    }
    out
}

/// CPU time each process has used so far.
fn cpu_now(stats: &[(u32, sys::Stat)]) -> BTreeMap<u32, Duration> {
    stats.iter().map(|(pid, s)| (*pid, s.cpu)).collect()
}

/// What the app cost over one stretch of doing nothing.
struct Reading {
    private: u64,
    resident: u64,
    cpu_percent: Option<f64>,
    last: Vec<(u32, sys::Stat)>,
}

/// One app being weighed: the family of processes, and the most they have held so far.
struct Run<'a> {
    a: &'a Args,
    tracker: sys::Tracker,
    launched: Option<sys::Launched>,
    started: Instant,
    /// The most private memory seen in any look.
    peak: u64,
    watch: Option<sys::FreezeWatch>,
    in_task: bool,
}

impl Run<'_> {
    /// Look at the app once: who belongs to it now and what each process costs.
    fn look(&mut self) -> Result<Vec<(u32, sys::Stat)>, String> {
        // One look can miss a family in the instant a launcher hands over to its child,
        // so only believe "gone" after a few looks in a row.
        for attempt in 0..5 {
            let all = sys::procs().map_err(|e| format!("could not list processes: {e}"))?;
            self.tracker.update(&all);
            if !self.tracker.is_empty() {
                break;
            }
            if attempt < 4 {
                std::thread::sleep(Duration::from_millis(30));
            }
        }
        if self.tracker.is_empty() {
            let exit = self.launched.as_mut().and_then(|l| {
                let status = l.child.try_wait().ok().flatten();
                status.or_else(|| {
                    std::thread::sleep(Duration::from_millis(50));
                    l.child.try_wait().ok().flatten()
                })
            });
            let after = self.started.elapsed().as_secs_f64();
            return Err(match (self.a.pid, exit, self.in_task) {
                (_, _, true) => "the app exited while the task was running. A task has to leave the app open, so that what it kept can be weighed".to_string(),
                (Some(pid), _, _) => format!("no running process has the id {pid}"),
                (None, Some(status), _) => {
                    format!("the app exited ({status}) after {after:.1} s, before it could be weighed. A scale needs it to keep running: start it the way a user would, or pass what it needs after --")
                }
                (None, None, _) => format!("the app was gone after {after:.1} s, before it could be weighed"),
            });
        }
        let pids = self.tracker.pids();
        let stats = sys::stats(&pids);
        self.peak = self.peak.max(stats.iter().map(|(_, s)| s.private).sum());
        if let Some(watch) = &self.watch {
            watch.follow(&pids);
        }
        Ok(stats)
    }

    /// Wait until the app has stopped working: at least `settle`, then for as long as it
    /// is still busy, within reason. Weighing it sooner would charge its work to "idle".
    fn quiet(&mut self, timing: &args::Timing, notes: &mut Vec<String>, after_task: bool) -> Result<(), String> {
        let settle = Duration::from_secs_f64(timing.settle);
        let settle_max = Duration::from_secs_f64(timing.settle_max);
        let step = Duration::from_millis(100);
        let t0 = Instant::now();
        // Look often, so short-lived launchers are seen before they leave.
        loop {
            self.look()?;
            if t0.elapsed() >= settle {
                break;
            }
            std::thread::sleep(step.min(settle.saturating_sub(t0.elapsed())));
        }
        while t0.elapsed() < settle_max {
            let before = cpu_now(&self.look()?);
            let window = Duration::from_secs(1).min(settle_max.saturating_sub(t0.elapsed()));
            let w0 = Instant::now();
            while w0.elapsed() < window {
                std::thread::sleep(step.min(window.saturating_sub(w0.elapsed())));
                self.look()?;
            }
            let after = cpu_now(&self.look()?);
            let used: f64 = after.iter().filter_map(|(pid, end)| before.get(pid).map(|start| end.saturating_sub(*start).as_secs_f64())).sum();
            let wall = w0.elapsed().as_secs_f64();
            if wall <= 0.0 || used / wall * 100.0 <= budget::QUIET_CPU_PERCENT {
                break;
            }
            if t0.elapsed() >= settle_max {
                let secs = settle_max.as_secs_f64();
                notes.push(if after_task { format!("still busy {secs:.0} s after the task; weighed anyway") } else { format!("still busy after {secs:.0} s of waiting; weighed anyway") });
            }
        }
        Ok(())
    }

    /// Weigh the app while it does nothing.
    fn sample(&mut self, seconds: f64) -> Result<Reading, String> {
        let sample = Duration::from_secs_f64(seconds);
        let s0 = Instant::now();
        let (mut privates, mut residents) = (Vec::new(), Vec::new());
        let mut first: BTreeMap<u32, Duration> = BTreeMap::new();
        let mut last: BTreeMap<u32, Duration> = BTreeMap::new();
        let (mut first_at, mut last_at) = (None, Instant::now());
        let mut first_cycles: BTreeMap<u32, f64> = BTreeMap::new();
        let mut last_cycles: BTreeMap<u32, f64> = BTreeMap::new();
        let (mut core_first, mut core_last) = (None, None);
        let mut final_stats = Vec::new();
        loop {
            let stats = self.look()?;
            if !stats.is_empty() {
                let now = Instant::now();
                first_at.get_or_insert(now);
                last_at = now;
                privates.push(stats.iter().map(|(_, s)| s.private).sum::<u64>());
                residents.push(stats.iter().map(|(_, s)| s.resident).sum::<u64>());
                for (pid, s) in &stats {
                    first.entry(*pid).or_insert(s.cpu);
                    last.insert(*pid, s.cpu);
                    if let Some(cycles) = s.cycles {
                        first_cycles.entry(*pid).or_insert(cycles);
                        last_cycles.insert(*pid, cycles);
                    }
                }
                if let Some(core) = stats.first().and_then(|(_, s)| s.core_cycles) {
                    core_first.get_or_insert(core);
                    core_last = Some(core);
                }
                final_stats = stats;
            }
            if s0.elapsed() >= sample {
                break;
            }
            std::thread::sleep(Duration::from_millis(250).min(sample.saturating_sub(s0.elapsed())));
        }
        if final_stats.is_empty() {
            return Err("the app's processes could not be read (not allowed, or they exited)".into());
        }
        let mut cpu_percent = None;
        if let Some(first_at) = first_at {
            let wall = last_at.duration_since(first_at).as_secs_f64();
            if wall > 0.0 {
                let used: f64 = last.iter().map(|(pid, end)| end.saturating_sub(first[pid]).as_secs_f64()).sum();
                cpu_percent = Some(used / wall * 100.0);
            }
        }
        // Where the system counts processor cycles, use them: the app's cycles over the
        // cycles one core had in the same stretch. Both are the same kind of count, so the
        // processor changing speed in between does not bend the result.
        if let (Some(a), Some(b)) = (core_first, core_last) {
            if b > a && last_cycles.len() == last.len() {
                let used: f64 = last_cycles.iter().map(|(pid, end)| (end - first_cycles[pid]).max(0.0)).sum();
                cpu_percent = Some(used / (b - a) * 100.0);
            }
        }
        Ok(Reading { private: median(privates), resident: median(residents), cpu_percent, last: final_stats })
    }

    /// Run the command that makes the app work, watching the app the whole time.
    fn task(&mut self, command: &str, timeout: f64, notes: &mut Vec<String>) -> Result<(), String> {
        let pids = self.tracker.pids();
        let root = self.launched.as_ref().map(|l| l.child.id()).or(self.a.pid);
        let main = root.filter(|pid| pids.contains(pid)).or(pids.first().copied()).unwrap_or(0);
        let all: Vec<String> = pids.iter().map(u32::to_string).collect();
        let mut child = sys::shell(command)
            .env("ONEMEG_PID", main.to_string())
            .env("ONEMEG_PIDS", all.join(" "))
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .spawn()
            .map_err(|e| format!("could not start the task: {e}"))?;
        self.in_task = true;
        // The command is usually a shell that starts the real script. Follow everything
        // it starts, so that stopping the task stops all of it.
        let mut family = sys::Tracker::new(child.id(), sys::task_group(&child));
        let t0 = Instant::now();
        let outcome = loop {
            if let Ok(all) = sys::procs() {
                family.update(&all);
            }
            if let Err(e) = self.look() {
                break Err(e);
            }
            match child.try_wait() {
                Ok(Some(status)) if status.success() => break Ok(()),
                Ok(Some(status)) => break Err(format!("the task failed ({status}), so there is nothing fair to weigh: {command}")),
                Ok(None) => {}
                Err(e) => break Err(format!("could not follow the task: {e}")),
            }
            if t0.elapsed().as_secs_f64() >= timeout {
                break Err(format!("the task was still running after {timeout:.0} s (--task-timeout to allow more): {command}"));
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        if outcome.is_err() {
            // A task left running would go on driving the app, and would hold this
            // program's output open for whoever is reading it.
            if let Ok(all) = sys::procs() {
                family.update(&all);
            }
            for pid in family.pids() {
                sys::terminate(pid);
            }
            let _ = child.kill();
            let _ = child.wait();
        } else {
            // The task is over, so nothing of it should be left. A helper it started and
            // did not wait for could go on working the app while it is weighed again,
            // and would outlive this program. What a shell cleans up by itself gets a
            // moment to go first.
            let ours = self.tracker.pids();
            let t0 = Instant::now();
            let left = loop {
                if let Ok(all) = sys::procs() {
                    family.update(&all);
                }
                let left: Vec<u32> = family.pids().into_iter().filter(|pid| !ours.contains(pid)).collect();
                if left.is_empty() || t0.elapsed() >= Duration::from_millis(500) {
                    break left;
                }
                std::thread::sleep(Duration::from_millis(50));
            };
            if !left.is_empty() {
                for pid in &left {
                    sys::terminate(*pid);
                }
                let n = left.len();
                notes.push(format!(
                    "the task left {n} {} running when it ended; {} stopped so the app could be weighed alone",
                    if n == 1 { "process" } else { "processes" },
                    if n == 1 { "it was" } else { "they were" }
                ));
            }
        }
        self.in_task = false;
        outcome
    }

    fn weigh(&mut self, timing: &args::Timing, m: &mut Measurement, notes: &mut Vec<String>) -> Result<(), String> {
        self.quiet(timing, notes, false)?;

        // Nothing touches the app while it is weighed at rest. Timing freezes means
        // sending its window messages, and that would show up as CPU it did not ask for.
        let idle = self.sample(timing.sample)?;
        m.private = Some(idle.private);
        m.resident = Some(idle.resident);
        m.cpu_percent = idle.cpu_percent;
        let mut last = idle.last;

        // From here on, a window that stops answering is a freeze.
        self.watch = sys::FreezeWatch::start();
        if let Some(command) = &timing.task {
            self.task(command, timing.task_timeout, notes)?;
            self.quiet(timing, notes, true)?;
            let after = self.sample(timing.sample)?;
            m.after = Some(after.private);
            m.kept = Some(after.private.saturating_sub(idle.private));
            last = after.last;
        } else if self.watch.is_some() && !sys::windows_of(&self.tracker.pids()).is_empty() {
            // No task: still listen for a short while, so an app that stalls with
            // nothing to do is caught.
            let listen = Duration::from_secs_f64(timing.sample.min(2.0));
            let t0 = Instant::now();
            while t0.elapsed() < listen {
                self.look()?;
                std::thread::sleep(Duration::from_millis(100));
            }
        }

        m.peak_private = Some(self.peak);
        m.freeze_ms = self.watch.take().and_then(sys::FreezeWatch::finish).map(|d| d.as_millis() as u64);
        m.peak = Some(last.iter().map(|(_, s)| s.peak).sum());
        m.committed = last.iter().map(|(_, s)| s.committed).sum::<Option<u64>>();
        m.exact = last.iter().all(|(_, s)| s.exact);
        m.process_count = last.len();
        if !m.exact {
            notes.push("memory is a looser number than usual on this system; treat it as an upper bound".into());
        }
        Ok(())
    }
}

/// Stop an app that was started here, and everything it started.
fn stop(mut l: sys::Launched) {
    let mut family = sys::Tracker::new(l.child.id(), l.group);
    if let Ok(all) = sys::procs() {
        family.update(&all);
    }
    for pid in family.pids() {
        sys::terminate(pid);
    }
    let _ = l.child.kill();
    let _ = l.child.wait();
}

fn measure_running(a: &Args, timing: &args::Timing, max_startup_ms: u64, m: &mut Measurement, notes: &mut Vec<String>) -> Result<(), String> {
    let mut started = Instant::now();
    let mut launched = None;
    let tracker = match a.pid {
        Some(pid) => sys::Tracker::new(pid, 0),
        None => {
            let app = a.app.as_ref().expect("checked by the parser");
            let launch = || sys::launch(app, &a.app_args).map_err(|e| format!("could not start {}: {e}", app.display()));
            let mut l = launch()?;
            let first = l.startup;
            let mut fastest = l.startup;
            // The first start of a program that was just built or downloaded includes the
            // system reading and checking the new file, which is not the program's doing.
            // A start over the limit is tried again, twice at most, and the fastest counts.
            let mut starts = 1;
            while starts < 3 && !l.startup_gave_up && fastest.is_some_and(|s| s.as_millis() as u64 > max_startup_ms) {
                stop(l);
                std::thread::sleep(Duration::from_millis(300));
                started = Instant::now();
                l = launch()?;
                starts += 1;
                fastest = match (fastest, l.startup) {
                    (Some(a), Some(b)) => Some(a.min(b)),
                    (a, b) => a.or(b),
                };
            }
            if let (true, Some(first), Some(fastest)) = (starts > 1, first, fastest) {
                notes.push(format!(
                    "started {starts} times: the first start took {} ms and the fastest {} ms. The first start of a new program file is slower, because the system reads and checks it",
                    first.as_millis(),
                    fastest.as_millis()
                ));
            }
            if l.startup_gave_up {
                notes.push("its window was still not ready for input after 15 s".into());
            }
            m.startup_ms = fastest.map(|d| d.as_millis() as u64);
            let t = sys::Tracker::new(l.child.id(), l.group);
            launched = Some(l);
            t
        }
    };
    let mut run = Run { a, tracker, launched, started, peak: 0, watch: None, in_task: false };
    let result = run.weigh(timing, m, notes);
    if let Some(watch) = run.watch.take() {
        watch.finish();
    }

    if let Some(mut l) = run.launched {
        if a.keep && result.is_ok() {
            notes.push(format!("left running, process id {}", l.child.id()));
        } else {
            for pid in run.tracker.pids() {
                sys::terminate(pid);
            }
            let _ = l.child.kill();
            let _ = l.child.wait();
        }
    }
    result
}
