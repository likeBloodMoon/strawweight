# The work Scroll is weighed at: a large log opened, read from end to end, and closed.
#
#   onemeg weigh scroll.exe --task "powershell -NoProfile -ExecutionPolicy Bypass -File task.ps1 -File big.log"
#
# onemeg runs this while it watches the app and passes the app's process id in
# ONEMEG_PID. Nothing here needs the keyboard, the mouse or the window in front.
param([Parameter(Mandatory = $true)][string]$File)
$ErrorActionPreference = 'Stop'

Add-Type -Namespace Onemeg -Name Keys -MemberDefinition @'
[DllImport("user32.dll")]
public static extern IntPtr SendMessageW(IntPtr window, uint message, IntPtr wparam, IntPtr lparam);
'@

$app = Get-Process -Id $env:ONEMEG_PID
$scroll = $app.Path
function Title { (Get-Process -Id $env:ONEMEG_PID).MainWindowTitle }
function Press([int]$key, [int]$times = 1) {
    $window = (Get-Process -Id $env:ONEMEG_PID).MainWindowHandle
    for ($i = 0; $i -lt $times; $i++) {
        [void][Onemeg.Keys]::SendMessageW($window, 0x0100, [IntPtr]$key, [IntPtr]::Zero)   # WM_KEYDOWN
        Start-Sleep -Milliseconds 25
    }
}

# A second Scroll hands the file to the window that is already open, and exits.
Start-Process -FilePath $scroll -ArgumentList "`"$File`"" -Wait

# Read while it is still counting lines, the way someone impatient would.
Press 0x22 10   # Page Down

$deadline = (Get-Date).AddSeconds(90)
while ((Title) -match 'indexing' -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 200 }
if ((Title) -notmatch 'lines$') { throw "the file was not ready in time: $(Title)" }

Press 0x23      # End
Press 0x21 20   # Page Up
Press 0x24      # Home
Press 0x22 20   # Page Down
Press 0x23      # End
Start-Sleep -Milliseconds 500

Start-Process -FilePath $scroll -ArgumentList '--close' -Wait
if ((Title) -ne 'Scroll') { throw "the file was not closed: $(Title)" }
Start-Sleep -Seconds 1
