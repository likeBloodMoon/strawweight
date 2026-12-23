# Baselines

The same empty window, built the common ways, so CI can weigh each with
onemeg and publish the numbers side by side. None of this is part of the
skills.

| Folder | What it is |
|---|---|
| `electron-empty` | One Electron window showing "Hello." |
| `webview2-empty` | A small .NET shell hosting the system web view (WebView2), showing "Hello." |
| `winforms-empty` | One empty Windows Forms window on .NET |

The native entry in the comparison is Jot, the example app in
`skills/onemeg/example-app`, which does more than any of these: it loads,
edits and saves text.

Each is weighed once per CI run on GitHub's `windows-latest` machine. The
shipped size counts everything in the app's output folder. For the .NET
baselines that does not include the .NET runtime, which is already
installed on that machine.
