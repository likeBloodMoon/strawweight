# What the scale measures, and how

## The run

1. Read the size of the app's file, or of everything under `--ship`.
2. Start the app.
3. **Settle** (5 s by default): wait while it finishes starting, and keep a
   list of every process it starts. If the app is still busy after that, keep
   waiting until it uses under 1 % of a core, up to 30 s in total
   (`--settle-max`). An app that never goes quiet is weighed anyway and the
   scorecard says so.
4. **Sample** (5 s by default): read memory and CPU time about four times a
   second while nobody touches the app.
5. Stop the app and everything it started, unless `--keep` was given.
6. Print the scorecard and exit 0, 1 or 2.

## The numbers

**file.** Bytes on disk. 1 MB is 1,048,576 bytes, as Explorer and Task
Manager count.

**memory.** Private memory in RAM: pages that belong to this app alone.
Shared system libraries are not charged to it, because they are in memory
whether the app runs or not.

- Windows: the private working set, which is the Memory column in Task
  Manager's Details and Processes views. Read from the system's process
  table.
- Linux: private pages plus swapped pages, from `/proc/<pid>/smaps_rollup`.

It is summed over every process the app started, and the value reported is
the median of the samples, so one brief spike doesn't decide the result.

**idle CPU.** CPU time the processes used during the sample, as a share of
one core over that time.

**startup** (Windows). Time from starting the process until its window is
waiting for input. Not available for console programs. Reported, and judged
only when a limit is set.

Also shown, not judged: memory in RAM including shared libraries, the peak
of that, and on Windows the committed memory (what the system has promised
the app, used or not).

## The process tree

The scale follows children, grandchildren and so on, including the case
where the first process starts the real app and exits. Web views and helper
processes are part of the app and are counted.

## What it can't tell you

- **Memory under use.** It measures an app doing nothing. Opening a large
  file is a different number; pass the file as an argument after `--` to
  weigh that state.
- **Other machines.** Memory varies a little with Windows version, screen
  density and window size. A result is a measurement on one machine.
- **Trimmed memory.** A minimised window or an explicit trim call can make
  an app look lighter than it is. Weigh it visible and untouched.
- **Display.** A windowed app needs a desktop session to start. On a
  machine without one, `--file-only` still weighs the file.

## Why the default memory budget is 10 MB

It sits in the gap the baselines show. In CI, windows drawn with the
system's own controls idle between 1 and 8 MB, and windows that bring a
browser engine idle near 60 MB (`toolkits.md` has the table). 10 MB passes
the first kind and fails the second. Set your own in `onemeg.json` at any
time.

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

`onemeg.json`, in the folder the scale is run from:

```json
{
  "maxFile": "1mb",
  "maxMemory": "10mb",
  "maxCpu": 0.5,
  "maxStartup": 300,
  "settle": 5,
  "settleMax": 30,
  "sample": 5
}
```

Flags win over the file.
