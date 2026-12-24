$ErrorActionPreference = 'Stop'
$module = Import-Module (Join-Path $PSScriptRoot '../TargetedResident.psm1') -Force -PassThru -DisableNameChecking
& $module {
    $script:mixedControlRequests = 0
    $script:mixedNoteRequests = 0
    $script:mixedComplete = $true
    function Import-Module {
        param([string]$Name, [switch]$Force, [switch]$DisableNameChecking)
        if ([IO.Path]::GetFileName($Name) -ne 'TargetedControlInventory.psm1') { throw 'Unexpected module request.' }
    }
    function Get-TargetedSessionDesktop { param($Entry) return 'Default' }
    function Get-TargetedControlInventory {
        param($Entry, [string]$SheetName, [string]$Desktop)
        if ($Entry.test_owner -ne 'owned' -or $SheetName -ne 'PowerEastP&L' -or $Desktop -ne 'Default') {
            throw 'Combined census lost its owner, sheet or desktop.'
        }
        $script:mixedControlRequests++
        return @{complete = $script:mixedComplete; source = 'native_com'; test_kind = 'controls'}
    }
    function Get-TargetedLegacyNotes {
        param($Entry, [string]$SheetName)
        if ($Entry.test_owner -ne 'owned' -or $SheetName -ne 'PowerEastP&L') { throw 'Note request lost its owner or sheet.' }
        $script:mixedNoteRequests++
        return @{complete = $script:mixedComplete; source = 'native_com'; test_kind = 'notes'}
    }
    $entry = [pscustomobject]@{test_owner = 'owned'}
    $job = @{entry = $entry; command = [pscustomobject]@{kind = 'reference_objects'; sheet = 'PowerEastP&L'}}
    [void](Resolve-TargetedResponse $job ([pscustomobject]@{ok = $true}))
    if ($script:mixedNoteRequests -ne 0 -or $script:mixedControlRequests -ne 0) { throw 'Ordinary request invoked combined census.' }
    $job.command | Add-Member NoteProperty legacy_notes $true
    $job.command | Add-Member NoteProperty legacy_controls $true
    $result = Resolve-TargetedResponse $job ([pscustomobject]@{ok = $true})
    if ($script:mixedNoteRequests -ne 1 -or $script:mixedControlRequests -ne 1 -or
        $result.legacy_notes.test_kind -ne 'notes' -or $result.legacy_controls.test_kind -ne 'controls' -or
        $result.legacy_notes.complete -ne $true -or $result.legacy_controls.complete -ne $true) {
        throw 'Combined response did not retain both independent censuses.'
    }
    $script:mixedComplete = $false
    $result = Resolve-TargetedResponse $job ([pscustomobject]@{ok = $true})
    if ($result.legacy_notes.complete -ne $false -or $result.legacy_controls.complete -ne $false) {
        throw 'Incomplete combined observation was hidden.'
    }
}
Write-Output 'Combined control/note request checks passed; no native Excel was started.'
