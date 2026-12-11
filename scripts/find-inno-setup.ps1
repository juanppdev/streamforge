param([string]$Iscc = '')
$ErrorActionPreference = 'Stop'
if ($Iscc) {
    if (-not (Test-Path -LiteralPath $Iscc -PathType Leaf)) { throw "Invalid ISCC path: $Iscc" }
    return (Resolve-Path -LiteralPath $Iscc).Path
}
$command = Get-Command ISCC.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
if ($command) { return $command.Source }
$roots = @($env:ProgramFiles, ${env:ProgramFiles(x86)}, "$env:LOCALAPPDATA\Programs") | Where-Object { $_ } | Select-Object -Unique
foreach ($version in @(7,6)) {
    foreach ($root in $roots) {
        $candidate = Join-Path $root "Inno Setup $version\ISCC.exe"
        if (Test-Path -LiteralPath $candidate -PathType Leaf) { return $candidate }
    }
}
throw 'Inno Setup 6 or 7 not found. Supply -Iscc.'
