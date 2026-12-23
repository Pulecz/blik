# windows-drive.ps1 FOLDER - the half of scripts/windows-test.py that runs on the Windows desktop (T-547): it does the lines
# of FOLDER\steps.txt one after the other and writes FOLDER\log.txt. Keys go out only while blik has the focus; every wait is for
# a title, a file or a line of blik's own, never for a time. blik's settings and logs go into FOLDER, not into the account's.
param([string]$Folder)
$ErrorActionPreference = "Stop"
$env:APPDATA = "$Folder\roaming"; $env:LOCALAPPDATA = "$Folder\local"
New-Item -ItemType Directory -Force $env:APPDATA, $env:LOCALAPPDATA | Out-Null
$lines = New-Object Collections.Generic.List[string]
Add-Type @"
using System; using System.Threading; using System.Runtime.InteropServices;
public static class Desk {
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern uint MapVirtualKey(uint c, uint t);
  [DllImport("user32.dll")] static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
  public static uint Front() { uint p; GetWindowThreadProcessId(GetForegroundWindow(), out p); return p; }
  static void Send(byte vk, uint flags) { keybd_event(vk, (byte)MapVirtualKey(vk, 0), flags, UIntPtr.Zero); }
  // Shift is held around the key as a finger holds it: blik asks whether it is down when its frame runs
  public static void Key(byte vk, bool ext, bool shift) {
    if (shift) { Send(0x10, 0); Thread.Sleep(80); }
    Send(vk, ext ? 1u : 0u); Send(vk, ext ? 3u : 2u);
    if (shift) { Thread.Sleep(80); Send(0x10, 2); } }
}
"@
$named = @{ right=0x27; left=0x25; enter=0x0D; delete=0x2E }
$blik = $null; $rc = 0

function Until($what, $test, $secs = 15) {
    $end = (Get-Date).AddSeconds($secs)
    while (-not (& $test)) {
        if ((Get-Date) -gt $end) { throw "waited $secs s for $what" }
        if ($blik -and $blik.HasExited) { throw "blik ended with code $($blik.ExitCode)" }
        Start-Sleep -Milliseconds 20
    }
}
function Said {
    # blik still writes into the file
    $f = New-Object IO.FileStream "$Folder\out.txt", "Open", "Read", "ReadWrite"
    try { (New-Object IO.StreamReader $f).ReadToEnd() } finally { $f.Dispose() }
}

try {
    foreach ($line in Get-Content "$Folder\steps.txt" -Encoding UTF8) {
        $verb, $rest = $line -split " ", 2
        switch ($verb) {
            "start" {
                $blik = Start-Process "$Folder\blik.exe" $rest -PassThru -RedirectStandardOutput "$Folder\out.txt" -RedirectStandardError "$Folder\err.txt"
                Until "a window" { $blik.Refresh(); $blik.MainWindowHandle -ne 0 } 30
            }
            "title" { Until "the title $rest" { $blik.Refresh(); $blik.MainWindowTitle.Contains($rest) } }
            "said" { Until "blik saying $rest" { (Said).Contains($rest) } }
            "file" { Until "the file $rest" { Test-Path -LiteralPath $rest } }
            "nofile" { Until "the file $rest to be gone" { -not (Test-Path -LiteralPath $rest) } }
            "append" { $file, $text = $rest -split " ", 2; Add-Content $file $text -Encoding ASCII }
            "key" {
                if ([Desk]::Front() -ne $blik.Id) { $blik.Refresh(); [Desk]::SetForegroundWindow($blik.MainWindowHandle) | Out-Null }
                Until "the focus" { [Desk]::Front() -eq $blik.Id } 10
                $shift = $rest.StartsWith("shift+"); $name = $rest -replace "^shift\+"
                $code = if ($named.ContainsKey($name)) { $named[$name] } else { [byte][char]$name.ToUpper() }
                [Desk]::Key($code, ($code -ge 0x25 -and $code -le 0x2E), $shift)
            }
            "quit" {
                $blik.CloseMainWindow() | Out-Null
                if (-not $blik.WaitForExit(10000)) { throw "blik did not close" }
                $blik = $null
            }
            default { throw "no such step" }
        }
        $lines.Add("ok $line")
    }
} catch {
    $lines.Add("FAIL $line : $($_.Exception.Message)"); $rc = 1
    if ($blik -and -not $blik.HasExited) { Stop-Process -Id $blik.Id }
}
$lines.Add("DONE $rc")
# written beside and renamed, so the reader never sees half a file
Set-Content "$Folder\log.part" $lines -Encoding UTF8
Move-Item "$Folder\log.part" "$Folder\log.txt"

