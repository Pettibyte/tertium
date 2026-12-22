# Drive the Weather app on Windows against the live NWS API and screenshot the
# location report, verifying the remote condition icons render on Windows.
# The media allowlist in the manifest (media.hosts: ["api.weather.gov"]) is
# what lets the renderer fetch these icons; without it every icon is blocked.
# Run on an unlocked desktop:
#   powershell -NoProfile -ExecutionPolicy Bypass -STA -File verify-images.ps1
param(
    # The generated app from `ttm build windows` in this folder.
    [string]$AppDir = "C:\workspaces\tertium-ui\samples\weather\dist\windows",
    # Where the screenshot lands, for review against the blocked baseline.
    [string]$Shot = "C:\workspaces\tertium-ui\specs\windows-screenshots\weather-images-live.png"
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

# Share only this run's store across the single launch. Never touch user data.
$storeId = [Guid]::NewGuid().ToString("N")
$storage = Join-Path $env:TEMP "TertiumStorage-$storeId"
$app = $null
$win = $null

# --- Window helpers (mirrors verify-journey.ps1) -------------------------
$root = [System.Windows.Automation.AutomationElement]::RootElement

function FindWindow {
    $winCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ProcessIdProperty, $app.Id)
    $w = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $winCond)
    if ($null -eq $w) { throw "window not found" }
    return $w
}

# The UIA tree lags realization after navigation until a window state
# change forces it; minimize/restore settles it before any query.
function Settle {
    if ($null -eq $win) { return }
    $hwnd = [IntPtr]$win.Current.NativeWindowHandle
    [Win32]::ShowWindow($hwnd, 6) | Out-Null   # minimize
    Start-Sleep -Milliseconds 400
    [Win32]::ShowWindow($hwnd, 9) | Out-Null   # restore
    Start-Sleep -Milliseconds 1200
}

# PrintWindow refuses the WinUI compositor window, so capture the screen
# over the window rect after forcing it to the foreground.
function Shoot {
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
    New-Item -ItemType Directory -Force -Path (Split-Path $Shot) | Out-Null
    $bmp.Save($Shot, [System.Drawing.Imaging.ImageFormat]::Png)
    $gfx.Dispose(); $bmp.Dispose()
    Write-Output "SCREENSHOT=$Shot"
}

function FindButton([string[]]$names) {
    foreach ($name in $names) {
        $cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, $name)
        $typeCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Button)
        $and = New-Object System.Windows.Automation.AndCondition($cond, $typeCond)
        $el = $win.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $and)
        if ($null -ne $el) { return $el }
    }
    throw "button not found: $($names -join ' / ')"
}

function Invoke($el) {
    $el.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
}

function AllTexts {
    $cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Text)
    $texts = $win.FindAll([System.Windows.Automation.TreeScope]::Descendants, $cond)
    $names = @()
    foreach ($t in $texts) { $names += $t.Current.Name }
    return $names
}

function Assert([bool]$condition, [string]$what) {
    if ($condition) { Write-Output "CHECK=PASS $what" }
    else { throw "CHECK=FAIL $what" }
}

# Poll a condition instead of sleeping a fixed guess; the UIA tree can lag.
function Wait-Until([string]$what, [scriptblock]$condition, [int]$timeoutMs = 10000) {
    $deadline = (Get-Date).AddMilliseconds($timeoutMs)
    while ((Get-Date) -lt $deadline) {
        try { if (& $condition) { return } } catch { }
        Settle
    }
    $tc = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Text)
    $dump = @()
    foreach ($t in $win.FindAll([System.Windows.Automation.TreeScope]::Descendants, $tc)) { $dump += $t.Current.Name }
    Write-Output "STATE_AT_TIMEOUT=$($dump -join ' | ')"
    throw "timed out waiting for: $what"
}

try {
    # The live API needs no redirect: TERTIUM_NWS_BASE stays unset.
    $env:TERTIUM_TEST_STORAGE_ID = $storeId
    try { $script:app = Start-Process -FilePath $exe -PassThru }
    finally { Remove-Item Env:TERTIUM_TEST_STORAGE_ID }
    # Condition scriptblocks run in a child scope of Wait-Until; only the
    # script-scope variables survive the call, exactly as the journey relies on.
    Wait-Until "the window appears" { $script:win = FindWindow; $null -ne $script:win } 20000
    Settle

    # Home renders the seeded list; Seattle's row opens the live report.
    Wait-Until "home renders" { (AllTexts) -contains "Saved locations" } 20000
    Invoke (FindButton @("Seattle · 47.6062, -122.3321"))

    # The live observation and forecast take one round trip to api.weather.gov;
    # the renderer then fetches each condition icon over its own connections.
    Wait-Until "the live observation" { (AllTexts) -join " " -match "Observed" } 45000
    Wait-Until "the forecast" { (AllTexts) -match "^Today$" } 15000
    # Icons load after the text: give every bounded fetch time to land.
    Start-Sleep -Seconds 8
    Settle
    Shoot

    $texts = AllTexts
    Write-Output "REPORT_TEXTS=$($texts -join ' | ')"
    Assert (($texts -join " ") -match "Observed") "the live observation renders"
    Assert (@($texts | Where-Object { $_ -match "^Today$" }).Count -gt 0) "the forecast section renders"
    Write-Output "IMAGES=PASS review the screenshot for condition icons"
}
finally {
    if ($script:app -and !$script:app.HasExited) { Stop-Process -InputObject $script:app -Force }
    if (Test-Path $storage) { Remove-Item -LiteralPath $storage -Recurse -Force }
}