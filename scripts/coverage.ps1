<#
.SYNOPSIS
    Prints line coverage for DeskSpace's pure crates and the least covered files.

.DESCRIPTION
    Runs `cargo llvm-cov` over deskspace-core, deskspace-config,
    deskspace-update, and deskspace-app, then summarizes line coverage per
    crate and lists the least covered source files. Requires `cargo-llvm-cov`
    and the `llvm-tools-preview` rustup component.

.EXAMPLE
    ./scripts/coverage.ps1
    Print per-crate line coverage and the 10 least covered files.

.EXAMPLE
    ./scripts/coverage.ps1 -Under 50
    Also list every measured source file strictly under 50% line coverage.

.EXAMPLE
    ./scripts/coverage.ps1 -Top 20 -All
    Print the 20 least covered files followed by every measured file.
#>
[CmdletBinding()]
param(
    # Number of least covered files to list.
    [ValidateRange(1, 1000)]
    [int]$Top = 10,
    # When greater than 0, also list every measured file strictly under this percentage.
    [ValidateRange(0, 100)]
    [double]$Under = 0,
    # List every measured file sorted by line coverage ascending.
    [switch]$All
)

$ErrorActionPreference = 'Stop'

$cargo = Get-Command cargo -ErrorAction SilentlyContinue
if (-not $cargo) {
    throw "cargo was not found on PATH. Ensure the Rust toolchain is installed and on PATH."
}

$null = & cargo llvm-cov --version 2>&1
if ($LASTEXITCODE -ne 0) {
    throw "cargo-llvm-cov is not available. Install it with 'cargo install cargo-llvm-cov --locked' and ensure the 'llvm-tools-preview' component from rust-toolchain.toml is installed."
}

$repoRoot = Split-Path -Parent $PSScriptRoot
$repoPrefix = ($repoRoot -replace '\\', '/').TrimEnd('/') + '/'
$jsonPath = Join-Path ([IO.Path]::GetTempPath()) "deskspace-coverage-$PID.json"
$crates = @('deskspace-core', 'deskspace-config', 'deskspace-update', 'deskspace-app')

Push-Location $repoRoot
try {
    & cargo llvm-cov `
        -p deskspace-core `
        -p deskspace-config `
        -p deskspace-update `
        -p deskspace-app `
        --exclude-from-report deskspace-platform `
        --locked `
        --json `
        --summary-only `
        --output-path $jsonPath
    if ($LASTEXITCODE -ne 0) {
        exit $LASTEXITCODE
    }

    $report = Get-Content $jsonPath -Raw | ConvertFrom-Json
    $files = @()
    foreach ($entry in $report.data[0].files) {
        $normalized = ($entry.filename -replace '\\', '/')
        if ($normalized.StartsWith($repoPrefix, [System.StringComparison]::OrdinalIgnoreCase)) {
            $rel = $normalized.Substring($repoPrefix.Length)
        } else {
            $rel = $normalized
        }
        if ($rel -match '^crates/(deskspace-core|deskspace-config|deskspace-update|deskspace-app)/src/.+\.rs$') {
            $crate = $Matches[1]
            $covered = [int]$entry.summary.lines.covered
            $count = [int]$entry.summary.lines.count
            $uncovered = $count - $covered
            $percent = if ($count -gt 0) { 100.0 * $covered / $count } else { 100.0 }
            $files += [PSCustomObject]@{
                Crate     = $crate
                Path      = $rel
                Covered   = $covered
                Count     = $count
                Uncovered = $uncovered
                Percent   = $percent
            }
        }
    }

    Write-Output ''
    Write-Output '--- Line coverage by crate ---'
    $totalCovered = 0
    $totalCount = 0
    foreach ($crate in $crates) {
        $crateFiles = $files | Where-Object { $_.Crate -eq $crate }
        $covered = ($crateFiles | Measure-Object -Property Covered -Sum).Sum
        $count = ($crateFiles | Measure-Object -Property Count -Sum).Sum
        if ($null -eq $covered) { $covered = 0 }
        if ($null -eq $count) { $count = 0 }
        $totalCovered += [int]$covered
        $totalCount += [int]$count
        $pct = if ($count -gt 0) { 100.0 * $covered / $count } else { 100.0 }
        Write-Output ('{0,-20} {1,6:F1}%  ({2}/{3} lines)' -f $crate, $pct, $covered, $count)
    }
    $totalPct = if ($totalCount -gt 0) { 100.0 * $totalCovered / $totalCount } else { 100.0 }
    Write-Output ('{0,-20} {1,6:F1}%  ({2}/{3} lines)' -f 'Total', $totalPct, $totalCovered, $totalCount)

    $measured = $files | Where-Object { $_.Count -gt 0 } | Sort-Object `
        @{ Expression = 'Percent'; Ascending = $true }, `
        @{ Expression = 'Uncovered'; Ascending = $false }, `
        @{ Expression = 'Path'; Ascending = $true }

    $shownTop = [Math]::Min($Top, @($measured).Count)
    Write-Output ''
    Write-Output "--- $shownTop least covered files ---"
    foreach ($file in ($measured | Select-Object -First $Top)) {
        Write-Output ('{0,6:F1}%  ({1,5}/{2,-5} lines)  {3}' -f $file.Percent, $file.Covered, $file.Count, $file.Path)
    }

    if ($Under -gt 0) {
        $underFiles = @($measured | Where-Object { $_.Percent -lt $Under })
        Write-Output ''
        Write-Output "--- Files under $Under% ---"
        if ($underFiles.Count -eq 0) {
            Write-Output '(none)'
        } else {
            foreach ($file in $underFiles) {
                Write-Output ('{0,6:F1}%  ({1,5}/{2,-5} lines)  {3}' -f $file.Percent, $file.Covered, $file.Count, $file.Path)
            }
        }
    }

    if ($All) {
        Write-Output ''
        Write-Output '--- All files ---'
        foreach ($file in $measured) {
            Write-Output ('{0,6:F1}%  ({1,5}/{2,-5} lines)  {3}' -f $file.Percent, $file.Covered, $file.Count, $file.Path)
        }
    }
} finally {
    Pop-Location
    if (Test-Path $jsonPath) {
        Remove-Item $jsonPath -Force
    }
}

exit 0
