$ErrorActionPreference = 'Stop'

function ConvertTo-TargetedChartGroup {
    <# .SYNOPSIS Qualify visible, unrotated ancestry from a native chart to its root group. #>
    param([string]$ChartName, [object[]]$Chain)
    if ([string]::IsNullOrWhiteSpace($ChartName) -or $Chain.Count -lt 2 -or $Chain.Count -gt 16) { return $null }
    if ($Chain[0].name -cne $ChartName) { return $null }
    $identifiers = [Collections.Generic.HashSet[int]]::new()
    for ($index = 0; $index -lt $Chain.Count; $index++) {
        $shape = $Chain[$index]
        if ($shape -isnot [Collections.IDictionary]) { return $null }
        foreach ($field in @('type','child','visible')) {
            if ($shape[$field] -isnot [int]) { return $null }
        }
        if ($shape.id -isnot [int] -or $shape.id -le 0 -or -not $identifiers.Add($shape.id)) { return $null }
        if ($shape.name -isnot [string] -or [string]::IsNullOrWhiteSpace($shape.name)) { return $null }
        $expectedType = if ($index -eq 0) { 3 } else { 6 } # msoChart, msoGroup
        $expectedChild = if ($index -eq $Chain.Count - 1) { 0 } else { -1 }
        if ($shape.type -cne $expectedType -or $shape.child -cne $expectedChild -or $shape.visible -cne -1) { return $null }
        foreach ($field in @('top','left','width','height','rotation')) {
            $value = $shape[$field]
            if (($value -isnot [double] -and $value -isnot [int]) -or [double]::IsNaN($value) -or [double]::IsInfinity($value)) { return $null }
        }
        if ($shape.width -le 0 -or $shape.height -le 0 -or $shape.rotation -ne 0) { return $null }
    }
    return @{version=1; chart_name=$ChartName; chain=@($Chain)}
}

function Get-TargetedChartGroup {
    <# .SYNOPSIS Read ancestry without selecting, ungrouping or modifying an owned chart. #>
    param($ChartObject)
    $range = $null
    $held = [Collections.Generic.List[object]]::new()
    $chain = [Collections.Generic.List[object]]::new()
    try {
        $range = $ChartObject.ShapeRange
        if ($range.Count -ne 1) { return $null }
        $shape = $range.Item(1)
        $held.Add($shape)
        if ([int]$shape.Child -eq 0) { return $null }
        for ($depth = 0; $depth -lt 16; $depth++) {
            $chain.Add(@{
                name=[string]$shape.Name; id=[int]$shape.ID; type=[int]$shape.Type
                child=[int]$shape.Child; visible=[int]$shape.Visible
                top=[double]$shape.Top; left=[double]$shape.Left
                width=[double]$shape.Width; height=[double]$shape.Height
                rotation=[double]$shape.Rotation
            })
            if ([int]$shape.Child -eq 0) {
                return ConvertTo-TargetedChartGroup ([string]$ChartObject.Name) $chain.ToArray()
            }
            $shape = $shape.ParentGroup
            $held.Add($shape)
        }
        return $null
    } finally {
        foreach ($reference in $held) {
            if ($null -ne $reference) { [void][Runtime.InteropServices.Marshal]::ReleaseComObject($reference) }
        }
        if ($null -ne $range) { [void][Runtime.InteropServices.Marshal]::ReleaseComObject($range) }
    }
}

Export-ModuleMember -Function Get-TargetedChartGroup
