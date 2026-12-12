param([string]$Destination = (Join-Path $PSScriptRoot '..\build\msvc-runtime\x64'))
$ErrorActionPreference = 'Stop'
# Use the redistributable CRT from the same Visual Studio toolchain used to build.
if (-not $env:VCToolsRedistDir) {
    throw 'VCToolsRedistDir is missing. Initialize the x64 Visual Studio developer environment first.'
}
$root = Join-Path $env:VCToolsRedistDir 'x64'
$crt = @(Get-ChildItem -LiteralPath $root -Directory | Where-Object Name -Match '^Microsoft\.VC\d+\.CRT$')
if ($crt.Count -ne 1) { throw "Expected exactly one x64 redistributable CRT directory in $root" }
# Keep this allowlist synchronized with update_security.rs (worker staging).
$names = @('concrt140.dll','msvcp140.dll','msvcp140_1.dll','msvcp140_2.dll','msvcp140_atomic_wait.dll','msvcp140_codecvt_ids.dll','vccorlib140.dll','vcruntime140.dll','vcruntime140_1.dll','vcruntime140_threads.dll')
$required = @('msvcp140.dll','vcruntime140.dll','vcruntime140_1.dll')
foreach ($name in $required) {
    if (-not (Test-Path -LiteralPath (Join-Path $crt[0].FullName $name) -PathType Leaf)) { throw "Required CRT missing: $name" }
}
$files = @(Get-ChildItem -LiteralPath $crt[0].FullName -File -Filter '*.dll')
foreach ($file in $files) {
    if ($file.Name -notin $names) { throw "Unreviewed CRT library: $($file.Name)" }
    $signature = Get-AuthenticodeSignature -FilePath $file.FullName
    if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch '(^|,\s*)O=Microsoft Corporation(,|$)') {
        throw "Microsoft signature verification failed: $($file.FullName) ($($signature.Status))"
    }
}
New-Item -ItemType Directory -Force -Path $Destination | Out-Null
# Only remove files managed by this script, not unrelated files.
Get-ChildItem -LiteralPath $Destination -File | Where-Object { $_.Name -in $names } | Remove-Item -Force
foreach ($file in $files) {
    Copy-Item -LiteralPath $file.FullName -Destination $Destination -Force
    if ((Get-FileHash -LiteralPath $file.FullName).Hash -ne (Get-FileHash -LiteralPath (Join-Path $Destination $file.Name)).Hash) { throw "CRT copy verification failed: $($file.Name)" }
    Write-Host "CRT: $($file.Name) $($file.VersionInfo.FileVersion)"
}
if (@(Get-ChildItem -LiteralPath $Destination -Force | Where-Object { $_.PSIsContainer -or $_.Name -notin $names }).Count -ne 0) { throw "Unexpected files in CRT staging directory: $Destination" }
