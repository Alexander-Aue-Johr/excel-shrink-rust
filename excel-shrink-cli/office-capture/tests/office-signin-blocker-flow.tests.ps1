$ErrorActionPreference = 'Stop'

# Stub only the native boundary: this test must never inspect or stop real Excel.
Add-Type -TypeDefinition @"
using System;
using System.Diagnostics;

public sealed class SigninDialogFixture
{
    public bool HasProgressBar = false;
    public bool HasPasswordInput = false;
    public bool IsModal = true;
    public int DecisionButtons = 0;
    public string ClassName = "NUIDialog";
    public long Handle = 123;
    public string[] Names = new[] { "Sign in to set up Office" };
}

public static class TargetedOpeningDialogs
{
    public static SigninDialogFixture[] Inspect(int processId, string desktop)
    {
        if (processId != CaptureProcesses.AllowedProcessId || desktop != "fixture-desktop")
            throw new InvalidOperationException("Unexpected dialog inspection owner.");
        return new[] { new SigninDialogFixture() };
    }

    public static bool DeclineSafeModeOffer(Process process, string desktop, SigninDialogFixture dialog)
    {
        return false;
    }
}

public static class CaptureProcesses
{
    public static int AllowedProcessId;
    public static int StopCalls;

    public static bool Stop(Process process)
    {
        if (process.Id != AllowedProcessId)
            throw new InvalidOperationException("Unexpected stop owner.");
        StopCalls++;
        return true;
    }
}
"@

$root = Join-Path ([IO.Path]::GetTempPath()) ('signin-blocker-flow-' + [Guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($root)
$module = Import-Module (Join-Path $PSScriptRoot '../TargetedResident.psm1') -Force -PassThru
[CaptureProcesses]::AllowedProcessId = $PID

& $module {
    param($Root, $OwnerId)

    function script:Get-TargetedSessionDesktop { param($Entry) return 'fixture-desktop' }
    function script:Confirm-TargetedLogChartWarning { param($Dialog, $ProcessId) return $null }
    function script:Read-TargetedEmbeddedDialog { param($Entry, $Dialog) return $script:FixtureEmbeddedNames }

    $fullNames = @('Sign in to set up Office', 'Sign in to get started with Office', 'Sign in or create account', 'I have a product key')
    foreach ($complete in @($true, $false)) {
        $folder = Join-Path $Root $(if ($complete) { 'complete' } else { 'incomplete' })
        [void][IO.Directory]::CreateDirectory($folder)
        $script:FixtureEmbeddedNames = $fullNames
        if (-not $complete) {
            $script:FixtureEmbeddedNames = @($fullNames | Where-Object { $_ -ne 'I have a product key' })
        }
        $launcher = [pscustomobject]@{}
        $launcher | Add-Member ScriptMethod WaitForExit { param($TimeoutMilliseconds) return $true }
        $entry = @{ process = Get-Process -Id $OwnerId; session = $folder; launcher = $launcher }
        [CaptureProcesses]::StopCalls = 0
        $caught = $null
        try { Test-TargetedWorkbookBlocker $entry 'opening' }
        catch { $caught = $_.Exception.Message }

        if ($complete) {
            if (-not $caught -or -not $caught.Contains('blocked [office_signin_setup_required]')) {
                throw "Expected explicit Office sign-in blocker, got: $caught"
            }
            $evidence = Get-Content -LiteralPath (Join-Path $folder 'blocking-dialog.json') -Raw | ConvertFrom-Json
            $finish = Get-Content -LiteralPath (Join-Path $folder 'finish.json') -Raw | ConvertFrom-Json
            if ($evidence.kind -ne 'office_signin_setup_required' -or
                $evidence.pid -ne $OwnerId -or $evidence.action -ne 'skip_without_accepting_prompt' -or
                $finish.reason -ne 'office_signin_setup_required' -or -not $finish.complete -or
                [CaptureProcesses]::StopCalls -ne 1) {
                throw 'Office sign-in blocker did not preserve ownership, evidence and cleanup flow.'
            }
        } else {
            if ($caught -or [CaptureProcesses]::StopCalls -ne 0 -or
                (Test-Path -LiteralPath (Join-Path $folder 'finish.json')) -or
                -not (Test-Path -LiteralPath (Join-Path $folder 'unclassified-dialog.json'))) {
                throw 'Incomplete wording must remain unclassified without stopping a process.'
            }
        }
    }
} $root $PID

Write-Output 'PASS: observed embedded Office sign-in wording stops the owned mock flow without consent; incomplete wording stays unclassified.'
Write-Output "Fixtures: $root"
