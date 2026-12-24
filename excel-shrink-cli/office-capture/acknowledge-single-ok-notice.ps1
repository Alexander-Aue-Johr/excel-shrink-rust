# No Refresh All, repair, authentication or external-link update is requested here.
param(
    [Parameter(Mandatory=$true)][int]$ExcelProcessId,
    [Parameter(Mandatory=$true)][long]$ExcelBirthUnixMs,
    [Parameter(Mandatory=$true)][long]$Handle,
    [Parameter(Mandatory=$true)][string]$Output,
    [Parameter(Mandatory=$true)][string]$DesktopName,
    [Parameter(Mandatory=$true)]
    [ValidateSet("external_range_layout_notice", "formula_reference_notice")]
    [string]$NoticeKind
)
$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'OpeningDialogKinds.psm1') -Force
Add-Type -Path (Join-Path $PSScriptRoot 'TargetedOpeningDialogs.cs')
$process = Get-Process -Id $ExcelProcessId -ErrorAction Stop
$birth = ([DateTimeOffset]$process.StartTime.ToUniversalTime()).ToUnixTimeMilliseconds()
if ($process.ProcessName -ne 'EXCEL' -or $birth -ne $ExcelBirthUnixMs) {
    throw 'The expected Excel process identity changed.'
}
$dialog = @([TargetedOpeningDialogs]::Inspect($ExcelProcessId, $DesktopName) |
    Where-Object { $_.Handle -eq $Handle -and $_.IsModal -and $_.ClassName -eq 'NUIDialog' })
if ($dialog.Count -ne 1 -or $dialog[0].HasPasswordInput -or $dialog[0].HasProgressBar) {
    throw 'The expected informational dialog is unavailable.'
}
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$root = [Windows.Automation.AutomationElement]::FromHandle([IntPtr]$Handle)
if ($root.Current.ProcessId -ne $ExcelProcessId) { throw 'Unexpected dialog owner.' }
$queue = New-Object 'Collections.Generic.Queue[Windows.Automation.AutomationElement]'
$queue.Enqueue($root)
$walker = [Windows.Automation.TreeWalker]::RawViewWalker
$names = @()
$buttons = @()
$visited = 0
$clock = [Diagnostics.Stopwatch]::StartNew()
while ($queue.Count -gt 0 -and $visited -lt 128 -and $clock.Elapsed.TotalSeconds -lt 1) {
    $element = $queue.Dequeue()
    $visited++
    $current = $element.Current
    if ($current.ProcessId -ne $ExcelProcessId) { throw 'Mixed dialog ownership.' }
    if ($current.IsPassword -or $current.ControlType -eq [Windows.Automation.ControlType]::Edit) {
        throw 'An informational acknowledgement cannot contain an editable field.'
    }
    if ($current.ControlType -eq [Windows.Automation.ControlType]::Text) { $names += $current.Name }
    if ($current.ControlType -eq [Windows.Automation.ControlType]::Button) { $buttons += $element }
    $child = $walker.GetFirstChild($element)
    while ($null -ne $child) {
        if ($queue.Count -ge 128) { throw 'Dialog inspection exceeded its bound.' }
        $queue.Enqueue($child)
        $child = $walker.GetNextSibling($child)
    }
}
if ($queue.Count -ne 0 -or $names.Count -ne 1 -or $buttons.Count -ne 1 -or
    (Get-TargetedOpeningDialogKind $names) -cne $NoticeKind -or
    $buttons[0].Current.Name -cne 'OK' -or -not $buttons[0].Current.IsEnabled) {
    throw 'Dialog is outside the complete single-OK notice family.'
}
$process.Refresh()
if ($process.HasExited -or $root.Current.ProcessId -ne $ExcelProcessId) {
    throw 'Excel or its dialog changed before acknowledgement.'
}
$pattern = $buttons[0].GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern)
$pattern.Invoke()
$result = @{
    kind=$NoticeKind; action='acknowledge_information_only'
    pid=$ExcelProcessId; process_birth_unix_ms=$birth; handle=$Handle; names=$names
    refresh_requested=$false; observed_at=[DateTime]::UtcNow.ToString('o')
}
[IO.File]::WriteAllText($Output, ($result | ConvertTo-Json -Depth 4 -Compress), [Text.UTF8Encoding]::new($false))
