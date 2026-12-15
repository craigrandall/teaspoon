<#
.SYNOPSIS
  Damaged-PST run: builds damaged COPIES of a small PST and runs tsp on each
  (inventory, --dry-run, export). Never modifies the source file.

.DESCRIPTION
  Variants (all deterministic, fixed seed):
    v0-control    unmodified copy (proves the harness itself works)
    v1-trunc50    first 50% of the bytes
    v2-trunc99    first 99% of the bytes
    v3-midcorrupt 4096 pseudo-random bytes overwritten at 25%, 50% and 75%
    v4-hdrcorrupt first 16 bytes zeroed

  Per variant and mode it records: exit status and class, seconds, stdout and
  stderr line counts, whether any output mentions a path or file name (a leak;
  the text itself is never printed), whether a panic was reported, and what is
  left in the output directory. Output is counts only.

.EXAMPLE
  cargo build --release
  .\tools\damaged-pst-run.ps1 -Source <path to the small PST>

.EXAMPLE
  .\tools\damaged-pst-run.ps1 -Source <path> -Protected    # password-protected PST
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Source,
    [string]$Tsp = '.\target\release\tsp.exe',
    [string]$WorkDir = 'C:\tmp\tsp-damaged',
    [int]$TimeoutSec = 120,
    [switch]$Protected
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

# ---- preflight ---------------------------------------------------------
if (-not (Test-Path -LiteralPath $Source -PathType Leaf)) { throw 'Source file not found.' }
if (-not (Test-Path -LiteralPath $Tsp -PathType Leaf)) { throw 'tsp executable not found; run: cargo build --release' }
$srcItem = Get-Item -LiteralPath $Source
if ($srcItem.Length -gt 256MB) { throw 'Source is over 256 MB; use a small fixture (the script loads it into memory).' }
if ($srcItem.Length -lt 16384) { throw 'Source is under 16 KB; too small for meaningful damage.' }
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

# ---- build the variants ------------------------------------------------
$bytes = [IO.File]::ReadAllBytes($Source)
$n = $bytes.Length

function Get-Prefix([byte[]]$b, [int]$len) {
    $t = New-Object byte[] $len
    [Array]::Copy($b, $t, $len)
    , $t
}

$mid = $bytes.Clone()
$rng = [Random]::new(42)
foreach ($pct in 25, 50, 75) {
    $off = [int][Math]::Floor($n * $pct / 100)
    $len = [Math]::Min(4096, $n - $off)
    $buf = New-Object byte[] $len
    $rng.NextBytes($buf)
    [Array]::Copy($buf, 0, $mid, $off, $len)
}
$hdr = $bytes.Clone()
for ($i = 0; $i -lt 16; $i++) { $hdr[$i] = 0 }

$variants = [ordered]@{
    'v0-control'    = $bytes
    'v1-trunc50'    = (Get-Prefix $bytes ([int][Math]::Floor($n * 0.50)))
    'v2-trunc99'    = (Get-Prefix $bytes ([int][Math]::Floor($n * 0.99)))
    'v3-midcorrupt' = $mid
    'v4-hdrcorrupt' = $hdr
}

$inputs = @()
foreach ($name in $variants.Keys) {
    $p = Join-Path $inDir "$name.pst"
    [IO.File]::WriteAllBytes($p, $variants[$name])
    $inputs += [pscustomobject]@{ Variant = $name; Path = $p; Bytes = (Get-Item -LiteralPath $p).Length; Sha256 = (Get-Sha $p) }
}
"Inputs (size and SHA-256 recorded before any run):"
$inputs | Select-Object Variant, Bytes, Sha256 | Format-Table -AutoSize | Out-String -Width 200 | Write-Host

# ---- run helper --------------------------------------------------------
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

function Invoke-Case($case, [string]$mode) {
    $label = "$($case.Variant).$mode"
    $so = Join-Path $logDir "$label.out.txt"
    $se = Join-Path $logDir "$label.err.txt"
    $outDir = $null
    $arg = '"{0}"' -f $case.Path
    if ($mode -eq 'dryrun') {
        $outDir = Join-Path $WorkDir "out-dry\$($case.Variant)"
        $arg += ' --out "{0}" --dry-run' -f $outDir
    }
    elseif ($mode -eq 'export') {
        $outDir = Join-Path $WorkDir "out-exp\$($case.Variant)"
        $arg += ' --out "{0}"' -f $outDir
    }

    $sw = [Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process -FilePath $Tsp -ArgumentList $arg -NoNewWindow -PassThru `
        -RedirectStandardOutput $so -RedirectStandardError $se
    $null = $p.Handle
    $timedOut = -not $p.WaitForExit($TimeoutSec * 1000)
    if ($timedOut) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue; $code = -999 }
    else { $code = $p.ExitCode }
    $sw.Stop()

    if ($timedOut) { $class = 'TIMEOUT' }
    elseif ($code -eq 0) { $class = 'ok' }
    elseif ($code -eq 1) { $class = 'error' }
    elseif ($code -eq 2) { $class = 'refused' }
    elseif ($code -eq 101) { $class = 'PANIC' }
    elseif ($code -lt 0 -or $code -gt 255) { $class = 'CRASH' }
    else { $class = 'other' }

    $tokens = @($case.Path, (Split-Path -Leaf $case.Path), $Source, (Split-Path -Leaf $Source), $WorkDir)
    if ($outDir) { $tokens += $outDir }
    $tokens += ($tokens | ForEach-Object { $_.Replace('\', '/') })
    $leak = Test-Leak @($so, $se) $tokens
    $all = ([IO.File]::ReadAllText($so)) + ([IO.File]::ReadAllText($se))
    $panic = ($all -match 'panicked at') -or ($all -match 'RUST_BACKTRACE')

    $exists = $false; $files = 0; $tmp = $false
    if ($outDir) {
        $exists = Test-Path -LiteralPath $outDir
        if ($exists) { $files = @(Get-ChildItem -LiteralPath $outDir -Recurse -Force -File).Count }
        $tmp = Test-Path -LiteralPath (Join-Path $outDir '.tsp-tmp')
    }

    [pscustomobject]@{
        Variant  = $case.Variant
        Mode     = $mode
        Exit     = $code
        Class    = $class
        Secs     = [Math]::Round($sw.Elapsed.TotalSeconds, 1)
        OutLines = @([IO.File]::ReadAllLines($so)).Count
        ErrLines = @([IO.File]::ReadAllLines($se)).Count
        Leak     = $leak
        Panic    = $panic
        OutDir   = $exists
        OutFiles = $files
        TmpLeft  = $tmp
    }
}

# ---- run everything ----------------------------------------------------
try {
    if ($Protected) {
        $s = Read-Host -AsSecureString "crkb password"
        $env:TSP_PST_PASSWORD = [Net.NetworkCredential]::new('', $s).Password
    }
    $rows = foreach ($item in $inputs) {
        foreach ($mode in 'inventory', 'dryrun', 'export') { Invoke-Case $item $mode }
    }
}
finally {
    Remove-Item Env:TSP_PST_PASSWORD -ErrorAction SilentlyContinue
}

"Results (counts only), part 1 of 2:"
$rows | Format-Table Variant, Mode, Exit, Class, Secs, OutLines, ErrLines, Leak -AutoSize | Out-String -Width 220 | Write-Host
"Results (counts only), part 2 of 2:"
$rows | Format-Table Variant, Mode, Panic, OutDir, OutFiles, TmpLeft -AutoSize | Out-String -Width 220 | Write-Host
$csv = Join-Path $WorkDir 'results.csv'
if ($PSVersionTable.PSVersion.Major -lt 6) { $rows | Export-Csv -LiteralPath $csv -NoTypeInformation }
else { $rows | Export-Csv -LiteralPath $csv }

# ---- findings ----------------------------------------------------------
$findings = New-Object System.Collections.Generic.List[string]
foreach ($r in $rows) {
    $id = "$($r.Variant)/$($r.Mode)"
    if ($r.Class -in 'PANIC', 'CRASH', 'TIMEOUT') { $findings.Add("$id : $($r.Class) (exit $($r.Exit))") }
    if ($r.Panic) { $findings.Add("$id : panic text in output") }
    if ($r.Leak) { $findings.Add("$id : output mentions a path or file name") }
    if ($r.Mode -eq 'dryrun' -and $r.OutFiles -gt 0) { $findings.Add("$id : dry run wrote $($r.OutFiles) file(s)") }
    if ($r.Mode -eq 'export' -and $r.Exit -ne 0 -and ($r.OutFiles -gt 0 -or $r.TmpLeft)) {
        $findings.Add("$id : leftover after a failed export (files=$($r.OutFiles), tmp=$($r.TmpLeft)); review")
    }
    if ($r.Variant -eq 'v0-control' -and $r.Exit -ne 0) { $findings.Add("$id : CONTROL FAILED; the other results are not valid") }
}

$srcShaAfter = Get-Sha $Source
if ($srcShaAfter -ne $srcShaBefore) { $findings.Add('SOURCE FILE CHANGED during the run') }
"Source SHA-256 unchanged: $($srcShaAfter -eq $srcShaBefore)"
"Findings: $($findings.Count)"
$findings | ForEach-Object { "  $_" }
"Details: results.csv and per-run stdout/stderr logs under the work directory (logs may hold names or paths if a leak was flagged; do not paste them)."
if ($findings.Count -gt 0) { exit 1 } else { exit 0 }
