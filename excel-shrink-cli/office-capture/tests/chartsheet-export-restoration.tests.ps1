$ErrorActionPreference = 'Stop'
$module = Import-Module (Join-Path $PSScriptRoot '../TargetedChartSheets.psm1') -Force -PassThru

& $module {
    # Native acquisition and ownership have separate tests. This fixture isolates
    # activation, export completeness and restoration without starting Excel.
    function Invoke-OwnedChartOperation {
        param($Entry, [scriptblock]$Operation)
        & $Operation $script:fixture.Book $script:fixture.Charts
    }
    function Test-TargetedChartPng {
        param([string]$Path)
        if ($Path -cne 'fixture.image') { throw 'Unexpected output path.' }
        return $script:fixture.Complete -and (
            -not $script:fixture.CompleteOnlyAfterActivation -or $script:fixture.ActiveChart)
    }
    function Start-Sleep { param([int]$Milliseconds) }

    function New-ExportFixture {
        param([int]$Visibility = -1)
        $script:fixture = @{
            Events = [Collections.Generic.List[string]]::new()
            ActiveChart = $false
            Complete = $true
            CompleteOnlyAfterActivation = $false
            RequiresActivation = $false
            ExportFails = $false
            RestoreFails = $false
            ActivateFails = $false
        }
        $previous = [pscustomobject]@{}
        $previous | Add-Member ScriptMethod Activate {
            $script:fixture.Events.Add('restore')
            if ($script:fixture.RestoreFails) { throw 'Fixture restoration failed.' }
            $script:fixture.ActiveChart = $false
        }
        $chart = [pscustomobject]@{
            Visible = $Visibility
            PageSetup = [pscustomobject]@{ ChartSize = 1 }
            ChartArea = [pscustomobject]@{ Width = 400; Height = 300 }
        }
        $chart | Add-Member ScriptMethod Activate {
            $script:fixture.Events.Add('activate')
            if ($script:fixture.ActivateFails) { throw 'Fixture activation failed.' }
            $script:fixture.ActiveChart = $true
        }
        $chart | Add-Member ScriptMethod Refresh { }
        $chart | Add-Member ScriptMethod Export {
            param($Path, $Filter, $Interactive)
            $script:fixture.Events.Add('export')
            if ($Path -cne 'fixture.image' -or $Filter -cne 'PNG' -or $Interactive -ne $false) {
                throw 'Export arguments changed.'
            }
            if ($script:fixture.RequiresActivation -and -not $script:fixture.ActiveChart) {
                throw [ArgumentException]::new('Fixture inactive chart argument.')
            }
            if ($script:fixture.ExportFails) { throw 'Fixture export failed.' }
            return $true
        }
        $charts = [pscustomobject]@{}
        $charts | Add-Member ScriptMethod Item { param($Name); return $script:fixture.Chart }
        $script:fixture.Chart = $chart
        $script:fixture.Book = [pscustomobject]@{ ActiveSheet = $previous }
        $script:fixture.Charts = $charts
    }

    function Run-Export {
        Export-TargetedChartSheet @{ pooled = $false } @{ chart = 'Chart'; output = 'fixture.image' }
    }
    function Expect-Failure {
        param([string[]]$Messages, [switch]$WithoutRestore)
        $observed = $null
        try { $null = Run-Export } catch { $observed = $_.Exception.ToString() }
        if ($null -eq $observed) { throw 'A failed export or restoration was reported as success.' }
        foreach ($message in $Messages) {
            if (-not $observed.Contains($message)) { throw "Failure context lost: $message" }
        }
        if ($WithoutRestore) {
            if ($script:fixture.Events.Contains('activate') -or $script:fixture.Events.Contains('restore')) {
                throw 'An unrelated export failure or hidden chart triggered activation.'
            }
        } elseif (-not $script:fixture.Events.Contains('restore')) { throw 'Restoration was not attempted.' }
    }

    New-ExportFixture
    $result = Run-Export
    if (($script:fixture.Events -join ',') -cne 'export' -or $script:fixture.ActiveChart) {
        throw 'A successful direct export triggered an unnecessary UI transition.'
    }
    if ($result.geometry.export_method -cne 'native-unactivated-chart-sheet-v1' -or
        $result.geometry.width -ne 400 -or $result.geometry.height -ne 300) { throw 'Native geometry or method missing.' }

    New-ExportFixture
    $script:fixture.RequiresActivation = $true
    $result = Run-Export
    if (($script:fixture.Events -join ',') -cne 'export,activate,export,restore' -or
        $script:fixture.ActiveChart -or
        $result.geometry.export_method -cne 'native-activated-chart-sheet-v2' -or
        $result.geometry.activation_reason -cne 'direct_export_invalid_argument') {
        throw 'The specific argument failure did not recover and restore the active sheet.'
    }

    New-ExportFixture
    $script:fixture.ExportFails = $true
    Expect-Failure @('Fixture export failed.') -WithoutRestore
    New-ExportFixture
    $script:fixture.RequiresActivation = $true
    $script:fixture.RestoreFails = $true
    Expect-Failure @('Fixture restoration failed.')
    New-ExportFixture
    $script:fixture.RequiresActivation = $true
    $script:fixture.ExportFails = $true
    $script:fixture.RestoreFails = $true
    Expect-Failure @('Fixture export failed.', 'Fixture restoration failed.')
    New-ExportFixture
    $script:fixture.RequiresActivation = $true
    $script:fixture.ActivateFails = $true
    Expect-Failure @('Fixture activation failed.')

    New-ExportFixture
    $script:fixture.Complete = $false
    Expect-Failure @('Chart-sheet export did not produce a complete PNG.')
    if (@($script:fixture.Events | Where-Object { $_ -eq 'export' }).Count -ne 20) { throw 'The two bounded PNG attempts changed.' }

    New-ExportFixture
    $script:fixture.CompleteOnlyAfterActivation = $true
    $result = Run-Export
    if (@($script:fixture.Events | Where-Object { $_ -eq 'export' }).Count -ne 11 -or
        $result.geometry.activation_reason -cne 'direct_export_incomplete_png') {
        throw 'Incomplete direct PNG did not receive bounded activation recovery.'
    }

    New-ExportFixture 0
    $result = Run-Export
    if (($script:fixture.Events -join ',') -cne 'export' -or
        $result.geometry.visibility -ne 0 -or
        $result.geometry.export_method -cne 'native-unactivated-chart-sheet-v1') {
        throw 'Hidden chart export acquired an activation or visibility change.'
    }
    New-ExportFixture 0
    $script:fixture.Complete = $false
    Expect-Failure @('Chart-sheet export did not produce a complete PNG.') -WithoutRestore
    if (@($script:fixture.Events | Where-Object { $_ -eq 'export' }).Count -ne 10) { throw 'Hidden PNG retry bound changed.' }
    'Direct-first chart export, specific recovery, restoration, combined failures and PNG bounds passed.'
}
