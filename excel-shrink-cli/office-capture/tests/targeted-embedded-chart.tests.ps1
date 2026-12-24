$ErrorActionPreference = 'Stop'
$module = Import-Module (Join-Path $PSScriptRoot '../TargetedChartSheets.psm1') -Force -PassThru
& $module {
    $script:validPng = [Convert]::FromBase64String('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC')
    function Invoke-OwnedChartOperation {
        param($Entry, [scriptblock]$Operation)
        & $Operation $script:book $script:chartSheets
    }
    $active = [pscustomobject]@{activations=0; fail=$false}
    $active | Add-Member ScriptMethod Activate {
        $this.activations++
        if ($this.fail) { throw 'Restoration failed' }
    }
    $chart = [pscustomobject]@{fail=$false; exports=0; activated=$false; corruptAlways=$false}
    $chart | Add-Member ScriptMethod Refresh { throw 'Direct export must not refresh the chart' }
    $chart | Add-Member ScriptMethod Export {
        param($Path, $Format, $Interactive)
        if ($this.activated) { throw 'Direct export must not activate the chart object' }
        $this.exports++
        if ($this.fail) { throw 'Export failed' }
        # A nonempty partial first export must be retried before acknowledging it.
        $bytes = if ($this.exports -eq 1 -or $this.corruptAlways) { [byte[]](1,2,3) } else { $script:validPng }
        [IO.File]::WriteAllBytes($Path, $bytes)
        return $true
    }
    $object = [pscustomobject]@{Name='Chart 3'; Top=12; Left=24; Width=100; Height=80; Chart=$chart}
    $object | Add-Member ScriptMethod Activate {
        $this.Chart.activated = $true
        throw 'Chart activation can raise a modal before export starts'
    }
    $objects = [pscustomobject]@{value=$object; Count=1; last=$null}
    $objects | Add-Member ScriptMethod Item { param($Name) $this.last=$Name; $this.value }
    $sheet = [pscustomobject]@{Visible=0; objects=$objects}
    $sheet | Add-Member ScriptMethod ChartObjects { $this.objects }
    $sheet | Add-Member ScriptMethod Activate { }
    $sheets = [pscustomobject]@{value=$sheet}
    $sheets | Add-Member ScriptMethod Item { param($Name) $this.value }
    $script:book = [pscustomobject]@{ActiveSheet=$active; Worksheets=$sheets}
    $output = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid().ToString('N')+'.png')
    $command = @{sheet='Sheet2'; chart='Chart 3'; output=$output}
    try {
        $result = Export-TargetedEmbeddedChart @{} $command
        if ($result.path -ne $output -or $result.geometry.export_method -ne 'native-existing-process') { throw 'Export evidence missing' }
        if ($chart.exports -ne 2) { throw 'Incomplete first export was not retried' }
        if ($sheet.Visible -ne 0 -or $active.activations -ne 1) { throw 'View was not restored after success' }
        $chart.fail = $true
        $failed = $false
        try { Export-TargetedEmbeddedChart @{} $command } catch { $failed = $true }
        if (-not $failed -or $sheet.Visible -ne 0 -or $active.activations -ne 2) { throw 'Failure was hidden or view was not restored' }
        $object.Height = 0
        $result = Export-TargetedEmbeddedChart @{} $command
        if (-not $result.non_rendering -or $chart.exports -ne 3) { throw 'Zero-area chart was exported' }
        $object.Height = 80
        $chart.fail = $false
        $command.chart_index = 0
        $null = Export-TargetedEmbeddedChart @{} $command
        if ($objects.last -isnot [int] -or $objects.last -ne 1) { throw 'Indexed fallback must use the one-based native object position.' }
        $command.chart = 'Renamed'
        $failed = $false
        try { Export-TargetedEmbeddedChart @{} $command } catch { $failed = $true }
        if (-not $failed) { throw 'A changed chart order must not export another object.' }
        $command.chart = 'Chart 3'
        $chart.corruptAlways = $true
        $before = $chart.exports
        $failed = $false
        try { Export-TargetedEmbeddedChart @{} $command } catch { $failed = $true }
        if (-not $failed -or $chart.exports - $before -ne 10 -or $sheet.Visible -ne 0) {
            throw 'Persistently incomplete exports must exhaust the bounded retry and restore visibility'
        }
        $chart.corruptAlways = $false
        $chart.fail = $true
        $active.fail = $true
        $details = ''
        try { Export-TargetedEmbeddedChart @{} $command }
        catch { $details = $_.Exception.Message }
        if ($details -notlike '*Export failed*' -or $details -notlike '*Restoration failed*') {
            throw 'A restoration failure must not hide the original export failure'
        }
        $active.fail = $false
        'Embedded chart export restores state on success/failure and preserves zero-area evidence.'
    } finally {
        if (Test-Path -LiteralPath $output) { Remove-Item -LiteralPath $output }
    }
    $window = [pscustomobject]@{WindowState=-4137; Width=800; Height=600; Left=10; Top=20; Zoom=75}
    $windows = [pscustomobject]@{value=$window}
    $windows | Add-Member ScriptMethod Item { param($Index) $this.value }
    $standalone = [pscustomobject]@{Visible=0; SizeWithWindow=$false;
        PageSetup=[pscustomobject]@{ChartSize=2}; ChartArea=[pscustomobject]@{Width=724.5; Height=442.5}}
    $standalone | Add-Member ScriptMethod Activate { }
    $standalone | Add-Member ScriptMethod Refresh { }
    $standalone | Add-Member ScriptMethod Export {
        param($Path, $Format, $Interactive)
        if (-not $this.SizeWithWindow -or $script:book.Windows.value.Width -ne 1000 -or
            $script:book.Windows.value.Height -ne 750) { throw 'Chart did not adopt the export viewport' }
        [IO.File]::WriteAllBytes($Path, $script:validPng)
        return $true
    }
    $script:chartSheets = [pscustomobject]@{value=$standalone}
    $script:chartSheets | Add-Member ScriptMethod Item { param($Name) $this.value }
    $script:book | Add-Member NoteProperty Windows $windows
    try {
        $null = Export-TargetedChartSheet @{} @{chart='fatigue plot'; output=$output}
        if ($standalone.SizeWithWindow -or $standalone.Visible -ne 0 -or
            $window.Width -ne 800 -or $window.Height -ne 600 -or $window.Zoom -ne 75 -or
            $window.WindowState -ne -4137 -or $standalone.PageSetup.ChartSize -ne 2) {
            throw 'Chart export did not restore the previous view'
        }
        'Chart sheet adopts the export viewport and restores its previous view.'
    } finally {
        if (Test-Path -LiteralPath $output) { Remove-Item -LiteralPath $output }
    }

}
