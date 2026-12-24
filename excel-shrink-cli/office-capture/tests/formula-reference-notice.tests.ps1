$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot '../OpeningDialogKinds.psm1') -Force
$module = Get-Module OpeningDialogKinds

& $module {
    $notice = 'Excel found a problem with one or more formula references in this worksheet.' +
        "`n`nCheck that the cell references, range names, defined names, and links to other workbooks in your formulas are all correct."
    if (-not (Test-TargetedFormulaReferenceNotice $notice)) {
        throw 'The complete observed formula-reference notice was not recognized.'
    }
    if ((Get-TargetedOpeningDialogKind @('Microsoft Excel', $notice, 'OK')) -cne 'formula_reference_notice') {
        throw 'The formula-reference notice was classified incorrectly.'
    }
    foreach ($text in @('', $null, 'formula references', $notice.Substring(0, 100),
        ($notice + ' Additional decision required.'), $notice.Replace('worksheet', 'workbook'))) {
        if (Test-TargetedFormulaReferenceNotice $text) {
            throw 'An incomplete, changed or extended message matched the closed notice family.'
        }
    }
    $cases = @(
        @('Password required', 'password_required'),
        @('We found a problem with some content in book.xlsx.', 'repair_required'),
        @('This workbook contains links to other data sources.', 'external_links_prompt'),
        @('Security warning', 'security_prompt')
    )
    foreach ($case in $cases) {
        if ((Get-TargetedOpeningDialogKind @($notice, $case[0], 'OK')) -cne $case[1]) {
            throw 'A decision-bearing or security prompt lost precedence.'
        }
    }
}

# Parse the real helpers in Windows PowerShell, not a second implementation.
foreach ($file in @('acknowledge-single-ok-notice.ps1', 'TargetedSingleOkNotice.psm1', 'TargetedResident.psm1')) {
    $errors = $null
    $tokens = $null
    $null = [Management.Automation.Language.Parser]::ParseFile(
        (Join-Path $PSScriptRoot ('../' + $file)), [ref]$tokens, [ref]$errors)
    if ($errors.Count -ne 0) { throw "Invalid syntax in ${file}: $errors" }
}

'Formula-reference notice classification and helper syntax passed; no dialog was acknowledged.'
