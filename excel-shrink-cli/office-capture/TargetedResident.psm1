Import-Module (Join-Path $PSScriptRoot 'CaptureTaskpanePackage.psm1') -Force -DisableNameChecking
# Transport to the existing native launcher and Office.js command protocol.
$ErrorActionPreference = 'Stop'
$sessions = @{}
$script:responseWatcher = $null
$utf8 = [Text.UTF8Encoding]::new($false)
Import-Module (Join-Path $PSScriptRoot 'TargetedSessionIdentity.psm1') -Force
Import-Module (Join-Path $PSScriptRoot 'WorkbookPool.psm1') -Force
Import-Module (Join-Path $PSScriptRoot 'TargetedChartWarnings.psm1') -Force
Import-Module (Join-Path $PSScriptRoot 'TargetedChartWarningMonitor.psm1') -Force
Import-Module (Join-Path $PSScriptRoot 'TargetedDialogText.psm1') -Force
Import-Module (Join-Path $PSScriptRoot 'TargetedSingleOkNotice.psm1') -Force
Import-Module (Join-Path $PSScriptRoot 'OpeningDialogKinds.psm1') -Force
Import-Module (Join-Path $PSScriptRoot 'TargetedChartSheets.psm1') -Force -DisableNameChecking
Import-Module (Join-Path $PSScriptRoot 'WindowsLongPaths.psm1') -Force
Import-Module (Join-Path $PSScriptRoot 'TargetedPerformanceCache.psm1') -DisableNameChecking

function Write-TargetedJson {
    param([string]$Path, $Value)
    $nativePath = ConvertTo-WindowsLongPath $Path
    $null = [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($nativePath))
    $pending = ConvertTo-WindowsLongPath ($Path + '.pending')
    [IO.File]::WriteAllText($pending, ($Value | ConvertTo-Json -Depth 12 -Compress), $utf8)
    Move-Item -LiteralPath $pending -Destination $nativePath -Force
}

function Read-TargetedJson {
    param([string]$Path)
    $nativePath = ConvertTo-WindowsLongPath $Path
    if ([IO.File]::Exists($nativePath)) {
        try { return [IO.File]::ReadAllText($nativePath) | ConvertFrom-Json }
        catch [IO.IOException] { return $null } # Publisher may briefly hold or replace the snapshot.
    }
    return $null
}

function Enter-TargetedStartupSlot {
    # Cold Excel/WebView startup has a larger transient footprint than steady
    # operation. Named mutexes release automatically if an owned worker dies.
    param([int]$TimeoutSeconds)
    if ($env:EXCEL_SHRINK_PREPARATION_START_SLOTS -ne '2') { return $null }
    $gates = @(
        [Threading.Mutex]::new($false, 'Local\ExcelShrink-Preparation-Startup-1'),
        [Threading.Mutex]::new($false, 'Local\ExcelShrink-Preparation-Startup-2')
    )
    $selected = [Threading.WaitHandle]::WaitTimeout
    try {
        try { $selected = [Threading.WaitHandle]::WaitAny([Threading.WaitHandle[]]$gates, $TimeoutSeconds * 1000) }
        catch [Threading.AbandonedMutexException] { $selected = $_.Exception.MutexIndex }
        if ($selected -eq [Threading.WaitHandle]::WaitTimeout) { throw 'Excel startup slot timed out.' }
        return $gates[$selected]
    } finally {
        for ($index = 0; $index -lt $gates.Count; $index++) {
            if ($index -ne $selected) { $gates[$index].Dispose() }
        }
    }
}

function Start-TargetedWorkbook {
    <# .SYNOPSIS
    Starts one native Excel/add-in client; all measurements use this same workbook.
    #>
    param($Command, $Owned)
    if ($sessions.ContainsKey($Command.lane)) { throw 'Targeted lane is already open.' }
    if (-not $env:EXCEL_SHRINK_EXPECTED_DESKTOP -or $env:EXCEL_SHRINK_EXPECTED_DESKTOP -eq 'Default') {
        throw 'Targeted comparisons require their private-desktop launcher.'
    }
    $root = Join-Path ([IO.Path]::GetDirectoryName($Command.path)) ('resident-' + $Command.lane)
    if ($Command.PSObject.Properties['resident_root'] -and $Command.resident_root) {
        $root = [IO.Path]::GetFullPath([string]$Command.resident_root)
        $parent = [IO.Path]::GetFullPath([IO.Path]::GetDirectoryName([string]$Command.path))
        if ([IO.Path]::GetDirectoryName($root) -ne $parent -or [IO.Directory]::Exists($root)) {
            throw 'Resident session directory must be a new sibling of the working workbook.'
        }
    } elseif ([IO.Directory]::Exists($root)) {
        $root += '-' + [Guid]::NewGuid().ToString('N')
    }
    $session = Join-Path $root 'session'
    $control = Join-Path $root 'control'
    Write-TargetedJson (Join-Path $control 'control.json') @{paused=$false; hide_excel=$false}
    Write-TargetedJson (Join-Path $session 'capacity.json') @{reserved_clients=1}
    Write-TargetedJson (Join-Path $session 'clients/one.json') @{
        client_id='one'; source_path=$Command.path; workbook='one.xlsx'; sheets=$Command.sheets
    }
    # Keep the existing desktop and profile ownership. In manual-handoff mode,
    # omitting -Visible lets the resident minimize its own Excel after add-in readiness.
    $minimizeAfterReady = $env:EXCEL_SHRINK_TARGETED_MINIMIZE_EXCEL -eq '1'
    if ($minimizeAfterReady -and $env:EXCEL_SHRINK_MANUAL_PRIVACY_HANDOFF -ne '1') {
        throw 'Minimized targeted Excel requires manual-handoff mode.'
    }
    $arguments = '-NoProfile -ExecutionPolicy Bypass -File "{0}" -SessionPath "{1}" -HostExecutable "{2}" -StartupTimeoutSeconds {3} -CaptureTimeoutSeconds {3}' -f `
        (Join-Path $PSScriptRoot 'resident.ps1'), $session, $Command.host_executable, $Command.timeout_seconds
    if (-not $minimizeAfterReady) { $arguments += ' -Visible' }
    # A manual recheck must not inherit a paused corpus or its visibility settings.
    $environment = @{
        EXCEL_SHRINK_CONTROL_ROOM_DIR=$control
        EXCEL_SHRINK_CONTROL_ROOM_GROUP_ID=('targeted-' + $Command.lane)
        EXCEL_SHRINK_CONTROL_ROOM_ATTEMPT_ID=[Guid]::NewGuid().ToString('N')
        EXCEL_SHRINK_CONTROL_ROOM_OWNER_PID=[string]$PID
        # This launcher already owns a private desktop. An inherited hide flag
        # would create a second desktop, outside the native adapter's scope.
        EXCEL_SHRINK_HIDE_EXCEL='0'
        EXCEL_SHRINK_CAPTURE_MANUAL_CALCULATION=$(if ($Command.manual_calculation -eq $true) { '1' } else { '0' })
        EXCEL_SHRINK_RESIDENT_PROFILE_ROOT=$(
            if ($Command.PSObject.Properties['profile_root']) { [string]$Command.profile_root }
        )
    }
    $startupSlot = Enter-TargetedStartupSlot $Command.timeout_seconds
    $previous = @{}
    try {
        foreach ($key in $environment.Keys) {
            $previous[$key] = [Environment]::GetEnvironmentVariable($key, 'Process')
            [Environment]::SetEnvironmentVariable($key, $environment[$key], 'Process')
        }
        $launcher = Start-Process powershell.exe -ArgumentList $arguments -WindowStyle Hidden -PassThru `
            -RedirectStandardOutput (Join-Path $root 'stdout.log') -RedirectStandardError (Join-Path $root 'stderr.log')
    } catch {
        if ($null -ne $startupSlot) { $startupSlot.ReleaseMutex(); $startupSlot.Dispose() }
        throw
    } finally {
        foreach ($key in $previous.Keys) { [Environment]::SetEnvironmentVariable($key, $previous[$key], 'Process') }
    }
    $Owned.Add($launcher)
    $entry = @{launcher=$launcher; session=$session; path=$Command.path; process=$null; sequence=0; startup_slot=$startupSlot; external_link_parts=[int]$Command.external_link_parts; pooled=[bool]$env:EXCEL_SHRINK_WORKBOOK_POOL_CONNECTION}
    $sessions[$Command.lane] = $entry
    return $entry
}


function Test-TargetedWorkbookBlocker {
    <# .SYNOPSIS Reject a proven blocking prompt before the capture-idle watchdog expires.
    Inspects the owned Excel PID. Acknowledgements are limited to closed informational families.
    #>
    param($Entry, [string]$Phase = 'opening')
    if ($null -eq $Entry.process) { return }
    $Entry.process.Refresh()
    if ($Entry.process.HasExited) { throw "Owned Excel exited during $Phase before completing its request." }
    if (-not ('TargetedOpeningDialogs' -as [type])) {
        Add-Type -Path (Join-Path $PSScriptRoot 'TargetedOpeningDialogs.cs')
    }
    foreach ($dialog in [TargetedOpeningDialogs]::Inspect($Entry.process.Id, (Get-TargetedSessionDesktop $Entry))) {
        if ($dialog.HasProgressBar) { continue }
        if ([TargetedOpeningDialogs]::DeclineSafeModeOffer($Entry.process, (Get-TargetedSessionDesktop $Entry), $dialog)) {
            Write-TargetedJson (Join-Path $Entry.session 'declined-safe-mode-offer.json') @{
                kind='safe_mode_offer_after_crash';action='decline_safe_mode_offer';requested_mode='normal'
                names=$dialog.Names;pid=$Entry.process.Id;handle=$dialog.Handle
                process_started_unix_ms=([DateTimeOffset]$Entry.process.StartTime.ToUniversalTime()).ToUnixTimeMilliseconds()
                observed_at=[DateTime]::UtcNow.ToString('o')
            }
            continue
        }
        $warning = Confirm-TargetedLogChartWarning $dialog $Entry.process.Id
        if ($null -ne $warning) {
            Write-TargetedJson (Join-Path $Entry.session 'acknowledged-chart-warning.json') $warning
            continue
        }
        $names = @($dialog.Names)
        $kind = Get-TargetedOpeningDialogKind $names $dialog.HasPasswordInput
        if (-not $kind) {
            $names += @(Read-TargetedEmbeddedDialog $Entry $dialog)
            $kind = Get-TargetedOpeningDialogKind $names $dialog.HasPasswordInput
        }
        if ($kind -eq 'external_range_layout_notice' -and $Phase -eq 'opening') {
            $notice = Confirm-TargetedSingleOkNotice $Entry $dialog 'external_range_layout_notice'
            if ($null -ne $notice) {
                Write-TargetedJson (Join-Path $Entry.session 'acknowledged-external-range-notice.json') $notice
                continue
            }
        }
        if ($kind -eq 'formula_reference_notice' -and $Phase -eq 'recalculate' -and
            -not $Entry.formula_reference_notice_acknowledged) {
            $notice = Confirm-TargetedSingleOkNotice $Entry $dialog 'formula_reference_notice'
            if ($null -ne $notice) {
                # This acknowledges a notification, not a repair or link update.
                # A repeated warning remains a blocker; never loop over dialogs.
                $Entry.formula_reference_notice_acknowledged = $true
                Write-TargetedJson (Join-Path $Entry.session 'acknowledged-formula-reference-notice.json') $notice
                continue
            }
        }
        if (-not $kind -and $dialog.IsModal -and $dialog.DecisionButtons -ge 2) {
            $kind = 'modal_confirmation_required'
        }
        if (-not $kind) {
            Write-TargetedJson (Join-Path $Entry.session 'unclassified-dialog.json') @{
                phase=$Phase; pid=$Entry.process.Id; class_name=$dialog.ClassName; names=$names
                modal=$dialog.IsModal; decision_buttons=$dialog.DecisionButtons; observed_at=[DateTime]::UtcNow.ToString('o')
            }
            continue
        }
        $evidence = Join-Path $Entry.session 'blocking-dialog.json'
        Write-TargetedJson $evidence @{
            kind=$kind; phase=$Phase; pid=$Entry.process.Id
            process_started_unix_ms=([DateTimeOffset]$Entry.process.StartTime.ToUniversalTime()).ToUnixTimeMilliseconds()
            class_name=$dialog.ClassName; handle=$dialog.Handle; names=$names
            modal=$dialog.IsModal; action='skip_without_accepting_prompt'; observed_at=[DateTime]::UtcNow.ToString('o')
        }
        # Stop the exact owned Excel handle, then let the resident restore its
        # temporary add-in registration. The owned job bounds a stuck cleanup.
        Write-TargetedJson (Join-Path $Entry.session 'finish.json') @{complete=$true;reason=$kind}
        $excelClosed = [CaptureProcesses]::Stop($Entry.process)
        $closed = $Entry.launcher.WaitForExit(3000)
        if (-not $closed) { $closed = [CaptureProcesses]::Stop($Entry.launcher) }
        throw "Targeted Excel blocked [$kind] during ${Phase}; no prompt was accepted (Excel exit confirmed: $excelClosed; resident exit confirmed: $closed). Inspect $evidence"
    }
}
function Wait-TargetedWorkbook {
    <# .SYNOPSIS
    Confirms readiness after the native launcher has already started.
    #>
    param($Command, $entry)
    $launcher = $entry.launcher
    $session = $entry.session
    $dialogCheck = [Diagnostics.Stopwatch]::StartNew()
    try {
        while (-not $launcher.HasExited) {
            # Inspect every concurrently opening lane, not only the first waiter.
            $metrics = $null
            foreach ($lane in @($sessions.Keys)) {
                $candidate = $sessions[$lane]
                $sample = Read-TargetedJson (Join-Path $candidate.session 'metrics.json')
                if ($null -ne $sample -and $sample.status -eq 'failed' -and $sample.error) {
                    throw "Targeted resident failed during opening for lane ${lane}: $($sample.error). Inspect $(Join-Path $candidate.session 'metrics.json')"
                }
                if ($null -ne $sample -and $sample.clients.one.pid -and $null -eq $candidate.process) {
                    $candidate.process = [Diagnostics.Process]::GetProcessById($sample.clients.one.pid)
                    $started = ([DateTimeOffset]$candidate.process.StartTime.ToUniversalTime()).ToUnixTimeMilliseconds()
                    if ([Math]::Abs($started - $sample.clients.one.process_started_unix_ms) -gt 2) { throw 'Excel PID identity changed.' }
                    $candidate.desktop_name = [string]$sample.clients.one.desktop_name
                    [Console]::WriteLine((@{event='process_started'; lane=$lane; pid=$candidate.process.Id; started_at=$started} | ConvertTo-Json -Compress))
                }
                if ($lane -eq $Command.lane) { $metrics = $sample }
            }
            if ($dialogCheck.Elapsed.TotalSeconds -ge 1) {
                foreach ($candidate in $sessions.Values) { Test-TargetedWorkbookBlocker $candidate }
                $dialogCheck.Restart()
            }
            if ($null -ne $metrics -and $metrics.primary_clients_ready) {
                $configuration = Read-TargetedJson (Join-Path $session 'launcher.json')
                $entry.staged = Join-Path $configuration.stage 'one.xlsx'
                return @{pid=$entry.process.Id; measurements=(Get-TargetedWorkbookMeasurements -Session $session -ExistingMetrics $metrics)}
            }
            Start-Sleep -Milliseconds 100
        }
        $stderr = Join-Path ([IO.Path]::GetDirectoryName($session)) 'stderr.log'
        $details = (Get-Content -LiteralPath $stderr -Tail 12 -ErrorAction SilentlyContinue) -join "`n"
        $finalMetrics = Read-TargetedJson (Join-Path $session 'metrics.json')
        if ($null -ne $finalMetrics -and $finalMetrics.error) {
            $details = "$($finalMetrics.error). Inspect $(Join-Path $session 'metrics.json'). $details"
        }
        throw "Targeted resident exited during opening; inspect $stderr. $details"
    } finally {
        if ($null -ne $entry.startup_slot) {
            $entry.startup_slot.ReleaseMutex()
            $entry.startup_slot.Dispose()
            $entry.startup_slot = $null
        }
    }
}

function Open-TargetedWorkbook {
    <# .SYNOPSIS
    Opens one dependent copy using the shared launch/readiness protocol.
    #>
    param($Command, $Owned)
    $entry = Start-TargetedWorkbook $Command $Owned
    return Wait-TargetedWorkbook $Command $entry
}

function Open-TargetedWorkbooks {
    <# .SYNOPSIS
    Starts independent copies before waiting for any add-in to become ready.
    #>
    param($Command, $Owned)
    $lanes = New-Object 'Collections.Generic.HashSet[string]'
    foreach ($item in $Command.jobs) {
        if (-not $lanes.Add([string]$item.lane) -or $sessions.ContainsKey($item.lane)) {
            throw 'Opening requires distinct, unopened lanes.'
        }
    }
    $pending = @()
    foreach ($item in $Command.jobs) {
        $pending += @{command=$item; entry=(Start-TargetedWorkbook $item $Owned)}
    }
    $results = @()
    foreach ($item in $pending) {
        $results += Wait-TargetedWorkbook $item.command $item.entry
    }
    return @{results=$results}
}

function Start-TargetedJob {
    <# .SYNOPSIS
    Publishes one command without waiting for its client, retaining its response identity.
    #>
    param($Command, [int]$Index)
    $entry = $sessions[$Command.lane]
    if ($null -eq $entry) { throw 'Targeted workbook is not open.' }
    if ($Command.kind -eq 'recalculate') {
        $Command | Add-Member -NotePropertyName external_link_parts -NotePropertyValue $entry.external_link_parts -Force
    }
    $entry.sequence++
    $id = 'targeted-' + $entry.sequence
    Write-TargetedJson (Join-Path $entry.session "commands/one/$id.json") @{
        id=$id; kind='diagnosis'; operation='targeted'; request=$Command
    }
    return @{command=$Command; entry=$entry; index=$Index; timer=[Diagnostics.Stopwatch]::StartNew(); response=(Join-Path $entry.session "responses/one/$id.json")}
}

function Get-TargetedLegacyNotes {
    <# .SYNOPSIS Read bounded legacy-note observations from this exact owned workbook. #>
    param($Entry, [string]$SheetName)
    $maximumNotes = 512
    $scope = $null
    $excel = $null; $book = $null; $sheets = $null; $sheet = $null
    $comments = $null; $shapes = $null
    try {
        $scope = [CaptureErrorChecking]::TryDisable($Entry.process, (Get-TargetedSessionDesktop $Entry))
        if ($null -eq $scope) { throw 'Owned Excel is inaccessible for note observation.' }
        $excel = $scope.GetOwnedApplication()
        $book = $excel.ActiveWorkbook
        if ($book.FullName -ne $Entry.staged) { throw 'Unexpected workbook for note observation.' }
        $sheets = $book.Worksheets
        $sheet = $sheets.Item($SheetName)
        $comments = $sheet.Comments
        $shapes = $sheet.Shapes
        $count = [int]$comments.Count
        if ($count -gt $maximumNotes) {
            return @{complete=$false; reason='legacy_note_inventory_limit'; note_count=$count; maximum_notes=$maximumNotes}
        }
        $notes = @()
        for ($index = 1; $index -le $count; $index++) {
            $note = $null; $shape = $null; $cell = $null
            try {
                $note = $comments.Item($index)
                $shape = $note.Shape
                $cell = $note.Parent
                $notes += @{
                    row=[int]$cell.Row; column=[int]$cell.Column
                    visible=[bool]$note.Visible
                    shape_id=[int]$shape.ID; shape_kind=[int]$shape.Type
                    shape_visible=[int]$shape.Visible
                    geometry=@{top=[double]$shape.Top; left=[double]$shape.Left; width=[double]$shape.Width; height=[double]$shape.Height}
                    anchor_geometry=@{top=[double]$cell.Top; left=[double]$cell.Left; width=[double]$cell.Width; height=[double]$cell.Height}
                }
            } finally {
                foreach ($reference in @($cell,$shape,$note)) {
                    if ($null -ne $reference) { [void][Runtime.InteropServices.Marshal]::ReleaseComObject($reference) }
                }
            }
        }
        return @{
            complete=$true; source='native_com'; sheet=$SheetName
            display_comment_indicator=[int]$excel.DisplayCommentIndicator
            note_count=$count; shape_count=[int]$shapes.Count; notes=$notes
            owned_excel_pid=$Entry.process.Id
            owned_excel_started_unix_ms=([DateTimeOffset]$Entry.process.StartTime.ToUniversalTime()).ToUnixTimeMilliseconds()
        }
    } catch {
        return @{complete=$false; reason='legacy_note_observation_failed'; error=$_.Exception.Message}
    } finally {
        foreach ($reference in @($shapes,$comments,$sheet,$sheets,$book,$excel)) {
            if ($null -ne $reference) { [void][Runtime.InteropServices.Marshal]::ReleaseComObject($reference) }
        }
        if ($null -ne $scope) { $scope.Dispose() }
    }
}

function Resolve-TargetedResponse {
    <# .SYNOPSIS
    Validates a completed response and adopts only the image owned by this session.
    #>
    param($Job, $Response)
    $command = $Job.command
    $entry = $Job.entry
    if ($Response.diagnostic_error.code -eq 'ItemNotFound' -and $command.kind -eq 'capture_chart' -and $command.chart_kind -eq 'embedded') {
        $native = Export-TargetedEmbeddedChart $entry $command
        if ($native.group_capture) {
            $groupCommand = [pscustomobject]@{
                kind='capture_chart'; lane=$command.lane; sheet=$command.sheet
                chart=$command.chart; output=$command.output; group_capture=$native.group_capture
            }
            return @(Invoke-TargetedJobs @($groupCommand))[0]
        }
        return $native
    }
    if ($Response.ok -ne $true -or $Response.diagnostic_error) {
        if ($command.kind -in @('capture', 'capture_many') -and
            $Response.diagnostic_error.code -eq 'DIAGNOSIS_FAILED' -and
            [string]$Response.diagnostic_error.message -match 'HTTP 400 .*INVALID_CAPTURE_PNG:') {
            $failure = New-Object InvalidOperationException ($Response | ConvertTo-Json -Depth 6 -Compress)
            $failure.Data['CapturePngInvalid'] = $true
            throw $failure
        }
        throw ($Response | ConvertTo-Json -Depth 6 -Compress)
    }
    if ($command.kind -eq 'charts') {
        $Response.charts = @($Response.charts) + @(Get-TargetedChartSheets $entry)
    }
    if ($command.kind -eq 'reference_objects' -and $command.legacy_notes -eq $true) {
        $observation = Get-TargetedLegacyNotes $entry $command.sheet
        $Response | Add-Member -NotePropertyName legacy_notes -NotePropertyValue $observation -Force
    }
    if ($command.kind -eq 'reference_objects' -and $command.legacy_controls -eq $true) {
        Import-Module (Join-Path $PSScriptRoot 'TargetedControlInventory.psm1') -Force -DisableNameChecking
        $observation = Get-TargetedControlInventory $entry $command.sheet (Get-TargetedSessionDesktop $entry)
        $Response | Add-Member -NotePropertyName legacy_controls -NotePropertyValue $observation -Force
    }
    if ($command.kind -in @('save','recalculate')) {
        Copy-Item -LiteralPath $entry.staged -Destination $entry.path -Force
        Remove-TargetedTaskpane $entry
    }
    if ($command.kind -in @('capture','capture_chart')) {
        return Resolve-TargetedImage $entry $Response $command.output
    }
    if ($command.kind -eq 'capture_many') {
        $images = @($Response.images)
        $requests = @($command.ranges)
        if ($images.Count -ne $requests.Count) { throw 'Incomplete capture image coverage.' }
        $results = @()
        for ($index = 0; $index -lt $requests.Count; $index++) {
            if ($images[$index].range -ne $requests[$index].range) { throw 'Capture range identity changed.' }
            $image = Resolve-TargetedImage $entry $images[$index] $requests[$index].output
            $image.range = $requests[$index].range
            $results += $image
        }
        return @{images=$results}
    }
    return $Response
}

function Resolve-TargetedImage {
    <# .SYNOPSIS Adopt only binary image receipts owned by this exact resident session. #>
    param($Entry, $Response, [string]$Output)
    if ($Response.non_rendering -eq $true) {
        return @{non_rendering=$true; reason=$Response.reason; geometry=$Response.geometry}
    }
    $image = [IO.Path]::GetFullPath([string]$Response.image_path)
    $ownedImages = [IO.Path]::GetFullPath((Join-Path $Entry.session 'diagnosis-images/one'))
    if (-not $image.StartsWith($ownedImages + '\', [StringComparison]::OrdinalIgnoreCase)) {
        throw 'Image receipt is outside this resident session.'
    }
    Move-Item -LiteralPath (ConvertTo-WindowsLongPath $image) `
        -Destination (ConvertTo-WindowsLongPath $Output) -ErrorAction Stop
    return @{path=$Output; geometry=$Response.geometry}
}

function Invoke-TargetedJobs {
    <# .SYNOPSIS
    Dispatches distinct lanes together and collects responses in request order.
    File notifications wake the waiter; bounded rescans also cover missed notifications.
    #>
    param([object[]]$Commands)
    if ($Commands.Count -lt 1 -or $Commands.Count -gt 6) { throw 'Invalid targeted batch size.' }
    $lanes = New-Object 'Collections.Generic.HashSet[string]'
    foreach ($command in $Commands) {
        if (-not $lanes.Add([string]$command.lane)) { throw 'A batch may contain only one job per Excel lane.' }
        if (-not $sessions.ContainsKey($command.lane)) { throw 'Targeted workbook is not open.' }
    }
    $root = [IO.Path]::GetDirectoryName($sessions[$Commands[0].lane].path)
    if ($null -eq $script:responseWatcher) {
        $script:responseWatcher = New-Object IO.FileSystemWatcher $root, 'targeted-*.json'
        $script:responseWatcher.IncludeSubdirectories = $true
        $script:responseWatcher.EnableRaisingEvents = $true
    } elseif ($script:responseWatcher.Path -ne $root) {
        throw 'A batch cannot span different comparison directories.'
    }
    $pending = New-Object 'Collections.Generic.List[object]'
    $results = New-Object object[] $Commands.Count
    for ($index = 0; $index -lt $Commands.Count; $index++) {
        $pending.Add((Start-TargetedJob $Commands[$index] $index))
    }
    $dialogCheck = [Diagnostics.Stopwatch]::StartNew()
    $invalidImageFailure = $null
    while ($pending.Count -gt 0) {
        for ($index = $pending.Count - 1; $index -ge 0; $index--) {
            $job = $pending[$index]
            if ($job.entry.launcher.HasExited) {
                $message = 'Targeted resident exited without a response.'
                try {
                    $metrics = Read-TargetedJson (Join-Path $job.entry.session 'metrics.json')
                    if ($null -ne $metrics -and $metrics.error) {
                        $message += ' ' + [string]$metrics.error
                    }
                } catch {
                    $message += ' Resident diagnostic could not be read.'
                }
                throw $message
            }
            $response = Read-TargetedJson $job.response
            if ($null -eq $response) { continue }
            try {
                $resolved = [pscustomobject](Resolve-TargetedResponse $job $response)
            } catch {
                if ($_.Exception.Data['CapturePngInvalid'] -ne $true) { throw }
                # Settle every dispatched lane before allowing a smaller partition.
                # Successful sibling images keep their immutable receipts.
                $invalidImageFailure = $_.Exception
                $pending.RemoveAt($index)
                continue
            }
            $timing = @{elapsed_ms=[long]$job.timer.ElapsedMilliseconds; client=$response.timings_ms}
            $resolved | Add-Member -NotePropertyName operation_timing -NotePropertyValue $timing -Force
            $results[$job.index] = $resolved
            $pending.RemoveAt($index)
        }
        if ($pending.Count -gt 0 -and $dialogCheck.Elapsed.TotalSeconds -ge 1) {
            foreach ($job in $pending) { Test-TargetedWorkbookBlocker $job.entry ([string]$job.command.kind) }
            $dialogCheck.Restart()
        }
        if ($pending.Count -gt 0) {
            $null = $script:responseWatcher.WaitForChanged([IO.WatcherChangeTypes]::All, 100)
        }
    }
    if ($null -ne $invalidImageFailure) { throw $invalidImageFailure }
    return $results
}

function Invoke-TargetedJob {
    <# .SYNOPSIS
    Uses the same response protocol for single commands and native chart-sheet exports.
    #>
    param($Command)
    $entry = $sessions[$Command.lane]
    if ($null -eq $entry) { throw 'Targeted workbook is not open.' }
    if ($Command.kind -eq 'measurements') {
        return Get-TargetedWorkbookMeasurements -Session $entry.session
    }
    if ($Command.kind -eq 'capture_chart' -and $Command.chart_kind -eq 'chart_sheet') {
        return Export-TargetedChartSheet $entry $Command
    }
    $results = @(Invoke-TargetedJobs @($Command))
    return $results[0]
}

function Invoke-TargetedCaptureBatch {
    <# .SYNOPSIS
    Dispatches geometry reads and cell captures together; mutations remain explicit ordered phases.
    #>
    param($Command)
    foreach ($job in $Command.jobs) {
        if ($job.kind -notin @('capture','capture_many','measure','measure_batch')) { throw 'A capture batch may not mutate workbooks.' }
    }
    return @{images=@(Invoke-TargetedJobs $Command.jobs)}
}

function Remove-TargetedTaskpane {
    param($Entry)
    $manifestPath = Join-Path ([IO.Path]::GetDirectoryName($Entry.staged)) 'one-manifest.xml'
    [xml]$manifest = [IO.File]::ReadAllText($manifestPath)
    $expected = $manifest.SelectSingleNode("/*[local-name()='OfficeApp']/*[local-name()='Id']").InnerText
    Remove-OwnedCaptureTaskpane $Entry.path $Entry.staged $expected
}

function Optimize-TargetedWorkbook {
    <# .SYNOPSIS
    Uses native UI only for Check Performance, borrowing the exact resident-owned Excel.
    #>
    param($Command)
    $entry = $sessions[$Command.lane]
    $scope = [CaptureErrorChecking]::TryDisable($entry.process, (Get-TargetedSessionDesktop $entry))
    if ($null -eq $scope) { throw 'Owned Excel has no accessible workbook window.' }
    $excel = $null
    $book = $null
    try {
        $excel = $scope.GetOwnedApplication()
        $book = $excel.ActiveWorkbook
        if ($book.FullName -ne $entry.staged) { throw 'Unexpected native Check Performance workbook.' }
        return Invoke-WorkbookPerformanceOptimization @{excel=$excel; workbook=$book; process=$entry.process;
            trace_path=(Join-Path $entry.session 'check-performance.trace.log')} $Command.timeout_seconds
    } finally {
        foreach ($reference in @($book, $excel)) {
            if ($null -ne $reference -and [Runtime.InteropServices.Marshal]::IsComObject($reference)) {
                [void][Runtime.InteropServices.Marshal]::ReleaseComObject($reference)
            }
        }
        $scope.Dispose()
    }
}

function Get-TargetedOperationSample {
    param($Command)
    if ($Command.kind -eq 'open_batch') {
        return @($Command.jobs | ForEach-Object { Get-TargetedOperationSample $_ })
    }
    if (-not $Command.lane) { return @{state='host_operation'; kind=$Command.kind} }
    $entry = $sessions[$Command.lane]
    if ($null -eq $entry -or $null -eq $entry.process) { return @{state='not_started'; lane=$Command.lane} }
    try {
        $process = $entry.process
        $process.Refresh()
        $metrics = Read-TargetedJson (Join-Path $entry.session 'metrics.json')
        return @{
            state='observed'; sampled_utc=[DateTime]::UtcNow.ToString('o'); lane=$Command.lane
            workbook_path=$entry.path
            pid=$process.Id; process_started_utc=$process.StartTime.ToUniversalTime().ToString('o')
            private_bytes=$process.PrivateMemorySize64; working_set_bytes=$process.WorkingSet64
            peak_working_set_bytes=$process.PeakWorkingSet64; virtual_bytes=$process.VirtualMemorySize64
            observed_peak_private_bytes=$metrics.clients.one.peak_private_bytes
            peak_scope='resident observations through this sample'
            paged_bytes=$process.PagedMemorySize64; peak_paged_bytes=$process.PeakPagedMemorySize64
            paged_system_bytes=$process.PagedSystemMemorySize64; nonpaged_system_bytes=$process.NonpagedSystemMemorySize64
            cpu_seconds=$process.TotalProcessorTime.TotalSeconds; handles=$process.HandleCount
            heap_bytes=$null; heap_measurement='unavailable from process counters'
            owned_process_resources=$metrics.owned_process_resources
            job_private_bytes=$metrics.current_job_bytes; job_peak_private_bytes=$metrics.peak_job_bytes
            job_private_working_set_bytes=$metrics.current_job_private_working_set_bytes
        }
    } catch { return @{state='unavailable'; lane=$Command.lane; error=$_.Exception.Message} }
}

function SaveAs-TargetedWorkbook {
    param($Command)
    $entry = $sessions[$Command.lane]
    if ($null -eq $entry) { throw 'Save As requires an open owned workbook.' }
    if ($entry.pooled) {
        $destination = Join-Path ([IO.Path]::GetDirectoryName($entry.staged)) 'one-save-as.xlsx'
        Invoke-ResidentPoolCommand $entry 'save_as' $destination | Out-Null
        $entry.staged = $destination
        Copy-Item -LiteralPath $destination -Destination $Command.output
        Remove-TargetedTaskpane @{path=$Command.output;staged=$entry.staged}
        return @{saved=$true;method='Workbook.SaveAs';format=51;output=$Command.output}
    }
    $scope = [CaptureErrorChecking]::TryDisable($entry.process, (Get-TargetedSessionDesktop $entry))
    if ($null -eq $scope) { throw 'Owned Excel workbook is inaccessible.' }
    $excel = $null; $book = $null
    try {
        $excel = $scope.GetOwnedApplication()
        $book = $excel.ActiveWorkbook
        if ($book.FullName -ne $entry.staged) { throw 'Unexpected Save As workbook.' }
        $destination = Join-Path ([IO.Path]::GetDirectoryName($entry.staged)) 'one-save-as.xlsx'
        $book.SaveAs($destination, 51, '', '', $false, $false)
        $entry.staged = $destination
        Copy-Item -LiteralPath $destination -Destination $Command.output
        Remove-TargetedTaskpane @{path=$Command.output; staged=$entry.staged}
        return @{saved=$true; method='Workbook.SaveAs'; format=51; output=$Command.output}
    } finally {
        foreach ($reference in @($book,$excel)) {
            if ($null -ne $reference) { [void][Runtime.InteropServices.Marshal]::ReleaseComObject($reference) }
        }
        $scope.Dispose()
    }
}

function Close-TargetedWorkbook {
    <# .SYNOPSIS
    Requests resident cleanup; the Rust deadline and owned job bound a stalled close.
    #>
    param([string]$Lane)
    $entry = $sessions[$Lane]
    if ($null -eq $entry) { return @{closed=$true} }
    try {
        Write-TargetedJson (Join-Path $entry.session 'finish.json') @{complete=$true}
        $entry.launcher.WaitForExit()
        if (-not $entry.pooled -and $null -ne $entry.process -and -not $entry.process.WaitForExit(5000)) { throw 'Targeted Excel exit unconfirmed.' }
    } finally {
        Stop-TargetedChartWarningMonitor $entry
    }
    $null = $sessions.Remove($Lane)
    if ($sessions.Count -eq 0 -and $null -ne $script:responseWatcher) {
        $script:responseWatcher.Dispose()
        $script:responseWatcher = $null
    }
    $metrics = Read-TargetedJson (Join-Path $entry.session 'metrics.json')
    if ($entry.pooled -and $metrics.pool_lease_released -ne $true) { throw 'Pooled workbook cleanup or lease release unconfirmed.' }
    $profileReusable = $metrics -and
        $metrics.PSObject.Properties['profile_job_exit_confirmed'] -and
        $metrics.profile_job_exit_confirmed -eq $true
    return @{closed=$true; profile_reusable=$profileReusable}
}

function Move-TargetedWorkbookLane {
    <# .SYNOPSIS
    Transfer the same resident process to its post-rebuild lane without reopening Excel.
    The old output file remains an immutable pre-rebuild control.
    #>
    param($Command)
    $rebuildLanes = @{ O = 'OR'; SD = 'SDR'; CP = 'CPR' }
    if (-not $rebuildLanes.ContainsKey([string]$Command.lane) -or
        $rebuildLanes[[string]$Command.lane] -ne $Command.target_lane) {
        throw 'Invalid resident workbook rebuild transition.'
    }
    $entry = $sessions[$Command.lane]
    if ($null -eq $entry -or $sessions.ContainsKey($Command.target_lane)) {
        throw 'In-place rebuild requires one source session and an unused target lane.'
    }
    $entry.process.Refresh()
    if ($entry.process.HasExited) { throw 'Owned source process exited before rebuild.' }
    $entry.path = [string]$Command.output
    $sessions[$Command.target_lane] = $entry
    $null = $sessions.Remove($Command.lane)
    return @{pid=$entry.process.Id; source_lane=$Command.lane; target_lane=$Command.target_lane; reopened=$false}
}

Export-ModuleMember -Function Move-TargetedWorkbookLane, Open-TargetedWorkbooks, Open-TargetedWorkbook, Invoke-TargetedJob, Invoke-TargetedCaptureBatch, Optimize-TargetedWorkbook, Close-TargetedWorkbook, Get-TargetedOperationSample, SaveAs-TargetedWorkbook
