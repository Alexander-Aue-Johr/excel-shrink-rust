$ErrorActionPreference = 'Stop'
$module = Import-Module (Join-Path $PSScriptRoot '../TargetedChartGroups.psm1') -Force -PassThru
& $module {
    function New-Chain {
        return @(
            @{name='Chart 5';id=6;type=3;child=-1;visible=-1;top=916.8;left=0.0;width=405.5;height=257.8;rotation=0.0},
            @{name='Group 4';id=5;type=6;child=0;visible=-1;top=900.7;left=0.0;width=405.5;height=274.0;rotation=0.0}
        )
    }
    $chain = New-Chain
    if ($null -eq (ConvertTo-TargetedChartGroup 'Chart 5' $chain)) { throw 'Valid native ancestry rejected.' }
    $nested = New-Chain
    $nested[1].child = -1
    $nested += @{name='Outer';id=8;type=6;child=0;visible=-1;top=0.0;left=0.0;width=500.0;height=1500.0;rotation=0.0}
    if ($null -eq (ConvertTo-TargetedChartGroup 'Chart 5' $nested)) { throw 'Nested group ancestry rejected.' }
    $mutations = @(
        @{field='id';value=6}, @{field='id';value=-1}, @{field='type';value=3},
        @{field='child';value=-1}, @{field='child';value=$false},
        @{field='visible';value=0}, @{field='visible';value=$true},
        @{field='rotation';value=1.0}, @{field='width';value=0.0},
        @{field='height';value=[double]::NaN}, @{field='top';value=[double]::PositiveInfinity},
        @{field='left';value='0'}, @{field='name';value=''}
    )
    foreach ($mutation in $mutations) {
        $invalid = New-Chain
        $invalid[1][$mutation.field] = $mutation.value
        if ($null -ne (ConvertTo-TargetedChartGroup 'Chart 5' $invalid)) { throw ('Invalid group accepted: ' + $mutation.field) }
    }
    if ($null -ne (ConvertTo-TargetedChartGroup 'Other chart' (New-Chain))) { throw 'Wrong chart identity accepted.' }
    'Two supported ancestry families and 14 counterexamples verified.'
}
