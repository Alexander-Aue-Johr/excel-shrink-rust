param(
    [Parameter(Mandatory=$true)][string]$SourceWrapper,
    [Parameter(Mandatory=$true)][string]$PinnedWrapper
)
$ErrorActionPreference = 'Stop'

function Read-WrapperAst {
    param([string]$Path)
    $tokens = $null
    $errors = $null
    $ast = [Management.Automation.Language.Parser]::ParseFile($Path, [ref]$tokens, [ref]$errors)
    if ($errors.Count -ne 0) { throw "Wrapper has syntax errors: $Path" }
    return $ast
}

function Read-ReferenceArguments {
    param($Ast, [bool]$Observe)
    $branches = @($Ast.FindAll({
        param($node)
        $node -is [Management.Automation.Language.IfStatementAst] -and
            $node.Clauses[0].Item1.Extent.Text -eq '$ReferencePlan' -and
            $node.Clauses[0].Item2.Extent.Text.Contains('regression reference-compare')
    }, $true))
    if ($branches.Count -ne 1) { throw 'Expected one reference argument branch.' }
    $body = $branches[0].Clauses[0].Item2.Extent.Text
    $body = [ScriptBlock]::Create($body.Substring(1, $body.Length - 2))
    $Original = 'a.xlsx'
    $Default = 'b.xlsx'
    $Output = 'result'
    $ReferencePlan = 'plan.json'
    $CheckPerformance = $false
    $SerialCaptures = $false
    $PrepareArtifactsOnly = $false
    $ObserveHiddenTailAliases = $Observe
    # Execute only the argument-building AST block, never the launcher itself.
    . $body
    return $arguments
}

function Test-ReferenceGuard {
    param($Ast)
    $guards = @($Ast.FindAll({
        param($node)
        $node -is [Management.Automation.Language.IfStatementAst] -and
            $node.Clauses[0].Item1.Extent.Text -eq '$ObserveHiddenTailAliases -and -not $ReferencePlan'
    }, $true))
    if ($guards.Count -ne 1) { throw 'Expected one explicit reference-only guard.' }
    $imports = @($Ast.FindAll({
        param($node)
        $node -is [Management.Automation.Language.CommandAst] -and
            $node.GetCommandName() -eq 'Import-Module'
    }, $true))
    if ($imports.Count -eq 0 -or $guards[0].Extent.StartOffset -ge $imports[0].Extent.StartOffset) {
        throw 'Reference-only guard must run before module or native initialization.'
    }
    $guard = [ScriptBlock]::Create($guards[0].Extent.Text)
    $ObserveHiddenTailAliases = $true
    $ReferencePlan = $null
    try { . $guard }
    catch {
        if ($_.Exception.Message -eq 'Hidden-tail observations require an explicit reference plan.') {
            return
        }
        throw
    }
    throw 'Observer was accepted without a reference plan.'
}

$sourceAst = Read-WrapperAst $SourceWrapper
$pinnedAst = Read-WrapperAst $PinnedWrapper
foreach ($ast in @($sourceAst, $pinnedAst)) {
    $parameter = @($ast.ParamBlock.Parameters | Where-Object {
        $_.Name.VariablePath.UserPath -eq 'ObserveHiddenTailAliases'
    })
    if ($parameter.Count -ne 1) { throw 'Observer switch is missing or ambiguous.' }
    $ordinary = Read-ReferenceArguments $ast $false
    $observed = Read-ReferenceArguments $ast $true
    if ($ordinary.Contains('--observe-hidden-tail-aliases')) { throw 'Observer must be opt-in.' }
    if ($observed -ne ($ordinary + ' --observe-hidden-tail-aliases')) {
        throw 'Observer changed unrelated reference arguments.'
    }
    Test-ReferenceGuard $ast
}
if ((Read-ReferenceArguments $sourceAst $true) -ne (Read-ReferenceArguments $pinnedAst $true)) {
    throw 'Source and pinned wrappers disagree on observer arguments.'
}
Write-Output 'Source and pinned wrapper observer controls passed; no native process launched.'
