# Observe opening dialogs independently of a blocked COM Workbooks.Open call.
param(
    [Parameter(Mandatory=$true)][string]$Session,
    [Parameter(Mandatory=$true)][int]$HelperPid
)
$ErrorActionPreference = 'Stop'

function Read-WorkerJson([string]$Path) {
    for ($attempt = 0; $attempt -lt 5; $attempt++) {
        $stream = $null
        $reader = $null
        try {
            # Status files are immutable after publication and replaced by rename.
            # Allow the writer to replace a file while this reader finishes its snapshot.
            $sharing = [IO.FileShare]::ReadWrite -bor [IO.FileShare]::Delete
            $stream = [IO.File]::Open($Path, [IO.FileMode]::Open, [IO.FileAccess]::Read, $sharing)
            $reader = [IO.StreamReader]::new($stream, [Text.Encoding]::UTF8, $true)
            return ($reader.ReadToEnd() | ConvertFrom-Json)
        } catch [IO.FileNotFoundException] {
            return $null
        } catch [UnauthorizedAccessException] {
            # A just-replaced Windows file can briefly be delete-pending. Persistent
            # access failures must still fail the monitor instead of hiding a bad ACL.
            if ($attempt -eq 4) { throw }
            Start-Sleep -Milliseconds 100
        } catch [IO.IOException] {
            $code = $_.Exception.HResult -band 0xffff
            if ($code -eq 32 -or $code -eq 33) {
                Start-Sleep -Milliseconds 50
                return $null
            }
            throw
        } finally {
            if ($null -ne $reader) { $reader.Dispose() }
            elseif ($null -ne $stream) { $stream.Dispose() }
        }
    }
}

try {
    Add-Type -Path (Join-Path $PSScriptRoot 'TargetedOpeningDialogs.cs')
    Import-Module (Join-Path $PSScriptRoot 'OpeningDialogKinds.psm1') -Force
    $identity = [IO.File]::ReadAllText((Join-Path $Session 'identity.json')) | ConvertFrom-Json
    $helper = [Diagnostics.Process]::GetProcessById($HelperPid)
    while (-not $helper.HasExited) {
        $activePath = Join-Path $Session 'active.json'
        if ([IO.File]::Exists($activePath)) {
            $active = Read-WorkerJson $activePath
            if ($null -eq $active) { continue }
            $progressPath = Join-Path $active.directory 'progress.json'
            if ([IO.File]::Exists($progressPath)) {
                $progress = Read-WorkerJson $progressPath
                if ($null -eq $progress) { continue }
                if ($progress.phase -eq 'opening workbook') {
                    $excel = [Diagnostics.Process]::GetProcessById($identity.pid)
                    try { $sameProcess = ([DateTimeOffset]$excel.StartTime.ToUniversalTime()).ToUnixTimeMilliseconds() -eq $identity.started_ms }
                    finally { $excel.Dispose() }
                    if (-not $sameProcess) { throw 'Opening monitor Excel identity changed.' }
                    foreach ($dialog in [TargetedOpeningDialogs]::Inspect($identity.pid, $identity.desktop)) {
                        if ($dialog.HasProgressBar) { continue }
                        $kind = Get-TargetedOpeningDialogKind $dialog.Names $dialog.HasPasswordInput
                        if (-not $kind) { continue }
                        $receipt = @{
                            id=$active.id; kind=$kind; phase=$progress.phase
                            excel_pid=$identity.pid; started_ms=$identity.started_ms
                            desktop=$identity.desktop; handle=$dialog.Handle
                            names=@($dialog.Names); action='skip_without_accepting_prompt'
                            observed_at=[DateTime]::UtcNow.ToString('o')
                        }
                        $path = Join-Path $active.directory 'blocking-dialog.json'
                        [IO.File]::WriteAllText(($path + '.pending'), ($receipt | ConvertTo-Json -Depth 5), [Text.UTF8Encoding]::new($false))
                        Move-Item -LiteralPath ($path + '.pending') -Destination $path
                        exit 0
                    }
                }
            }
        }
        Start-Sleep -Milliseconds 1000
    }
} catch {
    [IO.File]::WriteAllText((Join-Path $Session 'dialog-monitor-error.json'), (@{error=$_.Exception.Message} | ConvertTo-Json), [Text.UTF8Encoding]::new($false))
    exit 1
} finally {
    if ($null -ne $helper) { $helper.Dispose() }
}
