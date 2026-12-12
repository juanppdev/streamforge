param([string]$Iscc = '', [switch]$SkipChecks)
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
function Invoke-Checked { param([string]$Exe,[string[]]$Arguments) & $Exe @Arguments; if ($LASTEXITCODE -ne 0) { throw "$Exe failed ($LASTEXITCODE)" } }
$metadata = cargo metadata --locked --no-deps --format-version 1
if ($LASTEXITCODE -ne 0) { throw 'cargo metadata failed' }
$version = ($metadata | ConvertFrom-Json).packages | Where-Object name -eq 'streamforge-desktop' | Select-Object -ExpandProperty version
if ($version -notmatch '^\d+\.\d+\.\d+(?:-(?:alpha|beta|rc)\.\d+)?$') { throw 'Unsupported release version' }
if (-not $SkipChecks) {
 Invoke-Checked cargo @('fmt','--all','--','--check')
 Invoke-Checked cargo @('check','--locked','--workspace')
 Invoke-Checked cargo @('test','--locked','--workspace')
 Invoke-Checked cargo @('clippy','--locked','--workspace','--all-targets')
}
Invoke-Checked cargo @('build','--release','--locked','-p','streamforge-desktop','--bins')
& (Join-Path $PSScriptRoot 'prepare-msvc-runtime.ps1')
$Iscc = & (Join-Path $PSScriptRoot 'find-inno-setup.ps1') -Iscc $Iscc
Write-Host "Using Inno Setup compiler: $Iscc"
# Remove only known generated distribution files, never arbitrary user files.
if (Test-Path dist) {
    Get-ChildItem dist -File | Where-Object { $_.Name -match '^StreamForge-(Setup|Portable)-.*-x64\.(exe|zip)$' -or $_.Name -in @('SHA256SUMS.txt','update.json','update.json.sig') } | Remove-Item -Force
}
New-Item -ItemType Directory -Force dist | Out-Null
$setup = "StreamForge-Setup-$version-x64.exe"
$portable = "StreamForge-Portable-$version-x64.zip"
Invoke-Checked $Iscc @("/DAppVersion=$version",'installers\windows\streamforge.iss')
$portableFiles = @('target/release/streamforge.exe') + @(Get-ChildItem 'build/msvc-runtime/x64' -File -Filter '*.dll' | Select-Object -ExpandProperty FullName)
Compress-Archive -Path $portableFiles -DestinationPath "dist/$portable" -Force
$hash = (Get-FileHash "dist/$setup" -Algorithm SHA256).Hash.ToLowerInvariant()
$portableHash = (Get-FileHash "dist/$portable" -Algorithm SHA256).Hash.ToLowerInvariant()
@("$hash  $setup", "$portableHash  $portable") | Set-Content dist/SHA256SUMS.txt -Encoding ascii
$channel = if ($version -match '-alpha') {'alpha'} elseif ($version -match '-(beta|rc)') {'beta'} else {'stable'}
@{schema_version=1;version=$version;channel=$channel;platform='windows';arch='x64';installer=@{name=$setup;sha256=$hash;size=(Get-Item "dist/$setup").Length;url="https://github.com/juanppdev/streamforge/releases/download/v$version/$setup"}} | ConvertTo-Json -Depth 4 | Set-Content dist/update.json -Encoding ascii
Write-Host "Built $version in dist"
