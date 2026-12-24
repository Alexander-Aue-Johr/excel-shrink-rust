$ErrorActionPreference = 'Stop'
$module = Import-Module (Join-Path $PSScriptRoot '../TargetedControlInventory.psm1') -Force -PassThru

& $module {
    function New-TestInventory {
        return @{
            identities = [Collections.Generic.HashSet[int]]::new()
            objects = [Collections.Generic.List[object]]::new()
        }
    }
    function New-TestShape([int]$Id, [int]$Kind = 8) {
        return [pscustomobject]@{
            ID = $Id; Name = "Shape $Id"; Type = $Kind; Visible = -1
            Rotation = 0; Left = 1; Top = 2; Width = 3; Height = 4
            FormControlType = 7
        }
    }
    function Assert-Rejected([scriptblock]$Action, [string]$Expected) {
        try { & $Action } catch {
            if ($_.Exception.Message -like "*$Expected*") { return }
            throw
        }
        throw "Accepted invalid inventory: $Expected"
    }

    $inventory = New-TestInventory
    $group = New-TestShape 1 6
    $children = [pscustomobject]@{Count = 1; Child = (New-TestShape 2)}
    $children | Add-Member ScriptMethod Item { param($Index) if ($Index -ne 1) { throw 'Unexpected index' }; return $this.Child }
    $group | Add-Member NoteProperty GroupItems $children
    Read-ControlInventoryShape $group @() $inventory
    if ($inventory.objects.Count -ne 2 -or $inventory.objects[1].form_control_type -ne 7 -or
        $inventory.objects[1].parent_shape_ids[0] -ne 1) { throw 'Group/control identity was lost.' }
    Assert-Rejected { Read-ControlInventoryShape (New-TestShape 2) @() $inventory } 'Duplicate native shape identity'

    $inventory = New-TestInventory
    Assert-Rejected { Read-ControlInventoryShape (New-TestShape 3) (1..9) $inventory } 'nesting budget'
    $inventory = New-TestInventory
    for ($index = 1; $index -le 256; $index++) {
        Read-ControlInventoryShape (New-TestShape $index) @() $inventory
    }
    Assert-Rejected { Read-ControlInventoryShape (New-TestShape 257) @() $inventory } 'shape or nesting budget'
    $inventory = New-TestInventory
    $unknown = New-TestShape 4 12
    Read-ControlInventoryShape $unknown @() $inventory
    if ($inventory.objects[0].ContainsKey('form_control_type')) { throw 'Unknown kind was treated as a form control.' }
}
Write-Output 'Native control census behavior checks passed.'
