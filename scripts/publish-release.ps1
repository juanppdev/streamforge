$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
function Git { & git.exe @args; if ($LASTEXITCODE -ne 0) { throw 'git failed' } }
if (Git status --porcelain) { throw 'Commit all changes first' }
if ((Git branch --show-current) -ne 'main') { throw 'Expected main branch' }
Git fetch origin --tags
$m = cargo metadata --locked --no-deps --format-version 1
if ($LASTEXITCODE -ne 0) { throw 'cargo metadata failed' }
$v = ($m | ConvertFrom-Json).packages | Where-Object name -eq 'streamforge-desktop' | Select-Object -ExpandProperty version
$tag = "v$v"
if (Git tag --list $tag) { throw "Tag $tag already exists" }
if ((Git rev-parse HEAD) -ne (Git rev-parse origin/main)) { throw 'Push main first' }
Git tag -a $tag -m "StreamForge $v"
Git push origin $tag
