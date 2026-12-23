# windows-drive.ps1 FOLDER - the half of scripts/windows-test.py that runs on the Windows desktop (T-547): it does the lines
# of FOLDER\steps.txt one after the other and writes FOLDER\log.txt. Keys go out only while blik has the focus; every wait is for
# a title, a file or a line of blik's own, never for a time. blik's settings and logs go into FOLDER, not into the account's.
param([string]$Folder)
$ErrorActionPreference = "Stop"
$env:APPDATA = "$Folder\roaming"; $env:LOCALAPPDATA = "$Folder\local"
New-Item -ItemType Directory -Force $env:APPDATA, $env:LOCALAPPDATA | Out-Null
$lines = New-Object Collections.Generic.List[string]
Add-Type @"
using System; using System.Diagnostics; using System.Threading; using System.Runtime.InteropServices;
public static class Desk {
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern uint MapVirtualKey(uint c, uint t);
  [DllImport("user32.dll")] static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr h);
  [DllImport("gdi32.dll")] static extern uint GetPixel(IntPtr dc, int x, int y);
  // looks at one spot of the screen as often as the screen changes, from its own thread. Windows fades a new window in, so a
  // white one shows as the desktop getting light: all three colours over the half counts (the desktop is dark at the spot)
  static volatile bool looking; static Thread eye;
  public static volatile int Looks, White; public static volatile uint Now; public static string Colours = "";
  public static void Look(int x, int y) {
    Looks = 0; White = 0; Colours = ""; looking = true; IntPtr dc = GetDC(IntPtr.Zero); Now = GetPixel(dc, x, y);
    eye = new Thread(() => { var t = Stopwatch.StartNew(); uint was = Now;
      while (looking) { uint c = GetPixel(dc, x, y); Looks++; if ((c & 0x808080) == 0x808080) White++;
        if (c != was) { Colours += " " + t.ElapsedMilliseconds + ":" + c.ToString("x6"); was = c; } Now = c; } });
    eye.Start(); }
  public static void LookAway() { looking = false; eye.Join(); }
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int what, out int value, int size);
  // there and not kept out of sight (blik hides a new window until it is drawn)
  public static bool Seen(IntPtr h) { int hidden; return DwmGetWindowAttribute(h, 14, out hidden, 4) == 0 && hidden == 0; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern uint GetDlgItemText(IntPtr h, int item, System.Text.StringBuilder text, int size);
  public static string Text(IntPtr box) { var s = new System.Text.StringBuilder(2000); GetDlgItemText(box, 0xFFFF, s, 2000); return s.ToString(); }
  public static uint Front() { uint p; GetWindowThreadProcessId(GetForegroundWindow(), out p); return p; }
  static void Send(byte vk, uint flags) { keybd_event(vk, (byte)MapVirtualKey(vk, 0), flags, UIntPtr.Zero); }
  // Shift or alt is held around the key as a finger holds it: blik asks whether it is down when its frame runs
  public static void Key(byte vk, bool ext, byte held) {
    if (held != 0) { Send(held, 0); Thread.Sleep(80); }
    Send(vk, ext ? 1u : 0u); Send(vk, ext ? 3u : 2u);
    if (held != 0) { Thread.Sleep(80); Send(held, 2); } }
}
"@
$named = @{ right=0x27; left=0x25; enter=0x0D; delete=0x2E; ">"=0xBE; "<"=0xBC }
$blik = $null; $rc = 0
Add-Type -AssemblyName System.Drawing, System.Windows.Forms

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
# a file that is being written anew is not there for a moment
function Sum($file) { try { (Get-FileHash $file).Hash } catch { $null } }

try {
    foreach ($line in Get-Content "$Folder\steps.txt" -Encoding UTF8) {
        $verb, $rest = $line -split " ", 2
        switch ($verb) {
            "start" {
                $blik = Start-Process "$Folder\blik\blik.exe" $rest -PassThru -RedirectStandardOutput "$Folder\out.txt" -RedirectStandardError "$Folder\err.txt"
                # by its title: winit has a window of its own before it, which must not be the one that "quit" closes
                Until "a window" { $blik.Refresh(); $blik.MainWindowTitle.StartsWith("blik") -and [Desk]::Seen($blik.MainWindowHandle) } 30
            }
            "watched" {
                # as start, with an eye on a spot of the new window all the while: it may never be white. Windows puts each new
                # window 26 pixels further on; this spot is in it every time, and never on the first start's question
                [Desk]::Look(300, 600); $desktop = [Desk]::Now
                if (($desktop -band 0x808080) -eq 0x808080) { throw "the desktop itself is light at the spot" }
                $blik = Start-Process "$Folder\blik\blik.exe" $rest -PassThru -RedirectStandardOutput "$Folder\out.txt" -RedirectStandardError "$Folder\err.txt"
                Until "the first picture" { [Desk]::Now -ne $desktop -and (Said).Contains("shown index=") } 30
                [Desk]::LookAway()
                $lines.Add("looked $([Desk]::Looks) times, white $([Desk]::White) times; ms:colour$([Desk]::Colours)")
                if ([Desk]::White) { throw "the new window was white" }
            }
            "doubleclick" {
                # through a link that the desktop itself opens: blik then has no terminal
                $link = (New-Object -ComObject WScript.Shell).CreateShortcut("$Folder\blik.lnk")
                $link.TargetPath = "$Folder\blik\blik.exe"; $link.Arguments = $rest; $link.Save()
                explorer.exe "$Folder\blik.lnk"
                Until "a program" { $null -ne ($script:blik = Get-Process blik -ErrorAction SilentlyContinue | Where-Object Path -eq "$Folder\blik\blik.exe") }
                Until "a window" { $blik.Refresh(); $blik.MainWindowTitle.StartsWith("blik") }
            }
            "box" { Until "a small window with $rest" { [Desk]::Text($blik.MainWindowHandle).Contains($rest) } }
            "copy" { $a, $b = $rest -split " ", 2; Copy-Item $a $b }
            "rename" { $a, $b = $rest -split " ", 2; Move-Item $a $b }
            "remove" { Remove-Item $rest }
            "bin" {
                # how many things the Recycle Bin shows: "bin count" keeps the number, "bin same" and "bin more" compare
                $count = { (New-Object -ComObject Shell.Application).NameSpace(10).Items().Count }
                if ($rest -eq "count") { $binned = & $count }
                elseif ($rest -eq "same") { Until "the Recycle Bin as before" { (& $count) -eq $binned } }
                else { Until "one more in the Recycle Bin" { (& $count) -eq $binned + 1 } }
            }
            "note" { $noted = (Sum $rest) }
            "changed" { Until "another $rest" { (Sum $rest) -notin $noted, $null } }
            "same" { Until "the old $rest" { (Sum $rest) -eq $noted } }
            "frames" { Until "$rest frames of video" { ([regex]::Matches((Said), "blik: vframe")).Count -ge [int]$rest } 30 }
            "title" { Until "the title $rest" { $blik.Refresh(); $blik.MainWindowTitle.Contains($rest) } }
            "said" { Until "blik saying $rest" { (Said).Contains($rest) } }
            "file" { Until "the file $rest" { Test-Path -LiteralPath $rest } }
            "nofile" { Until "the file $rest to be gone" { -not (Test-Path -LiteralPath $rest) } }
            "append" { $file, $text = $rest -split " ", 2; Add-Content $file $text -Encoding ASCII }
            "key" {
                if ([Desk]::Front() -ne $blik.Id) { $blik.Refresh(); [Desk]::SetForegroundWindow($blik.MainWindowHandle) | Out-Null }
                Until "the focus" { [Desk]::Front() -eq $blik.Id } 10
                $name = $rest -replace "^(shift|alt)\+"
                $held = if ($rest -match "^shift\+|^[<>]$") { 0x10 } elseif ($rest -match "^alt\+") { 0x12 } else { 0 }
                $code = if ($named.ContainsKey($name)) { $named[$name] } else { [byte][char]$name.ToUpper() }
                [Desk]::Key($code, ($code -ge 0x25 -and $code -le 0x2E), $held)
            }
            "shot" {
                $all = [Windows.Forms.Screen]::PrimaryScreen.Bounds
                $bits = New-Object Drawing.Bitmap $all.Width, $all.Height
                $pen = [Drawing.Graphics]::FromImage($bits)
                $pen.CopyFromScreen($all.Location, [Drawing.Point]::Empty, $all.Size)
                $bits.Save("$Folder\$rest.jpg", [Drawing.Imaging.ImageFormat]::Jpeg)
                $pen.Dispose(); $bits.Dispose()
            }
            "quit" {
                $blik.Refresh()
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

