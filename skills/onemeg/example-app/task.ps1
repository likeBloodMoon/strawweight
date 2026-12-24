# The work Jot is weighed at: a long note pasted in, saved, then deleted again.
#
#   onemeg weigh jot.exe --task "powershell -NoProfile -ExecutionPolicy Bypass -File task.ps1" -- scratch.txt
#
# onemeg runs this while it watches the app and passes the app's process id in
# ONEMEG_PID. It works on any window whose text box is the standard Windows one.
# Give the app a scratch file to work on: the task replaces whatever is in the box.
param([int]$Kilobytes = 100)
$ErrorActionPreference = 'Stop'

Add-Type -Namespace Onemeg -Name Win -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)]
public static extern IntPtr FindWindowExW(IntPtr parent, IntPtr after, string cls, string title);
[DllImport("user32.dll", CharSet = CharSet.Unicode)]
public static extern IntPtr SendMessageW(IntPtr window, uint message, IntPtr wparam, string lparam);
[DllImport("user32.dll", EntryPoint = "SendMessageW")]
public static extern IntPtr SendNumbers(IntPtr window, uint message, IntPtr wparam, IntPtr lparam);
'@

$window = (Get-Process -Id $env:ONEMEG_PID).MainWindowHandle
if ($window -eq [IntPtr]::Zero) { throw "process $($env:ONEMEG_PID) has no window" }
$box = [Onemeg.Win]::FindWindowExW($window, [IntPtr]::Zero, 'Edit', $null)
if ($box -eq [IntPtr]::Zero) { throw 'the window has no standard text box' }

# Select everything and type over it, the way a paste does (it can be undone, and the
# app is told the text changed).
function Set-Note([string]$text) {
    [void][Onemeg.Win]::SendNumbers($box, 0xB1, [IntPtr]0, [IntPtr](-1))
    [void][Onemeg.Win]::SendMessageW($box, 0xC2, [IntPtr]1, $text)
}

$note = New-Object System.Text.StringBuilder
$n = 0
while ($note.Length -lt $Kilobytes * 1024) {
    $n++
    [void]$note.Append("$n. The quick brown fox jumps over the lazy dog and makes a note of it, twice. ").Append("`r`n")
}

Set-Note $note.ToString()
Start-Sleep -Milliseconds 1500   # long enough for the app to save
Set-Note ''
Start-Sleep -Milliseconds 1500
