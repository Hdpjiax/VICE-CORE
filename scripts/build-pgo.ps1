# VICE-CORE LLVM Profile-Guided Optimization (PGO) Build Script
# Requires: `rustup component add llvm-tools` (already installed in toolchain).
#
# Usage:
#   1. Build instrumented larp.exe and deploy it:
#        .\scripts\build-pgo.ps1 -Stage instrument
#   2. Launch GTA VI via ViceCore.exe and play 2-3 minutes (driving + walking).
#      Raw .profraw files are written automatically to C:\Users\Administrator\vice\pgo-data\.
#   3. Merge profiles and build final PGO-optimized + Fat LTO x86-64-v3 larp.exe:
#        .\scripts\build-pgo.ps1 -Stage optimize
param(
    [Parameter(Mandatory = $true)]
    [ValidateSet("instrument", "optimize")]
    [string]$Stage,
    [string]$PgoDir = "C:\Users\Administrator\vice\pgo-data",
    [string]$DeployDir = "C:\Users\Administrator\Downloads\LowVRAM_GTAVI"
)

$ErrorActionPreference = "Stop"
$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot "..")
Set-Location $RepoRoot

New-Item -ItemType Directory -Path $PgoDir -Force | Out-Null

if ($Stage -eq "instrument") {
    Write-Host "[PGO] Cleaning old .profraw/.profdata in $PgoDir..." -ForegroundColor Cyan
    Get-ChildItem $PgoDir -Include "*.profraw", "*.profdata" -Recurse -ErrorAction SilentlyContinue | Remove-Item -Force
    $env:RUSTFLAGS = "-C target-cpu=x86-64-v3 -C profile-generate=$PgoDir"
    Write-Host "[PGO] Building instrumented larp.exe (Fat LTO + x86-64-v3)..." -ForegroundColor Cyan
    cargo build --release --bin larp
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    Copy-Item "$RepoRoot\target\release\larp.exe" "$DeployDir\bin\larp.exe" -Force
    [Environment]::SetEnvironmentVariable("LARP_PGO_FLUSH", "1", "User")
    Write-Host "[PGO] Instrumented larp.exe deployed to $DeployDir\bin\larp.exe (LARP_PGO_FLUSH=1 set)" -ForegroundColor Green
    Write-Host "[PGO] Play GTA VI for 2-3 minutes, close the game cleanly, then run:" -ForegroundColor Yellow
    Write-Host "      .\scripts\build-pgo.ps1 -Stage optimize" -ForegroundColor Yellow
}
elseif ($Stage -eq "optimize") {
    [Environment]::SetEnvironmentVariable("LARP_PGO_FLUSH", $null, "User")
    $sysroot = (rustc --print sysroot).Trim()
    $llvmProfdata = Get-ChildItem "$sysroot\lib\rustlib" -Recurse -Filter "llvm-profdata.exe" | Select-Object -First 1 -ExpandProperty FullName
    if (-not $llvmProfdata) {
        throw "llvm-profdata.exe not found in Rust sysroot. Run: rustup component add llvm-tools"
    }
    $rawFiles = Get-ChildItem $PgoDir -Filter "*.profraw"
    if (-not $rawFiles -or $rawFiles.Count -eq 0) {
        throw "No .profraw files found in $PgoDir. Run -Stage instrument and play 2-3 minutes first."
    }
    $merged = Join-Path $PgoDir "merged.profdata"
    Write-Host "[PGO] Merging $($rawFiles.Count) profile(s) with llvm-profdata..." -ForegroundColor Cyan
    & $llvmProfdata merge -o $merged ($rawFiles | ForEach-Object { $_.FullName })
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    $env:RUSTFLAGS = "-C target-cpu=x86-64-v3 -C profile-use=$merged -C llvm-args=-pgo-warn-missing-function=false"
    Write-Host "[PGO] Building final PGO-optimized larp.exe (Fat LTO + x86-64-v3)..." -ForegroundColor Cyan
    cargo build --release --bin larp
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    Copy-Item "$RepoRoot\target\release\larp.exe" "$DeployDir\bin\larp.exe" -Force
    $hash = (Get-FileHash "$DeployDir\bin\larp.exe" -Algorithm SHA256).Hash
    Write-Host "[PGO] Optimized larp.exe deployed! SHA256: $hash" -ForegroundColor Green
}
