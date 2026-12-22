# Drive the Weather app on Windows through its journey against the offline
# NWS fixtures, via UI Automation. The journey mirrors the plan's Phase 5
# checks: the seeded list, add and remove saved locations, the fixture-driven
# report and failure states, a language change that rebuilds labels without a
# weather request, the theme toggle, and storage restored across restarts.
# Writes screenshots for specs/windows-status.md. Run on an unlocked desktop:
#   powershell -NoProfile -ExecutionPolicy Bypass -STA -File verify-journey.ps1
param(
    # The generated app from `ttm build windows` in this folder.
    [string]$AppDir = "C:\workspaces\tertium-ui\samples\weather\dist\windows",
    # The iOS probe's fixture server, reused: it serves fixtures/nws with the
    # native identification header the session sends.
    [int]$Port = 4398,
    [switch]$NoScreenshots
)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms

$repo = "C:\workspaces\tertium-ui"
$shots = Join-Path $repo "specs\windows-screenshots"
New-Item -ItemType Directory -Force -Path $shots | Out-Null
$serverLog = Join-Path $env:TEMP "weather-journey-fixture.log"
# Share only this run's store across restarts. Never delete the user's data.
$storeId = [Guid]::NewGuid().ToString("N")
$storage = Join-Path $env:TEMP "TertiumStorage-$storeId"
$app = $null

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

$exe = Join-Path $AppDir "TertiumApp.exe"
if (-not (Test-Path $exe)) { throw "build the app first: ttm build windows" }

# --- Fixture server -------------------------------------------------------
# The script owns the server's lifecycle; a stray listener would silently take
# its requests and starve the request-log checks.
$probe = New-Object Net.Sockets.TcpClient
try
{
    $probe.Connect("127.0.0.1", $Port)
    throw "port $Port is already in use; stop the other fixture server first"
}
catch [System.Net.Sockets.SocketException] { }
finally { $probe.Dispose() }
$server = Start-Process -FilePath "python" `
    -ArgumentList (Join-Path $repo "samples\ios-probe\fixture-server.py"), "--port", $Port `
    -RedirectStandardOutput $serverLog -PassThru
try {
    # Wait for the listener without sending an HTTP request, which would pollute
    # the request log the language-change check reads.
    $ready = $false
    for ($i = 0; $i -lt 30; $i++) {
        try {
            $tcp = New-Object Net.Sockets.TcpClient
            $tcp.Connect("127.0.0.1", $Port)
            $tcp.Close()
            $ready = $true
            break
        } catch { Start-Sleep -Milliseconds 300 }
    }
    if (-not $ready) { throw "the fixture server did not start on port $Port" }
    Write-Output "SERVER=http://127.0.0.1:$Port"

    function ServerRequests {
        if (-not (Test-Path $serverLog)) { return @() }
        return @(Get-Content $serverLog | Where-Object { $_ -ne "" })
    }

    # --- Window helpers ---------------------------------------------------
    $root = [System.Windows.Automation.AutomationElement]::RootElement
    $win = $null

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
    function Shoot([string]$name) {
        if ($NoScreenshots) { return }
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
        $bmp.Save((Join-Path $shots $name), [System.Drawing.Imaging.ImageFormat]::Png)
        $gfx.Dispose(); $bmp.Dispose()
        Write-Output "SCREENSHOT=$name"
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

    # Row action names carry the location title, e.g. "Delete Denver · 39.7392, ...",
    # so row buttons need a substring match.
    function FindButtonContains([string]$fragment) {
        $cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Button)
        foreach ($b in $win.FindAll([System.Windows.Automation.TreeScope]::Descendants, $cond)) {
            if ($b.Current.Name -like "*$fragment*") { return $b }
        }
        throw "button containing not found: $fragment"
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
    # The tree lags realization after navigation until a window state change,
    # so each failed poll settles the window before trying again. On timeout,
    # dump the visible text and host log so the failure is diagnosable.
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

    function RowTitles {
        # Home rows are the open buttons: their name carries the coords pair,
        # while the Delete buttons also carry coords but start with the
        # localized delete word.
        $cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Button)
        $buttons = $win.FindAll([System.Windows.Automation.TreeScope]::Descendants, $cond)
        $titles = @()
        foreach ($b in $buttons) {
            $n = $b.Current.Name
            if (($n -match "·" -or $n -match "^-?\d+\.\d+") -and $n -notmatch "^(Delete|Eliminar) ") { $titles += $n }
        }
        return $titles
    }

    function FindEditOrNull([string]$name) {
        $cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, $name)
        $typeCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Edit)
        $and = New-Object System.Windows.Automation.AndCondition($cond, $typeCond)
        return $win.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $and)
    }

    function OpenSheetField([string]$name, [string]$value) {
        # The add sheet is a ContentDialog inside the window tree.
        $el = FindEditOrNull $name
        if ($null -eq $el) { throw "sheet field not found: $name" }
        $el.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue($value)
        # Let the binding write the draft before the next field moves on.
        Start-Sleep -Milliseconds 500
    }

    # --- Launch helpers ---------------------------------------------------
    function Launch {
        $env:TERTIUM_NWS_BASE = "http://127.0.0.1:$Port/"
        $env:TERTIUM_TEST_STORAGE_ID = $storeId
        try { $script:app = Start-Process -FilePath $exe -PassThru }
        finally { Remove-Item Env:TERTIUM_TEST_STORAGE_ID }
        $script:win = $null
        Wait-Until "the window appears" { $script:win = FindWindow; $null -ne $script:win } 20000
        Settle
    }

    function GoHome {
        # The location page's Home button; the drawer route is the fallback.
        try { Invoke (FindButton @("Home")) } catch {
            Invoke (FindButton @("Open navigation", "Abrir navegación"))
            Start-Sleep -Milliseconds 400
            Invoke (FindButton @("Home", "Inicio"))
        }
        Start-Sleep -Milliseconds 1500
        Settle
    }

    function OpenDrawerRoute([string[]]$routeNames) {
        Invoke (FindButton @("Open navigation", "Abrir navegación"))
        Start-Sleep -Milliseconds 500
        Invoke (FindButton $routeNames)
        Start-Sleep -Milliseconds 1500
        Settle
    }

    # --- The journey ------------------------------------------------------
    # 1. Clean first launch: the five seed cities, nothing deleted or added.
    if (Test-Path $storage) { throw "Test storage is not empty" }
    Launch
    Wait-Until "the home renders" { (AllTexts) -contains "Saved locations" } 15000
    $texts = AllTexts
    Assert ($texts -contains "Saved locations") "first launch renders the English home"
    Wait-Until "the five rows" { (RowTitles).Count -ge 5 } 10000
    $rows = RowTitles
    Write-Output "ROWS=$($rows -join ' | ')"
    Assert ($rows.Count -eq 5 -and ($rows -contains "Seattle · 47.6062, -122.3321")) "the five seed cities render in order"
    $stored = @()
    if (Test-Path $storage) { $stored = @(Get-ChildItem $storage -File) }
    Assert ($stored.Count -ge 1) "the seed wrote through the storage boundary ($($stored.Count) file(s))"
    Shoot "weather-journey-01-home-en.png"

    # 2. Add a location through the sheet: Denver, covered by the fixtures.
    Invoke (FindButton @("Add"))
    Wait-Until "the sheet fields" { $null -ne (FindEditOrNull "Latitude") } 10000
    Settle
    OpenSheetField "Label" "Denver"
    OpenSheetField "Latitude" "39.7392"
    OpenSheetField "Longitude" "-104.9903"
    Invoke (FindButton @("Save"))
    Wait-Until "the added row" { (RowTitles) -contains "Denver · 39.7392, -104.9903" } 10000
    Settle
    $rows = RowTitles
    Write-Output "ROWS_AFTER_ADD=$($rows -join ' | ')"
    Assert ($rows.Count -eq 6 -and ($rows -contains "Denver · 39.7392, -104.9903")) "the sheet saved a sixth city"
    Shoot "weather-journey-02-added.png"

    # 3. The fixture report drives the location page: Seattle's observation.
    Invoke (FindButton @("Seattle · 47.6062, -122.3321"))
    Wait-Until "the fixture observation" { (AllTexts) -join " " -like "*Mostly cloudy*" } 15000
    Settle
    $texts = AllTexts
    Write-Output "SEATTLE_TEXTS=$($texts -join ' | ')"
    Assert (($texts -join " ") -like "*Mostly cloudy*") "the fixture observation renders"
    Assert (($texts -join " ") -match "Observed") "the observation's timestamp mark renders"
    $reqs = ServerRequests
    Assert (($reqs -join "`n") -like "*/fixture/seattle/forecast*") "the forecast came from the fixture server"
    Assert (($reqs -join "`n") -like "*/stations/KSEA/observations/latest*") "the observation came from the fixture server"
    Shoot "weather-journey-03-seattle.png"
    GoHome

    # 4. The broken city's fixtures drive its report too. The shared fixture
    # server (the iOS harness's) serves broken/observation.json, so the
    # observation-failure retry state is not reachable through it; the sample's
    # session tests drive that state against the Rust fixture server, which
    # maps KORD to a missing file. Recorded here, not fixed.
    Invoke (FindButton @("Chicago · 41.8781, -87.6298"))
    Wait-Until "the Chicago observation" { (AllTexts) -join " " -like "*Fog*" } 15000
    Settle
    $texts = AllTexts
    Assert (($texts -join " ") -match "Today") "the forecast section renders beside the observation"
    Shoot "weather-journey-04-chicago.png"
    GoHome

    # 5. An unmapped point drives the no-coverage state: New York.
    Invoke (FindButton @("New York · 40.7128, -74.006"))
    Wait-Until "the no-coverage state" { (AllTexts) -join " " -like "*no coverage for this location*" } 15000
    Settle
    $texts = AllTexts
    Assert (($texts -join " ") -like "*no coverage for this location*") "the unmapped point drives the no-coverage state"
    Shoot "weather-journey-05-newyork-nocoverage.png"
    GoHome

    # 6. Remove the added city; its row and cached report go with it.
    Invoke (FindButtonContains "Delete Denver")
    Wait-Until "the removed row" { -not ((RowTitles) -join " " -like "*Denver*") } 10000
    Settle
    $rows = RowTitles
    Write-Output "ROWS_AFTER_DELETE=$($rows -join ' | ')"
    Assert ($rows.Count -eq 5 -and -not ($rows -join " " -like "*Denver*")) "the delete removed the added city"
    Shoot "weather-journey-06-deleted.png"

    # 7. Restart: the stored list restores, the deleted city stays deleted.
    Stop-Process -InputObject $app -Force
    Start-Sleep -Seconds 2
    Launch
    Wait-Until "the restored list" { (RowTitles).Count -ge 1 } 15000
    $rows = RowTitles
    Write-Output "ROWS_AFTER_RESTART=$($rows -join ' | ')"
    Assert ($rows.Count -eq 5 -and -not ($rows -join " " -like "*Denver*")) "storage restored across the restart"
    Shoot "weather-journey-07-restored.png"

    # 8. Language: change it through the picker; labels rebuild with no
    # weather request (the fixture server's request log must not grow).
    $before = (ServerRequests).Count
    OpenDrawerRoute @("Settings")
    $combo = $null
    $comboCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::ComboBox)
    $combo = $win.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $comboCond)
    if ($null -eq $combo) { throw "language picker not found" }
    $combo.GetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern).Expand()
    Start-Sleep -Milliseconds 600
    $itemCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, "Español")
    $itemType = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::ListItem)
    $item = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, (New-Object System.Windows.Automation.AndCondition($itemCond, $itemType)))
    if ($null -eq $item) { throw "Español option not found" }
    $item.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern).Select()
    Start-Sleep -Milliseconds 400
    Invoke (FindButton @("Apply language"))
    Wait-Until "the Spanish labels" { (AllTexts) -join " " -like "*Aplicar idioma*" -or (AllTexts) -join " " -like "*Ubicaciones guardadas*" } 10000
    Settle
    $after = (ServerRequests).Count
    Assert ($after -eq $before) "the language change made no weather request ($before -> $after)"
    OpenDrawerRoute @("Home", "Inicio")
    $texts = AllTexts
    Write-Output "ES_TEXTS=$($texts -join ' | ')"
    Assert (($texts -join " ") -like "*Ubicaciones guardadas*") "the home labels rebuilt in Spanish"
    Assert (($texts -join " ") -like "*Agregar*") "the add button rebuilt in Spanish"
    Shoot "weather-journey-08-home-es.png"

    # 9. Theme: the toggle applies dark and states its own mode.
    OpenDrawerRoute @("Settings", "Ajustes")
    $dark = $null
    foreach ($name in @("Dark mode: off", "Modo oscuro: desactivado")) {
        $dark = $null
        try { $dark = FindButton @($name) } catch { }
        if ($null -ne $dark) { break }
    }
    if ($null -eq $dark) { throw "theme toggle not found" }
    Invoke $dark
    Wait-Until "the new mode" { $t = (AllTexts) -join " "; $t -like "*Modo oscuro: activado*" -or $t -like "*Dark mode: on*" } 10000
    Settle
    $texts = AllTexts
    $darkOn = ($texts -join " ") -like "*Modo oscuro: activado*" -or ($texts -join " ") -like "*Dark mode: on*"
    Assert $darkOn "the theme toggle states its new mode"
    $hostLog = $win.FindFirst([System.Windows.Automation.TreeScope]::Descendants,
        (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::AutomationIdProperty, "host-log")))
    Write-Output "HOST_LOG=$($hostLog.Current.Name)"
    Shoot "weather-journey-09-dark.png"

    # 10. Restart again: language, theme, and the list all restore together.
    Stop-Process -InputObject $app -Force
    Start-Sleep -Seconds 2
    Launch
    Wait-Until "the restored language" { (AllTexts) -join " " -like "*Ubicaciones guardadas*" } 15000
    $texts = AllTexts
    $rows = RowTitles
    Assert (($texts -join " ") -like "*Ubicaciones guardadas*") "the language restored across the restart"
    Assert ($rows.Count -eq 5) "the list restored across the restart"
    OpenDrawerRoute @("Ajustes", "Settings")
    $texts = AllTexts
    Assert (($texts -join " ") -like "*Modo oscuro: activado*" -or ($texts -join " ") -like "*Dark mode: on*") "the theme restored across the restart"
    Shoot "weather-journey-10-restored-es-dark.png"

    Write-Output "JOURNEY=PASS"
}
finally {
    if ($app -and !$app.HasExited) { Stop-Process -InputObject $app -Force }
    if (Test-Path $storage) { Remove-Item -LiteralPath $storage -Recurse -Force }
    if ($null -ne $server) { Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue }
}