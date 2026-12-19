# Drive the Tertium scenario of the Windows Probe through the three Phase 4
# checks via UI Automation: focus and invoke the inner button (visibility focus
# evacuation), invoke both grid row actions (distinct row_id payloads), open the
# sheet, dismiss it, and read the assembled PASS verdict. Capture screenshots
# for specs/windows-status.md. Run with the probe window open in the tertium
# scenario:
#   $env:WINDOWS_PROBE_SCENARIO = "tertium"
#   powershell -NoProfile -ExecutionPolicy Bypass -STA -File verify-tertium.ps1
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms

$ErrorActionPreference = "Stop"

$root = [System.Windows.Automation.AutomationElement]::RootElement
$cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, "Windows Probe")
$win = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $cond)
if ($null -eq $win) { throw "window not found" }

# Bring the window to the foreground so focus and SendKeys reach it.
$shell = New-Object -ComObject WScript.Shell
$shell.AppActivate((Get-Process WindowsProbe).Id) | Out-Null
Start-Sleep -Milliseconds 500

function Find-ByName($name) {
    $c = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, $name)
    return $win.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $c)
}

function Find-All-ByName($name) {
    $c = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, $name)
    return $win.FindAll([System.Windows.Automation.TreeScope]::Descendants, $c)
}

function Get-Verdict {
    $c = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::AutomationIdProperty, "probe-result")
    $r = $win.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $c)
    if ($null -eq $r) { return "" }
    return $r.Current.Name
}

function Get-Log {
    $c = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::AutomationIdProperty, "probe-log")
    $r = $win.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $c)
    if ($null -eq $r) { return "" }
    return $r.Current.Name
}

# Wait until $script:test evaluates true; throws with the verdict when it times out.
function Wait-Until($name, $test, $timeoutMs) {
    $deadline = (Get-Date).AddMilliseconds($timeoutMs)
    while ((Get-Date) -lt $deadline) {
        if (& $test) { return }
        Start-Sleep -Milliseconds 200
    }
    throw "$name did not complete within $timeoutMs ms (result: $(Get-Verdict))"
}

function Screenshot($file) {
    $rect = $win.Current.BoundingRectangle
    $bmp = New-Object System.Drawing.Bitmap([int]$rect.Width, [int]$rect.Height)
    $gfx = [System.Drawing.Graphics]::FromImage($bmp)
    $gfx.CopyFromScreen([int]$rect.X, [int]$rect.Y, 0, 0, [System.Drawing.Size]::new([int]$rect.Width, [int]$rect.Height))
    New-Item -ItemType Directory -Force -Path (Split-Path $file) | Out-Null
    $bmp.Save($file, [System.Drawing.Imaging.ImageFormat]::Png)
    $gfx.Dispose(); $bmp.Dispose()
    Write-Output "SCREENSHOT=$file"
}

# 0. The surface must mount: the inner button proves the Tertium catalog resolved.
$inner = $null
Wait-Until "mount" { $script:inner = Find-ByName "Hide inner"; $null -ne $script:inner } 15000
$inner = $script:inner
Write-Output "MOUNT=inner button present"

# 1. Visibility: focus the inner button, invoke it, the container hides and
#    focus must leave the subtree. The probe log carries the verdict.
$inner.SetFocus()
Start-Sleep -Milliseconds 300
$focusBefore = $inner.Current.HasKeyboardFocus
Write-Output "FOCUS_BEFORE=$focusBefore"
if (-not $focusBefore) { throw "the inner button did not take focus" }
$inner.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
Wait-Until "visibility check" { (Get-Log) -match "visibility: (PASS|FAIL)" } 10000
Write-Output "VISIBILITY=$((Get-Log) -split "`n" | Where-Object { $_ -match "^visibility:" })"

# 2. Grid: each row's action button dispatches its own stable row_id payload.
$row1 = Find-ByName "Open: Acme Corp"
$row2 = Find-ByName "Open: Globex"
if ($null -eq $row1 -or $null -eq $row2) { throw "grid row action buttons not found" }
$row1.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
Wait-Until "first row payload" { (Get-Log) -match "grid: row payload 1/2" } 10000
$row2.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
Wait-Until "grid check" { (Get-Log) -match "grid: (PASS|FAIL)" } 10000
Write-Output "GRID=$((Get-Log) -split "`n" | Where-Object { $_ -match "^grid:" })"

# 3. Sheet: focus the opener, open the dialog, dismiss it, focus must return.
$opener = Find-ByName "Open sheet"
if ($null -eq $opener) { throw "sheet opener not found" }
$opener.SetFocus()
Start-Sleep -Milliseconds 300
if (-not $opener.Current.HasKeyboardFocus) { throw "the sheet opener did not take focus" }
$opener.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
$close = $null
Wait-Until "sheet open" { $script:close = Find-ByName "Close"; $null -ne $script:close } 10000
$close = $script:close
Write-Output "SHEET_OPEN=dismiss button present"
Screenshot "C:\workspaces\tertium-ui\specs\windows-screenshots\probe-tertium-sheet.png"
$close.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
Wait-Until "sheet check" { (Get-Verdict) -match "^(PASS|FAIL)" } 12000
Write-Output "RESULT=$(Get-Verdict)"
Screenshot "C:\workspaces\tertium-ui\specs\windows-screenshots\probe-tertium-pass.png"

# 4. The full evidence trail, for the status record.
Write-Output "LOG_BEGIN"
Write-Output (Get-Log)
Write-Output "LOG_END"

if ((Get-Verdict) -notmatch "^PASS") { throw "the tertium scenario did not pass" }