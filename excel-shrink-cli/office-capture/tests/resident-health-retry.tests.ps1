$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$tokens = $null
$parseErrors = $null
$source = Join-Path $PSScriptRoot '../resident.ps1'
$ast = [Management.Automation.Language.Parser]::ParseFile($source, [ref]$tokens, [ref]$parseErrors)
if ($parseErrors.Count) { throw 'Resident launcher has syntax errors.' }
$function = $ast.FindAll({param($node)
    $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq 'Read-HostHealth'
}, $false)
. ([scriptblock]::Create($function.Extent.Text))

$controlUrl = 'http://127.0.0.1:1'
$healthSampleClock = @{ElapsedMilliseconds=0}
function Reset-Fixture {
    $script:calls = 0
    $script:resourceChecks = 0
    $script:waits = 0
    $script:events = 0
    $script:failures = 0
    $script:guardFailure = $false
    $script:status = [Net.WebExceptionStatus]::Timeout
    $script:healthy = @{ok=$true;errors=@();clients=@()}
}
function Invoke-RestMethod {
    param($Uri, $TimeoutSec)
    $script:calls++
    if ($TimeoutSec -ne 5) { throw 'Health request lost its timeout.' }
    if ($script:failures -gt 0) {
        $script:failures--
        throw [Net.WebException]::new('Synthetic transport failure', $script:status)
    }
    return $script:healthy
}
function Update-Resources {
    $script:resourceChecks++
    if ($script:guardFailure) { throw 'Synthetic RAM reserve failure' }
}
function Start-Sleep { param($Milliseconds) $script:waits++ }
function Add-SessionEvent { param($Type,$Client,$Details) $script:events++ }
function Update-ClientActivity { param($Health) }
function Update-ClientReadySamples { param($Health) }
function Assert($Condition, $Message) { if (-not $Condition) { throw $Message } }

Reset-Fixture
$null = Read-HostHealth
Assert ($calls -eq 1 -and $waits -eq 0) 'Healthy requests gained retries.'

Reset-Fixture
$failures = 1
$result = Read-HostHealth
Assert ($result.ok -and $calls -eq 2 -and $resourceChecks -eq 1 -and $events -eq 1) 'Transient timeout did not recover with an active guard.'

Reset-Fixture
$failures = 10
$status = [Net.WebExceptionStatus]::ReceiveFailure
$failed = $false
try { $null = Read-HostHealth } catch [Net.WebException] { $failed = $true }
Assert ($failed -and $calls -eq 3 -and $resourceChecks -eq 2) 'Persistent failure exceeded its bounded attempts.'

Reset-Fixture
$failures = 1
$status = [Net.WebExceptionStatus]::ProtocolError
$failed = $false
try { $null = Read-HostHealth } catch [Net.WebException] { $failed = $true }
Assert ($failed -and $calls -eq 1 -and $waits -eq 0) 'Protocol errors became successful fallbacks.'

Reset-Fixture
$failures = 1
$guardFailure = $true
$message = ''
try { $null = Read-HostHealth } catch { $message = $_.Exception.Message }
Assert ($message -eq 'Synthetic RAM reserve failure' -and $calls -eq 1) 'Health retries suppressed the memory guard.'

Reset-Fixture
$healthy.errors = @('Synthetic client failure')
$message = ''
try { $null = Read-HostHealth } catch { $message = $_.Exception.Message }
Assert ($message -like 'Resident client error:*' -and $calls -eq 1) 'A native client error was retried or hidden.'
Write-Output 'Resident health retry tests passed'
