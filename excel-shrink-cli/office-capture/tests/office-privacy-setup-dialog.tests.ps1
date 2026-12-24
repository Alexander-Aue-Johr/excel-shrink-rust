$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot '../OpeningDialogKinds.psm1') -Force

$observed = @(
    'Microsoft respects your privacy', 'Microsoft respects your privacy', 'Next',
    'Required diagnostic data', 'Your privacy settings',
    'When you entrust your data to Office, you remain the owner of that data.'
)
if ((Get-TargetedOpeningDialogKind $observed) -ne 'office_privacy_setup_required') {
    throw 'Observed Office setup dialog was not recognized.'
}
foreach ($required in @('Microsoft respects your privacy', 'Required diagnostic data', 'Your privacy settings')) {
    $incomplete = @($observed | Where-Object { $_ -ne $required })
    if ($null -ne (Get-TargetedOpeningDialogKind $incomplete)) {
        throw "Incomplete privacy wording was classified: $required"
    }
}
if ((Get-TargetedOpeningDialogKind @('We found a problem with some content in one.xlsx.')) -ne 'repair_required') {
    throw 'Existing repair classification changed.'
}
'Office privacy setup classification: observed positive, three incomplete negatives and repair control passed.'
