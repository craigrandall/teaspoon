<#
.SYNOPSIS
  Damaged-PST run: builds damaged COPIES of a small PST and runs tsp on each
  (inventory, --dry-run, export, export with --fail-on-loss), then optionally
  sweeps many seeded mid-file corruptions. Never modifies the source file.

.DESCRIPTION
  Variants (all deterministic):
    v0-control    unmodified copy (proves the harness itself works)
    v1-trunc50    first 50% of the bytes
    v2-trunc99    first 99% of the bytes
    v3-midcorrupt 4096 pseudo-random bytes overwritten at 25%, 50% and 75% (seed -Seed, default 42;
                  the offsets are fixed, so the recorded hash stays reproducible)
    v4-hdrcorrupt first 16 bytes zeroed

  Modes per variant: inventory, dryrun, export, exportfail (export plus --fail-on-loss).

  Per run it records: exit status and class (ok, error = 1, refused = 2, loss = 3,
  PANIC = 101, CRASH, TIMEOUT), seconds, stdout and stderr line counts, whether any
  output mentions a path or file name (a leak; the text is never printed), whether a
  panic was reported, and what is left in the output directory. Counts only.

  The --fail-on-loss check is consistency, not a fixture fact: if the plain export exits
  non-zero, exportfail must exit the same; if it exits 0 and printed warning lines on
  standard error, exportfail must exit 3 and have written the archive; if it exits 0
  with no stderr output, exportfail must exit 0.

  Sweep: with -Count N, N more corruptions are built with seeds Seed+1 .. Seed+N and run in
  inventory, dryrun and export. For each seed the random generator picks three offsets
  anywhere in the file (so, unlike v3, a seed can hit the header or the page structures) and
  then the bytes written there; each offset set is recorded in sweep.csv. The summary prints
  the distribution of exit classes and of failed messages and failed attachments in the
  exports, next to the control's counts, and how many exports lost more than the control. A
  seed whose runs show PANIC, CRASH, TIMEOUT, other, a leak, panic text or a dry-run file is
  kept (its input copy, output and logs) for investigation, and every other seed is deleted
  as it goes, so disk use stays at one variant.

.EXAMPLE
  cargo build --release
  .\tools\damaged-pst-run.ps1 -Source <path to the small PST>

.EXAMPLE
  .\tools\damaged-pst-run.ps1 -Source <path> -Count 50          # plus a 50-seed sweep

.EXAMPLE
  .\tools\damaged-pst-run.ps1 -Source <path> -Protected         # password-protected PST
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Source,
    [string]$Tsp = '.\target\release\tsp.exe',
    [string]$WorkDir = 'C:\tmp\tsp-damaged',
    [int]$TimeoutSec = 120,
    [int]$Seed = 42,
    [int]$Count = 0,
    [switch]$Protected
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

# ---- preflight ---------------------------------------------------------
if (-not (Test-Path -LiteralPath $Source -PathType Leaf)) { throw 'Source file not found.' }
if (-not (Test-Path -LiteralPath $Tsp -PathType Leaf)) { throw 'tsp executable not found; run: cargo build --release' }
if ($Count -lt 0) { throw '-Count must not be negative.' }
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

# Fixed offsets (25%, 50%, 75%) by default; with -Random the seed also picks the three offsets.
function New-MidCorrupt([byte[]]$b, [int]$seed, [switch]$Random) {
    $c = $b.Clone()
    $rng = [Random]::new($seed)
    if ($Random) {
        $offsets = @(1..3 | ForEach-Object { $rng.Next(0, $b.Length - 4096 + 1) })
    }
    else {
        $offsets = @(25, 50, 75 | ForEach-Object { [int][Math]::Floor($b.Length * $_ / 100) })
    }
    foreach ($off in $offsets) {
        $len = [Math]::Min(4096, $b.Length - $off)
        $buf = New-Object byte[] $len
        $rng.NextBytes($buf)
        [Array]::Copy($buf, 0, $c, $off, $len)
    }
    [pscustomobject]@{ Bytes = $c; Offsets = ($offsets -join ';') }
}

$hdr = $bytes.Clone()
for ($i = 0; $i -lt 16; $i++) { $hdr[$i] = 0 }

$variants = [ordered]@{
    'v0-control'    = $bytes
    'v1-trunc50'    = (Get-Prefix $bytes ([int][Math]::Floor($n * 0.50)))
    'v2-trunc99'    = (Get-Prefix $bytes ([int][Math]::Floor($n * 0.99)))
    'v3-midcorrupt' = (New-MidCorrupt $bytes $Seed).Bytes
    'v4-hdrcorrupt' = $hdr
}

$inputs = @()
foreach ($name in $variants.Keys) {
    $p = Join-Path $inDir "$name.pst"
    [IO.File]::WriteAllBytes($p, $variants[$name])
    $inputs += [pscustomobject]@{ Variant = $name; Path = $p; Bytes = (Get-Item -LiteralPath $p).Length; Sha256 = (Get-Sha $p); Offsets = '' }
}
"Inputs (size and SHA-256 recorded before any run; mid-file seed $Seed):"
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

# The value of one `key=NUMBER` line in a stdout log, or $null when the line is absent.
function Get-Count([string]$file, [string]$key) {
    $m = [regex]::Match([IO.File]::ReadAllText($file), "(?m)^$key=(\d+)\s*$")
    if ($m.Success) { [int]$m.Groups[1].Value } else { $null }
}

function Get-OutDir([string]$mode, [string]$variant) {
    switch ($mode) {
        'dryrun'     { return Join-Path (Join-Path $WorkDir 'out-dry') $variant }
        'export'     { return Join-Path (Join-Path $WorkDir 'out-exp') $variant }
        'exportfail' { return Join-Path (Join-Path $WorkDir 'out-fol') $variant }
        default      { return $null }
    }
}

function Invoke-Case($case, [string]$mode) {
    $label = "$($case.Variant).$mode"
    $so = Join-Path $logDir "$label.out.txt"
    $se = Join-Path $logDir "$label.err.txt"
    $outDir = Get-OutDir $mode $case.Variant
    $arg = '"{0}"' -f $case.Path
    if ($mode -eq 'dryrun') { $arg += ' --out "{0}" --dry-run' -f $outDir }
    elseif ($mode -eq 'export') { $arg += ' --out "{0}"' -f $outDir }
    elseif ($mode -eq 'exportfail') { $arg += ' --out "{0}" --fail-on-loss' -f $outDir }

    $sw = [Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process -FilePath $Tsp -ArgumentList $arg -NoNewWindow -PassThru `
        -RedirectStandardOutput $so -RedirectStandardError $se
    $null = $p.Handle
    $timedOut = -not $p.WaitForExit($TimeoutSec * 1000)
    if ($timedOut) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue; $code = -999 }
    else { $p.WaitForExit(); $code = $p.ExitCode }   # the no-argument call also waits for the redirected output to be flushed
    $sw.Stop()

    if ($timedOut) { $class = 'TIMEOUT' }
    elseif ($code -eq 0) { $class = 'ok' }
    elseif ($code -eq 1) { $class = 'error' }
    elseif ($code -eq 2) { $class = 'refused' }
    elseif ($code -eq 3) { $class = 'loss' }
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
        Offsets  = $case.Offsets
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
        MsgsFailed = $(if ($mode -in 'export', 'exportfail') { Get-Count $so 'export_messages_failed' })
        AttsFailed = $(if ($mode -in 'export', 'exportfail') { Get-Count $so 'export_attachments_failed' })
    }
}

function Test-Problem($r) {
    $r.Class -in 'PANIC', 'CRASH', 'TIMEOUT', 'other' -or $r.Leak -or $r.Panic -or ($r.Mode -eq 'dryrun' -and $r.OutFiles -gt 0)
}

# ---- run everything ----------------------------------------------------
$sweepRows = New-Object System.Collections.Generic.List[object]
$kept = New-Object System.Collections.Generic.List[string]
try {
    if ($Protected) {
        $s = Read-Host -AsSecureString "crkb password"
        $env:TSP_PST_PASSWORD = [Net.NetworkCredential]::new('', $s).Password
    }
    $rows = foreach ($item in $inputs) {
        foreach ($mode in 'inventory', 'dryrun', 'export', 'exportfail') { Invoke-Case $item $mode }
    }

    for ($i = 1; $i -le $Count; $i++) {
        $sd = $Seed + $i
        $name = "sweep-$sd"
        $path = Join-Path $inDir "$name.pst"
        $dmg = New-MidCorrupt $bytes $sd -Random
        [IO.File]::WriteAllBytes($path, $dmg.Bytes)
        $case = [pscustomobject]@{ Variant = $name; Path = $path; Bytes = $n; Sha256 = ''; Offsets = $dmg.Offsets }
        $mine = @(foreach ($mode in 'inventory', 'dryrun', 'export') { Invoke-Case $case $mode })
        foreach ($m in $mine) { $sweepRows.Add($m) }
        if (@($mine | Where-Object { Test-Problem $_ }).Count -gt 0) {
            $kept.Add($name)
        }
        else {
            Remove-Item -LiteralPath $path -Force
            foreach ($d in 'out-dry', 'out-exp') {
                $o = Join-Path (Join-Path $WorkDir $d) $name
                if (Test-Path -LiteralPath $o) { Remove-Item -LiteralPath $o -Recurse -Force }
            }
            Get-ChildItem -LiteralPath $logDir -Filter "$name.*" | Remove-Item -Force
        }
    }
}
finally {
    Remove-Item Env:TSP_PST_PASSWORD -ErrorAction SilentlyContinue
}

"Results (counts only), part 1 of 2:"
$rows | Format-Table Variant, Mode, Exit, Class, Secs, OutLines, ErrLines, Leak -AutoSize | Out-String -Width 220 | Write-Host
"Results (counts only), part 2 of 2:"
$rows | Format-Table Variant, Mode, Panic, OutDir, OutFiles, TmpLeft, MsgsFailed, AttsFailed -AutoSize | Out-String -Width 220 | Write-Host
$csv = Join-Path $WorkDir 'results.csv'
if ($PSVersionTable.PSVersion.Major -lt 6) { $rows | Export-Csv -LiteralPath $csv -NoTypeInformation }
else { $rows | Export-Csv -LiteralPath $csv }

if ($Count -gt 0) {
    "Sweep: $Count seeds ($($Seed + 1) to $($Seed + $Count)), $($sweepRows.Count) runs. Exit classes by mode:"
    $sweepRows | Group-Object Mode, Class | Sort-Object Name | ForEach-Object { [pscustomobject]@{ ModeAndClass = $_.Name; Runs = $_.Count } } |
        Format-Table -AutoSize | Out-String -Width 120 | Write-Host
    $ctl = @($rows | Where-Object { $_.Variant -eq 'v0-control' -and $_.Mode -eq 'export' })[0]
    $sx = @($sweepRows | Where-Object { $_.Mode -eq 'export' })
    $ran = @($sx | Where-Object { $null -ne $_.MsgsFailed })
    $more = @($ran | Where-Object { $_.MsgsFailed -gt $ctl.MsgsFailed -or $_.AttsFailed -gt $ctl.AttsFailed })
    "Sweep exports: $($ran.Count) reached the export summary, $($sx.Count - $ran.Count) did not (refused or failed before it)."
    "Control (unmodified copy): $($ctl.MsgsFailed) failed message(s), $($ctl.AttsFailed) failed attachment(s). Sweep exports with more failed messages or attachments than the control: $($more.Count) of $($ran.Count)."
    if ($ran.Count -gt 0) {
        "Failed messages and attachments per sweep export:"
        $ran | Group-Object MsgsFailed, AttsFailed | Sort-Object Name | ForEach-Object {
            [pscustomobject]@{ 'MsgsFailed, AttsFailed' = $_.Name; Exports = $_.Count } } |
            Format-Table -AutoSize | Out-String -Width 120 | Write-Host
    }
    "Distinct damage offset sets: $(@($sweepRows | Select-Object -ExpandProperty Offsets -Unique).Count) of $Count seeds."
    "Longest run in the sweep: $(($sweepRows | Measure-Object -Property Secs -Maximum).Maximum) s. Seeds kept for investigation: $($kept.Count)"
    if ($kept.Count -gt 0) { "  " + ($kept -join ', ') }
    $scsv = Join-Path $WorkDir 'sweep.csv'
    if ($PSVersionTable.PSVersion.Major -lt 6) { $sweepRows | Export-Csv -LiteralPath $scsv -NoTypeInformation }
    else { $sweepRows | Export-Csv -LiteralPath $scsv }
}

# ---- findings ----------------------------------------------------------
$findings = New-Object System.Collections.Generic.List[string]
foreach ($r in $rows) {
    $id = "$($r.Variant)/$($r.Mode)"
    if ($r.Class -in 'PANIC', 'CRASH', 'TIMEOUT') { $findings.Add("$id : $($r.Class) (exit $($r.Exit))") }
    if ($r.Class -eq 'other') { $findings.Add("$id : unexpected exit status $($r.Exit)") }
    if ($r.Panic) { $findings.Add("$id : panic text in output") }
    if ($r.Leak) { $findings.Add("$id : output mentions a path or file name") }
    if ($r.Mode -eq 'dryrun' -and $r.OutFiles -gt 0) { $findings.Add("$id : dry run wrote $($r.OutFiles) file(s)") }
    if (($r.Mode -in 'export', 'exportfail') -and ($r.Exit -notin 0, 3) -and ($r.OutFiles -gt 0 -or $r.TmpLeft)) {
        $findings.Add("$id : leftover after a failed export (files=$($r.OutFiles), tmp=$($r.TmpLeft)); review")
    }
    if ($r.Variant -eq 'v0-control' -and $r.Exit -ne 0 -and $r.Mode -ne 'exportfail') { $findings.Add("$id : CONTROL FAILED; the other results are not valid") }
}
foreach ($item in $inputs) {
    $plain = @($rows | Where-Object { $_.Variant -eq $item.Variant -and $_.Mode -eq 'export' })[0]
    $strict = @($rows | Where-Object { $_.Variant -eq $item.Variant -and $_.Mode -eq 'exportfail' })[0]
    if ($plain.Exit -ne 0) { $expected = $plain.Exit }
    elseif ($plain.ErrLines -gt 0) { $expected = 3 }
    else { $expected = 0 }
    if ($strict.Exit -ne $expected) {
        $findings.Add("$($item.Variant)/exportfail : exit $($strict.Exit), expected $expected (plain export exit $($plain.Exit), $($plain.ErrLines) stderr line(s))")
    }
    if ($strict.Exit -eq 3 -and $strict.OutFiles -eq 0) { $findings.Add("$($item.Variant)/exportfail : exit 3 but no archive was written") }
}
foreach ($r in $sweepRows) {
    if (Test-Problem $r) { $findings.Add("$($r.Variant)/$($r.Mode) : sweep problem (class $($r.Class), leak $($r.Leak), panic text $($r.Panic))") }
}

$srcShaAfter = Get-Sha $Source
if ($srcShaAfter -ne $srcShaBefore) { $findings.Add('SOURCE FILE CHANGED during the run') }
"Source SHA-256 unchanged: $($srcShaAfter -eq $srcShaBefore)"
"Findings: $($findings.Count)"
$findings | ForEach-Object { "  $_" }
"Details: results.csv (and sweep.csv) and per-run stdout/stderr logs under the work directory (logs may hold names or paths if a leak was flagged; do not paste them)."
if ($findings.Count -gt 0) { exit 1 } else { exit 0 }
