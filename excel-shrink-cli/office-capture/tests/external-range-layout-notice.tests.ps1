$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot '../OpeningDialogKinds.psm1') -Force
$module = Get-Module OpeningDialogKinds

& $module {
    $notice = 'This workbook contains one or more external data ranges for which sorting, filtering, and layout changes to columns are no longer being retained.' +
        "`n`nTo start retaining these changes, click OK, and then on the Data tab, in the Connections group, click Refresh All."

    if (-not (Test-TargetedExternalRangeLayoutNotice $notice)) {
        throw 'The observed complete notice was not recognized.'
    }
    if ((Get-TargetedOpeningDialogKind @('Microsoft Excel', $notice, 'OK')) -ne 'external_range_layout_notice') {
        throw 'The notice must become an explicit blocker instead of an opening timeout.'
    }
    foreach ($text in @('', $null, 'Refresh All', $notice.Substring(0, 100), ($notice + ' Additional decision required.'))) {
        if (Test-TargetedExternalRangeLayoutNotice $text) {
            throw 'An incomplete or extended message matched the closed notice family.'
        }
    }
    $repair = 'We found a problem with some content in book.xlsx.'
    if ((Get-TargetedOpeningDialogKind @($notice, $repair, 'OK')) -ne 'repair_required') {
        throw 'A repair decision must retain precedence over informational text.'
    }
    if ((Get-TargetedOpeningDialogKind @($notice, 'Password required')) -ne 'password_required') {
        throw 'A password decision must retain precedence.'
    }
}

'External-range notice classification passed; no dialog was acknowledged.'
