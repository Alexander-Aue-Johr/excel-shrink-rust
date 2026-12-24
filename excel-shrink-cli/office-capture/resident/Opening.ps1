function Save-ResidentRowBreakPreparation {
    param($clientMetrics, $rowBreaks)
    # A later preparation retry sees an already normalized package. Keep the
    # first edit's source hashes and decisions instead of replacing them with a no-op.
    $previous = $clientMetrics.row_break_span_preparation
    if ($null -ne $previous -and @($previous.changes).Count -gt 0) {
        if (@($rowBreaks.Changes).Count -gt 0) {
            throw 'Repeated row-break edits require a new preparation evidence chain.'
        }
        return
    }
    $clientMetrics.row_break_span_preparation = [ordered]@{
        version = 1
        policy = 'missing-manual-row-break-maximum-v1'
        scope = 'private-grid-capture-copy; print-layout equivalence not established'
        source_sha256 = $rowBreaks.SourceSha256
        prepared_sha256 = $rowBreaks.PreparedSha256
        changes = @($rowBreaks.Changes | ForEach-Object {
            [ordered]@{
                worksheet_part = $_.WorksheetPart
                break_id = $_.BreakId
                minimum = $_.Minimum
                maximum = $_.Maximum
            }
        })
    }
}

# Opening steps share the resident session's owned processes, metrics and controls.
# They preserve per-workbook staging, private desktops and add-in readiness semantics.

function Initialize-ResidentClientRequest {
    <# .SYNOPSIS
    Reserve capacity, validate a new client and publish its initial staging state.
    #>
    param($spec, $visibilityOverride)
    if ($null -eq $script:captureGroupSlot) {
        $script:captureGroupSlot = Enter-CaptureGroupSlot
        $specs = @(Get-ChildItem -LiteralPath (Join-Path $session 'clients') -File -Filter '*.json' | Sort-Object Name)
        $capacity = [IO.File]::ReadAllText((Join-Path $session 'capacity.json'), $utf8) | ConvertFrom-Json
        $script:reservedClientCount = [int]$capacity.reserved_clients
        if ($reservedClientCount -lt $specs.Count -or $reservedClientCount -gt 16) {
            throw 'Invalid resident client reservation.'
        }
    }
    $id = [string]$spec.client_id
    if ($id -notmatch '^[a-zA-Z0-9][a-zA-Z0-9_-]{0,79}$') { throw 'Invalid resident client id.' }
    if ($clients.ContainsKey($id)) { return }
    if ($clients.Count -ge 16) { throw 'Resident session exceeded 16 clients.' }
    $specCount = @(Get-ChildItem -LiteralPath (Join-Path $session 'clients') -File -Filter '*.json').Count
    if ($specCount -gt $reservedClientCount) { throw 'Resident session exceeded reserved Excel slots.' }
    $source = [IO.Path]::GetFullPath([string]$spec.source_path)
    if (-not (Test-Path -LiteralPath $source -PathType Leaf)) { throw "Resident workbook missing: $id" }
    $startupSelection = $null
    $initialSheetIndex = if (@($spec.sheets).Count) {
        $startupSelection = [CaptureWorkbook]::ChooseStartupWorksheet($source, [int]$spec.sheets[0].index)
        [int]$startupSelection.SelectedIndex
    } else {
        [CaptureWorkbook]::FindVisibleChartSheetIndex($source)
    }
    Update-Resources
    $hideClient = Get-ResidentHideExcel
    if ($null -ne $visibilityOverride) { $hideClient = [bool]$visibilityOverride }
    $metrics.clients[$id] = [ordered]@{
        status='requested'
        stage='staging'
        requested_at=[DateTime]::UtcNow.ToString('o')
        pid=$null
        process_started_unix_ms=$null
        process_alive=$null
        heartbeat_count=0
        last_heartbeat_at=$null
        last_activity_at=$null
        hide_excel=[bool]$hideClient
        startup_seconds=$null
        opened_at=$null
        peak_private_bytes=0
        closed=$false
    }
    if ($null -ne $startupSelection) {
        $metrics.clients[$id].startup_worksheet_selection = [ordered]@{
            version=1
            policy='visible-nonpivot-startup-v1'
            preferred_index=$startupSelection.PreferredIndex
            selected_index=$startupSelection.SelectedIndex
            preferred_part=$startupSelection.PreferredPart
            selected_part=$startupSelection.SelectedPart
            reason=$startupSelection.Reason
            inspected_metadata_parts=$startupSelection.InspectedMetadataParts
            inspected_metadata_bytes=$startupSelection.InspectedMetadataBytes
        }
    }
    Write-ResourceMetrics
    return @{ id=$id; source=$source; initial_sheet_index=$initialSheetIndex }
}

function Prepare-ResidentClientWorkbook {
    <# .SYNOPSIS
    Stage a separate workbook, inject its add-in and register its manifest.
    #>
    param($spec, $request)
    $id = $request.id
    $source = $request.source
    $guid = [Guid]::NewGuid().ToString()
    if ($poolLease) { $guid = [string]$poolLease.manifest_id }
    [xml]$manifest = [IO.File]::ReadAllText((Join-Path $webStage 'manifest.xml'), $utf8).Replace('http://localhost:3000', $baseUrl)
    $manifest.SelectSingleNode("/*[local-name()='OfficeApp']/*[local-name()='Id']").InnerText = $guid
    $version = $manifest.SelectSingleNode("/*[local-name()='OfficeApp']/*[local-name()='Version']").InnerText.Trim()
    foreach ($node in $manifest.SelectNodes('//*[@DefaultValue]')) {
        $url = $node.GetAttribute('DefaultValue')
        if ($url.StartsWith($baseUrl + '/')) { $node.SetAttribute('DefaultValue', ($url + '?client=' + $id)) }
    }
    $manifestPath = Join-Path $stage ($id + '-manifest.xml')
    [IO.File]::WriteAllText($manifestPath, $manifest.OuterXml, $utf8)
    $book = Join-Path $stage ($id + [IO.Path]::GetExtension($source))
    Copy-Item -LiteralPath $source -Destination $book
    if ($env:EXCEL_SHRINK_CAPTURE_MANUAL_CALCULATION -eq '1') {
        # Normalize only the owned staging copy; a full native rebuild still follows.
        $ids = [DuplicateSheetIdCopies]::PrepareGridCapture($book)
        $sheetMappings = @($ids.Sheets | ForEach-Object {
            [ordered]@{
                name = $_.Name
                relationship_id = $_.RelationshipId
                original_id = $_.OriginalId
                replacement_id = $_.ReplacementId
            }
        })
        $hasUnboundDeclarations = $ids.UnboundVeryHiddenIndices.Count -gt 0
        $hasLargeReferenceInspection = $ids.InspectedXmlBytes -gt (32 * 1024 * 1024)
        $hasPreservedWord = $ids.Status -eq 'normalized_private_sheet_ids' -and $ids.PreservedEmbeddedWords.Count -gt 0
        $sheetIdVersion = if ($hasPreservedWord) { 4 } elseif ($hasLargeReferenceInspection) { 3 } elseif ($hasUnboundDeclarations) { 2 } else { 1 }
        $sheetIdPolicy = if ($hasPreservedWord) {
            'passive-word-grid-sheet-id-reference-v4'
        } elseif ($hasLargeReferenceInspection) {
            'closed-large-worksheet-id-reference-v3'
        } elseif ($hasUnboundDeclarations) {
            'closed-local-sheet-id-normalization-with-unbound-veryhidden-v2'
        } else {
            'closed-local-sheet-id-normalization-v1'
        }
        $metrics.clients[$id].duplicate_sheet_id_preparation = [ordered]@{
            version = $sheetIdVersion
            policy = $sheetIdPolicy
            status = $ids.Status
            reason = $ids.Reason
            inspected_xml_parts = $ids.InspectedXmlParts
            inspected_xml_bytes = $ids.InspectedXmlBytes
            local_scope_indices = $ids.LocalScopeIndices
            external_cache_indices = $ids.ExternalCacheIndices
            sheet_count = $ids.SheetCount
            duplicate_ids = $ids.DuplicateIds
            package_parts = $ids.PackageParts
            package_uncompressed_bytes = $ids.PackageUncompressedBytes
            elapsed_milliseconds = $ids.ElapsedMilliseconds
            calc_chain_removed = $ids.CalcChainRemoved
            source_sha256 = $ids.SourceSha256
            prepared_sha256 = $ids.PreparedSha256
            workbook_xml_sha256 = $ids.WorkbookXmlSha256
            sheets = $sheetMappings
            changed_parts = @($ids.ChangedParts)
        }
        if ($hasPreservedWord) {
            $metrics.clients[$id].duplicate_sheet_id_preparation.scope = 'canonical-grid-capture; embedded-document-activation-unverified'
            $metrics.clients[$id].duplicate_sheet_id_preparation.preserved_embedded_words = @($ids.PreservedEmbeddedWords | ForEach-Object {
                [ordered]@{
                    part = $_.Part
                    content_type = 'application/msword'
                    prog_id = 'Word.Document.8'
                    payload_bytes = $_.PayloadBytes
                    payload_sha256 = $_.PayloadSha256
                    behavior_scope = 'opaque-bytes-retained; activation-unverified'
                    owners = @($_.Owners | ForEach-Object {
                        [ordered]@{ worksheet_part = $_.WorksheetPart; relationship_id = $_.RelationshipId; shape_id = $_.ShapeId }
                    })
                }
            })
        }
        if ($hasUnboundDeclarations -or $hasLargeReferenceInspection) {
            $metrics.clients[$id].duplicate_sheet_id_preparation.unbound_veryhidden_indices = @($ids.UnboundVeryHiddenIndices)
        }
        if ($hasLargeReferenceInspection) {
            $metrics.clients[$id].duplicate_sheet_id_preparation.inspection_xml_budget_bytes = 128 * 1024 * 1024
            $metrics.clients[$id].duplicate_sheet_id_preparation.dom_part_budget_bytes = 8 * 1024 * 1024
            $metrics.clients[$id].duplicate_sheet_id_preparation.reference_inspection_mode = 'forward-only-large-worksheets'
        }
        # Invalid saved selection state may block Excel before the add-in loads.
        # Preserve its source binding; do not request Excel's destructive repair mode.
        $selection = [InvalidPivotSelectionCopies]::Prepare($book)
        $selectionDecisions = @($selection.Decisions | ForEach-Object {
            [ordered]@{
                worksheet_part = $_.WorksheetPart
                pivot_part = $_.PivotPart
                field_index = $_.FieldIndex
                item_count = $_.ItemCount
                invalid_indices = @($_.InvalidIndices)
                removed_xml_sha256 = $_.RemovedXmlSha256
            }
        })
        $metrics.clients[$id].invalid_pivot_selection_preparation = [ordered]@{
            version = 1
            policy = 'closed-invalid-pivot-selection-v1'
            status = $selection.Status
            reason = $selection.Reason
            inspected_xml_bytes = $selection.InspectedXmlBytes
            package_parts = $selection.PackageParts
            source_sha256 = $selection.SourceSha256
            prepared_sha256 = $selection.PreparedSha256
            decisions = $selectionDecisions
            changed_parts = @($selection.ChangedParts)
        }
        # Inspect the private copy before adding taskpane metadata.
        $final = [MarkedFinalCopies]::Prepare($book)
        $changedParts = @()
        if ($final.Status -eq 'cleared_private_final') { $changedParts = @('docProps/custom.xml') }
        $metrics.clients[$id].marked_final_preparation = [ordered]@{
            version = 1
            policy = 'closed-local-final-flag-v1'
            status = $final.Status
            reason = $final.Reason
            package_parts = $final.PackageParts
            inspected_metadata_parts = $final.InspectedMetadataParts
            inspected_metadata_bytes = $final.InspectedMetadataBytes
            inspected_worksheet_parts = $final.InspectedWorksheetParts
            inspected_worksheet_bytes = $final.InspectedWorksheetBytes
            cell_formulas = $final.CellFormulas
            auxiliary_formulas = $final.AuxiliaryFormulas
            shared_masters = $final.SharedMasters
            shared_followers = $final.SharedFollowers
            array_masters = $final.ArrayMasters
            source_sha256 = $final.SourceSha256
            prepared_sha256 = $final.PreparedSha256
            changed_parts = $changedParts
        }
        $aliases = [UnusedPrintAliases]::Prepare($book)
        $renames = @($aliases.Renames | ForEach-Object {
            [ordered]@{
                original_name = $_.OriginalName
                local_sheet_index = $_.LocalSheetIndex
                replacement = $_.Replacement
                expression_sha256 = $_.ExpressionSha256
            }
        })
        $metrics.clients[$id].unused_print_alias_preparation = [ordered]@{
            version = 1
            policy = 'unused-reserved-print-names-v1'
            status = $aliases.Status
            reason = $aliases.Reason
            inspected_xml_parts = $aliases.InspectedXmlParts
            inspected_xml_bytes = $aliases.InspectedXmlBytes
            inspection_limits = [ordered]@{
                version = 1
                policy = 'canonical-worksheet-xml-limits-v1'
                metadata_part_bytes = [UnusedPrintAliases]::MetadataXmlPartBudgetBytes
                worksheet_part_bytes = [UnusedPrintAliases]::WorksheetXmlPartBudgetBytes
                package_bytes = [UnusedPrintAliases]::XmlPackageBudgetBytes
            }
            constant_formulas = $aliases.ConstantFormulas
            renamed_names = $renames.Count
            renames = $renames
            source_sha256 = $aliases.SourceSha256
            prepared_sha256 = $aliases.PreparedSha256
        }
        if ($aliases.IndependentExternalCacheParts -gt 0) {
            $metrics.clients[$id].unused_print_alias_preparation.version = 5
            $metrics.clients[$id].unused_print_alias_preparation.policy = 'closed-inactive-external-cache-name-dependencies-v5'
            $metrics.clients[$id].unused_print_alias_preparation.independent_external_cache_parts = $aliases.IndependentExternalCacheParts
            if ($aliases.Status -eq 'renamed_unused_aliases' -and @($aliases.Renames | Where-Object { $null -eq $_.LocalSheetIndex }).Count -gt 0) {
                $metrics.clients[$id].unused_print_alias_preparation.version = 6
                $metrics.clients[$id].unused_print_alias_preparation.policy = 'closed-global-error-aliases-v6'
                foreach ($rename in $renames) {
                    $rename.scope = if ($null -eq $rename.local_sheet_index) { 'workbook' } else { 'worksheet' }
                }
            }
            if ($aliases.Status -eq 'renamed_unused_aliases' -and @($aliases.Renames | Where-Object { $_.OriginalName -ceq '_FilterDatabase' }).Count -gt 0) {
                $metrics.clients[$id].unused_print_alias_preparation.version = 7
                $metrics.clients[$id].unused_print_alias_preparation.policy = 'closed-filter-database-aliases-v7'
                for ($renameIndex = 0; $renameIndex -lt $renames.Count; $renameIndex++) {
                    $rename = $renames[$renameIndex]
                    $rename.scope = if ($null -eq $rename.local_sheet_index) { 'workbook' } else { 'worksheet' }
                    $rename.original_hidden = $aliases.Renames[$renameIndex].OriginalHidden
                }
            }
            if ($aliases.Status -eq 'renamed_unused_aliases' -and
                $aliases.Reason -ceq 'closed-cache-local-name-dependencies-v8') {
                $evidence = $metrics.clients[$id].unused_print_alias_preparation
                $evidence.version = 8
                $evidence.policy = 'closed-cache-local-name-dependencies-v8'
                $evidence.independent_conditional_formulas = $aliases.IndependentConditionalFormulas
                $evidence.independent_local_formulas = $aliases.IndependentLocalFormulas
                $evidence.independent_chart_references = $aliases.IndependentChartReferences
                $evidence.independent_shared_formulas = $aliases.IndependentSharedFormulas
                if ($null -ne $aliases.PSObject.Properties['IndependentExternalCellReferences']) {
                    $evidence.independent_external_cell_references = $aliases.IndependentExternalCellReferences
                }
                for ($renameIndex = 0; $renameIndex -lt $renames.Count; $renameIndex++) {
                    $rename = $renames[$renameIndex]
                    $rename.scope = if ($null -eq $rename.local_sheet_index) { 'workbook' } else { 'worksheet' }
                    $rename.original_hidden = $aliases.Renames[$renameIndex].OriginalHidden
                }
            }
        } elseif ($aliases.IndependentSharedFormulas -gt 0) {
            $metrics.clients[$id].unused_print_alias_preparation.version = 4
            $metrics.clients[$id].unused_print_alias_preparation.policy = 'closed-shared-local-name-dependencies-v4'
            $metrics.clients[$id].unused_print_alias_preparation.independent_conditional_formulas = $aliases.IndependentConditionalFormulas
            $metrics.clients[$id].unused_print_alias_preparation.independent_local_formulas = $aliases.IndependentLocalFormulas
            $metrics.clients[$id].unused_print_alias_preparation.independent_chart_references = $aliases.IndependentChartReferences
            $metrics.clients[$id].unused_print_alias_preparation.independent_shared_formulas = $aliases.IndependentSharedFormulas
        } elseif ($aliases.IndependentLocalFormulas -gt 0 -or $aliases.IndependentChartReferences -gt 0) {
            $metrics.clients[$id].unused_print_alias_preparation.version = 3
            $metrics.clients[$id].unused_print_alias_preparation.policy = 'closed-local-name-dependencies-v3'
            $metrics.clients[$id].unused_print_alias_preparation.independent_conditional_formulas = $aliases.IndependentConditionalFormulas
            $metrics.clients[$id].unused_print_alias_preparation.independent_local_formulas = $aliases.IndependentLocalFormulas
            $metrics.clients[$id].unused_print_alias_preparation.independent_chart_references = $aliases.IndependentChartReferences
        } elseif ($aliases.IndependentConditionalFormulas -gt 0) {
            $metrics.clients[$id].unused_print_alias_preparation.version = 2
            $metrics.clients[$id].unused_print_alias_preparation.policy = 'closed-contains-errors-local-a1-v2'
            $metrics.clients[$id].unused_print_alias_preparation.independent_conditional_formulas = $aliases.IndependentConditionalFormulas
        }
        if ($aliases.IndependentEmptyQueryParts -gt 0) {
            $evidence = $metrics.clients[$id].unused_print_alias_preparation
            $evidence.version = 9
            $evidence.policy = 'closed-empty-query-mashup-name-dependencies-v9'
            $evidence.empty_query_domain = 'observed-empty-query-mashup-v1'
            $evidence.independent_empty_query_parts = $aliases.IndependentEmptyQueryParts
            $evidence.empty_query_parts_sha256 = $aliases.EmptyQueryPartSha256
            $evidence.independent_external_cache_parts = $aliases.IndependentExternalCacheParts
            $evidence.independent_conditional_formulas = $aliases.IndependentConditionalFormulas
            $evidence.independent_local_formulas = $aliases.IndependentLocalFormulas
            $evidence.independent_chart_references = $aliases.IndependentChartReferences
            $evidence.independent_shared_formulas = $aliases.IndependentSharedFormulas
            for ($renameIndex = 0; $renameIndex -lt $renames.Count; $renameIndex++) {
                $rename = $renames[$renameIndex]
                $rename.scope = if ($null -eq $rename.local_sheet_index) { 'workbook' } else { 'worksheet' }
                $rename.original_hidden = $aliases.Renames[$renameIndex].OriginalHidden
            }
        }
        if ($aliases.UsedOwnedSheetCacheDomain) {
            $evidence = $metrics.clients[$id].unused_print_alias_preparation
            $evidence.version = 10
            $evidence.policy = 'closed-owned-sheet-cache-name-dependencies-v10'
            $evidence.name_dependency_domain = 'explicit-sheet-cache-consumers-v1'
            $evidence.independent_external_cache_parts = $aliases.IndependentExternalCacheParts
            $evidence.owned_scalar_expressions = $aliases.OwnedScalarExpressions
            $evidence.owned_shared_nodes = $aliases.OwnedSharedNodes
            $evidence.owned_extended_error_comparisons = $aliases.OwnedExtendedErrorComparisons
            $evidence.overlapping_shared_rectangles = $aliases.OwnedOverlappingSharedRectangles
            $evidence.shared_node_budget_per_worksheet = 16384
            $evidence.shared_rectangle_cell_budget = 4096
            for ($renameIndex = 0; $renameIndex -lt $renames.Count; $renameIndex++) {
                $rename = $renames[$renameIndex]
                $rename.scope = if ($null -eq $rename.local_sheet_index) { 'workbook' } else { 'worksheet' }
                $rename.original_hidden = $aliases.Renames[$renameIndex].OriginalHidden
            }
        }
    }
    Add-AutoOpenTaskpane $book $guid $version
    $legacySharedHeader = [CaptureWorkbook]::HasLegacySharedHeaderLink($book)
    for ($attempt = 0; $attempt -lt 12; $attempt++) {
        try {
            $manualCalculation = $env:EXCEL_SHRINK_CAPTURE_MANUAL_CALCULATION -eq '1'
            $rowBreaks = Set-InitialWorksheet $book ([int]$request.initial_sheet_index) $true $manualCalculation -ReportRowBreakSpans
            Save-ResidentRowBreakPreparation $metrics.clients[$id] $rowBreaks
            if ($manualCalculation) {
                $hints = [CaptureWorkbook]::PrepareKnownXllErrorHints($book)
                $metrics.clients[$id].xll_error_hint_preparation = [ordered]@{
                    version = 1
                    policy = 'known-xll-error-ca-v1'
                    cleared_hints = $hints.ClearedHints - $hints.ArithmeticHints - $hints.LegacyDateHints
                    inspected_worksheets = $hints.InspectedWorksheets
                    budget_skipped_worksheets = $hints.BudgetSkippedWorksheets
                    # Preserve the existing host envelope while identifying the
                    # arithmetic preparation separately from known XLL calls.
                    arithmetic_error_hint_preparation = [ordered]@{
                        version = 1
                        policy = 'local-scalar-arithmetic-error-ca-v1'
                        cleared_hints = $hints.ArithmeticHints
                    }
                    legacy_date_error_hint_preparation = [ordered]@{
                        version = 1
                        policy = 'exact-legacy-eomonth-error-ca-v1'
                        cleared_hints = $hints.LegacyDateHints
                    }
                }
            }
            break
        }
        catch { if ($attempt -eq 11) { throw }; Start-Sleep -Milliseconds 250 }
    }
    $metrics.clients[$id].legacy_shared_revision_headers_unlinked = $legacySharedHeader
    $registrations[$guid] = Register-AddIn $guid $manifestPath $session
    return @{ path=$book; registration=$guid }
}

function Release-ResidentPreparationMemory {
    <# .SYNOPSIS
    Reclaim temporary large XML graphs before starting another native process.
    #>
    param([string]$id)
    if ([long]$metrics.clients[$id].unused_print_alias_preparation.inspected_xml_bytes -le 16MB) { return }
    # Preparation has returned: only its small evidence record is retained.
    # Waiting for the machine-wide GC threshold otherwise overlaps discarded
    # XML graphs with Excel's live workbook and can exhaust the owned job.
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $before = [GC]::GetTotalMemory($false)
    [GC]::Collect()
    [GC]::WaitForPendingFinalizers()
    [GC]::Collect()
    $metrics.clients[$id].preparation_memory_cleanup = [ordered]@{
        policy = 'large-xml-prelaunch-collection-v1'
        managed_bytes_before = $before
        managed_bytes_after = [GC]::GetTotalMemory($false)
        elapsed_ms = $clock.ElapsedMilliseconds
    }
}

function Start-ResidentClientExcel {
    <# .SYNOPSIS
    Start the owned Excel process and begin its launch-to-add-in-ready measurement.
    #>
    param([string]$id, $workbook, $visibilityOverride)
    # Each group starts independently. An add-in that never registers must
    # not prevent other groups from launching their own Excel processes.
    if (Test-Path -LiteralPath (Join-Path $session 'finish.json')) { throw 'Resident session finished before workbook startup.' }
    Release-ResidentPreparationMemory $id
    Add-SessionEvent 'opening_started' $id $null
    $arguments = '/x ' + (Quote-Argument $workbook.path)
    # Freeze visibility for this process. Study groups use their immutable
    # admission setting; standalone sessions use the next-launch preference.
    $hideClient = Get-ResidentHideExcel
    if ($null -ne $visibilityOverride) { $hideClient = [bool]$visibilityOverride }
    $desktopName = $null
    if ($hideClient) {
        if ($null -eq $script:captureDesktop) { $script:captureDesktop = New-Object CaptureDesktop }
        $desktopName = $captureDesktop.Name
    } elseif ($env:EXCEL_SHRINK_EXPECTED_DESKTOP) {
        # Targeted launchers own this desktop. Specify it explicitly: a helper
        # started through PowerShell must not redirect Excel to Default.
        if ($env:EXCEL_SHRINK_EXPECTED_DESKTOP -eq 'Default') { throw 'Expected a private capture desktop.' }
        $desktopName = $env:EXCEL_SHRINK_EXPECTED_DESKTOP
    }
    # Browser processes may be shared within a desktop, but a visible reset
    # must not attach to a browser running on this group's private desktop.
    $profileRoot = Join-Path $stage 'webview2-profile'
    $metrics.clients[$id].webview_profile_policy = 'fresh-isolated'
    if ($env:EXCEL_SHRINK_RESIDENT_PROFILE_ROOT) {
        $profileRoot = [IO.Path]::GetFullPath($env:EXCEL_SHRINK_RESIDENT_PROFILE_ROOT)
        $metrics.clients[$id].webview_profile_policy = 'pooled-isolated'
    }
    $env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $profileRoot $(if ($desktopName) { 'private' } else { 'interactive' })
    $metrics.clients[$id].webview2_user_data_folder = $env:WEBVIEW2_USER_DATA_FOLDER
    $openClock = [Diagnostics.Stopwatch]::StartNew()
    if ($poolLease) {
        $desktopName = [string]$poolLease.process.desktop
        $process = [Diagnostics.Process]::GetProcessById([int]$poolLease.process.pid)
        if ($process.StartTime.ToUniversalTime().Ticks -ne ([DateTimeOffset]::Parse($poolLease.process.started_utc)).UtcTicks) {
            throw 'Pooled Excel process identity changed.'
        }
        Invoke-WorkbookPoolCommand $poolConnection $poolLease 'open_working_copy' $workbook.path $StartupTimeoutSeconds | Out-Null
        $metrics.clients[$id].webview_profile_policy = 'warm-worker-owned'
    } else { $process = $owned.Start($excelExecutable, $arguments, [bool]$hideClient, $desktopName) }
    $clients[$id] = @{
        process=$process
        open_clock=$openClock
        seen=$false
        closed=$false
        registration=$workbook.registration
        error_checking_scope=$null
        desktop_name=$desktopName
        hide_excel=[bool]$hideClient
        private_desktop=($null -ne $desktopName)
    }
    $metrics.clients[$id].window_mode = if ($desktopName) { 'private_desktop' } elseif ($hideClient) { 'hidden_window' } else { 'interactive_desktop' }
    $metrics.clients[$id].desktop_name = $desktopName
    $metrics.clients[$id].pid = $process.Id
    $metrics.clients[$id].process_started_unix_ms = ([DateTimeOffset]$process.StartTime.ToUniversalTime()).ToUnixTimeMilliseconds()
    $metrics.clients[$id].process_alive = $true
    $metrics.clients[$id].hide_excel = [bool]$hideClient
    $metrics.clients[$id].status = 'opening'
    $metrics.clients[$id].stage = 'waiting_for_addin'
    $metrics.clients[$id].opened_at = [DateTime]::UtcNow.ToString('o')
    Write-ResourceMetrics
}

function Wait-ResidentClientAddIn {
    <# .SYNOPSIS
    Wait for the actual add-in registration and then publish the ready state.
    #>
    param([string]$id)
    while ($true) {
        Update-Resources
        $health = Read-HostHealth
        if ($clients[$id].seen) { break }
        if (Test-Path -LiteralPath (Join-Path $session 'finish.json')) { throw 'Resident session finished during workbook startup.' }
        if (Test-ResidentDeadline 'opening' $clients[$id].open_clock.Elapsed.TotalSeconds) { throw "Resident Office add-in startup timeout: $id" }
        Start-Sleep -Milliseconds 200
    }
    $metrics.clients[$id].seen_at = [DateTime]::UtcNow.ToString('o')
    $metrics.clients[$id].status = 'ready'
    $metrics.clients[$id].stage = 'waiting_for_job'
    Write-ResourceMetrics
}
