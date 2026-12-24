function Test-TargetedExternalRangeLayoutNotice {
    <# .SYNOPSIS Recognize the complete observed notice, allowing only whitespace variation. #>
    param([string]$Text)
    if ([string]::IsNullOrWhiteSpace($Text)) { return $false }
    $notice = 'This workbook contains one or more external data ranges for which sorting, filtering, and layout changes to columns are no longer being retained. To start retaining these changes, click OK, and then on the Data tab, in the Connections group, click Refresh All.'
    return ([regex]::Replace($Text, '\s+', ' ').Trim() -ceq $notice)
}

function Test-TargetedFormulaReferenceNotice {
    <# .SYNOPSIS Recognize the complete observed informational reference warning. #>
    param([string]$Text)
    if ([string]::IsNullOrWhiteSpace($Text)) { return $false }
    $notice = 'Excel found a problem with one or more formula references in this worksheet. Check that the cell references, range names, defined names, and links to other workbooks in your formulas are all correct.'
    return ([regex]::Replace($Text, '\s+', ' ').Trim() -ceq $notice)
}

function Get-TargetedOpeningDialogKind {
    <# .SYNOPSIS Classify visible dialog text; worksheet protection or security bars are not dialogs. #>
    param([string[]]$Names, [bool]$HasPasswordInput = $false)
    $text = $Names -join " "
    # Office onboarding is an infrastructure blocker, not a workbook defect.
    # Require the observed wizard wording; never sign in or choose activation.
    if ($Names -contains 'Sign in to set up Office' -and
        $Names -contains 'Sign in to get started with Office' -and
        $Names -contains 'Sign in or create account' -and
        $Names -contains 'I have a product key') {
        return 'office_signin_setup_required'
    }
    # This first-run wizard blocks Office.js; never advance it or choose consent.
    if ($Names -contains 'Microsoft respects your privacy' -and
        $Names -contains 'Required diagnostic data' -and
        $Names -contains 'Your privacy settings') {
        return 'office_privacy_setup_required'
    }
    # Native inspection exposes only this exact title on the shorter wizard.
    # Recognition only routes it to manual handoff; it never grants consent.
    if ($Names -contains 'Your privacy, your choice') {
        return 'office_privacy_setup_required'
    }
    if ($text -match "couldn.t start last time.*safe mode|abgesicherten modus.*starten") { return 'safe_mode_offer' }
    if (@($Names | Where-Object { $_ -match '^(?:Name Conflict|Namenskonflikt)$' }).Count -gt 0) { return 'name_conflict' }
    if ($text -match 'AADSTS50020|does not exist in tenant') { return 'tenant_access_denied' }
    if ($text -match '\bAADSTS\d+\b|trouble signing you in|sign in to (?:your account|access)' -or
        @($Names | Where-Object { $_ -match '^(?:Microsoft\s+)?(?:Sign in|Anmelden)$' }).Count -gt 0) { return 'authentication_required' }
    if ($HasPasswordInput -or $text -match 'password|kennwort|passwort') { return 'password_required' }
    if ($text -match 'found a problem with some content|problem.*(?:einigen )?inhalten|unreadable content|unlesbare.*inhalte|repair.*workbook|arbeitsmappe.*repar') { return 'repair_required' }
    if ($text -match 'compatibility checker|kompatibilit[a\u00e4]tspr[u\u00fc]fung') { return 'compatibility_confirmation_required' }
    if ($text -match 'locked for editing|f[u\u00fc]r die bearbeitung gesperrt|zur bearbeitung gesperrt|being used by another') { return 'file_locked' }
    if ($text -match 'read.only|schreibgesch[u\u00fc]tzt|schreibschutz') { return 'read_only_prompt' }
    if ($text -match 'contains links|update.*links|aktualisieren.*verkn[u\u00fc]pf|verkn[u\u00fc]pf.*aktualisieren') { return 'external_links_prompt' }
    if ($text -match 'file format and extension|dateiformat.*dateierweiterung') { return 'format_mismatch' }
    if ($text -match 'circular reference|zirkelbez[u\u00fc]g') { return 'circular_reference' }
    if ($text -match 'cannot open|could not open|couldn.t open|kann.*nicht.*ge[o\u00f6]ffnet|datei.*besch[a\u00e4]digt') { return 'file_open_error' }
    if ($text -match 'security warning|sicherheitswarnung|protected view|gesch[u\u00fc]tzte ansicht') { return 'security_prompt' }
    if ($text -match 'not enough memory|out of memory|nicht gen[u\u00fc]gend.*speicher') { return 'resource_error' }
    if (@($Names | Where-Object { Test-TargetedExternalRangeLayoutNotice $_ }).Count -gt 0) {
        return 'external_range_layout_notice'
    }
    if (@($Names | Where-Object { Test-TargetedFormulaReferenceNotice $_ }).Count -gt 0) {
        return 'formula_reference_notice'
    }
    return $null
}

Export-ModuleMember -Function Get-TargetedOpeningDialogKind
