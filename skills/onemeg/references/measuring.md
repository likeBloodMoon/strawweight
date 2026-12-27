# What the scale measures, and how

## The run

1. Read the size of the app's file, or of everything under `--ship`.
2. Start the app.
3. **Settle** (5 s by default): wait while it finishes starting, and keep a
   list of every process it starts. If the app is still busy after that, keep
   waiting until it uses under 1 % of a core, up to 30 s in total
   (`--settle-max`). An app that never goes quiet is weighed anyway and the
   scorecard says so.
4. **Sample at rest** (5 s by default): read memory and CPU time about four
   times a second while nobody touches the app.
5. **Run the task**, if one was given. The scale watches the app the whole
   time, about twenty times a second.
6. **Settle and sample again**, the same way, once the task has ended.
7. Stop the app and everything it started, unless `--keep` was given.
8. Print the scorecard and exit 0, 1 or 2.

Without a task, steps 5 and 6 are skipped and the scorecard says the app
was weighed at rest only.

A limit that nothing was held against is never left out quietly. The
scorecard lists it as `not checked` with the reason, and `--json` lists it
under `notChecked`. A pass covers what was checked and nothing else.

## The task

A task is any command that makes the app do its real work and then undo it:
open a large file and close it, fill a list and clear it, play and stop.

```
onemeg weigh app.exe --task "powershell -File open-and-close.ps1"
```

or in `onemeg.json`: `{ "task": "powershell -File open-and-close.ps1" }`.

- It runs through `cmd /C` on Windows and `sh -c` elsewhere.
- It gets the app's process id in `ONEMEG_PID` (and every process of the
  app, separated by spaces, in `ONEMEG_PIDS`).
- It must leave the app running and exit with code 0. A task that fails,
  runs past `--task-timeout` (120 s) or closes the app is an error, exit 2,
  not a reading. The scale then stops the task and everything the
  task started.
- Its own processes are not counted as the app.
- It must finish what it starts. A helper it leaves running when it ends
  could go on working the app while the app is weighed again, so the scale
  stops it and the scorecard says so.
- End it on the undo step plus a short pause. The scale then waits for the
  app to go quiet before it weighs what was kept.

Size the task for the job the app is built for, and say what you chose. A
scratchpad is fairly asked to take a long note; a file manager, a folder of
thousands of files. `example-app/task.ps1` is a working example that needs
no keyboard or mouse: it sends the text straight to the window.

If the app can't be driven from a script, pass the document as an argument
after `--` instead. Peak and startup are then real; kept is not measured.

## The numbers

**file.** Bytes on disk. 1 MB is 1,048,576 bytes, as Explorer and Task
Manager count.

**memory.** Private memory in RAM at rest: pages that belong to this app
alone. Shared system libraries are not charged to it, because they are in
memory whether the app runs or not.

- Windows: the private working set, which is the Memory column in Task
  Manager's Details and Processes views. Read from the system's process
  table.
- Linux: private pages plus swapped pages, from `/proc/<pid>/smaps_rollup`.

It is summed over every process the app started, and the value reported is
the median of the samples, so one brief spike doesn't decide the result.

**peak.** The highest that same number was at any look during the run:
starting up, at rest, during the task and after it. The scale looks ten to
twenty times a second, so a spike shorter than about 50 ms can be missed.

**kept.** Memory at rest after the task, minus memory at rest before it.
This is what the app did not give back. It includes anything the app loaded
on first use and holds on to, which is why every class allows a little.

**idle CPU.** CPU time the processes used during the at-rest sample, as a
share of one core over that time. Nothing touches the app while this is
read.

- Windows: from processor cycles, which the system counts exactly for every
  process. The app's cycles are divided by the cycles one core had in the
  same stretch, counting idle ones, so nothing is converted into seconds
  and a processor that changes speed does not bend the result. The usual
  CPU-time figures move in steps of about 16 ms and count a program that
  wakes briefly only by luck; the scale falls back to them if the cycle
  counts are not there.
- Linux: from `/proc/<pid>/stat`, in steps of 10 ms. Over a 5 s sample the
  reading moves in steps of 0.2 %.

**freeze** (Windows). The longest any of the app's windows took to answer.
Once the at-rest sample is done, the scale sends each visible window a
message that needs no work, about sixty times a second, and times the
reply. It does this while the task runs and until the app has been weighed
again; without a task it listens for two seconds. A window answers only
when its program gets back to its message loop, so the wait is how long the
window was stuck. Console programs have no window and no freeze reading.

**startup** (Windows). Time from starting the process until its window is
waiting for input. Not available for console programs. A window that is
still not ready after 15 s is reported as that slow, and the scorecard says
so.

The first start of a program that was just built or downloaded is slower
than the rest, because the system reads and checks the new file. A build
machine starts every program for the first time, so a start that is over
the limit is tried again, twice at most, and the fastest start counts. The
scorecard says when this happened and gives both times. The limit is
therefore held against a warm start.

Also shown, not judged: memory in RAM including shared libraries, memory
after the task, and on Windows the committed memory (what the system has
promised the app, used or not).

## The process tree

The scale follows children, grandchildren and so on, including the case
where the first process starts the real app and exits. Web views and helper
processes are part of the app and are counted.

A system hands a process id out again once its process has gone. The scale
keeps each process's start time beside its id, so a newcomer that is given
an old id is not taken for the app, and neither are its children.

## What each system measures

| Reading | Windows | Linux |
|---|---|---|
| file | yes | yes |
| memory, peak, kept | private working set, the Memory column in Task Manager | private pages in RAM plus swap, from `smaps_rollup` |
| idle CPU | processor cycles, counted exactly at every switch | clock ticks of 10 ms |
| freeze | yes, for an app with a window | not yet |
| startup | yes, for an app with a window | not yet |

The two memory readings answer the same question, how much memory is this
app's alone, but they are counted by different systems and are not the same
number. Compare an app with itself, or with other apps weighed on the same
system. The class limits were set from programs weighed on Windows.

On Linux a pass therefore leaves the freeze and startup limits of the class
unchecked, and the scorecard says so on every run.

## What it can't tell you

- **Work you didn't put in the task.** Peak, kept and freeze describe the
  task that ran. A different document is a different reading.
- **Other machines.** Memory varies a little with Windows version, screen
  density and window size. A result is a measurement on one machine.
- **Trimmed memory.** A minimised window or an explicit trim call can make
  an app look lighter than it is. Weigh it visible and untouched.
- **Display.** A windowed app needs a desktop session to start. On a
  machine without one, `--file-only` still weighs the file.
- **Cold starts.** The first start after a restart or an install is slower
  than the one the limit is held against, and more so the more there is to
  read from disk. When the scale had to start an app again, the first time
  is in the note; otherwise it was not seen.
- **Freeze and startup on Linux.** The scale can't time a window there yet.
  Both are listed as not checked.
- **A window that answers but ignores you.** The freeze reading times how
  long a window takes to answer a message. A program that keeps answering
  messages while it is too busy to handle the keyboard and mouse, for
  instance by flooding its own queue, reads as responsive.

## Where the limits come from

From weighing real programs in CI, most of them known for staying small. `classes.md` has the
readings and the reasoning. Set your own in `onemeg.json` at any time.

## Without the scale

If the scale can't be built on the machine, the same numbers by hand:

**Windows (PowerShell).** Start the app, wait a few seconds, then:

```powershell
(Get-Item .\app.exe).Length                       # file size in bytes
Get-CimInstance Win32_PerfRawData_PerfProc_Process |
  Where-Object Name -like 'app*' |
  Select-Object Name, IDProcess, WorkingSetPrivate # private working set in bytes
$a = (Get-Process app).CPU; Start-Sleep 5; $b = (Get-Process app).CPU
($b - $a) / 5 * 100                               # idle CPU, percent of one core
```

Add the child processes by hand if the app starts any.

**Linux.**

```sh
stat -c %s ./app                                  # file size in bytes
grep -E '^(Private_|Swap:)' /proc/$(pidof app)/smaps_rollup   # add these up, in kB
```

## Configuration

`onemeg.json`, in the folder the scale is run from. Everything is optional:

```json
{
  "class": "document",
  "task": "powershell -NoProfile -File open-and-close.ps1",
  "taskTimeout": 120,
  "maxFile": "32mb",
  "maxMemory": "25mb",
  "maxPeak": "64mb",
  "maxKept": "4mb",
  "maxCpu": 0.5,
  "maxFreeze": 100,
  "maxStartup": 600,
  "settle": 5,
  "settleMax": 30,
  "sample": 5
}
```

A file that is there but can't be read, isn't valid JSON, or has a setting
the scale doesn't know is an error, exit 2. The scale never falls back to
the defaults quietly: that would judge the app against limits nobody chose.

The class sets every limit. A single limit in the file wins over the class,
and a flag wins over the file. Raising `maxMemory` raises the peak limit by as
much unless `maxPeak` is set, and the peak limit is never taken as lower than
the at-rest limit.

The file is plain JSON, so a backslash in a path is written `\\`.

## Comparing with last time

`--save last.json` writes the result to a file. `--compare last.json` puts what
each reading gained or lost since then at the end of its line. It only
informs; the limits alone decide. Memory differs a little from run to run, so
a few dozen kilobytes either way mean nothing. A result from Windows is not
compared with one from Linux, because they count memory differently.
