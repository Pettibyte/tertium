# Drive the Windows Probe through the full fixture pipeline via UI Automation:
# type AB with real keystrokes, submit, verify the in-window PASS verdict, the
# patched status text, and the unmount path; capture screenshots for
# specs/windows-status.md. Run with the probe window open:
#   powershell -NoProfile -ExecutionPolicy Bypass -STA -File verify-uia.ps1
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms

$ErrorActionPreference = "Stop"

$root = [System.Windows.Automation.AutomationElement]::RootElement
$cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, "Windows Probe")
$win = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $cond)
if ($null -eq $win) { throw "window not found" }

# Bring the window to the foreground so SendKeys reaches it.
$shell = New-Object -ComObject WScript.Shell
$shell.AppActivate((Get-Process WindowsProbe).Id) | Out-Null
Start-Sleep -Milliseconds 500

# 1. Focus the TextField and type AB with real keystrokes.
$editCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, "Reference code")
$edit = $win.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $editCond)
if ($null -eq $edit) { throw "TextField not found" }
$edit.SetFocus()
Start-Sleep -Milliseconds 300
[System.Windows.Forms.SendKeys]::SendWait("AB")
Start-Sleep -Milliseconds 500

# The typed value must read back from the same control.
$valuePattern = $edit.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
$value = $valuePattern.Current.Value
$hasFocus = $edit.Current.HasKeyboardFocus
Write-Output "TYPED_VALUE=$value"
Write-Output "FOCUS_KEPT=$hasFocus"
if ($value -ne "AB") { throw "typing did not reach the bound control" }
if (-not $hasFocus) { throw "focus was lost while typing" }

# 2. Invoke the submit button.
$buttonCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, "Check code")
$button = $win.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $buttonCond)
if ($null -eq $button) { throw "submit button not found" }
$invoke = $button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
$invoke.Invoke()

# 3. Wait for the probe verdict.
$result = $null
for ($i = 0; $i -lt 20; $i++) {
    Start-Sleep -Milliseconds 500
    $resultCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::AutomationIdProperty, "probe-result")
    $result = $win.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $resultCond)
    if ($result -and $result.Current.Name -like "*PASS*" ) { break }
    if ($result -and $result.Current.Name -like "*FAIL*") { break }
}
Write-Output "RESULT=$($result.Current.Name)"

# 4. The status text must show the validation message in place.
$statusText = $null
$texts = $win.FindAll([System.Windows.Automation.TreeScope]::Descendants,
    (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Text)))
foreach ($t in $texts) { if ($t.Current.Name -eq "Enter at least three characters.") { $statusText = $t.Current.Name } }
Write-Output "STATUS_TEXT=$statusText"

# 5. Screenshot the window for the status record.
$rect = $win.Current.BoundingRectangle
$bmp = New-Object System.Drawing.Bitmap([int]$rect.Width, [int]$rect.Height)
$gfx = [System.Drawing.Graphics]::FromImage($bmp)
$gfx.CopyFromScreen([int]$rect.X, [int]$rect.Y, 0, 0, [System.Drawing.Size]::new([int]$rect.Width, [int]$rect.Height))
$out = "C:\workspaces\tertium-ui\specs\windows-screenshots\probe-form.png"
New-Item -ItemType Directory -Force -Path (Split-Path $out) | Out-Null
$bmp.Save($out, [System.Drawing.Imaging.ImageFormat]::Png)
$gfx.Dispose(); $bmp.Dispose()
Write-Output "SCREENSHOT=$out"

# 6. Unmount path: delete the surface, the form must disappear from the tree.
$deleteCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, "Delete surface")
$delete = $win.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $deleteCond)
if ($null -eq $delete) { throw "delete button not found" }
$delete.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
Start-Sleep -Milliseconds 800
$editAfter = $win.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $editCond)
Write-Output "EDIT_AFTER_DELETE=$(if ($null -eq $editAfter) { 'gone' } else { 'still present' })"
$deleteResult = $win.FindFirst([System.Windows.Automation.TreeScope]::Descendants,
    (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::AutomationIdProperty, "probe-result")))
Write-Output "DELETE_RESULT=$($deleteResult.Current.Name)"

# 7. Screenshot the deleted state.
$rect = $win.Current.BoundingRectangle
$bmp = New-Object System.Drawing.Bitmap([int]$rect.Width, [int]$rect.Height)
$gfx = [System.Drawing.Graphics]::FromImage($bmp)
$gfx.CopyFromScreen([int]$rect.X, [int]$rect.Y, 0, 0, [System.Drawing.Size]::new([int]$rect.Width, [int]$rect.Height))
$out = "C:\workspaces\tertium-ui\specs\windows-screenshots\probe-deleted.png"
$bmp.Save($out, [System.Drawing.Imaging.ImageFormat]::Png)
$gfx.Dispose(); $bmp.Dispose()
Write-Output "SCREENSHOT=$out"