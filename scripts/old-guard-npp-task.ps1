# The work Notepad++ is weighed at in CI: open a 5 MB text file in the running window,
# then close it again. Run by scripts/old-guard.sh as the scale's --task.
param([string]$Exe, [string]$File)
$ErrorActionPreference = 'Stop'

Add-Type -Namespace Onemeg -Name Npp -MemberDefinition @'
[DllImport("user32.dll")]
public static extern IntPtr SendMessageW(IntPtr window, uint message, IntPtr wparam, IntPtr lparam);
'@

# A second Notepad++ hands the file to the one already running and exits.
Start-Process -FilePath $Exe -ArgumentList "`"$File`"" -Wait
Start-Sleep -Seconds 4

$window = (Get-Process -Id $env:ONEMEG_PID).MainWindowHandle
if ($window -eq [IntPtr]::Zero) { throw 'Notepad++ has no window' }
# WM_COMMAND with Notepad++'s own "File > Close All" (IDM_FILE_CLOSEALL).
[void][Onemeg.Npp]::SendMessageW($window, 0x0111, [IntPtr]41004, [IntPtr]::Zero)
Start-Sleep -Seconds 2
