# Runs Oyen Bar on the shell of Windows 10 (Windows Server 2022) and looks whether the taskbar goes and comes back.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class W {
  delegate bool F(IntPtr h, IntPtr l);
  [DllImport("user32")] static extern bool EnumWindows(F f, IntPtr l);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32")] public static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
  public struct R { public int l, t, r, b; }
  // The visible windows of a class, by process: "pid left,top,right,bottom".
  public static List<string> Shown(string cls) {
    var all = new List<string>();
    EnumWindows((h, l) => {
      var s = new StringBuilder(200); GetClassNameW(h, s, 200);
      if (s.ToString() == cls && IsWindowVisible(h)) { uint p; R r; GetWindowThreadProcessId(h, out p); GetWindowRect(h, out r); all.Add(p + " " + r.l + "," + r.t + "," + r.r + "," + r.b); }
      return true;
    }, IntPtr.Zero);
    return all;
  }
}
'@
$out = New-Item -ItemType Directory -Force out
$exe = (Resolve-Path target\fast\oyen-bar.exe).Path
$env:OYEN_HOME = "$out\home"; New-Item -ItemType Directory -Force $env:OYEN_HOME | Out-Null
$env:OYEN_TEST = '1'
$script:bad = 0
function Say($t) { Write-Host "::notice::$t" }
function Check($t, $ok) { if ($ok) { Say "ok: $t" } else { $script:bad++; Write-Host "::error::FAILED: $t" } }
function Shot($name) {
  $s = [Windows.Forms.SystemInformation]::VirtualScreen
  $b = New-Object Drawing.Bitmap $s.Width, $s.Height
  $g = [Drawing.Graphics]::FromImage($b)
  try { $g.CopyFromScreen($s.X, $s.Y, 0, 0, $b.Size); $b.Save("$out\$name.png") } catch { Say "no screenshot ${name}: $_" }
}
function Taskbar { $e = @(Get-Process explorer -ErrorAction SilentlyContinue).Id; @([W]::Shown('Shell_TrayWnd') | Where-Object { $e -contains [int]($_ -split ' ')[0] }) }
function Ours { @(Get-Process oyen-bar -ErrorAction SilentlyContinue) }
function Await($secs, $what) { for ($i = 0; $i -lt $secs * 4; $i++) { if (& $what) { return $true }; Start-Sleep -Milliseconds 250 }; $false }

Say "Windows build $([Environment]::OSVersion.Version), screen $([Windows.Forms.SystemInformation]::VirtualScreen)"
Shot '0-before'
$before = Taskbar
Check "Explorer shows a taskbar to begin with ($before)" ($before.Count -gt 0)

$p = Start-Process $exe '--try' -PassThru; Start-Sleep 12
Shot '1-try'
Check '--try still runs after 12 s' (-not $p.HasExited)
Check '--try leaves the taskbar alone' ((Taskbar).Count -gt 0)
& $exe --quit | Out-Null; Check '--try ends when asked' (Await 10 { (Ours).Count -eq 0 })

$p = Start-Process $exe -PassThru; Start-Sleep 12
Shot '2-full'
Check 'full mode still runs after 12 s' (-not $p.HasExited)
Check 'full mode hides the taskbar' (Await 5 { (Taskbar).Count -eq 0 })
Say "processes: $((Ours | ForEach-Object { "$($_.Id) $([math]::Round($_.WorkingSet64 / 1MB)) MB" }) -join '; ')"
[W]::keybd_event(0xAF, 0, 0, 0); [W]::keybd_event(0xAF, 0, 2, 0); Start-Sleep -Milliseconds 900
Shot '3-volume'
Say "volume windows of Windows still shown: $([W]::Shown('NativeHWNDHost') -join '; ')"
& $exe --quit | Out-Null
Check 'the taskbar is back after --quit' (Await 15 { (Taskbar).Count -gt 0 })
Check 'nothing keeps running after --quit' (Await 10 { (Ours).Count -eq 0 })
Shot '4-after-quit'

$p = Start-Process $exe -PassThru; Start-Sleep 8
Check 'full mode hides the taskbar again' (Await 5 { (Taskbar).Count -eq 0 })
taskkill /F /PID $p.Id | Out-Null
Check 'the taskbar is back after being killed' (Await 15 { (Taskbar).Count -gt 0 })
Shot '5-after-kill'
Ours | Stop-Process -Force -ErrorAction SilentlyContinue

$crash = Join-Path $env:OYEN_HOME 'crash.txt'
Check 'no crash was written down' (-not (Test-Path $crash))
if (Test-Path $crash) { Write-Host "::error::$((Get-Content $crash -TotalCount 12) -join ' | ')" }
exit [int]($script:bad -gt 0)
