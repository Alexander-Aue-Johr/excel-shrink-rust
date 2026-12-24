$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot '../OpeningDialogKinds.psm1') -Force

$observed = @(
    'Sign in to set up Office',
    'Sign in to get started with Office',
    'Sign in or create account',
    'I have a product key',
    'Close Excel'
)
if ((Get-TargetedOpeningDialogKind $observed) -ne 'office_signin_setup_required') {
    throw 'Observed Office sign-in setup dialog was not recognized.'
}
foreach ($required in $observed[0..3]) {
    $incomplete = @($observed | Where-Object { $_ -ne $required })
    if ((Get-TargetedOpeningDialogKind $incomplete) -eq 'office_signin_setup_required') {
        throw "Incomplete wizard wording was classified as Office setup: $required"
    }
}
if ((Get-TargetedOpeningDialogKind @('Sign in')) -ne 'authentication_required') {
    throw 'Generic authentication classification changed.'
}
if ($null -ne (Get-TargetedOpeningDialogKind @('Sign in to set up Office'))) {
    throw 'A title alone must not establish the Office setup wizard.'
}
'PASS: complete Office sign-in setup wording recognized; incomplete wording and existing authentication remain distinct.'
