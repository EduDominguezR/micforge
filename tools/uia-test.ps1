param([Parameter(Mandatory=$true)][string]$Exe)
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$proc = Start-Process -FilePath $Exe -PassThru
for ($i=0; $i -lt 40; $i++) { $proc.Refresh(); if ($proc.MainWindowHandle -ne [IntPtr]::Zero) { break }; Start-Sleep -Milliseconds 250 }
Start-Sleep -Seconds 2
$root = [System.Windows.Automation.AutomationElement]::FromHandle($proc.MainWindowHandle)
$cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, "Tema")
$el = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $cond)
if ($null -eq $el) { "NO UIA ELEMENT" } else {
  "FOUND: $($el.Current.Name) $($el.Current.ControlType.ProgrammaticName) B=$($el.Current.BoundingRectangle)"
  try {
    $pat = $el.GetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern)
    $pat.Expand()
    Start-Sleep -Milliseconds 500
    "EXPANDED"
  } catch { "EXPAND FAILED: $($_.Exception.Message)" }
}
Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
