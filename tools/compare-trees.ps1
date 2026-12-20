# compare-trees.ps1
#
# Compares two exported archives file by file and prints counts only (never a name, subject, or
# path). Made for "does the new build write the same archive as the old one": every file must
# exist on both sides with the same size and SHA-256, except that the root folder.json may differ
# in "tool_version" alone (the version string is the one thing a version bump changes). Exit code
# 0 when the trees match on that rule, 1 otherwise, 2 when an input directory is missing.
#
# Usage:
#
#   .\compare-trees.ps1 -Old <old archive root> -New <new archive root>
#
# Each argument is the archive directory: the one that holds the root folder.json, which is the
# directory named after the source INSIDE the --out directory, not the --out directory itself
# (the script stops with exit code 2 if either has no folder.json at its top). Compare exports
# made at output roots of the same length: the root folder.json also records values that depend
# on the root's length, and the tree hash depends on it too.
#
# Output (one line):
#   files_old files_new only_old only_new differing_other_than_root unhashed root_state
#   root_differs_only_in_tool_version result
# root_state is identical, tool_version_only, differs_otherwise or missing. A file that cannot be
# hashed is counted in unhashed and is not treated as equal: result is pass only when unhashed is 0.
#
# What it does not compare: empty directories, file times, and anything but file contents and
# relative paths. It finds names that differ only by case as one name (NTFS does).

param(
    [Parameter(Mandatory = $true)][string]$Old,
    [Parameter(Mandatory = $true)][string]$New
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

foreach ($d in @($Old, $New)) {
    if (-not (Test-Path -LiteralPath $d -PathType Container)) { Write-Output 'result=fail input_directory_missing'; exit 2 }
}

# Absolute, without a trailing separator, so that a file's key is its path below the root.
function Get-Root($p) { ([System.IO.Path]::GetFullPath((Convert-Path -LiteralPath $p))).TrimEnd('\', '/') }

# Relative path (with its leading separator) -> file, for every file below the root, hidden ones included.
function Get-Index($root) {
    $h = @{}
    Get-ChildItem -LiteralPath $root -Recurse -File -Force -ErrorAction Stop |
        ForEach-Object { $h[$_.FullName.Substring($root.Length)] = $_ }
    $h
}

# SHA-256, or $null when the file cannot be read (counted, never silently equal).
function Get-Sha($path) {
    try { (Get-FileHash -LiteralPath $path -Algorithm SHA256 -ErrorAction Stop).Hash } catch { $null }
}

$oldRoot = Get-Root $Old
$newRoot = Get-Root $New
$a = Get-Index $oldRoot
$b = Get-Index $newRoot

# Both arguments must be archive roots; otherwise the comparison below would only look like a mismatch.
$rootName = [System.IO.Path]::DirectorySeparatorChar + 'folder.json'
if (-not $a.ContainsKey($rootName) -or -not $b.ContainsKey($rootName)) {
    Write-Output ('result=fail root_folder_json_not_at_top old={0} new={1} (pass the archive directory inside --out)' -f $a.ContainsKey($rootName), $b.ContainsKey($rootName))
    exit 2
}

$onlyOld = @($a.Keys | Where-Object { -not $b.ContainsKey($_) }).Count
$onlyNew = @($b.Keys | Where-Object { -not $a.ContainsKey($_) }).Count

$differing = New-Object System.Collections.Generic.List[string]
$unhashed = 0
foreach ($k in $a.Keys) {
    if (-not $b.ContainsKey($k)) { continue }
    if ($a[$k].Length -ne $b[$k].Length) { $differing.Add($k); continue }
    $ha = Get-Sha $a[$k].FullName
    $hb = Get-Sha $b[$k].FullName
    if ($null -eq $ha -or $null -eq $hb) { $unhashed++; continue }
    if ($ha -ne $hb) { $differing.Add($k) }
}

# The root folder.json: identical, or different in the tool_version value only.
$rootState = 'missing'
if ($a.ContainsKey($rootName) -and $b.ContainsKey($rootName)) {
    $strip = { param($p) (Get-Content -LiteralPath $p -Raw) -replace '"tool_version"\s*:\s*"[^"]*"', '"tool_version":"X"' }
    if (-not $differing.Contains($rootName)) {
        $rootState = 'identical'
    }
    elseif ((& $strip $a[$rootName].FullName) -ceq (& $strip $b[$rootName].FullName)) {
        $rootState = 'tool_version_only'
    }
    else {
        $rootState = 'differs_otherwise'
    }
}
$others = @($differing | Where-Object { $_ -ne $rootName }).Count
$rootOk = ($rootState -eq 'tool_version_only')
$pass = ($onlyOld -eq 0 -and $onlyNew -eq 0 -and $others -eq 0 -and $unhashed -eq 0 -and
         ($rootState -eq 'identical' -or $rootState -eq 'tool_version_only'))

'files_old={0} files_new={1} only_old={2} only_new={3} differing_other_than_root={4} unhashed={5} root_state={6} root_differs_only_in_tool_version={7} result={8}' -f `
    $a.Count, $b.Count, $onlyOld, $onlyNew, $others, $unhashed, $rootState, $rootOk, $(if ($pass) { 'pass' } else { 'fail' })
exit $(if ($pass) { 0 } else { 1 })
