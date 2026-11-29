param([Parameter(Mandatory=$true)][string]$Exe)
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$proc = Start-Process -FilePath $Exe -PassThru
for ($i=0; $i -lt 40; $i++) { $proc.Refresh(); if ($proc.MainWindowHandle -ne [IntPtr]::Zero) { break }; Start-Sleep -Milliseconds 250 }
Start-Sleep -Seconds 2
$root = [System.Windows.Automation.AutomationElement]::FromHandle($proc.MainWindowHandle)
$all = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
"COUNT=$($all.Count)"
foreach ($e in $all) { "$($e.Current.Name) | $($e.Current.ControlType.ProgrammaticName) | $($e.Current.BoundingRectangle)" }
Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
