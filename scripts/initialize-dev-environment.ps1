
$ErrorActionPreference = "Stop"

Write-Host ""
Write-Host "========================================" -ForegroundColor Cyan
Write-Host " StreamForge Development Environment" -ForegroundColor Cyan
Write-Host "========================================" -ForegroundColor Cyan
Write-Host ""

# Locate Visual Studio Installer
$vswhere = Join-Path `
    ${env:ProgramFiles(x86)} `
    "Microsoft Visual Studio\Installer\vswhere.exe"

if (-not (Test-Path -LiteralPath $vswhere)) {
    throw "Visual Studio Installer (vswhere.exe) was not found."
}

# Locate Visual Studio with C++ build tools
$vsPath = & $vswhere `
    -latest `
    -products '*' `
    -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 `
    -property installationPath

if ($LASTEXITCODE -ne 0 -or -not $vsPath) {
    throw "Visual Studio with C++ build tools was not found."
}

Write-Host "[OK] Visual Studio detected" -ForegroundColor Green
Write-Host "     $vsPath"

# Locate Developer PowerShell
$devShellModule = Join-Path `
    $vsPath `
    "Common7\Tools\Microsoft.VisualStudio.DevShell.dll"

if (-not (Test-Path -LiteralPath $devShellModule)) {
    throw "Visual Studio Developer Shell module was not found."
}

# Initialize the current PowerShell session
Import-Module $devShellModule -ErrorAction Stop

Enter-VsDevShell `
    -VsInstallPath $vsPath `
    -SkipAutomaticLocation `
    -DevCmdArguments "-arch=x64 -host_arch=x64"

Write-Host ""
Write-Host "Checking required tools..." -ForegroundColor Cyan

$requiredTools = @(
    "rc.exe",
    "cl.exe",
    "link.exe",
    "cargo.exe",
    "rustc.exe"
)

foreach ($tool in $requiredTools) {

    $command = Get-Command `
        $tool `
        -CommandType Application `
        -ErrorAction SilentlyContinue |
        Select-Object -First 1

    if (-not $command) {
        throw "Required tool not found: $tool"
    }

    Write-Host "[OK] $tool" -ForegroundColor Green
    Write-Host "     $($command.Source)"
}

Write-Host ""
Write-Host "Rust toolchain:" -ForegroundColor Cyan

rustc --version
cargo --version

Write-Host ""
Write-Host "========================================" -ForegroundColor Green
Write-Host " Environment initialized successfully" -ForegroundColor Green
Write-Host "========================================" -ForegroundColor Green
Write-Host ""
