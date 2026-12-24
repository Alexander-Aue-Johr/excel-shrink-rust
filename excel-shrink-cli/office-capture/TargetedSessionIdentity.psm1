$ErrorActionPreference = 'Stop'

function Get-TargetedSessionDesktop {
    <# .SYNOPSIS Resolve the private desktop belonging to this workbook session. #>
    param($Entry)
    $name = [string]$Entry.desktop_name
    if ([string]::IsNullOrWhiteSpace($name)) { $name = $env:EXCEL_SHRINK_EXPECTED_DESKTOP }
    if ($name -notmatch '^[a-zA-Z0-9_-]{1,128}$' -or $name -eq 'Default') {
        throw 'Targeted workbook session requires its private desktop identity.'
    }
    return $name
}


function Test-TargetedChartWarningDesktop {
    param([string]$DesktopName)
    if ($DesktopName -cmatch '^es-capture-[a-f0-9]{32}$') { return $true }
    # The visible desktop is permitted only by the explicit manual-handoff mode.
    return ($DesktopName -ceq 'Default' -and
        $env:EXCEL_SHRINK_MANUAL_PRIVACY_HANDOFF -ceq '1' -and
        $env:EXCEL_SHRINK_EXPECTED_DESKTOP -ceq 'Default')
}

Export-ModuleMember -Function Get-TargetedSessionDesktop, Test-TargetedChartWarningDesktop
