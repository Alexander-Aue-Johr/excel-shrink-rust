$ErrorActionPreference = 'Stop'

function Get-TargetedSha256 {
    param([string]$Path)
    $stream = [IO.File]::OpenRead($Path)
    $sha = [Security.Cryptography.SHA256]::Create()
    try { return [BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-', '').ToLowerInvariant() }
    finally { $sha.Dispose(); $stream.Dispose() }
}

function Get-TargetedCacheEnvironment {
    <# .SYNOPSIS
    Identifies Excel and the generation recipe without another Excel process.
    #>
    Import-Module (Join-Path $PSScriptRoot 'CaptureSetup.psm1') -DisableNameChecking
    $excel = Get-Item -LiteralPath (Find-ExcelExecutable)
    $recipe = @('check-performance-native-v1')
    $files = @(Get-ChildItem -LiteralPath $PSScriptRoot -File | Where-Object Extension -in @('.ps1', '.psm1', '.cs'))
    $files += @(Get-ChildItem -LiteralPath (Join-Path $PSScriptRoot 'web') -File -Recurse | Where-Object Extension -eq '.js')
    foreach ($file in ($files | Sort-Object FullName)) {
        $recipe += $file.FullName.Substring($PSScriptRoot.Length) + ':' + (Get-TargetedSha256 $file.FullName).ToUpperInvariant()
    }
    $sha = [Security.Cryptography.SHA256]::Create()
    try {
        $digest = $sha.ComputeHash([Text.Encoding]::UTF8.GetBytes(($recipe -join "`n")))
        $recipeHash = [BitConverter]::ToString($digest).Replace('-', '').ToLowerInvariant()
    } finally { $sha.Dispose() }
    return @{
        excel_sha256=(Get-TargetedSha256 $excel.FullName)
        excel_version=$excel.VersionInfo.FileVersion
        excel_path=$excel.FullName
        machine=$env:COMPUTERNAME
        user=$env:USERNAME
        culture=[Globalization.CultureInfo]::CurrentCulture.Name
        ui_culture=[Globalization.CultureInfo]::CurrentUICulture.Name
        os_version=[Environment]::OSVersion.VersionString
        generation_recipe=$recipeHash
        calculation='manual; explicit full rebuild only'
        window_mode='owned-private-desktop'
    }
}

function Get-TargetedWorkbookMeasurements {
    <# .SYNOPSIS
    Retains compact existing launcher observations, without an additional open.
    Peaks are observed through this sample, not a full-lifetime maximum.
    #>
    param([string]$Session, $ExistingMetrics = $null)
    $path = Join-Path $Session 'metrics.json'
    $deadline = [DateTime]::UtcNow.AddSeconds(5)
    $metrics = $ExistingMetrics
    while ($null -eq $metrics) {
        try {
            $metrics = [IO.File]::ReadAllText($path) | ConvertFrom-Json
            break
        } catch [IO.IOException] {
            if ([DateTime]::UtcNow -ge $deadline) { throw }
            Start-Sleep -Milliseconds 25
        }
    }
    if ($null -eq $metrics.clients.one) { throw 'Workbook measurements are unavailable.' }
    $client = $metrics.clients.one
    $sample = @{
        sampled_at=[DateTime]::UtcNow.ToString('o')
        machine=$env:COMPUTERNAME
        method='existing-resident-launcher-snapshot-v1'
        peak_scope='observed through sample; not a full-lifetime peak'
    }
    foreach ($name in @('pid','process_started_unix_ms','requested_at','opened_at','ready_at',
        'startup_seconds','startup_measurement_method','startup_sampled_unix_ms',
        'startup_memory_private_bytes','startup_memory_working_set_bytes',
        'working_set_bytes','private_bytes','peak_private_bytes','peak_working_set_bytes')) {
        $sample[$name] = $client.$name
    }
    if ($client.PSObject.Properties['webview_profile_policy']) {
        $sample.webview_profile_policy = $client.webview_profile_policy
    }
    if ($client.PSObject.Properties['legacy_shared_revision_headers_unlinked']) {
        $sample.legacy_shared_revision_headers_unlinked = [bool]$client.legacy_shared_revision_headers_unlinked
    }
    if ($client.PSObject.Properties['xll_error_hint_preparation']) {
        $sample.xll_error_hint_preparation = $client.xll_error_hint_preparation
    }
    if ($client.PSObject.Properties['unused_print_alias_preparation']) {
        $sample.unused_print_alias_preparation = $client.unused_print_alias_preparation
    }
    if ($client.PSObject.Properties['duplicate_sheet_id_preparation']) {
        $sample.duplicate_sheet_id_preparation = $client.duplicate_sheet_id_preparation
    }
    if ($client.PSObject.Properties['marked_final_preparation']) {
        $sample.marked_final_preparation = $client.marked_final_preparation
    }
    if ($client.PSObject.Properties['invalid_pivot_selection_preparation']) {
        $sample.invalid_pivot_selection_preparation = $client.invalid_pivot_selection_preparation
    }
    if ($client.PSObject.Properties['row_break_span_preparation']) {
        $sample.row_break_span_preparation = $client.row_break_span_preparation
    }
    if ($client.PSObject.Properties['startup_worksheet_selection']) {
        $sample.startup_worksheet_selection = $client.startup_worksheet_selection
    }
    return $sample
}

Export-ModuleMember -Function Get-TargetedCacheEnvironment, Get-TargetedWorkbookMeasurements
