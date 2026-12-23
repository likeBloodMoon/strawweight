//! What the scale needs from the operating system, and the process-tree bookkeeping
//! that is the same everywhere.

use std::collections::BTreeSet;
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
    /// CPU time used since the process started.
    pub cpu: Duration,
}

/// Follows an app and everything it starts, even when the first process exits.
#[derive(Debug)]
pub struct Tracker {
    known: BTreeSet<u32>,
    /// Every process that was ever part of the family, so a child that shows up after
    /// its parent has gone is still recognised.
    ever: BTreeSet<u32>,
    group: u32,
}

impl Tracker {
    /// `group` is the process group the app was started in, or 0 when there is none.
    pub fn new(root: u32, group: u32) -> Self {
        Tracker { known: BTreeSet::from([root]), ever: BTreeSet::from([root]), group }
    }

    /// Bring the set up to date with a fresh process list: adopt new descendants and
    /// group members first, then forget what has exited.
    pub fn update(&mut self, all: &[Proc]) {
        loop {
            let mut grew = false;
            for p in all {
                let ours = self.ever.contains(&p.ppid) || (self.group != 0 && p.group == self.group);
                if ours && self.known.insert(p.pid) {
                    self.ever.insert(p.pid);
                    grew = true;
                }
            }
            if !grew {
                break;
            }
        }
        let live: BTreeSet<u32> = all.iter().map(|p| p.pid).collect();
        self.known.retain(|pid| live.contains(pid));
    }

    pub fn pids(&self) -> Vec<u32> {
        self.known.iter().copied().collect()
    }

    pub fn is_empty(&self) -> bool {
        self.known.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pid: u32, ppid: u32) -> Proc {
        Proc { pid, ppid, group: 0 }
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
        t.update(&[Proc { pid: 20, ppid: 1, group: 10 }, Proc { pid: 30, ppid: 1, group: 7 }]);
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
