# windows-drive.ps1 FOLDER - the half of scripts/windows-test.py that runs on the Windows desktop (T-547): it does the lines
# of FOLDER\steps.txt one after the other and writes FOLDER\log.txt. Keys and clicks go out only while blik has the focus; every
# wait is for a title, a file, the screen or a line of blik's own, never for a time. blik's settings and logs go into FOLDER, not
# into the account's. `fresh NAME` begins a part, with the folders of made\ as they were: a step that fails ends its part, and
# the next one runs.
#   key, type, click, pick, over, hold, letgo, mouse   act; "said" looks at all blik said since its start, "then" at what it
#   said since the last of these. click, pick, over and hold take WHERE or WHERE|WORDS: the place blik gave WORDS in its line
#   "blik: WHERE ..."; pick and over want a line said since the last act, click and hold take an older one too.
# What a part changes in the account (the bin, who answers blik:// links) is written down before it is changed, and put back by the
# next part, at the end, and when the run breaks off. `windows-drive.ps1 FOLDER -Back NAME` does that for a run that was ended from
# outside: it ends the driver and what it started first, and takes FOLDER away; when it cannot, FOLDER\NAME says why. It needs no
# more rights than the driver, and gets none: no shell with more of them writes or deletes in FOLDER. Anybody can guess FOLDER's
# name and make it first, so the driver makes it closed to other accounts, and -Back leaves one alone that is not made so.
# -From DIR: where the files were sent to, a folder that only administrators write in; they are copied into FOLDER first.
param([string]$Folder, [string]$From, [string]$Back)
$ErrorActionPreference = "Stop"
$kept = "$Folder\before.txt"; $user = [Microsoft.Win32.Registry]::CurrentUser
$me = [Security.Principal.WindowsIdentity]::GetCurrent().User
# whether FOLDER is one that the driver made: no link, this account's own, and with a list of its own
function Ours {
    $d = Get-Item -Force -LiteralPath $Folder -ErrorAction SilentlyContinue
    if (-not $d -or $d.Attributes -band [IO.FileAttributes]::ReparsePoint) { return $false }
    $list = $d.GetAccessControl()
    $list.AreAccessRulesProtected -and $list.GetOwner([Security.Principal.SecurityIdentifier]) -eq $me
}
# the key that holds how large this account's bin on C: is
function BinKey {
    "Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket\Volume\" + ((Get-Volume -DriveLetter C).UniqueId -replace "^.*(\{.*\}).*$", '$1')
}
# the values NAMES of the key PATH as they are now; "*" where there is no such key
function Keep($path, $names) {
    if ((Test-Path $kept) -and @(Get-Content $kept -Encoding UTF8 | Where-Object { $_.StartsWith("$path`t") })) { return }
    $key = $user.OpenSubKey($path)
    if (-not $key) { Add-Content $kept "$path`t*" -Encoding UTF8; return }
    foreach ($n in $names) {
        $old = $key.GetValue($n, $null, "DoNotExpandEnvironmentNames")
        $kind = if ($null -ne $old) { $key.GetValueKind($n) } else { "" }
        Add-Content $kept "$path`t$n`t$kind`t$old" -Encoding UTF8
    }
    $key.Dispose()
}
function PutBack {
    if (-not (Test-Path $kept)) { return }
    $lines = @(Get-Content $kept -Encoding UTF8)
    # what a part may change, and no more: a line with another key ends this before anything is put back
    $may = @{ "Software\Classes\blik" = "*", "", "URL Protocol"; "Software\Classes\blik\shell\open\command" = "*", ""; (BinKey) = "*", "MaxCapacity", "NukeOnDelete" }
    foreach ($line in $lines) {
        $path, $name = ($line -split "`t", 4)[0, 1]
        if (-not $may.ContainsKey($path) -or $may[$path] -notcontains $name) { throw "before.txt names a value that no part changes: $path, $name" }
    }
    foreach ($line in $lines) {
        $path, $name, $kind, $old = $line -split "`t", 4
        if ($name -eq "*") { $user.DeleteSubKeyTree($path, $false); continue }
        $key = $user.CreateSubKey($path)
        if (-not $kind) { $key.DeleteValue($name, $false) }
        elseif ($kind -eq "DWord") { $key.SetValue($name, [int]$old, "DWord") }
        else { $key.SetValue($name, [string]$old, $kind) }
        $key.Dispose()
    }
    Move-Item -Force $kept "$Folder\put-back.txt"
}
# a program of this run, by its number and the moment it began: the number alone may be another program's by then
function Mine($process) { Add-Content "$Folder\mine.txt" "$($process.Id) $($process.StartTime.Ticks)" }
# when its last window goes, Edge starts itself again without one, and that one keeps its files in this folder and stays: from
# 2026-12-29 to 31 each run left one behind. It is known by a helper of its own whose line names the folder
function EdgeEnds {
    $end = (Get-Date).AddSeconds(20)
    while ((Get-Date) -lt $end) {
        $help = @(Get-CimInstance Win32_Process -Filter "Name = 'msedge.exe'" | Where-Object { $_.CommandLine -and $_.CommandLine.Contains("$Folder\") })
        if (-not $help) { return }
        foreach ($h in $help) {
            foreach ($id in $h.ParentProcessId, $h.ProcessId) {
                Get-Process -Id $id -ErrorAction SilentlyContinue | Where-Object Name -eq "msedge" | ForEach-Object { Stop-Process -Id $_.Id -Force -ErrorAction SilentlyContinue; $_.WaitForExit(10000) | Out-Null }
            }
        }
    }
    throw "an Edge of this run does not end"
}
if ($Back) {
    # nothing in it is believed, and no answer is written there
    if (-not (Ours)) { exit 2 }
    trap {
        # written beside and renamed, so the reader never sees half a file
        Set-Content "$Folder\back.part" "not put back: $($_.Exception.Message)" -Encoding UTF8
        Move-Item -Force "$Folder\back.part" "$Folder\$Back"; exit 1
    }
    foreach ($line in @(Get-Content "$Folder\mine.txt" -ErrorAction SilentlyContinue)) {
        $id, $ticks = $line -split " "
        Get-Process -Id $id -ErrorAction SilentlyContinue | Where-Object { $_.StartTime.Ticks -eq [long]$ticks } | ForEach-Object { Stop-Process -Id $_.Id -Force; $_.WaitForExit(10000) | Out-Null }
    }
    # blik starts itself anew for some of its work
    Get-Process blik -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq "$Folder\blik\blik.exe" } | ForEach-Object { Stop-Process -Id $_.Id -Force; $_.WaitForExit(10000) | Out-Null }
    EdgeEnds
    PutBack
    # what the test left in the bin, by the notes there; the rest of the bin is not ours
    $bin = "C:\`$Recycle.Bin\" + [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    foreach ($note in @(Get-ChildItem -Force -LiteralPath $bin -Filter "`$I*" -ErrorAction SilentlyContinue)) {
        $b = [IO.File]::ReadAllBytes($note.FullName)
        if ($b[0] -eq 2 -and [Text.Encoding]::Unicode.GetString($b, 28, $b.Length - 28).StartsWith("$Folder\")) {
            Remove-Item -Force -LiteralPath $note.FullName, "$bin\`$R$($note.Name.Substring(2))"
        }
    }
    # rd takes a folder that leads elsewhere away and leaves alone what is there
    cmd.exe /d /c rd /s /q $Folder
    if (Test-Path $Folder) { throw "the folder does not go away: a program of the test still runs there" }
    exit 0
}
# what goes wrong outside a step ends the run, and the reader hears it
trap {
    $why = "FAIL the driver, line $($_.InvocationInfo.ScriptLineNumber): $($_.Exception.Message)"
    if (Ours) {
        try { PutBack } catch { $why += "; not put back: $($_.Exception.Message)" }
        Set-Content "$Folder\log.txt" $why -Encoding UTF8
    }
    exit 1
}
if (Test-Path $Folder) { throw "$Folder is there already" }
# with its list from its first moment: this account, the administrators and the system
$list = New-Object Security.AccessControl.DirectorySecurity
$list.SetSecurityDescriptorSddlForm("D:PAI(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)(A;OICI;FA;;;$me)", "Access")
[IO.Directory]::CreateDirectory($Folder, $list) | Out-Null
if (-not (Ours)) { throw "$Folder is not as it was made" }
Copy-Item -Recurse -Force "$From\*" $Folder
Set-Location $Folder; [Environment]::CurrentDirectory = $Folder
Mine (Get-Process -Id $PID)
$env:APPDATA = "$Folder\roaming"; $env:LOCALAPPDATA = "$Folder\local"
New-Item -ItemType Directory -Force $env:APPDATA, $env:LOCALAPPDATA | Out-Null
$lines = New-Object Collections.Generic.List[string]
Add-Type @"
using System; using System.Diagnostics; using System.Threading; using System.Runtime.InteropServices;
public static class Desk {
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern uint MapVirtualKey(uint c, uint t);
  [DllImport("user32.dll")] static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr h);
  [DllImport("gdi32.dll")] static extern uint GetPixel(IntPtr dc, int x, int y);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint flags, int x, int y, int data, UIntPtr extra);
  [DllImport("user32.dll")] static extern short VkKeyScan(char c);
  [DllImport("user32.dll")] static extern IntPtr SendMessage(IntPtr h, uint what, IntPtr a, IntPtr b);
  [StructLayout(LayoutKind.Sequential)] struct Spot { public int x, y; }
  [StructLayout(LayoutKind.Sequential)] struct Box { public int left, top, right, bottom; }
  [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h, ref Spot p);
  [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h, out Box b);
  static Spot At(IntPtr h, double x, double y) { var p = new Spot { x = (int)Math.Round(x), y = (int)Math.Round(y) }; ClientToScreen(h, ref p); return p; }
  public static int[] Size(IntPtr h) { Box b; GetClientRect(h, out b); return new[] { b.right, b.bottom }; }
  // the colour of a pixel of the window, as rrggbb
  public static int Pixel(IntPtr h, double x, double y) { var p = At(h, x, y); IntPtr dc = GetDC(IntPtr.Zero); uint c = GetPixel(dc, p.x, p.y);
    ReleaseDC(IntPtr.Zero, dc); return (int)((c & 0xff) << 16 | (c & 0xff00) | c >> 16 & 0xff); }
  [DllImport("user32.dll")] static extern int ReleaseDC(IntPtr h, IntPtr dc);
  // a hand moves before it presses: the window sees where the pointer is first
  public static void Move(IntPtr h, double x, double y) { var p = At(h, x, y); SetCursorPos(p.x - 2, p.y); Thread.Sleep(30); SetCursorPos(p.x, p.y); Thread.Sleep(30); }
  public static void Press(bool down, bool right) { mouse_event(right ? (down ? 8u : 16u) : (down ? 2u : 4u), 0, 0, 0, UIntPtr.Zero); Thread.Sleep(40); }
  public static void Wheel(int detents) { mouse_event(0x800, 0, 0, detents * 120, UIntPtr.Zero); }
  public static void Hold(byte vk, bool down) { Send(vk, down ? 0u : 2u); Thread.Sleep(80); }
  public static void Type(string s) { foreach (char c in s) { short k = VkKeyScan(c); Key((byte)(k & 0xff), false, (k & 0x100) != 0 ? new byte[] { 0x10 } : new byte[0]); } }
  // the window's small icon: 0 when it has none of its own
  public static IntPtr Icon(IntPtr h) { return SendMessage(h, 0x7F, (IntPtr)0, IntPtr.Zero); }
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
  public static void LookAway() { looking = false; if (eye != null) eye.Join(); }
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int what, out int value, int size);
  // there and not kept out of sight (blik hides a new window until it is drawn)
  public static bool Seen(IntPtr h) { int hidden; return DwmGetWindowAttribute(h, 14, out hidden, 4) == 0 && hidden == 0; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern uint GetDlgItemText(IntPtr h, int item, System.Text.StringBuilder text, int size);
  public static string Text(IntPtr box) { var s = new System.Text.StringBuilder(2000); GetDlgItemText(box, 0xFFFF, s, 2000); return s.ToString(); }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, System.Text.StringBuilder text, int size);
  public static string Title(IntPtr h) { var s = new System.Text.StringBuilder(300); GetWindowText(h, s, 300); return s.ToString(); }
  public static uint Front() { uint p; GetWindowThreadProcessId(GetForegroundWindow(), out p); return p; }
  static void Send(byte vk, uint flags) { keybd_event(vk, (byte)MapVirtualKey(vk, 0), flags, UIntPtr.Zero); }
  // Shift, ctrl or alt is held around the key as a finger holds it: blik asks whether it is down when its frame runs
  public static void Key(byte vk, bool ext, byte[] held) {
    foreach (byte h in held) Send(h, 0);
    if (held.Length > 0) Thread.Sleep(80);
    Send(vk, ext ? 1u : 0u); Send(vk, ext ? 3u : 2u);
    if (held.Length > 0) Thread.Sleep(80);
    foreach (byte h in held) Send(h, 2); }
}
"@
$named = @{ right=0x27; left=0x25; enter=0x0D; delete=0x2E; ">"=0xBE; "<"=0xBC; ","=0xBC; down=0x28; ":"=0; esc=0x1B; f2=0x71 }
$mods = @{ shift=0x10; ctrl=0x11; alt=0x12 }
$blik = $null; $web = $null; $rc = 0; $since = 0; $failed = $false; $part = ""; $clock = $null
Add-Type -AssemblyName System.Drawing, System.Windows.Forms, UIAutomationClient, UIAutomationTypes
[Desk]::SetProcessDPIAware() | Out-Null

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
# what blik said since the last act
function Since { $all = Said; if ($all.Length -gt $since) { $all.Substring($since) } else { "" } }
function Focus {
    if ([Desk]::Front() -ne $blik.Id) { $blik.Refresh(); [Desk]::SetForegroundWindow($blik.MainWindowHandle) | Out-Null }
    Until "the focus" { [Desk]::Front() -eq $blik.Id } 10
    $script:since = (Said).Length
}
# the middle of what blik named: "WHERE|WORDS" is WORDS in its last line "blik: WHERE ...", in the lines since the last act when $new
function Place($what, $new) {
    $where, $words = $what -split "\|", 2
    $gap = if ($where -like "list*") { "[^|]*?" } else { "(?: up| down)?" }
    $at = if ($words) { "(?:^|[ :;*])" + [regex]::Escape($words) + $gap + "(?: at)?[ =](-?\d+),(-?\d+),(\d+),(\d+)" } else { "^ at (-?\d+),(-?\d+),(\d+),(\d+)" }
    $script:found = $null
    Until "a place for $what" {
        $lines = @($(if ($new) { Since } else { Said }) -split "\r?\n" | Where-Object { $_.StartsWith("blik: $where") })
        for ($i = $lines.Count - 1; $i -ge 0 -and -not $script:found; $i--) {
            $m = [regex]::Matches($lines[$i].Substring("blik: $where".Length), $at)
            if ($m.Count) { $g = $m[$m.Count - 1].Groups; $script:found = @(([int]$g[1].Value + [int]$g[3].Value / 2), ([int]$g[2].Value + [int]$g[4].Value / 2)) }
        }
        $null -ne $script:found
    }
    $script:found
}
# a file's bytes. A file that somebody reads cannot be moved on Windows unless the reader allows it, and blik moves files: this
# one allows it, and the steps look at a file only once blik has said that it is done with it
function Bytes($file) {
    $f = New-Object IO.FileStream $file, "Open", "Read", "ReadWrite, Delete"
    try { $m = New-Object IO.MemoryStream; $f.CopyTo($m); $m.Position = 0; , $m } finally { $f.Dispose() }
}
# a picture file's width and height
function Shape($file) {
    try { $s = Bytes $file; $p = [Drawing.Image]::FromStream($s, $false, $false); "$($p.Width)x$($p.Height)"; $p.Dispose() } catch { "" } finally { if ($s) { $s.Dispose() } }
}
function IconSum {
    $h = [Desk]::Icon($blik.MainWindowHandle)
    if ($h -eq [IntPtr]::Zero) { return "none" }
    $b = [Drawing.Icon]::FromHandle($h).ToBitmap(); $sum = New-Object Text.StringBuilder
    for ($y = 0; $y -lt $b.Height; $y++) { for ($x = 0; $x -lt $b.Width; $x++) { $sum.Append($b.GetPixel($x, $y).ToArgb()).Append(",") | Out-Null } }
    $sum.ToString()
}
function Shot($name) {
    $all = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    $bits = New-Object Drawing.Bitmap $all.Width, $all.Height
    $pen = [Drawing.Graphics]::FromImage($bits)
    $pen.CopyFromScreen($all.Location, [Drawing.Point]::Empty, $all.Size)
    $bits.Save("$Folder\$name.jpg", [Drawing.Imaging.ImageFormat]::Jpeg)
    $pen.Dispose(); $bits.Dispose()
}
# a file that is being written anew is not there for a moment
function Sum($file) { try { (Get-FileHash -InputStream (Bytes $file)).Hash } catch { $null } }

foreach ($line in Get-Content "$Folder\steps.txt" -Encoding UTF8) {
    $verb, $rest = $line -split " ", 2
    if ($failed -and $verb -ne "fresh") { continue }
    # the test of the test breaks the run off here (windows-test.py --cut): not a step that fails, the driver itself
    if ($verb -eq "throw") { throw "on purpose" }
    try {
        switch ($verb) {
            "fresh" {
                if ($clock) { $lines.Add("part $part $([int]$clock.ElapsedMilliseconds) ms$(if ($failed) { ' FAIL' })") }
                PutBack
                $part = $rest; $failed = $false; $clock = [Diagnostics.Stopwatch]::StartNew()
                # what the part before left in blik's own folders stays beside, for a look
                foreach ($d in $env:APPDATA, $env:LOCALAPPDATA) {
                    if (Test-Path "$d\blik") { Move-Item "$d\blik" "$d\before-$rest" }
                }
                New-Item -ItemType Directory "$Folder\before-$rest" | Out-Null
                foreach ($d in Get-ChildItem "$Folder\made" -Directory) {
                    $old = "$Folder\$($d.Name)"; if (Test-Path $old) { Move-Item $old "$Folder\before-$rest" }
                    Copy-Item -Recurse $d.FullName $Folder
                }
                if ($part -eq "links") { Keep "Software\Classes\blik" "", "URL Protocol"; Keep "Software\Classes\blik\shell\open\command" "" }
            }
            "stall" { Set-Content "$Folder\stalled" ""; Start-Sleep 3600 }
            "start" {
                $blik = Start-Process "$Folder\blik\blik.exe" $rest -PassThru -RedirectStandardOutput "$Folder\out.txt" -RedirectStandardError "$Folder\err.txt"
                Mine $blik
                # by its title: winit has a window of its own before it, which must not be the one that "quit" closes
                Until "a window" { $blik.Refresh(); $blik.MainWindowTitle.StartsWith("blik") -and [Desk]::Seen($blik.MainWindowHandle) } 30
            }
            "watched" {
                # as start, with an eye on a spot of the new window all the while: it may never be white. Windows puts each new
                # window 26 pixels further on; this spot is in it every time, and never on the first start's question
                [Desk]::Look(300, 600); $desktop = [Desk]::Now
                if (($desktop -band 0x808080) -eq 0x808080) { throw "the desktop itself is light at the spot" }
                $blik = Start-Process "$Folder\blik\blik.exe" $rest -PassThru -RedirectStandardOutput "$Folder\out.txt" -RedirectStandardError "$Folder\err.txt"
                Mine $blik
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
            "asked" { Until "the question $rest" { [Desk]::Front() -eq $blik.Id -and [Desk]::Title([Desk]::GetForegroundWindow()) -like $rest } }
            "box" { Until "a small window with $rest" { [Desk]::Text($blik.MainWindowHandle).Contains($rest) } }
            "browse" {
                # a browser as the PC has it, with a new profile that goes away with the folder and that starts nothing for later
                New-Item -ItemType Directory -Force "$Folder\edge" | Out-Null
                Set-Content "$Folder\edge\Local State" '{"background_mode":{"enabled":false},"startup_boost":{"enabled":false}}' -Encoding ASCII
                $web = Start-Process "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe" "--user-data-dir=$Folder\edge --no-first-run --no-default-browser-check --disable-sync --disable-background-networking `"file:///$($rest.Replace('\', '/'))`"" -PassThru
                Mine $web
                Until "the page in the browser" { $web.Refresh(); $web.MainWindowTitle.StartsWith("links") -and [Desk]::Seen($web.MainWindowHandle) } 40
            }
            "visit" {
                # a click on the page, then yes to the browser's own question. Edge draws it inside its window, where only a
                # screen reader's way finds it: a button "Open", clicked where it is
                $page = $web.MainWindowHandle
                $auto = [Windows.Automation.AutomationElement]
                $yes = New-Object Windows.Automation.AndCondition (New-Object Windows.Automation.PropertyCondition $auto::ControlTypeProperty, ([Windows.Automation.ControlType]::Button)), (New-Object Windows.Automation.PropertyCondition $auto::NameProperty, "Open")
                $asks = { $script:open = $auto::FromHandle($page).FindFirst([Windows.Automation.TreeScope]::Descendants, $yes); $null -ne $open }
                [Desk]::SetForegroundWindow($page) | Out-Null
                Until "the browser in front" { [Desk]::GetForegroundWindow() -eq $page }
                $w, $h = [Desk]::Size($page)
                [Desk]::Move($page, $w / 2, $h * [double]$rest)
                [Desk]::Press($true, $false); [Desk]::Press($false, $false)
                Until "the browser's question" $asks
                Shot "asks"
                # it takes no answer in the first moment, so that nobody says yes by accident
                Until "the browser to take the yes" {
                    if (& $asks) {
                        $at = $open.Current.BoundingRectangle
                        [Windows.Forms.Cursor]::Position = New-Object Drawing.Point ([int]($at.X + $at.Width / 2)), ([int]($at.Y + $at.Height / 2))
                        Start-Sleep -Milliseconds 60
                        [Desk]::Press($true, $false); [Desk]::Press($false, $false)
                        Start-Sleep -Milliseconds 300
                    }
                    -not (& $asks)
                }
            }
            "marked" {
                $found = $null; $shell = New-Object -ComObject Shell.Application
                Until "$rest marked in the Explorer" {
                    foreach ($e in @($shell.Windows())) { foreach ($i in @($e.Document.SelectedItems())) { if ($i.Path -eq $rest) { $script:found = $e } } }
                    $null -ne $found
                }
                Shot "marked"
                $found.Quit()
            }
            "told" {
                $told = $null
                Until "a notice with $rest" {
                    $script:told = Get-Process blik -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq "$Folder\blik\blik.exe" -and [Desk]::Text($_.MainWindowHandle).Contains($rest) }
                    $null -ne $told
                }
                $told.CloseMainWindow() | Out-Null
                if (-not $told.WaitForExit(10000)) { throw "the notice did not close" }
            }
            "leave" {
                $web.CloseMainWindow() | Out-Null
                if (-not $web.WaitForExit(15000)) { throw "the browser did not close" }
                $web = $null
            }
            "copy" { $a, $b = $rest -split " ", 2; Copy-Item $a $b }
            "many" {
                # "many N FILE FOLDER": a new folder with the file N times, named 0001 and so on
                $n, $a, $b = $rest -split " ", 3; $all = [IO.File]::ReadAllBytes($a); $kind = [IO.Path]::GetExtension($a)
                New-Item -ItemType Directory $b | Out-Null
                foreach ($i in 1..$n) { [IO.File]::WriteAllBytes("$b\$($i.ToString("0000"))$kind", $all) }
            }
            "rename" { $a, $b = $rest -split " ", 2; Move-Item $a $b }
            "remove" { Remove-Item $rest }
            "sneak" {
                # another program saves the file: one other byte, the same size, and the old time of writing set again
                $when = [IO.File]::GetLastWriteTimeUtc($rest); $all = [IO.File]::ReadAllBytes($rest)
                $all[$all.Length - 1] = $all[$all.Length - 1] -bxor 1
                [IO.File]::WriteAllBytes($rest, $all); [IO.File]::SetLastWriteTimeUtc($rest, $when)
            }
            "pad" { $a, $n = $rest -split " (?=\d+$)"; $f = [IO.File]::OpenWrite($a); $f.SetLength($f.Length + [int]$n * 1MB); $f.Close() }
            "small" {
                # this account's bin holds N MB from now on, or is switched off ("none"), until the next part or the end. More than
                # is in it already: Windows throws out the oldest to make room, and others test on this PC too
                $path = BinKey
                Keep $path "MaxCapacity", "NukeOnDelete"
                $key = $user.OpenSubKey($path, $true)
                if (-not $key -or -not $key.GetValue("MaxCapacity")) { throw "no size of the bin under $path" }
                if ($rest -eq "none") { $key.SetValue("NukeOnDelete", 1, "DWord") } else { $key.SetValue("MaxCapacity", [int]$rest, "DWord"); $key.SetValue("NukeOnDelete", 0, "DWord") }
                $key.Dispose()
            }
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
            "frames" {
                $came = { ([regex]::Matches((Said), "blik: vframe")).Count }
                try { Until "$rest frames of video" { (& $came) -ge [int]$rest } 30 } catch { throw "$($_.Exception.Message), $(& $came) came" }
            }
            "title" { Until "the title $rest" { $blik.Refresh(); $blik.MainWindowTitle.Contains($rest) } }
            "said" { Until "blik saying $rest" { (Said).Contains($rest) } }
            "then" { Until "blik saying $rest after that" { (Since).Contains($rest) } }
            { $_ -in "click", "pick", "over", "hold" } {
                $x, $y = Place $rest ($verb -in "pick", "over")
                Focus
                [Desk]::Move($blik.MainWindowHandle, $x, $y)
                if ($verb -ne "over") { [Desk]::Press($true, $false) }
                if ($verb -in "click", "pick") { [Desk]::Press($false, $false) }
            }
            "letgo" { $since = (Said).Length; [Desk]::Press($false, $false) }
            "mouse" {
                # places are shares of the window's width and height
                $how, $at = $rest -split " "; $at = @($at | ForEach-Object { [double]$_ })
                Focus
                $w, $h = [Desk]::Size($blik.MainWindowHandle)
                [Desk]::Move($blik.MainWindowHandle, $w * $at[0], $h * $at[1])
                switch ($how) {
                    "left" { [Desk]::Press($true, $false); [Desk]::Press($false, $false) }
                    "right" { [Desk]::Press($true, $true); [Desk]::Press($false, $true) }
                    "ctrlright" { [Desk]::Hold(0x11, $true); [Desk]::Press($true, $true); [Desk]::Press($false, $true); [Desk]::Hold(0x11, $false) }
                    "wheel" { [Desk]::Wheel(1) }
                    "drag" {
                        [Desk]::Press($true, $false)
                        foreach ($i in 1..8) { [Desk]::Move($blik.MainWindowHandle, $w * ($at[0] + ($at[2] - $at[0]) * $i / 8), $h * ($at[1] + ($at[3] - $at[1]) * $i / 8)) }
                        [Desk]::Press($false, $false)
                    }
                    "none" { }
                    default { throw "no such hand" }
                }
            }
            "type" { Focus; [Desk]::Type($rest) }
            "screen" {
                $fx, $fy, $rgb = $rest -split " "
                $w, $h = [Desk]::Size($blik.MainWindowHandle); $want = [Convert]::ToInt32($rgb, 16)
                Until "$rgb on the screen at $fx $fy" {
                    $script:is = [Desk]::Pixel($blik.MainWindowHandle, $w * $fx, $h * $fy)
                    (0, 8, 16 | ForEach-Object { [Math]::Abs((($script:is -shr $_) -band 255) - (($want -shr $_) -band 255)) } | Measure-Object -Maximum).Maximum -le 6
                }
            }
            "clip" {
                $kind, $want = $rest -split " ", 2
                if ($kind -eq "text") { Until "the clipboard with $want" { [Windows.Forms.Clipboard]::GetText() -eq $want } }
                else { Until "a picture of $want on the clipboard" { $p = [Windows.Forms.Clipboard]::GetImage(); $p -and "$($p.Width)x$($p.Height)" -eq $want } }
            }
            "size" { $f, $want = $rest -split " (?=\d+x\d+$)"; Until "$f as $want" { (Shape $f) -eq $want } }
            "notsize" { $f, $want = $rest -split " (?=\d+x\d+$)"; Until "$f not as $want" { (Shape $f) -notin $want, "" } }
            "icon" {
                if ($rest -eq "note") { $icon = IconSum; if ($icon -eq "none") { throw "the window has no icon" } }
                else { Until "another icon" { (IconSum) -notin $icon, "none" } }
            }
            "came" {
                # a program of that name in front, begun since the last key; it and nothing older is ended again
                $since_then = { Get-Process $rest -ErrorAction SilentlyContinue | Where-Object StartTime -gt $acted }
                try { Until "$rest in front" { (Get-Process -Id ([Desk]::Front()) -ErrorAction SilentlyContinue).Name -eq $rest -and (& $since_then) } }
                catch {
                    $new = Get-Process | Where-Object { try { $_.StartTime -gt $acted } catch { $false } } | ForEach-Object { "$($_.Name) '$($_.MainWindowTitle)'" }
                    throw "$_; in front: $((Get-Process -Id ([Desk]::Front())).Name); begun since: $($new -join ', ')"
                }
                finally { Shot "came-$rest"; & $since_then | Stop-Process -Force -ErrorAction SilentlyContinue }
            }
            "run" {
                $code, $args_ = $rest -split " ", 2
                $ran = Start-Process "$Folder\blik\blik.exe" $args_ -PassThru -RedirectStandardOutput "$Folder\ran.txt" -RedirectStandardError "$Folder\ranerr.txt"
                $null = $ran.Handle # without it there is no exit code later
                if (-not $ran.WaitForExit(60000)) { Stop-Process -Id $ran.Id; throw "still at it after 60 s" }
                if ($ran.ExitCode -ne $code) { throw "ended with $($ran.ExitCode): $((Get-Content "$Folder\ran.txt", "$Folder\ranerr.txt" -Encoding UTF8 | Select-Object -Last 3) -join ' / ')" }
            }
            "ran" {
                $all = (Get-Content "$Folder\ran.txt", "$Folder\ranerr.txt" -Encoding UTF8) -join "`n"
                if (-not $all.Contains($rest)) { throw "it said: $($all.Substring(0, [Math]::Min(300, $all.Length)))" }
            }
            "file" { Until "the file $rest" { Test-Path -LiteralPath $rest } }
            "nofile" { Until "the file $rest to be gone" { -not (Test-Path -LiteralPath $rest) } }
            "holds" { $file, $text = $rest -split " ", 2; Until "$text in $file" { [Text.Encoding]::UTF8.GetString((Bytes $file).ToArray()).Contains($text) } }
            "append" { $file, $text = $rest -split " ", 2; Add-Content $file $text -Encoding ASCII }
            "key" {
                Focus; $acted = Get-Date
                $names = $rest -split "\+(?=.)"
                $name = $names[-1]
                $held = @($names | Select-Object -SkipLast 1 | ForEach-Object { $mods[$_] })
                if ($name -in ">", "<") { $held += 0x10 }
                if ($name -eq ":") { [Desk]::Type(":") }
                else {
                    $code = if ($named.ContainsKey($name)) { $named[$name] } else { [byte][char]$name.ToUpper() }
                    [Desk]::Key($code, ($code -ge 0x25 -and $code -le 0x2E), [byte[]]$held)
                }
            }
            "shot" { Shot $rest }
            "quit" {
                $blik.Refresh()
                $blik.CloseMainWindow() | Out-Null
                if (-not $blik.WaitForExit(10000)) { throw "blik did not close" }
                $blik = $null
            }
            default { throw "no such step" }
        }
        $lines.Add("ok $line")
    } catch {
        $lines.Add("FAIL $part, $line : $($_.Exception.Message)"); $rc = 1; $failed = $true
        [Desk]::LookAway()
        Shot "fail-$part"
        if ($blik -and -not $blik.HasExited) {
            (Said) -split "\r?\n" | Select-Object -Last 12 | Where-Object { $_ -notlike "blik: frame *" } | ForEach-Object { $lines.Add("  $_") }
            Stop-Process -Id $blik.Id; $blik.WaitForExit(10000) | Out-Null
            # the next part writes over it
            Copy-Item "$Folder\out.txt" "$Folder\fail-$part.txt"
        }
        $blik = $null
        if ($web) {
            if (-not $web.HasExited) { Stop-Process -Id $web.Id; $web.WaitForExit(10000) | Out-Null }
            $web = $null
        }
        PutBack
    }
}
PutBack
if ($clock) { $lines.Add("part $part $([int]$clock.ElapsedMilliseconds) ms$(if ($failed) { ' FAIL' })") }
$lines.Add("DONE $rc")
# written beside and renamed, so the reader never sees half a file
Set-Content "$Folder\log.part" $lines -Encoding UTF8
Move-Item "$Folder\log.part" "$Folder\log.txt"

