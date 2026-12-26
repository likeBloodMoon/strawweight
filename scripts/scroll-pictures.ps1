# Runs in CI after Scroll has been weighed. Takes a picture of its window with the
# large log open, and measures what the system's file dialog costs: Scroll is weighed,
# the dialog is opened and closed, and Scroll is weighed again.
#
#   pwsh scripts/scroll-pictures.ps1 -Exe scroll.exe -Log big.log -Scale onemeg.exe
param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [Parameter(Mandatory = $true)][string]$Log,
    [Parameter(Mandatory = $true)][string]$Scale
)
$ErrorActionPreference = 'Stop'
Add-Type -Namespace Onemeg -Name Window -MemberDefinition @'
[DllImport("user32.dll")] public static extern IntPtr SendMessageW(IntPtr window, uint message, IntPtr wparam, IntPtr lparam);
[DllImport("user32.dll")] public static extern IntPtr PostMessageW(IntPtr window, uint message, IntPtr wparam, IntPtr lparam);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string cls, string title);
'@

$app = Start-Process -FilePath $Exe -ArgumentList "`"$Log`"" -PassThru
try {
    $deadline = (Get-Date).AddSeconds(90)
    do { Start-Sleep -Milliseconds 250; $title = (Get-Process -Id $app.Id).MainWindowTitle } while ($title -notmatch 'lines$' -and (Get-Date) -lt $deadline)
    if ($title -notmatch 'lines$') { throw "Scroll did not finish counting lines: $title" }
    $window = (Get-Process -Id $app.Id).MainWindowHandle
    [void][Onemeg.Window]::SendMessageW($window, 0x0100, [IntPtr]0x23, [IntPtr]::Zero)   # End
    Start-Sleep -Milliseconds 500
    powershell -NoProfile -ExecutionPolicy Bypass -File "$PSScriptRoot\window-shot.ps1" -ProcessId $app.Id -Out scroll.png

    & $Scale weigh --pid $app.Id --settle 1 --sample 2 --class document --json | Out-File -Encoding utf8 scroll-dialog-before-scorecard.json
    [void][Onemeg.Window]::PostMessageW($window, 0x0111, [IntPtr]1, [IntPtr]::Zero)      # Scroll's own "open a file"
    Start-Sleep -Seconds 5
    $dialog = [Onemeg.Window]::FindWindowW('#32770', 'Open')
    if ($dialog -eq [IntPtr]::Zero) { throw 'the file dialog did not open' }
    [void][Onemeg.Window]::PostMessageW($dialog, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero)  # close it
    Start-Sleep -Seconds 3
    if (-not (Get-Process -Id $app.Id).Responding) { throw 'Scroll stopped answering after the dialog' }
    & $Scale weigh --pid $app.Id --settle 1 --sample 2 --class document --json | Out-File -Encoding utf8 scroll-dialog-after-scorecard.json
    'the file dialog opened and closed, and Scroll is still answering'
}
finally {
    Stop-Process -Id $app.Id -ErrorAction SilentlyContinue
}
