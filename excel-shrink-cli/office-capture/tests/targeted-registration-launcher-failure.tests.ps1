$ErrorActionPreference = 'Stop'
$temporaryRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
$root = Join-Path $temporaryRoot ('registration-launcher-test-' + [Guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($root)
$identity = [Guid]::NewGuid().ToString()
$previousIdentity = $env:EXCEL_SHRINK_TEST_REGISTRATION_ID
$previousPool = $env:EXCEL_SHRINK_WEBVIEW_PROFILE_POOL
$previousOwner = $env:EXCEL_SHRINK_CAPTURE_REGISTRATION_OWNER
$env:EXCEL_SHRINK_TEST_REGISTRATION_ID = $identity
$env:EXCEL_SHRINK_WEBVIEW_PROFILE_POOL = $null
$env:EXCEL_SHRINK_CAPTURE_REGISTRATION_OWNER = 'inherited-parent-value'
$key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Software\Microsoft\Office\16.0\WEF\Developer', $true)
try {
    $binary = Join-Path $root 'registration-failure-fixture.exe'
    $source = @'
using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using System.Web.Script.Serialization;
using Microsoft.Win32;

public static class RegistrationFailureFixture
{
    public static int Main(string[] arguments)
    {
        int index = Array.IndexOf(arguments, "--output");
        if (index < 0 || index + 1 >= arguments.Length) return 20;
        string output = arguments[index + 1];
        string owner = Environment.GetEnvironmentVariable("EXCEL_SHRINK_CAPTURE_REGISTRATION_OWNER");
        Guid parsed;
        if (!Guid.TryParseExact(owner, "N", out parsed)) return 21;
        string identity = Environment.GetEnvironmentVariable("EXCEL_SHRINK_TEST_REGISTRATION_ID");
        string session = Path.Combine(output, "resident-O-fixture", "session");
        Directory.CreateDirectory(session);
        string manifest = Path.Combine(session, "one-manifest.xml");
        File.WriteAllText(manifest, "fixture only; never opened by Excel");
        using (RegistryKey key = Registry.CurrentUser.CreateSubKey(@"Software\Microsoft\Office\16.0\WEF\Developer"))
        {
            if (key.GetValue(identity) != null) return 22;
            var journal = new Dictionary<string, object> {
                {"id", identity}, {"manifest", manifest}, {"previous_exists", false},
                {"previous_value", null}, {"previous_kind", null}, {"registration_owner", owner}
            };
            byte[] bytes = Encoding.UTF8.GetBytes(new JavaScriptSerializer().Serialize(journal));
            using (var stream = new FileStream(Path.Combine(session, "addin-registration-fixture.json"), FileMode.CreateNew))
            {
                stream.Write(bytes, 0, bytes.Length);
                stream.Flush(true);
            }
            key.SetValue(identity, manifest, RegistryValueKind.String);
        }
        // No resident, Excel, WebView, profile lease or successful comparison is
        // fabricated. The real wrapper must reach its owned-job termination path.
        File.WriteAllText(Path.Combine(output, "fixture-created.json"), "{}");
        return 9;
    }
}
'@
    Add-Type -TypeDefinition $source -ReferencedAssemblies 'System.Web.Extensions' `
        -OutputAssembly $binary -OutputType ConsoleApplication
    $output = Join-Path $root 'comparison'
    $observatory = Join-Path $root 'observatory'
    [void][IO.Directory]::CreateDirectory($observatory)
    $shell = Join-Path $env:SystemRoot 'System32/WindowsPowerShell/v1.0/powershell.exe'
    $arguments = @('-STA', '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File',
        (Join-Path $PSScriptRoot '../run-targeted-comparison.ps1'),
        '-Binary', $binary, '-Original', (Join-Path $root 'unused-original.xlsx'),
        '-Default', (Join-Path $root 'unused-default.xlsx'), '-Output', $output,
        '-ObservatoryGroup', $observatory, '-OperationTimeoutSeconds', '10', '-CaptureIdleTimeoutSeconds', '10')
    $previousPreference = $ErrorActionPreference
    try {
        # Windows PowerShell wraps expected child stderr in NativeCommandError.
        # Inspect the deliberate failure rather than terminating the test there.
        $ErrorActionPreference = 'Continue'
        $log = & $shell @arguments 2>&1
        $childExit = $LASTEXITCODE
    } finally { $ErrorActionPreference = $previousPreference }
    if ($childExit -eq 0) { throw 'Deliberate fixture failure was reported as success.' }
    if (-not [IO.File]::Exists((Join-Path $output 'fixture-created.json'))) { throw 'Fixture did not reach registration.' }
    if ($null -ne $key.GetValue($identity)) { throw 'No-lease launcher failure left its own registration installed.' }
    if ($env:EXCEL_SHRINK_CAPTURE_REGISTRATION_OWNER -cne 'inherited-parent-value') { throw 'Child changed parent ownership environment.' }
    $journal = [IO.File]::ReadAllText((Join-Path $output 'resident-O-fixture/session/addin-registration-fixture.json')) | ConvertFrom-Json
    $parsed = [Guid]::Empty
    if (-not [Guid]::TryParseExact($journal.registration_owner, 'N', [ref]$parsed)) { throw 'Launcher did not supply a fresh owner token.' }
    Write-Output 'PASS: real owned launcher nonzero exit restores its registration with no profile lease; no Excel or WebView was started.'
} finally {
    $key.DeleteValue($identity, $false)
    $key.Dispose()
    $env:EXCEL_SHRINK_TEST_REGISTRATION_ID = $previousIdentity
    $env:EXCEL_SHRINK_WEBVIEW_PROFILE_POOL = $previousPool
    $env:EXCEL_SHRINK_CAPTURE_REGISTRATION_OWNER = $previousOwner
    $resolved = [IO.Path]::GetFullPath($root)
    if (-not $resolved.StartsWith($temporaryRoot, [StringComparison]::OrdinalIgnoreCase) -or
        [IO.Path]::GetFileName($resolved) -notmatch '^registration-launcher-test-[0-9a-f]{32}$') {
        throw 'Unexpected launcher fixture cleanup path.'
    }
    Remove-Item -LiteralPath $resolved -Recurse -Force
}
