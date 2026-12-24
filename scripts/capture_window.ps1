# 窗口级截图辅助（阶段五 README 截图）：将指定进程主窗口切到前台并截取包含原生标题栏的整窗 PNG。
# 用法：pwsh -NoProfile -File scripts/capture_window.ps1 -ProcessId <pid> -OutFile <png 路径>
param(
    [Parameter(Mandatory = $true)][int]$ProcessId,
    [Parameter(Mandatory = $true)][string]$OutFile
)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing
if (-not ("WinCapNative" -as [type])) {
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class WinCapNative {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left; public int Top; public int Right; public int Bottom; }
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr hWnd, IntPtr hWndInsertAfter, int X, int Y, int cx, int cy, uint uFlags);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint lpdwProcessId);
    [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint idAttach, uint idAttachTo, bool fAttach);
    [DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
}
"@
}
[WinCapNative]::SetProcessDPIAware() | Out-Null
$p = Get-Process -Id $ProcessId -ErrorAction Stop
$h = $p.MainWindowHandle
if ($h -eq [IntPtr]::Zero) { throw "process $ProcessId has no main window handle" }

# 恢复并切到前台：AttachThreadInput + BringWindowToTop + SetForegroundWindow + 短暂置顶
[WinCapNative]::ShowWindow($h, 9) | Out-Null
$fg = [WinCapNative]::GetForegroundWindow()
$fgPid = [uint32]0
$fgThread = [WinCapNative]::GetWindowThreadProcessId($fg, [ref]$fgPid)
$curThread = [WinCapNative]::GetCurrentThreadId()
[WinCapNative]::AttachThreadInput($curThread, $fgThread, $true) | Out-Null
[WinCapNative]::BringWindowToTop($h) | Out-Null
[WinCapNative]::SetForegroundWindow($h) | Out-Null
[WinCapNative]::SetWindowPos($h, [IntPtr](-1), 0, 0, 0, 0, 0x0003) | Out-Null
[WinCapNative]::SetWindowPos($h, [IntPtr](-2), 0, 0, 0, 0, 0x0003) | Out-Null
[WinCapNative]::AttachThreadInput($curThread, $fgThread, $false) | Out-Null
Start-Sleep -Milliseconds 700

$rect = New-Object WinCapNative+RECT
if (-not [WinCapNative]::GetWindowRect($h, [ref]$rect)) { throw "GetWindowRect failed" }
$w = $rect.Right - $rect.Left
$hgt = $rect.Bottom - $rect.Top
if ($w -le 0 -or $hgt -le 0) { throw "invalid window rect: ${w}x${hgt}" }
$outDir = Split-Path -Parent $OutFile
if ($outDir -and -not (Test-Path $outDir)) { New-Item -ItemType Directory -Force -Path $outDir | Out-Null }
$bmp = New-Object System.Drawing.Bitmap($w, $hgt)
$g = [System.Drawing.Graphics]::FromImage($bmp)
try {
    $g.CopyFromScreen($rect.Left, $rect.Top, 0, 0, $bmp.Size)
} finally {
    $g.Dispose()
}
try {
    $bmp.Save($OutFile, [System.Drawing.Imaging.ImageFormat]::Png)
} finally {
    $bmp.Dispose()
}
$title = (Get-Process -Id $ProcessId -ErrorAction SilentlyContinue).MainWindowTitle
Write-Host ("CAPTURED " + $OutFile + " " + $w + "x" + $hgt + " title=" + $title)
