<#
.SYNOPSIS
  ANSI-PST refusal run: runs tsp on a COPY of one ANSI (Outlook 97-2002) PST as inventory,
  --dry-run and export, and records what each mode did. Never modifies the source file.

.DESCRIPTION
  Expected today (plan decisions 19 and 23, v4.46): the export and --dry-run each refuse with exit
  status 2 before anything is staged (AnsiPstRefusal), print nothing on standard output, and leave
  no output directory and no .tsp-tmp. Inventory opens either format through the dyn API; what it
  does on an ANSI file is recorded and only checked for safety (no panic, no crash, no timeout,
  no leak).

  Per run it records: exit status and class (ok, error = 1, refused = 2, loss = 3, PANIC = 101,
  CRASH, TIMEOUT), seconds, stdout and stderr line counts, whether any output mentions the file
  name or the directory (a leak; the text is never printed), whether a panic was reported, and
  what is left in the output directory. Counts only. Exit code of this script: 0 when every
  check passes, 1 otherwise ("Findings: N" says how many).

.EXAMPLE
  cargo build --release
  .\tools\ansi-refusal-run.ps1 -Source <path to the ANSI PST>
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Source,
    [string]$Tsp = '.\target\release\tsp.exe',
    [string]$WorkDir = 'C:\tmp\tsp-ansi',
    [int]$TimeoutSec = 120
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

# ---- preflight ---------------------------------------------------------
if (-not (Test-Path -LiteralPath $Source -PathType Leaf)) { throw 'Source file not found.' }
if (-not (Test-Path -LiteralPath $Tsp -PathType Leaf)) { throw 'tsp executable not found; run: cargo build --release' }
$srcItem = Get-Item -LiteralPath $Source
$Source = $srcItem.FullName
$Tsp = (Resolve-Path -LiteralPath $Tsp).Path
$WorkDir = [IO.Path]::GetFullPath($WorkDir)
if ((Test-Path -LiteralPath $WorkDir) -and (Get-ChildItem -LiteralPath $WorkDir -Force | Select-Object -First 1)) {
    throw 'WorkDir exists and is not empty; choose another -WorkDir or delete it.'
}
$inDir = Join-Path $WorkDir 'in'
$logDir = Join-Path $WorkDir 'logs'
New-Item -ItemType Directory -Force -Path $inDir, $logDir | Out-Null

function Get-Sha([string]$p) { (Get-FileHash -LiteralPath $p -Algorithm SHA256).Hash.ToLowerInvariant() }
$srcShaBefore = Get-Sha $Source
$copy = Join-Path $inDir 'ansi.pst'
Copy-Item -LiteralPath $Source -Destination $copy
"Input: $($srcItem.Length) bytes, SHA-256 $srcShaBefore"

function Test-Leak([string[]]$files, [string[]]$tokens) {
    foreach ($f in $files) {
        if (-not (Test-Path -LiteralPath $f)) { continue }
        $t = [IO.File]::ReadAllText($f)
        foreach ($k in $tokens) {
            if ($k.Length -ge 3 -and $t.IndexOf($k, [StringComparison]::OrdinalIgnoreCase) -ge 0) { return $true }
        }
    }
    return $false
}

function Get-LineCount([string]$f) {
    if (-not (Test-Path -LiteralPath $f)) { return 0 }
    @(Get-Content -LiteralPath $f).Count
}

$leakTokens = @('ansi.pst', $inDir, $WorkDir)
$findings = 0
$rows = @()

foreach ($mode in 'inventory', 'dryrun', 'export') {
    $so = Join-Path $logDir "$mode.out.txt"
    $se = Join-Path $logDir "$mode.err.txt"
    $outDir = Join-Path $WorkDir "out-$mode"
    $arg = '"{0}"' -f $copy
    if ($mode -eq 'dryrun') { $arg += ' --out "{0}" --dry-run' -f $outDir }
    elseif ($mode -eq 'export') { $arg += ' --out "{0}"' -f $outDir }

    $sw = [Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process -FilePath $Tsp -ArgumentList $arg -NoNewWindow -PassThru `
        -RedirectStandardOutput $so -RedirectStandardError $se
    $null = $p.Handle
    $timedOut = -not $p.WaitForExit($TimeoutSec * 1000)
    if ($timedOut) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue; $code = -999 }
    else { $p.WaitForExit(); $code = $p.ExitCode }
    $sw.Stop()

    $class = switch ($code) {
        0 { 'ok' } 1 { 'error' } 2 { 'refused' } 3 { 'loss' } 101 { 'PANIC' } -999 { 'TIMEOUT' }
        default { if ($code -lt 0 -or $code -gt 255) { 'CRASH' } else { 'other' } }
    }
    $errText = if (Test-Path -LiteralPath $se) { [IO.File]::ReadAllText($se) } else { '' }
    $panic = $errText -match 'panicked at'
    $leak = Test-Leak @($so, $se) $leakTokens
    $left = if ($mode -eq 'inventory') { 'n/a' }
            elseif (Test-Path -LiteralPath $outDir) { (@(Get-ChildItem -LiteralPath $outDir -Recurse -Force).Count) }
            else { 0 }

    $bad = @()
    if ($class -in 'PANIC', 'CRASH', 'TIMEOUT', 'other') { $bad += "class $class" }
    if ($panic) { $bad += 'panic text' }
    if ($leak) { $bad += 'leak' }
    if ($mode -in 'dryrun', 'export') {
        # Both refuse an ANSI PST the same way (plan decision 23, option b): exit 2, nothing on
        # standard output, nothing left on disk, and the content-free refusal text.
        if ($class -ne 'refused') { $bad += "$mode exit class is $class, expected refused (2)" }
        if ((Get-LineCount $so) -ne 0) { $bad += "$mode wrote to standard output" }
        if ($left -ne 0) { $bad += "$mode left an output directory or .tsp-tmp" }
        if ($errText -notmatch 'ANSI-format PST') { $bad += "$mode refusal text missing" }
    }
    $findings += $bad.Count
    $rows += [pscustomobject]@{
        Mode = $mode; Exit = $code; Class = $class; Seconds = [Math]::Round($sw.Elapsed.TotalSeconds, 1)
        StdoutLines = (Get-LineCount $so); StderrLines = (Get-LineCount $se); Leak = $leak; Panic = $panic
        Left = $left; Problems = ($bad -join '; ')
    }
}

$rows | Format-Table -AutoSize | Out-String -Width 220 | Write-Host
$srcShaAfter = Get-Sha $Source
if ($srcShaAfter -ne $srcShaBefore) { $findings++; 'Source file changed during the run.' }
"Source SHA-256 unchanged: $($srcShaAfter -eq $srcShaBefore)"
"Findings: $findings"
if ($findings -gt 0) { exit 1 }
