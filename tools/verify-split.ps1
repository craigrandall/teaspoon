# Proves the v0.1.20 module split did not change output, and that later releases keep the
# long-standing outputs unchanged.
# Builds tag v0.1.19.1 (pre-split) in a separate worktree, runs both binaries on the same inputs,
# and compares SHA-256 of the raw output bytes. Output is counts only, so it is safe to share.
#
# The PST run ignores whole lines that start with "pst_password=" (the report key added in v0.1.39,
# which the v0.1.19.1 baseline cannot print). Every other byte must match, and the number of
# ignored lines is reported. Use an unprotected PST: v0.1.39 and later refuse a protected PST
# unless TSP_PST_PASSWORD is set, while the old baseline reads it without a password.
#
# Usage (from the repo root, with a clean working tree on the commit under test):
#   .\verify-split.ps1
#   .\verify-split.ps1 -Pst "C:\path\to\tsp-tester.pst"
param(
    [string]$Pst = "C:\dev\csr\main\teaspoon\_NOTES\test-fixtures\golden-psts\tsp-tester.pst",
    [string]$Msgs = "C:\dev\csr\main\teaspoon\_NOTES\test-fixtures\msgs",
    [string]$OldTag = "v0.1.19.1",
    [string]$Work = "C:\dev\csr\main\teaspoon\_NOTES\split-check"
)
$ErrorActionPreference = "Stop"
$repo = (Get-Location).Path
$oldTree = Join-Path (Split-Path $repo -Parent) "teaspoon_$OldTag"

<# "== current commit =="
git describe --tags
git status --short

"== building baseline $OldTag in a worktree =="
if (Test-Path $oldTree) { throw "$oldTree already exists; remove it with: git worktree remove --force `"$oldTree`"" }
git worktree add $oldTree $OldTag | Out-Null
Push-Location $oldTree
cargo build --release
Pop-Location

"== building current =="
cargo build --release #>

$old = Join-Path $oldTree "target\release\tsp.exe"
$new = Join-Path $repo "target\release\tsp.exe"

# Fail early and clearly instead of reporting an empty comparison.
foreach ($p in @($Pst, $Msgs)) {
    if (-not (Test-Path -LiteralPath $p)) { throw "input not found: $p" }
}
foreach ($exe in @($old, $new)) {
    if (-not (Test-Path -LiteralPath $exe)) { throw "binary not found: $exe (build it first)" }
}
New-Item -ItemType Directory -Force $Work | Out-Null

# Byte-exact comparison helpers. Latin-1 maps every byte to one character and back, so removing
# whole lines and re-encoding cannot alter any other byte. With no pattern the hash equals the
# SHA-256 of the raw file.
$latin1 = [Text.Encoding]::GetEncoding(28591)

function Get-LinePattern($prefixes) {
    if (-not $prefixes) { return $null }
    $alts = ($prefixes | ForEach-Object { [regex]::Escape($_) }) -join "|"
    return "(?m)^(?:$alts)[^\r\n]*(?:\r?\n|\z)"
}

function Get-OutputText($path) {
    return $latin1.GetString([IO.File]::ReadAllBytes($path))
}

function Get-FilteredHash($path, $pattern) {
    $text = Get-OutputText $path
    if ($pattern) { $text = [regex]::Replace($text, $pattern, "") }
    $sha = [Security.Cryptography.SHA256]::Create()
    try {
        return -join ($sha.ComputeHash($latin1.GetBytes($text)) | ForEach-Object { $_.ToString("X2") })
    } finally {
        $sha.Dispose()
    }
}

function Get-IgnoredCount($path, $pattern) {
    if (-not $pattern) { return 0 }
    return [regex]::Matches((Get-OutputText $path), $pattern).Count
}

function Run($exe, $tag, $name, $argList) {
    $o = Join-Path $Work "$tag-$name.txt"
    $e = Join-Path $Work "$tag-$name.err.txt"
    Start-Process -FilePath $exe -ArgumentList $argList -RedirectStandardOutput $o `
        -RedirectStandardError $e -NoNewWindow -Wait
}

$runs = @(
    @{ name = "default"; args = "`"$Msgs`"" },
    @{ name = "verify";  args = "--verify `"$Msgs`"" },
    @{ name = "pst";     args = "`"$Pst`""; ignore = @("pst_password=") }
)
foreach ($r in $runs) {
    Run $old "old" $r.name $r.args
    Run $new "new" $r.name $r.args
}

"== results =="
foreach ($r in $runs) {
    $n = $r.name
    $of = Join-Path $Work "old-$n.txt"; $nf = Join-Path $Work "new-$n.txt"
    $oe = Join-Path $Work "old-$n.err.txt"; $ne = Join-Path $Work "new-$n.err.txt"
    $pattern = Get-LinePattern $r.ignore
    $ho = Get-FilteredHash $of $pattern; $hn = Get-FilteredHash $nf $pattern
    $size = (Get-Item $nf).Length
    $lines = (Get-Content $nf).Count
    $errs = (Get-Item $oe).Length + (Get-Item $ne).Length
    if ($size -eq 0) {
        $verdict = "EMPTY (invalid check)"
    } elseif ($ho -ne $hn) {
        $verdict = "DIFFERENT"
    } elseif ($pattern) {
        $verdict = "IDENTICAL (filtered)"
    } else {
        $verdict = "IDENTICAL"
    }
    $line = "{0,-8} {1,-22} bytes={2} lines={3} stderr_bytes={4}" -f $n, $verdict, $size, $lines, $errs
    if ($pattern) { $line += " ignored_lines=$(Get-IgnoredCount $nf $pattern)" }
    $line
    # Only when the new output is empty: show why, so a bad path or a refusal is obvious.
    if ($size -eq 0 -and (Get-Item $ne).Length -gt 0) {
        "         new stderr, first line: " + (Get-Content $ne -TotalCount 1)
    }
}
"-- key lines from the new --verify output --"
Select-String -Path (Join-Path $Work "new-verify.txt") -Pattern "^(files_scanned|structural_gate_violations|rtf_decompressed_bytes_mismatch|embedded_message_class_readable_total)="
"-- password line in the new PST output --"
Select-String -Path (Join-Path $Work "new-pst.txt") -Pattern "^pst_password="

"== cleanup (optional): git worktree remove --force `"$oldTree`" =="
