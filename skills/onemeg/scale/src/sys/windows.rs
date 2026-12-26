//! Windows: one system call returns every process with its parent, memory and CPU time.
//! It is the same table Task Manager reads, so the numbers agree with it.

use super::{Proc, Stat};
use std::ffi::c_void;
use std::io;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

#[repr(C)]
struct UnicodeString {
    length: u16,
    maximum_length: u16,
    buffer: *mut u16,
}

/// SYSTEM_PROCESS_INFORMATION, up to the last field the scale reads.
#[repr(C)]
struct ProcessInfo {
    next_entry_offset: u32,
    number_of_threads: u32,
    working_set_private_size: i64,
    hard_fault_count: u32,
    number_of_threads_high_watermark: u32,
    cycle_time: u64,
    create_time: i64,
    user_time: i64,
    kernel_time: i64,
    image_name: UnicodeString,
    base_priority: i32,
    unique_process_id: usize,
    inherited_from_unique_process_id: usize,
    handle_count: u32,
    session_id: u32,
    unique_process_key: usize,
    peak_virtual_size: usize,
    virtual_size: usize,
    page_fault_count: u32,
    peak_working_set_size: usize,
    working_set_size: usize,
    quota_peak_paged_pool_usage: usize,
    quota_paged_pool_usage: usize,
    quota_peak_non_paged_pool_usage: usize,
    quota_non_paged_pool_usage: usize,
    pagefile_usage: usize,
    peak_pagefile_usage: usize,
    private_page_count: usize,
}

const SYSTEM_PROCESS_INFORMATION: u32 = 5;
const STATUS_INFO_LENGTH_MISMATCH: i32 = 0xC000_0004_u32 as i32;
const PROCESS_TERMINATE: u32 = 0x0001;

#[link(name = "ntdll")]
extern "system" {
    fn NtQuerySystemInformation(class: u32, buffer: *mut c_void, length: u32, returned: *mut u32) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
    fn TerminateProcess(process: *mut c_void, exit_code: u32) -> i32;
    fn CloseHandle(handle: *mut c_void) -> i32;
    fn GetLastError() -> u32;
    fn GetActiveProcessorCount(group: u16) -> u32;
}

/// Whether the last look at the process table could count CPU use in processor cycles.
static COUNTS_CYCLES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn cpu_source() -> &'static str {
    if COUNTS_CYCLES.load(std::sync::atomic::Ordering::Relaxed) {
        "processor cycles, as a share of the cycles one core had"
    } else {
        "clock ticks of about 16 ms"
    }
}

#[link(name = "user32")]
extern "system" {
    fn WaitForInputIdle(process: *mut c_void, milliseconds: u32) -> u32;
    fn EnumWindows(each: unsafe extern "system" fn(*mut c_void, isize) -> i32, param: isize) -> i32;
    fn GetWindowThreadProcessId(window: *mut c_void, pid: *mut u32) -> u32;
    fn IsWindowVisible(window: *mut c_void) -> i32;
    fn SendMessageTimeoutW(window: *mut c_void, message: u32, wparam: usize, lparam: isize, flags: u32, milliseconds: u32, result: *mut usize) -> isize;
}

struct Row {
    pid: u32,
    ppid: u32,
    /// When the process was created, in 100 ns steps.
    started: u64,
    stat: Stat,
}

fn table() -> io::Result<Vec<Row>> {
    // u64 storage keeps every entry aligned for the struct above.
    let mut buf: Vec<u64> = vec![0; 64 * 1024];
    loop {
        let mut needed = 0u32;
        let bytes = (buf.len() * 8) as u32;
        let status = unsafe { NtQuerySystemInformation(SYSTEM_PROCESS_INFORMATION, buf.as_mut_ptr().cast(), bytes, &mut needed) };
        if status == STATUS_INFO_LENGTH_MISMATCH {
            let want = (needed as usize).max(buf.len() * 8) + 256 * 1024;
            buf = vec![0; want / 8 + 1];
            continue;
        }
        if status < 0 {
            return Err(io::Error::new(io::ErrorKind::Other, format!("the system would not list processes (status {status:#x})")));
        }
        break;
    }
    let base = buf.as_ptr().cast::<u8>();
    let limit = buf.len() * 8;
    let mut rows = Vec::new();
    // Windows counts CPU use two ways. The usual one charges whoever is running when
    // the clock ticks, about every 16 ms, so a program that wakes briefly is counted by
    // luck. The other counts processor cycles exactly at every switch. Cycles are not
    // time, and how many fit in a second can change with the processor's speed, so they
    // are never turned into time here: the app's cycles are compared with the cycles
    // every process and the idle process used over the same stretch.
    let mut all_cycles = 0f64;
    let mut idle_cycles = 0u64;
    let mut offset = 0usize;
    loop {
        if offset + std::mem::size_of::<ProcessInfo>() > limit {
            break;
        }
        // SAFETY: the system filled the buffer with entries of at least this layout,
        // each starting at an 8-byte boundary, and `offset` stays inside the buffer.
        let info = unsafe { &*base.add(offset).cast::<ProcessInfo>() };
        let private_ws = info.working_set_private_size.max(0) as u64;
        let commit = info.private_page_count as u64;
        let ticks = (info.user_time.max(0) + info.kernel_time.max(0)) as u64; // 100 ns each
        rows.push(Row {
            pid: info.unique_process_id as u32,
            ppid: info.inherited_from_unique_process_id as u32,
            started: info.create_time.max(0) as u64,
            stat: Stat {
                private: if private_ws > 0 { private_ws } else { commit },
                resident: info.working_set_size as u64,
                peak: info.peak_working_set_size as u64,
                committed: Some(commit),
                exact: private_ws > 0,
                cpu: Duration::from_nanos(ticks * 100),
                cycles: Some(info.cycle_time as f64),
                core_cycles: None,
            },
        });
        all_cycles += info.cycle_time as f64;
        if info.unique_process_id == 0 {
            idle_cycles = info.cycle_time;
        }
        if info.next_entry_offset == 0 {
            break;
        }
        offset += info.next_entry_offset as usize;
    }
    // Without the idle process's cycles there is nothing to compare against, and the
    // reading falls back to clock ticks.
    let cores = unsafe { GetActiveProcessorCount(0xFFFF) }.max(1) as f64;
    let core_cycles = (idle_cycles > 0).then_some(all_cycles / cores);
    COUNTS_CYCLES.store(core_cycles.is_some(), std::sync::atomic::Ordering::Relaxed);
    for row in &mut rows {
        row.stat.core_cycles = core_cycles;
        if core_cycles.is_none() {
            row.stat.cycles = None;
        }
    }
    // If this program cannot find itself, the table was not read the way it is laid out,
    // and every number in it would be wrong.
    if !rows.iter().any(|r| r.pid == std::process::id()) {
        return Err(io::Error::new(io::ErrorKind::Other, "the process list could not be read on this version of Windows"));
    }
    Ok(rows)
}

pub fn procs() -> io::Result<Vec<Proc>> {
    // Process 0 is the idle process; it is nobody's parent and nobody's child.
    Ok(table()?.into_iter().filter(|r| r.pid != 0).map(|r| Proc { pid: r.pid, ppid: r.ppid, group: 0, started: r.started }).collect())
}

pub fn stats(pids: &[u32]) -> Vec<(u32, Stat)> {
    match table() {
        Ok(rows) => rows.into_iter().filter(|r| pids.contains(&r.pid)).map(|r| (r.pid, r.stat)).collect(),
        Err(_) => Vec::new(),
    }
}

pub struct Launched {
    pub child: Child,
    pub group: u32,
    pub startup: Option<Duration>,
    /// True when the window was still not ready for input when the wait was given up.
    pub startup_gave_up: bool,
}

const WAIT_TIMEOUT: u32 = 0x102;

/// Start the app and time how long it takes until its window is waiting for input.
pub fn launch(app: &Path, args: &[String]) -> io::Result<Launched> {
    let started = Instant::now();
    let child = Command::new(app).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    // Returns 0 once a windowed app is waiting for input. A timeout means it has a window
    // that is still not ready, which is a slow start and is reported as one. Anything
    // else means there is no window to wait for (a console program), and then there is
    // no startup time.
    let waited = unsafe { WaitForInputIdle(child.as_raw_handle().cast(), 15_000) };
    let startup = if waited == 0 || waited == WAIT_TIMEOUT { Some(started.elapsed()) } else { None };
    Ok(Launched { child, group: 0, startup, startup_gave_up: waited == WAIT_TIMEOUT })
}

pub fn terminate(pid: u32) {
    unsafe {
        let handle = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if !handle.is_null() {
            TerminateProcess(handle, 1);
            CloseHandle(handle);
        }
    }
}

pub const MEMORY_SOURCE: &str = "private working set, the Memory column in Task Manager";

pub const SEES_WINDOWS: bool = true;

/// Startup is the time until the window is waiting for input.
pub const TIMES_STARTUP: bool = true;

const WM_NULL: u32 = 0;
const SMTO_NORMAL: u32 = 0;
const ERROR_TIMEOUT: u32 = 1460;

struct Search<'a> {
    pids: &'a [u32],
    found: Vec<usize>,
}

unsafe extern "system" fn each_window(window: *mut c_void, param: isize) -> i32 {
    // SAFETY: `param` is the Search that windows_of passed in, alive for the whole call.
    let search = &mut *(param as *mut Search);
    let mut pid = 0u32;
    GetWindowThreadProcessId(window, &mut pid);
    if search.pids.contains(&pid) && IsWindowVisible(window) != 0 {
        search.found.push(window as usize);
    }
    1
}

/// The visible top-level windows that belong to these processes.
pub fn windows_of(pids: &[u32]) -> Vec<usize> {
    let mut search = Search { pids, found: Vec::new() };
    unsafe { EnumWindows(each_window, &mut search as *mut Search as isize) };
    search.found
}

/// Ask a window a question that needs no work and time the answer. None when the
/// window has gone; `give_up` when it had not answered by then.
pub fn ping(window: usize, give_up: Duration) -> Option<Duration> {
    let asked = Instant::now();
    let mut result = 0usize;
    let answered = unsafe { SendMessageTimeoutW(window as *mut c_void, WM_NULL, 0, 0, SMTO_NORMAL, give_up.as_millis() as u32, &mut result) };
    let took = asked.elapsed();
    if answered != 0 {
        Some(took)
    } else if unsafe { GetLastError() } == ERROR_TIMEOUT {
        Some(took.max(give_up))
    } else {
        None
    }
}

/// The command a task is run with.
pub fn shell(command: &str) -> Command {
    use std::os::windows::process::CommandExt;
    let mut c = Command::new("cmd");
    // /S with one pair of outer quotes hands the rest to cmd exactly as written.
    c.arg("/D").arg("/S").arg("/C").raw_arg(format!("\"{command}\""));
    c
}

/// Windows has no process groups; a task's children are found through their parents.
pub fn task_group(_task: &Child) -> u32 {
    0
}
