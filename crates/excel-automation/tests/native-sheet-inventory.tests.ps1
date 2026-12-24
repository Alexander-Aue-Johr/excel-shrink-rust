$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot '../src/pool/NativeSheetInventory.psm1') -Force

function New-TestSheetCollection($Items) {
    $collection = [pscustomobject]@{ Count = $Items.Count; Items = $Items }
    $collection | Add-Member -MemberType ScriptMethod -Name Item -Value {
        param([int]$Index)
        return $this.Items[$Index - 1]
    }
    return $collection
}

$visible = [pscustomobject]@{ Name = 'Visible'; Type = -4167; Visible = -1 }
$hidden = [pscustomobject]@{ Name = 'Hidden'; Type = -4167; Visible = 2 }
$other = [pscustomobject]@{ Name = 'Legacy entry'; Type = 3; Visible = 2 }
$workbook = [pscustomobject]@{
    Sheets = New-TestSheetCollection @($visible, $hidden, $other)
    Worksheets = New-TestSheetCollection @($visible, $hidden)
}
$inventory = Get-NativeWorkbookSheetInventory $workbook
if ($inventory.sheets.count -ne 3 -or $inventory.worksheets.count -ne 2) {
    throw 'Sheets and Worksheets collections were conflated.'
}
if ($inventory.sheets.items[2].name -ne 'Legacy entry' -or
    $inventory.worksheets.items[1].native_visibility_value -ne 2 -or
    $inventory.worksheets.items[0].native_type_value -ne -4167) {
    throw 'Native names, types or visibility values were lost.'
}

$empty = [pscustomobject]@{
    Sheets = New-TestSheetCollection @()
    Worksheets = New-TestSheetCollection @()
}
$emptyInventory = Get-NativeWorkbookSheetInventory $empty
if ($emptyInventory.sheets.items.Count -ne 0 -or -not $emptyInventory.sheets.complete) {
    throw 'An empty native collection was not represented explicitly.'
}

$broken = New-TestSheetCollection @($visible, $hidden)
$broken | Add-Member -MemberType ScriptMethod -Name Item -Force -Value {
    param([int]$Index)
    if ($Index -eq 2) { throw 'Controlled enumeration failure' }
    return $this.Items[$Index - 1]
}
$failed = $false
try {
    Get-NativeWorkbookSheetInventory ([pscustomobject]@{
        Sheets = $broken
        Worksheets = New-TestSheetCollection @($visible)
    }) | Out-Null
} catch {
    $failed = $true
}
if (-not $failed) { throw 'A partial collection was reported as complete.' }
Write-Output 'Native sheet inventory: collection identity, properties, empty collection and failure checks passed.'
