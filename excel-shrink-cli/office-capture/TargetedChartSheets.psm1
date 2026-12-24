# Standalone chart sheets use the existing PID-validated resident, never a new Excel application.
$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'TargetedSessionIdentity.psm1') -Force
Import-Module (Join-Path $PSScriptRoot 'WorkbookPool.psm1') -Force
Import-Module (Join-Path $PSScriptRoot 'TargetedChartWarningMonitor.psm1') -Force
Import-Module (Join-Path $PSScriptRoot 'TargetedChartGroups.psm1') -Force

function Test-TargetedChartPng {
    param([string]$Path)
    if (-not ('CapturePng' -as [type])) {
        Add-Type -Path (Join-Path $PSScriptRoot 'CapturePng.cs')
    }
    return [CapturePng]::IsCompleteFile($Path)
}

function Invoke-OwnedChartOperation {
    <# .SYNOPSIS Borrow the owned workbook and preserve both operation and cleanup errors. #>
    param($Entry, [scriptblock]$Operation)
    $guard = Enter-TargetedChartWarningScope $Entry
    $scope = $null
    $excel = $null
    $book = $null
    $charts = $null
    $result = $null
    $failures = [Collections.Generic.List[Management.Automation.ErrorRecord]]::new()
    try {
        $unavailableReason = $null
        $scope = [CaptureErrorChecking]::TryDisable(
            $Entry.process, (Get-TargetedSessionDesktop $Entry), [ref]$unavailableReason)
        if ($null -eq $scope) {
            throw "Could not acquire the owned Excel application for chart capture: $unavailableReason"
        }
        $excel = $scope.GetOwnedApplication()
        $book = $excel.ActiveWorkbook
        if ($book.FullName -ne $Entry.staged) { throw 'Unexpected chart-sheet workbook.' }
        $charts = $book.Charts
        $result = & $Operation $book $charts
    } catch {
        $failures.Add($_)
    } finally {
        foreach ($reference in @($charts, $book, $excel)) {
            try {
                if ($null -ne $reference -and [Runtime.InteropServices.Marshal]::IsComObject($reference)) {
                    [void][Runtime.InteropServices.Marshal]::ReleaseComObject($reference)
                }
            } catch { $failures.Add($_) }
        }
        try {
            if ($null -ne $scope) { $scope.Dispose() }
        } catch { $failures.Add($_) }
        try {
            Exit-TargetedChartWarningScope $Entry $guard
        } catch { $failures.Add($_) }
    }
    if ($failures.Count -gt 0) {
        $details = @($failures | ForEach-Object { $_.ToString() + ' ' + $_.ScriptStackTrace }) -join '; '
        throw [InvalidOperationException]::new($details, $failures[0].Exception)
    }
    if ($result -is [Collections.IDictionary] -and $result.Contains('geometry') -and
        $Entry.native_chart_warning_observations.Count -gt 0) {
        $result['warning_acknowledgements'] = @($Entry.native_chart_warning_observations)
    }
    return $result
}

function Get-TargetedChartSheets {
    <# .SYNOPSIS
    Avoids COM entirely for files without standalone chart-sheet parts.
    #>
    param($Entry)
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = [IO.Compression.ZipFile]::OpenRead($Entry.path)
    try {
        $hasChartSheets = @($archive.Entries | Where-Object {
            $_.FullName.StartsWith('xl/chartsheets/') -and $_.FullName.EndsWith('.xml')
        }).Count -gt 0
    } finally { $archive.Dispose() }
    if (-not $hasChartSheets) { return }
    if ($Entry.pooled) {
        return (Invoke-ResidentPoolCommand $Entry 'chart_sheets' '').result
    }
    Invoke-OwnedChartOperation $Entry {
        param($Book, $Charts)
        for ($index = 1; $index -le $Charts.Count; $index++) {
            $chart = $null
            try {
                $chart = $Charts.Item($index)
                @{sheet=[string]$chart.Name; name=[string]$chart.Name; kind='chart_sheet'}
            } finally {
                if ($null -ne $chart) { [void][Runtime.InteropServices.Marshal]::ReleaseComObject($chart) }
            }
        }
    }
}

function Export-TargetedChartPng {
    <# .SYNOPSIS Export at most ten times, accepting only a complete PNG. #>
    param($Chart, [string]$Path)
    [void]$Chart.Refresh()
    for ($attempt = 0; $attempt -lt 10; $attempt++) {
        Start-Sleep -Milliseconds 200
        $exported = $Chart.Export($Path, 'PNG', $false)
        if ($exported -and (Test-TargetedChartPng $Path)) { return $true }
        [void]$Chart.Refresh()
    }
    return $false
}

function Export-TargetedChartSheet {
    <# .SYNOPSIS
    Exports the owned chart, restoring the active sheet without saving UI state.
    #>
    param($Entry, $Command)
    if ($Entry.pooled) {
        return (Invoke-ResidentPoolCommand $Entry 'export_chart' $Command.output `
            @{chart_kind='chart_sheet';chart=$Command.chart}).result
    }
    Invoke-OwnedChartOperation $Entry {
        param($Book, $Charts)
        $chart = $null
        $area = $null
        $page = $null
        $previousSheet = $null
        $directFailure = $null
        $activationReason = $null
        $result = $null
        $failures = [Collections.Generic.List[Management.Automation.ErrorRecord]]::new()
        try {
            $chart = $Charts.Item($Command.chart)
            $visibility = $chart.Visible
            $page = $chart.PageSetup
            $chartSize = $page.ChartSize
            # Keep the direct route: activating some EGI charts can block redraw.
            # Only the known argument failure or incomplete PNG permits recovery.
            $complete = $false
            try {
                $complete = Export-TargetedChartPng $chart $Command.output
            } catch {
                if ($visibility -ne -1 -or $_.Exception.GetBaseException().HResult -ne -2147024809) { throw }
                $directFailure = $_
                $activationReason = 'direct_export_invalid_argument'
            }
            if (-not $complete -and $visibility -eq -1) {
                if ($null -eq $activationReason) { $activationReason = 'direct_export_incomplete_png' }
                $previousSheet = $Book.ActiveSheet
                [void]$chart.Activate()
                $complete = Export-TargetedChartPng $chart $Command.output
            }
            if (-not $complete) { throw 'Chart-sheet export did not produce a complete PNG.' }
            $area = $chart.ChartArea
            $method = if ($null -ne $previousSheet) {
                'native-activated-chart-sheet-v2'
            } else {
                'native-unactivated-chart-sheet-v1'
            }
            $geometry = @{width=$area.Width; height=$area.Height;
                visibility=$visibility; page_chart_size=$chartSize;
                export_method=$method}
            if ($null -ne $previousSheet) { $geometry.activation_reason = $activationReason }
            $result = @{path=$Command.output; geometry=$geometry}
        } catch {
            $failures.Add($_)
        } finally {
            try {
                if ($null -ne $previousSheet) { [void]$previousSheet.Activate() }
            } catch { $failures.Add($_) }
            foreach ($reference in @($previousSheet, $page, $area, $chart)) {
                try {
                    if ($null -ne $reference -and [Runtime.InteropServices.Marshal]::IsComObject($reference)) {
                        [void][Runtime.InteropServices.Marshal]::ReleaseComObject($reference)
                    }
                } catch { $failures.Add($_) }
            }
        }
        if ($failures.Count -gt 0) {
            if ($null -ne $directFailure) { $failures.Insert(0, $directFailure) }
            $details = @($failures | ForEach-Object { $_.ToString() + ' ' + $_.ScriptStackTrace }) -join '; '
            throw [InvalidOperationException]::new($details, $failures[0].Exception)
        }
        return $result
    }
}

function Export-TargetedEmbeddedChart {
    <# .SYNOPSIS
    Exports an Office.js-inaccessible chart through the same PID-validated Excel process.
    Restores the active sheet and visibility without saving the temporary render state.
    #>
    param($Entry, $Command)
    if ($Entry.pooled) {
        $parameters = @{
            chart_kind = 'embedded'
            sheet = $Command.sheet
            chart = $Command.chart
            chart_index = $Command.chart_index
        }
        $response = Invoke-ResidentPoolCommand $Entry 'export_chart' $Command.output $parameters
        return $response.result
    }
    Invoke-OwnedChartOperation $Entry {
        param($Book, $Charts)
        $active = $null
        $sheet = $null
        $objects = $null
        $object = $null
        $chart = $null
        $visibility = $null
        $exportError = $null
        try {
            $active = $Book.ActiveSheet
            $sheet = $Book.Worksheets.Item($Command.sheet)
            $visibility = $sheet.Visible
            $objects = $sheet.ChartObjects()
            if ($null -ne $Command.chart_index) {
                $index = [int]$Command.chart_index
                if ($index -lt 0 -or $index -ge $objects.Count) { throw 'Invalid chart collection index.' }
                $object = $objects.Item($index + 1)
                if ($object.Name -cne $Command.chart) { throw 'Chart collection order changed since enumeration.' }
            } else {
                $object = $objects.Item($Command.chart)
            }
            $geometry = @{
                top=$object.Top; left=$object.Left; width=$object.Width; height=$object.Height
                export_method='native-existing-process'
            }
            if ($object.Width -eq 0 -or $object.Height -eq 0) {
                return @{non_rendering=$true; reason='zero-area-chart'; geometry=$geometry}
            }
            $group = Get-TargetedChartGroup $object
            if ($null -ne $group) {
                $group.native_pid = $Entry.process.Id
                $group.native_started_ms = ([DateTimeOffset]$Entry.process.StartTime.ToUniversalTime()).ToUnixTimeMilliseconds()
                return @{group_capture=$group}
            }
            $chart = $object.Chart
            if ($null -eq $chart) { throw 'Embedded chart reference unavailable before activation.' }
            if ($visibility -ne -1) { $sheet.Visible = -1 }
            $sheet.Activate()
            # Export directly: chart selection or Refresh can raise a modal before export starts.
            for ($attempt = 0; $attempt -lt 10; $attempt++) {
                Start-Sleep -Milliseconds 200
                $exported = $chart.Export($Command.output, 'PNG', $false)
                if ($exported -and (Test-TargetedChartPng $Command.output)) {
                    return @{path=$Command.output; geometry=$geometry}
                }
            }
            throw 'Embedded chart export did not produce a complete PNG.'
        } catch {
            $exportError = $_
            throw
        } finally {
            try {
                if ($null -ne $active) { $active.Activate() }
                if ($null -ne $visibility) { $sheet.Visible = $visibility }
            } catch {
                if ($null -ne $exportError) {
                    throw [AggregateException]::new(
                        ('Embedded export failed: ' + $exportError.ToString() +
                         ' [export stack: ' + $exportError.ScriptStackTrace +
                         ']; active-sheet restoration failed: ' + $_.ToString()),
                        [Exception[]]@($exportError.Exception, $_.Exception))
                }
                throw
            } finally {
                foreach ($reference in @($chart, $object, $objects, $sheet, $active)) {
                    if ($null -ne $reference -and [Runtime.InteropServices.Marshal]::IsComObject($reference)) {
                        [void][Runtime.InteropServices.Marshal]::ReleaseComObject($reference)
                    }
                }
            }
        }
    }
}

Export-ModuleMember -Function Get-TargetedChartSheets, Export-TargetedChartSheet, Export-TargetedEmbeddedChart
