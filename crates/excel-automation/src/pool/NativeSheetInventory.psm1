function Get-NativeSheetCollectionInventory {
    param($Workbook, [string]$CollectionName)

    $collection = $null
    try {
        $collection = $Workbook.$CollectionName
        $count = [int]$collection.Count
        $items = [Collections.Generic.List[object]]::new()
        for ($index = 1; $index -le $count; $index++) {
            $sheet = $null
            try {
                $sheet = $collection.Item($index)
                $items.Add(@{
                    index = $index
                    name = [string]$sheet.Name
                    native_type_value = [int]$sheet.Type
                    native_visibility_value = [int]$sheet.Visible
                })
            } finally {
                if ($null -ne $sheet -and [Runtime.InteropServices.Marshal]::IsComObject($sheet)) {
                    [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($sheet)
                }
            }
        }
        return @{ count = $count; complete = $true; items = $items.ToArray() }
    } finally {
        if ($null -ne $collection -and [Runtime.InteropServices.Marshal]::IsComObject($collection)) {
            [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($collection)
        }
    }
}

function Get-NativeWorkbookSheetInventory {
    param($Workbook)

    # Keep both collections: source XML declarations are not a native census,
    # and Sheets can contain objects outside the Worksheets collection.
    return @{
        version = 1
        sheets = Get-NativeSheetCollectionInventory $Workbook 'Sheets'
        worksheets = Get-NativeSheetCollectionInventory $Workbook 'Worksheets'
    }
}

Export-ModuleMember -Function Get-NativeWorkbookSheetInventory
