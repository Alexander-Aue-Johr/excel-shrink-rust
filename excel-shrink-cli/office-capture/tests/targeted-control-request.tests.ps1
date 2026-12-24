$ErrorActionPreference = 'Stop'
$module = Import-Module (Join-Path $PSScriptRoot '../TargetedResident.psm1') -Force -PassThru -DisableNameChecking
& $module {
    $script:controlRequests = 0
    $script:controlImports = @()
    $script:controlComplete = $true
    function Import-Module {
        param([string]$Name, [switch]$Force, [switch]$DisableNameChecking)
        if ([IO.Path]::GetFileName($Name) -ne 'TargetedControlInventory.psm1') { throw 'Unexpected module request.' }
        $script:controlImports += $Name
    }
    function Get-TargetedSessionDesktop { param($Entry) return 'Default' }
    function Get-TargetedControlInventory {
        param($Entry, [string]$SheetName, [string]$Desktop)
        if ($Entry.test_owner -ne 'owned' -or $SheetName -ne 'By Country' -or $Desktop -ne 'Default') {
            throw 'Census request lost its session or worksheet.'
        }
        $script:controlRequests++
        return @{complete = $script:controlComplete; reason = 'test observation'}
    }
    $entry = [pscustomobject]@{test_owner = 'owned'}
    $job = @{entry = $entry; command = [pscustomobject]@{kind = 'reference_objects'; sheet = 'By Country'}}
    $result = Resolve-TargetedResponse $job ([pscustomobject]@{ok = $true})
    if ($script:controlRequests -ne 0 -or $script:controlImports.Count -ne 0) {
        throw 'Ordinary object inventory unexpectedly invoked the control census.'
    }
    $job.command | Add-Member NoteProperty legacy_controls $true
    $result = Resolve-TargetedResponse $job ([pscustomobject]@{ok = $true})
    if ($script:controlRequests -ne 1 -or $script:controlImports.Count -ne 1 -or
        $result.legacy_controls.complete -ne $true) { throw 'Requested census was not retained.' }
    $script:controlComplete = $false
    $result = Resolve-TargetedResponse $job ([pscustomobject]@{ok = $true})
    if ($script:controlRequests -ne 2 -or $result.legacy_controls.complete -ne $false -or
        $result.legacy_controls.reason -ne 'test observation') { throw 'Incomplete census was hidden.' }
}
Write-Output 'Opt-in native control request checks passed.'
