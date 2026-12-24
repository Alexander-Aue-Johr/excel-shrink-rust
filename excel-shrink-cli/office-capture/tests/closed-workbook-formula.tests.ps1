param()
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Add-Type -Path (Join-Path $PSScriptRoot '../ClosedWorkbookFormula.cs')
$sheets = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
foreach ($sheet in @('Sheet1', 'All Samples', "O'Brien")) { [void]$sheets.Add($sheet) }

$accepted = @(
    'K316+L316',
    'COUNTIF(E4:E430,">0")',
    'STDEVA(IF(E4:E430>0,E4:E430))',
    'SUM($A$1,Sheet1!B2,''All Samples''!C3)',
    'IF(TRUE,1E-3,.5)',
    'COUNTIF(A1:A2,"CELL(""filename"")")',
    '''O''''Brien''!$XFD$1048576',
    'FREQUENCY(A1:A3,{1,2,3})'
)
$rejected = @(
    'CELL("filename")', 'INFO("directory")', 'INDIRECT("A1")',
    'GET.CELL(1,A1)', 'EVALUATE("1")', 'CALL("library")',
    'MyUdf(A1)', 'SUM(CustomName)', '_xlfn.SINGLE(A1)',
    '[external.xlsx]Sheet1!A1', '''[external.xlsx]Sheet1''!A1',
    'UnknownSheet!A1', '''All Samples''!CustomName',
    'XFE1', 'A1048577', 'SUM(A1', 'SUM(A1})',
    'SUM(A1)#', 'A1@', 'SUM(A1) + α', 'Sheet1!',
    'SUM(A1,"unclosed)', 'SUM(A1,''unclosed)', ''
)
foreach ($formula in $accepted) {
    if (-not [ClosedWorkbookFormula]::HasOnlyClosedDependencies($formula, $sheets)) {
        throw "Expected closed dependencies: $formula"
    }
}
foreach ($formula in $rejected) {
    if ([ClosedWorkbookFormula]::HasOnlyClosedDependencies($formula, $sheets)) {
        throw "Accepted unknown dependency: $formula"
    }
}
Write-Output "Closed formula dependency tests passed: $($accepted.Count) accepted, $($rejected.Count) rejected."
