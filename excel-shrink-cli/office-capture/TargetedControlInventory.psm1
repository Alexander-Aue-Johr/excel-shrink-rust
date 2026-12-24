# Read-only observations from the exact Excel instance owned by a capture session.
$ErrorActionPreference = 'Stop'

function Release-ControlInventoryReference {
    param($Reference)
    if ($null -ne $Reference -and [Runtime.InteropServices.Marshal]::IsComObject($Reference)) {
        [void][Runtime.InteropServices.Marshal]::ReleaseComObject($Reference)
    }
}

function Read-ControlInventoryShape {
    param($Shape, [int[]]$Parents, $Inventory)
    if ($Inventory.objects.Count -ge 256 -or $Parents.Count -gt 8) {
        throw 'Control inventory exceeds its shape or nesting budget.'
    }
    $shapeId = [int]$Shape.ID
    if (-not $Inventory.identities.Add($shapeId)) {
        throw 'Duplicate native shape identity in control inventory.'
    }
    $kind = [int]$Shape.Type
    $record = @{
        shape_id = $shapeId
        name = [string]$Shape.Name
        shape_kind = $kind
        visible = [int]$Shape.Visible
        rotation = [double]$Shape.Rotation
        parent_shape_ids = @($Parents)
        geometry = @{
            left = [double]$Shape.Left
            top = [double]$Shape.Top
            width = [double]$Shape.Width
            height = [double]$Shape.Height
        }
    }
    # msoFormControl. ActiveX and unknown kinds remain separately observable.
    if ($kind -eq 8) {
        $record.form_control_type = [int]$Shape.FormControlType
    }
    $Inventory.objects.Add($record)
    # msoGroup: enumerate children explicitly, without leaking a COM enumerator.
    if ($kind -eq 6) {
        $children = $null
        try {
            $children = $Shape.GroupItems
            $count = [int]$children.Count
            if ($count -gt 256 - $Inventory.objects.Count) {
                throw 'Native group exceeds the remaining shape budget.'
            }
            for ($index = 1; $index -le $count; $index++) {
                $child = $null
                try {
                    $child = $children.Item($index)
                    Read-ControlInventoryShape $child (@($Parents) + $shapeId) $Inventory
                } finally {
                    Release-ControlInventoryReference $child
                }
            }
        } finally {
            Release-ControlInventoryReference $children
        }
    }
}

function Get-TargetedControlInventory {
    param($Entry, [string]$SheetName, [string]$Desktop)
    $scope = $null
    $excel = $null; $book = $null; $sheets = $null; $sheet = $null; $shapes = $null
    try {
        $scope = [CaptureErrorChecking]::TryDisable($Entry.process, $Desktop)
        if ($null -eq $scope) { throw 'Owned Excel is inaccessible for control observation.' }
        $excel = $scope.GetOwnedApplication()
        $book = $excel.ActiveWorkbook
        if ($book.FullName -ne $Entry.staged) { throw 'Unexpected workbook for control observation.' }
        $sheets = $book.Worksheets
        $sheet = $sheets.Item($SheetName)
        $shapes = $sheet.Shapes
        $count = [int]$shapes.Count
        if ($count -gt 256) { throw 'Native worksheet exceeds the shape budget.' }
        $inventory = @{
            identities = [Collections.Generic.HashSet[int]]::new()
            objects = [Collections.Generic.List[object]]::new()
        }
        for ($index = 1; $index -le $count; $index++) {
            $shape = $null
            try {
                $shape = $shapes.Item($index)
                Read-ControlInventoryShape $shape @() $inventory
            } finally {
                Release-ControlInventoryReference $shape
            }
        }
        return @{
            complete = $true
            source = 'native_com'
            sheet = $SheetName
            top_level_shape_count = $count
            objects = @($inventory.objects.ToArray())
            owned_excel_pid = $Entry.process.Id
            owned_excel_started_unix_ms = ([DateTimeOffset]$Entry.process.StartTime.ToUniversalTime()).ToUnixTimeMilliseconds()
        }
    } catch {
        # Partial inventories never qualify capture coverage.
        return @{complete = $false; reason = 'control_inventory_failed'; error = $_.Exception.Message}
    } finally {
        foreach ($reference in @($shapes, $sheet, $sheets, $book, $excel)) {
            Release-ControlInventoryReference $reference
        }
        if ($null -ne $scope) { $scope.Dispose() }
    }
}

Export-ModuleMember -Function Get-TargetedControlInventory
