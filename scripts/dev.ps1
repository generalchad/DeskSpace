<#
.SYNOPSIS
    Builds and runs Plinth for quick manual testing.

.DESCRIPTION
    Stops any Plinth started from this repository's target folder (a
    running instance locks the executable and makes the build fail), builds,
    and runs the app in the foreground. Press Ctrl+C or use the tray menu's
    Exit to stop it; both save the configuration.

    By default the app uses a scratch configuration under
    %TEMP%\plinth-dev, so your real configuration is never touched. The
    scratch file persists between runs; use -Fresh to start over.

.EXAMPLE
    ./scripts/dev.ps1
    Debug build, scratch config, desktop items left in place.

.EXAMPLE
    ./scripts/dev.ps1 -Isolated
    Try welcome in a new, separate scratch folder. The printed path remains
    available for testing a restart with --config.

.EXAMPLE
    ./scripts/dev.ps1 -Fresh -OnTop -Settings
    Start from an empty scratch config, spaces above other windows, settings open.

.EXAMPLE
    ./scripts/dev.ps1 -Check -Release
    Run fmt, clippy, and tests first, then a release build.

.EXAMPLE
    ./scripts/dev.ps1 -Check -Changed -NoRun
    Run fmt and clippy, but test only the crates changed since main and the
    crates that depend on them. Use -Base to compare with another branch.
    The gates still run on the whole workspace before a commit.

.EXAMPLE
    ./scripts/dev.ps1 -RealConfig -- --placement desktop-background
    Use the real configuration and pass extra arguments to Plinth.

.EXAMPLE
    ./scripts/dev.ps1 -Fresh --debug
    Open the debug window. Arguments the script does not know go to
    Plinth, with or without a `--` before them.

.EXAMPLE
    ./scripts/dev.ps1 --OnTop --Debug
    The same switches and flags in either spelling, in any order: a `--Name`
    that names one of this script's switches sets it (`--OnTop`, `--on-top`),
    any other `--PascalCase` flag reaches Plinth as `--kebab-case`, and
    -Debug opens the debug window like `--debug`.
#>
# No positional binding: a bare app flag such as `--debug` would otherwise
# bind to -Verbosity, the first non-switch parameter, and fail as an int.
[CmdletBinding(PositionalBinding = $false)]
param(
    # Build with optimizations.
    [switch]$Release,
    # Delete the scratch configuration before running.
    [switch]$Fresh,
    # Use a new scratch directory without clearing the usual dev profile.
    [switch]$Isolated,
    # Use the real configuration (%APPDATA%) instead of the scratch one.
    [switch]$RealConfig,
    # Keep spaces above other windows so they are visible over your editor.
    [switch]$OnTop,
    # Open the settings window on start.
    [switch]$Settings,
    # Skip welcome on a first launch.
    [switch]$NoIcons,
    # Run cargo fmt, clippy (warnings as errors), and tests before building.
    [switch]$Check,
    # With -Check, test only the crates a change can affect.
    [switch]$Changed,
    # The branch -Changed compares with.
    [string]$Base = 'main',
    # Build only; do not run.
    [switch]$NoRun,
    # Log verbosity: 0 = info, 1 = debug, 2 = trace.
    [ValidateRange(0, 2)]
    [int]$Verbosity = 0,
    # Extra arguments passed to Plinth unchanged.
    [Parameter(ValueFromRemainingArguments)]
    [string[]]$AppArgs
)

$ErrorActionPreference = 'Stop'

# Accept switches written the app's way, and app flags written PowerShell's
# way, so `--OnTop` and `--Debug` work as `-OnTop` and `--debug` do. Done
# first, because switches such as -Release and -Check change the build.
$scriptSwitches = 'Release', 'Fresh', 'Isolated', 'RealConfig', 'OnTop', 'Settings', 'NoIcons', 'Check', 'Changed', 'NoRun'
$passThrough = @()
foreach ($arg in $AppArgs) {
    if ($arg -eq '--') { continue }
    if ($arg -match '^--([A-Za-z][A-Za-z-]*)$') {
        $name = $Matches[1]
        # -eq ignores case, so `--ontop` and `--on-top` both find OnTop.
        $scriptSwitch = $scriptSwitches | Where-Object { $_ -eq ($name -replace '-', '') }
        if ($scriptSwitch) {
            Set-Variable -Name $scriptSwitch -Value ([switch]$true)
            continue
        }
        $arg = '--' + ($name -creplace '(?<=[a-z0-9])([A-Z])', '-$1').ToLowerInvariant()
    }
    $passThrough += $arg
}
# -Debug is PowerShell's own common parameter (from CmdletBinding); without
# this it would be taken silently and Plinth would never see it.
if ($PSBoundParameters.ContainsKey('Debug') -and $passThrough -notcontains '--debug') {
    $passThrough += '--debug'
}

$root = Split-Path -Parent $PSScriptRoot
$profileDir = if ($Release) { 'release' } else { 'debug' }
$exe = Join-Path $root "target\$profileDir\plinth.exe"
if ($Isolated -and ($Fresh -or $RealConfig)) {
    throw 'Use -Isolated on its own without -Fresh or -RealConfig.'
}
$scratchName = if ($Isolated) { 'plinth-dev-' + [guid]::NewGuid().ToString('N') } else { 'plinth-dev' }
$scratchDir = Join-Path $env:TEMP $scratchName
$scratchConfig = Join-Path $scratchDir 'plinth.toml'

function Invoke-Cargo {
    param([string[]]$Arguments)
    Write-Host "> cargo $($Arguments -join ' ')" -ForegroundColor DarkGray
    & cargo @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "cargo $($Arguments[0]) failed with exit code $LASTEXITCODE"
    }
}

function Get-GitLines {
    param([string[]]$Arguments)
    $lines = & git @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "git $($Arguments -join ' ') failed with exit code $LASTEXITCODE"
    }
    @($lines)
}

function Get-ChangedFiles {
    param([string]$BaseBranch)
    $files = @(
        Get-GitLines @('diff', '--name-only', "$BaseBranch...HEAD")
        Get-GitLines @('diff', '--name-only', 'HEAD')
        Get-GitLines @('ls-files', '--others', '--exclude-standard')
    )
    @($files | Where-Object { $_ } | Sort-Object -Unique)
}

function Get-WorkspaceCrates {
    $json = & cargo metadata --format-version 1 --no-deps --locked
    if ($LASTEXITCODE -ne 0) {
        throw "cargo metadata failed with exit code $LASTEXITCODE"
    }
    foreach ($package in ($json | ConvertFrom-Json).packages) {
        $manifestDir = Split-Path -Parent $package.manifest_path
        [pscustomobject]@{
            Name         = $package.name
            Dir          = [IO.Path]::GetRelativePath($root, $manifestDir) -replace '\\', '/'
            Dependencies = @($package.dependencies | Where-Object { $_.path } | ForEach-Object { $_.name })
        }
    }
}

function Test-AffectsEveryCrate {
    param([string]$File)
    $File -in 'Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml' -or $File.StartsWith('.cargo/')
}

function Get-ChangedCrates {
    param([string[]]$Files, [object[]]$Crates)
    if ($Files | Where-Object { Test-AffectsEveryCrate $_ }) {
        return @($Crates.Name)
    }
    @($Crates | Where-Object {
            $prefix = "$($_.Dir)/"
            $Files | Where-Object { $_.StartsWith($prefix) }
        } | ForEach-Object { $_.Name })
}

function Add-Dependents {
    param([string[]]$Names, [object[]]$Crates)
    $affected = @($Names)
    do {
        $added = @($Crates | Where-Object {
                $_.Name -notin $affected -and ($_.Dependencies | Where-Object { $_ -in $affected })
            } | ForEach-Object { $_.Name })
        $affected += $added
    } while ($added)
    $affected
}

function Invoke-AffectedTests {
    param([string]$BaseBranch)
    $crates = @(Get-WorkspaceCrates)
    $changed = Get-ChangedCrates -Files (Get-ChangedFiles $BaseBranch) -Crates $crates
    $affected = @(Add-Dependents -Names $changed -Crates $crates)
    if (-not $affected) {
        Write-Host 'No crate changed; no tests to run.' -ForegroundColor Green
        return
    }
    Write-Host "Testing the affected crates: $($affected -join ', ')" -ForegroundColor Green
    Invoke-Cargo (@('test', '--locked') + @($affected | ForEach-Object { '-p', $_ }))
}

Push-Location $root
try {
    $targetDir = Join-Path $root 'target'
    $running = Get-Process -Name plinth -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -and $_.Path.StartsWith($targetDir, [StringComparison]::OrdinalIgnoreCase) }
    foreach ($process in $running) {
        Write-Host "Stopping Plinth (pid $($process.Id)) so the build can replace it" -ForegroundColor Yellow
        Stop-Process -Id $process.Id -Force
        $process.WaitForExit(5000) | Out-Null
    }

    if ($Check) {
        Invoke-Cargo @('fmt', '--all')
        Invoke-Cargo @('clippy', '--workspace', '--all-targets', '--', '-D', 'warnings')
        if ($Changed) {
            Invoke-AffectedTests $Base
        }
        else {
            Invoke-Cargo @('test', '--workspace')
        }
    }

    $build = @('build', '-p', 'plinth-app')
    if ($Release) { $build += '--release' }
    Invoke-Cargo $build

    if ($NoRun) {
        Write-Host "Built $exe" -ForegroundColor Green
        return
    }

    $arguments = @()
    if (-not $RealConfig) {
        if ($Fresh -and (Test-Path $scratchDir)) {
            Remove-Item -Recurse -Force $scratchDir
        }
        New-Item -ItemType Directory -Force -Path $scratchDir | Out-Null
        $arguments += @('--config', $scratchConfig, '--welcome')
    }
    if ($OnTop) { $arguments += '--on-top' }
    if ($Settings) { $arguments += '--settings' }
    if ($NoIcons) { $arguments += '--no-icons' }
    if ($Verbosity -gt 0) { $arguments += '-' + ('v' * $Verbosity) }
    $arguments += $passThrough

    $configLabel = if ($RealConfig) { 'real config' } else { $scratchConfig }
    Write-Host "Running Plinth ($profileDir, $configLabel). Ctrl+C or tray > Exit to stop." -ForegroundColor Green
    & $exe @arguments
    if ($LASTEXITCODE -ne 0) {
        Write-Host "Plinth exited with code $LASTEXITCODE" -ForegroundColor Red
    }
}
finally {
    Pop-Location
}
