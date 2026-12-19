# Drive the Windows Host through the validation journey via UI Automation:
# AB yields the error fixture's /status, ABC succeeds, the draft survives the
# patch, and a restart starts fresh. Writes screenshots for
# specs/windows-status.md. Run with the host window open:
#   powershell -NoProfile -ExecutionPolicy Bypass -STA -File verify-uia.ps1
param(
    [string]$HostDir = "C:\workspaces\tertium-ui\samples\windows-probe\session\dist\windows",
    # The generated host process is TertiumApp.exe; a dev build of this folder is Host.exe.
    [string]$ProcessName = "TertiumApp"
)
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms

$ErrorActionPreference = "Stop"
$shots = "C:\workspaces\tertium-ui\specs\windows-screenshots"
New-Item -ItemType Directory -Force -Path $shots | Out-Null

$root = [System.Windows.Automation.AutomationElement]::RootElement
$cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, "Windows Host")
$win = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $cond)
if ($null -eq $win) { throw "window not found" }

$shell = New-Object -ComObject WScript.Shell
$shell.AppActivate((Get-Process $ProcessName).Id) | Out-Null
Start-Sleep -Milliseconds 500

$editCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, "Reference code")
$buttonCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, "Check code")

function ReadText($aid) {
    $c = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::AutomationIdProperty, $aid)
    $el = $win.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $c)
    if ($null -eq $el) { return "<missing $aid>" }
    return $el.Current.Name
}

function StatusText {
    $texts = $win.FindAll([System.Windows.Automation.TreeScope]::Descendants,
        (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Text)))
    foreach ($t in $texts) {
        if ($t.Current.Name -like "*Enter at least three*" -or $t.Current.Name -like "*Code accepted*") { return $t.Current.Name }
    }
    return "<no status>"
}

function Submit {
    $b = $win.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $buttonCond)
    $b.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    Start-Sleep -Milliseconds 800
}

function Shoot([string]$name) {
    $rect = $win.Current.BoundingRectangle
    $bmp = New-Object System.Drawing.Bitmap([int]$rect.Width, [int]$rect.Height)
    $gfx = [System.Drawing.Graphics]::FromImage($bmp)
    $gfx.CopyFromScreen([int]$rect.X, [int]$rect.Y, 0, 0, [System.Drawing.Size]::new([int]$rect.Width, [int]$rect.Height))
    $bmp.Save((Join-Path $shots $name), [System.Drawing.Imaging.ImageFormat]::Png)
    $gfx.Dispose(); $bmp.Dispose()
    Write-Output "SCREENSHOT=$name"
}

# 1. AB yields the error fixture's status.
$edit = $win.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $editCond)
$edit.SetFocus()
Start-Sleep -Milliseconds 300
[System.Windows.Forms.SendKeys]::SendWait("AB")
Submit
$status1 = StatusText
Write-Output "AB_STATUS=$status1"

# 2. The draft survives the patch: same control, value still AB.
$value = $edit.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value
$focus = $edit.Current.HasKeyboardFocus
Write-Output "DRAFT_AFTER_PATCH=$value FOCUS=$focus"
Shoot "host-ab.png"

# 3. ABC succeeds: replace the draft, submit, status flips.
# The submit left focus on the button; refocus the field like a user would.
$edit = $win.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $editCond)
$edit.SetFocus()
Start-Sleep -Milliseconds 300
[System.Windows.Forms.SendKeys]::SendWait("^a")
[System.Windows.Forms.SendKeys]::SendWait("ABC")
Submit
$status2 = StatusText
$value2 = $edit.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value
Write-Output "ABC_STATUS=$status2 DRAFT=$value2"
Shoot "host-abc.png"

# 4. Log shows the session started without host requests.
Write-Output "LOG=$(ReadText 'host-log')"

# 5. Restart: closing the window ends the process; a fresh launch must not
# reuse stale messages. The status starts empty and the form renders again.
Stop-Process -Name $ProcessName -Force
Start-Sleep -Seconds 2
Start-Process -FilePath (Join-Path $HostDir "$ProcessName.exe")
Start-Sleep -Seconds 8
$win = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $cond)
if ($null -eq $win) { throw "window not found after restart" }
Write-Output "RESTART_STATUS=$(StatusText)"
Write-Output "RESTART_LOG=$(ReadText 'host-log')"
Shoot "host-restart.png"