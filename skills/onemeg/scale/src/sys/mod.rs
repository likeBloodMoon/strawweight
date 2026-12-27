//! What the scale needs from the operating system, and the process-tree bookkeeping
//! that is the same everywhere.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

#[cfg(not(any(target_os = "linux", windows)))]
mod unsupported;
#[cfg(not(any(target_os = "linux", windows)))]
pub use unsupported::*;

/// One live process. `group` is the process group on Unix and 0 on Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Proc {
    pub pid: u32,
    pub ppid: u32,
    pub group: u32,
    /// When the process started, in whatever unit the system counts in; only ever
    /// compared with other start times. 0 when it is not known.
    pub started: u64,
}

/// What one process costs right now.
#[derive(Debug, Clone, Copy)]
pub struct Stat {
    /// Memory that belongs to this process alone and is in RAM. The number that is judged.
    pub private: u64,
    /// Everything of the process that is in RAM, shared libraries included.
    pub resident: u64,
    /// The highest `resident` has been.
    pub peak: u64,
    /// Memory the system has promised the process (Windows only).
    pub committed: Option<u64>,
    /// False when `private` had to fall back to a looser number.
    pub exact: bool,
    /// CPU time used since the process started, as the system's clock counts it.
    pub cpu: Duration,
    /// Processor cycles the process has used, where the system counts them.
    pub cycles: Option<f64>,
    /// Processor cycles one core has had to give in the same time, running or idle.
    /// A share of a core is cycles used over cycles available: the two are counted the
    /// same way over the same stretch, so nothing has to be turned into seconds.
    pub core_cycles: Option<f64>,
}

/// Times how long the app's windows take to answer. It asks each window a question that
/// needs no work, many times a second, from a thread of its own; a window whose program
/// is busy cannot answer until it gets back to its messages, and that wait is the freeze.
pub struct FreezeWatch {
    pids: Arc<Mutex<Vec<u32>>>,
    stop: Arc<AtomicBool>,
    thread: JoinHandle<Option<Duration>>,
}

impl FreezeWatch {
    /// A window stuck for this long is reported as stuck for this long, not waited out.
    const GIVE_UP: Duration = Duration::from_secs(10);
    const EVERY: Duration = Duration::from_millis(15);

    /// None on systems where windows cannot be asked.
    pub fn start() -> Option<Self> {
        if !SEES_WINDOWS {
            return None;
        }
        let pids = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let (their_pids, their_stop) = (Arc::clone(&pids), Arc::clone(&stop));
        let thread = std::thread::spawn(move || {
            let mut worst: Option<Duration> = None;
            while !their_stop.load(Ordering::Relaxed) {
                let now: Vec<u32> = their_pids.lock().map(|p| p.clone()).unwrap_or_default();
                for window in windows_of(&now) {
                    if let Some(took) = ping(window, Self::GIVE_UP) {
                        worst = Some(worst.map_or(took, |w| w.max(took)));
                    }
                }
                std::thread::sleep(Self::EVERY);
            }
            worst
        });
        Some(FreezeWatch { pids, stop, thread })
    }

    /// Tell the watch which processes belong to the app now.
    pub fn follow(&self, pids: &[u32]) {
        if let Ok(mut mine) = self.pids.lock() {
            if mine.as_slice() != pids {
                *mine = pids.to_vec();
            }
        }
    }

    /// The longest any window took to answer, or None when the app never showed one.
    pub fn finish(self) -> Option<Duration> {
        self.stop.store(true, Ordering::Relaxed);
        self.thread.join().ok().flatten()
    }
}

/// Follows an app and everything it starts, even when the first process exits.
#[derive(Debug)]
pub struct Tracker {
    /// The processes that are part of the family now, each with its start time.
    known: BTreeMap<u32, u64>,
    /// Every process that was ever part of the family, so a child that shows up after
    /// its parent has gone is still recognised.
    ever: Vec<Life>,
    group: u32,
}

#[derive(Debug)]
/// One process that was part of the family: its id, and the stretch of time in which a
/// child naming that id as its parent can really be its child. Ids are handed out again
/// once a process has gone, so the id alone is not enough.
struct Life {
    pid: u32,
    /// 0 until the process has been seen.
    started: u64,
    /// The start of whatever was seen holding the id after it, or the newest start time
    /// on the system when it was found gone. `u64::MAX` while it lives.
    ended: u64,
}

impl Tracker {
    /// `group` is the process group the app was started in, or 0 when there is none.
    pub fn new(root: u32, group: u32) -> Self {
        Tracker { known: BTreeMap::from([(root, 0)]), ever: vec![Life { pid: root, started: 0, ended: u64::MAX }], group }
    }

    fn life(&mut self, pid: u32, started: u64) -> Option<&mut Life> {
        self.ever.iter_mut().rev().find(|l| l.pid == pid && l.started == started)
    }

    /// Bring the set up to date with a fresh process list: let go of ids that now belong
    /// to someone else, adopt new descendants and group members, then forget what has
    /// exited.
    pub fn update(&mut self, all: &[Proc]) {
        for p in all {
            let Some(&since) = self.known.get(&p.pid) else { continue };
            if p.started == 0 || since == p.started {
                continue;
            }
            if since == 0 {
                // First sight of a process that was taken on by its id alone.
                self.known.insert(p.pid, p.started);
                if let Some(l) = self.life(p.pid, 0) {
                    l.started = p.started;
                }
            } else {
                // Same id, different start: ours has exited and this is another process.
                self.known.remove(&p.pid);
                if let Some(l) = self.life(p.pid, since) {
                    l.ended = l.ended.min(p.started);
                }
            }
        }
        loop {
            let mut grew = false;
            for p in all {
                if self.known.contains_key(&p.pid) {
                    continue;
                }
                let child = self.ever.iter().any(|l| l.pid == p.ppid && (p.started == 0 || (l.started <= p.started && p.started < l.ended)));
                if child || (self.group != 0 && p.group == self.group) {
                    self.known.insert(p.pid, p.started);
                    self.ever.push(Life { pid: p.pid, started: p.started, ended: u64::MAX });
                    grew = true;
                }
            }
            if !grew {
                break;
            }
        }
        let live: BTreeSet<u32> = all.iter().map(|p| p.pid).collect();
        // Anything that names a dead member as its parent and started after this moment
        // is the child of whoever holds the id next.
        let now = all.iter().map(|p| p.started).max().unwrap_or(0);
        let gone: Vec<(u32, u64)> = self.known.iter().filter(|(pid, _)| !live.contains(pid)).map(|(pid, since)| (*pid, *since)).collect();
        for (pid, since) in gone {
            self.known.remove(&pid);
            if now != 0 {
                if let Some(l) = self.life(pid, since) {
                    l.ended = l.ended.min(now + 1);
                }
            }
        }
    }

    pub fn pids(&self) -> Vec<u32> {
        self.known.keys().copied().collect()
    }

    pub fn is_empty(&self) -> bool {
        self.known.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pid: u32, ppid: u32) -> Proc {
        Proc { pid, ppid, group: 0, started: 0 }
    }

    /// A process with a known start time.
    fn at(pid: u32, ppid: u32, started: u64) -> Proc {
        Proc { pid, ppid, group: 0, started }
    }

    #[test]
    fn a_process_older_than_its_named_parent_is_not_its_child() {
        // Windows keeps a dead parent's id on the child. When that id is handed to a new
        // process, the old child seems to belong to it. Start times tell them apart: no
        // child is older than its parent.
        let mut t = Tracker::new(10, 0);
        t.update(&[at(10, 1, 500), at(77, 10, 200), at(11, 10, 600)]);
        assert_eq!(t.pids(), vec![10, 11]);
    }

    #[test]
    fn an_id_taken_over_by_a_new_process_is_no_longer_ours() {
        let mut t = Tracker::new(10, 0);
        t.update(&[at(10, 1, 500), at(11, 10, 600)]);
        assert_eq!(t.pids(), vec![10, 11]);
        // 11 exited and a stranger was given its id; the stranger starts a child of its own
        t.update(&[at(10, 1, 500), at(11, 99, 900), at(12, 11, 950)]);
        assert_eq!(t.pids(), vec![10]);
        // a child the old 11 started before it went still counts
        t.update(&[at(10, 1, 500), at(11, 99, 900), at(12, 11, 950), at(13, 11, 700)]);
        assert_eq!(t.pids(), vec![10, 13]);
    }

    #[test]
    fn an_id_reused_inside_the_family_starts_a_new_life() {
        let mut t = Tracker::new(10, 0);
        t.update(&[at(10, 1, 500), at(11, 10, 600)]);
        // 11 exited, and the app's next child happens to get the same id
        t.update(&[at(10, 1, 500), at(11, 10, 900), at(12, 11, 950)]);
        assert_eq!(t.pids(), vec![10, 11, 12]);
    }

    #[test]
    fn children_of_whoever_takes_a_dead_members_id_later_are_strangers() {
        let mut t = Tracker::new(10, 0);
        t.update(&[at(10, 1, 500), at(11, 10, 600), at(50, 1, 650)]);
        t.update(&[at(10, 1, 500), at(50, 1, 650)]); // 11 is gone
                                                     // much later a stranger has id 11 and starts a child
        t.update(&[at(10, 1, 500), at(50, 1, 650), at(11, 50, 900), at(12, 11, 950)]);
        assert_eq!(t.pids(), vec![10]);
    }

    #[test]
    fn follows_children_and_grandchildren() {
        let mut t = Tracker::new(10, 0);
        t.update(&[p(1, 0), p(10, 1), p(11, 10), p(12, 11), p(99, 1)]);
        assert_eq!(t.pids(), vec![10, 11, 12]);
    }

    #[test]
    fn grandchild_listed_before_its_parent_is_still_found() {
        let mut t = Tracker::new(10, 0);
        t.update(&[p(12, 11), p(11, 10), p(10, 1)]);
        assert_eq!(t.pids(), vec![10, 11, 12]);
    }

    #[test]
    fn keeps_a_child_whose_parent_exited_and_was_reparented() {
        let mut t = Tracker::new(10, 0);
        t.update(&[p(10, 1), p(11, 10)]);
        t.update(&[p(11, 1)]); // launcher gone, child adopted by init
        assert_eq!(t.pids(), vec![11]);
    }

    #[test]
    fn adopts_a_child_that_still_names_its_dead_parent() {
        // Windows keeps the parent id after the parent has exited.
        let mut t = Tracker::new(10, 0);
        t.update(&[p(11, 10)]);
        assert_eq!(t.pids(), vec![11]);
    }

    #[test]
    fn follows_the_process_group_when_the_launcher_vanishes_at_once() {
        let mut t = Tracker::new(10, 10);
        t.update(&[Proc { pid: 20, ppid: 1, group: 10, started: 0 }, Proc { pid: 30, ppid: 1, group: 7, started: 0 }]);
        assert_eq!(t.pids(), vec![20]);
    }

    #[test]
    fn a_child_that_appears_after_its_parent_left_is_still_adopted() {
        // The launcher can exit between two looks at the process list.
        let mut t = Tracker::new(10, 0);
        t.update(&[p(1, 0)]);
        assert!(t.is_empty());
        t.update(&[p(1, 0), p(11, 10)]);
        assert_eq!(t.pids(), vec![11]);
    }

    #[test]
    fn empty_when_everything_exited() {
        let mut t = Tracker::new(10, 0);
        t.update(&[p(1, 0)]);
        assert!(t.is_empty());
    }
}
