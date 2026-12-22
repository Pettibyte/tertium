# Exercise the light/dark theme switch on Windows and screenshot each state.
# Launches once with a fresh store (system theme), toggles Dark mode in Settings,
# then relaunches with the same store to prove the saved choice survives.
# Run on an unlocked desktop:
#   powershell -NoProfile -ExecutionPolicy Bypass -STA -File theme-verify.ps1
param(
    [string]$AppDir = "C:\workspaces\tertium-ui\samples\weather\dist\windows",
    [string]$Shots = "C:\workspaces\tertium-ui\specs\windows-screenshots"
)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms

$exe = Join-Path $AppDir "TertiumApp.exe"
if (-not (Test-Path $exe)) { throw "build the app first: ttm build windows" }

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Win32 {
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, IntPtr lpdwProcessId);
    [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint idAttach, uint idAttachTo, bool fAttach);
}
"@

$storeId = [Guid]::NewGuid().ToString("N")
$storage = Join-Path $env:TEMP "TertiumStorage-$storeId"
$app = $null
$win = $null

# --- Window helpers (mirrors verify-journey.ps1) -------------------------
$root = [System.Windows.Automation.AutomationElement]::RootElement

function FindWindow {
    $winCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ProcessIdProperty, $script:app.Id)
    $w = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $winCond)
    if ($null -eq $w) { throw "window not found" }
    return $w
}

# The cached element goes stale across navigation; refresh before every use.
function RefreshWindow {
    try { $script:win = FindWindow } catch { $script:win = $null }
    return $script:win
}

function Settle {
    if ($null -eq (RefreshWindow)) { return }
    $hwnd = [IntPtr]$win.Current.NativeWindowHandle
    [Win32]::ShowWindow($hwnd, 6) | Out-Null
    Start-Sleep -Milliseconds 400
    [Win32]::ShowWindow($hwnd, 9) | Out-Null
    Start-Sleep -Milliseconds 1200
}

function Shoot([string]$name) {
    if ($null -eq (RefreshWindow)) { throw "window gone before screenshot" }
    $hwnd = [IntPtr]$win.Current.NativeWindowHandle
    $fg = [Win32]::GetForegroundWindow()
    $target = [Win32]::GetWindowThreadProcessId($hwnd, [IntPtr]::Zero)
    $fore = [Win32]::GetWindowThreadProcessId($fg, [IntPtr]::Zero)
    if ($fore -ne $target) {
        [Win32]::AttachThreadInput($fore, $target, $true) | Out-Null
        [Win32]::SetForegroundWindow($hwnd) | Out-Null
        [Win32]::AttachThreadInput($fore, $target, $false) | Out-Null
    }
    Start-Sleep -Milliseconds 600
    $rect = $win.Current.BoundingRectangle
    $bmp = New-Object System.Drawing.Bitmap([int]$rect.Width, [int]$rect.Height)
    $gfx = [System.Drawing.Graphics]::FromImage($bmp)
    $gfx.CopyFromScreen([int]$rect.X, [int]$rect.Y, 0, 0, [System.Drawing.Size]::new([int]$rect.Width, [int]$rect.Height))
    New-Item -ItemType Directory -Force -Path $Shots | Out-Null
    $bmp.Save((Join-Path $Shots $name), [System.Drawing.Imaging.ImageFormat]::Png)
    $gfx.Dispose(); $bmp.Dispose()
    Write-Output "SCREENSHOT=$name"
}

function FindButtonContains([string]$fragment) {
    if ($null -eq (RefreshWindow)) { throw "window gone while finding $fragment" }
    $cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Button)
    foreach ($b in $win.FindAll([System.Windows.Automation.TreeScope]::Descendants, $cond)) {
        if ($b.Current.Name -like "*$fragment*") { return $b }
    }
    throw "button containing not found: $fragment"
}

function Invoke($el) {
    $el.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
}

function AllTexts {
    if ($null -eq (RefreshWindow)) { return @() }
    $cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Text)
    $texts = $win.FindAll([System.Windows.Automation.TreeScope]::Descendants, $cond)
    $names = @()
    foreach ($t in $texts) { $names += $t.Current.Name }
    return $names
}

function Wait-Until([string]$what, [scriptblock]$condition, [int]$timeoutMs = 10000) {
    $deadline = (Get-Date).AddMilliseconds($timeoutMs)
    while ((Get-Date) -lt $deadline) {
        try { if (& $condition) { return } } catch { }
        Settle
    }
    throw "timed out waiting for: $what"
}

# Mean luminance of the window background sample: high means a light page.
function BackgroundIsLight {
    if ($null -eq (RefreshWindow)) { throw "window gone while sampling" }
    $rect = $win.Current.BoundingRectangle
    $bmp = New-Object System.Drawing.Bitmap([int]$rect.Width, [int]$rect.Height)
    $gfx = [System.Drawing.Graphics]::FromImage($bmp)
    $gfx.CopyFromScreen([int]$rect.X, [int]$rect.Y, 0, 0, [System.Drawing.Size]::new([int]$rect.Width, [int]$rect.Height))
    $gfx.Dispose()
    # Sample an empty band near the bottom of the window, away from controls.
    $y = [int]($rect.Height * 0.85)
    $samples = @()
    for ($x = [int]($rect.Width * 0.2); $x -lt [int]($rect.Width * 0.8); $x += 40) {
        $samples += $bmp.GetPixel($x, $y)
    }
    $bmp.Dispose()
    $sum = 0
    foreach ($s in $samples) { $sum += [int](0.299 * $s.R + 0.587 * $s.G + 0.114 * $s.B) }
    return ($sum / $samples.Count) -gt 128
}

function Launch {
    $env:TERTIUM_TEST_STORAGE_ID = $storeId
    try { $script:app = Start-Process -FilePath $exe -PassThru }
    finally { Remove-Item Env:TERTIUM_TEST_STORAGE_ID }
    $script:win = $null
    Wait-Until "the window appears" { $script:win = FindWindow; $null -ne $script:win } 20000
    Settle
}

try {
    # 1. Fresh launch: the platform theme, whatever it is.
    Launch
    Wait-Until "home renders" { (AllTexts) -contains "Saved locations" } 20000
    $first = BackgroundIsLight
    Write-Output "LAUNCH_LIGHT=$first"
    Shoot "theme-1-launch.png"

    # 2. Settings: toggle twice. With no saved choice the platform preference
    # decides the launch, and the first toggle lands on the opposite of the
    # stored state — so from a system-dark launch the visible switch to light
    # is the second click (None -> Dark -> Light).
    Invoke (FindButtonContains "Open navigation")
    Start-Sleep -Milliseconds 500
    Invoke (FindButtonContains "Settings")
    Wait-Until "settings renders" { (AllTexts) -join " " -match "mode" } 15000
    Invoke (FindButtonContains "mode")
    Start-Sleep -Milliseconds 1200
    Settle
    Invoke (FindButtonContains "mode")
    Start-Sleep -Milliseconds 1200
    Settle
    $second = BackgroundIsLight
    Write-Output "AFTER_TOGGLE_LIGHT=$second"
    Shoot "theme-2-toggled.png"
    if ($second -eq $first) { throw "the toggle did not change the background" }
    if (-not $second) { throw "the second toggle should land on light" }

    # 3. Restart with the same store: the saved choice must render at launch.
    Stop-Process -InputObject $script:app -Force
    Start-Sleep -Seconds 2
    Launch
    Wait-Until "home renders" { (AllTexts) -contains "Saved locations" } 20000
    $third = BackgroundIsLight
    Write-Output "RESTART_LIGHT=$third"
    Shoot "theme-3-restart.png"
    if (-not $third) { throw "the saved light theme did not survive the restart" }

    Write-Output "THEME=PASS"
}
finally {
    if ($script:app -and !$script:app.HasExited) { Stop-Process -InputObject $script:app -Force }
    if (Test-Path $storage) { Remove-Item -LiteralPath $storage -Recurse -Force }
}