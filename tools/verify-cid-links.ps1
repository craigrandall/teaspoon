<#
verify-cid-links.ps1 -Root <archive directory>

Counts-only check of an exported archive (M4f-2b). Walks every message.md under -Root, at any
depth (embedded messages included), and checks, against the metadata.json beside it:

  - every link to attachments/<file> resolves to a file on disk;
  - the file is one the metadata records as an extracted attachment of that message;
  - no attachment is marked inline without a content ID;
  - the number of such links equals the sum of body.cid_references.rewritten.

Prints only counts and gate_violations (0 on a clean archive). Never prints a name, a subject,
or a path. Read-only.
#>
param([Parameter(Mandatory = $true)][string]$Root)
$ErrorActionPreference = 'Stop'

if (-not (Test-Path -LiteralPath $Root -PathType Container)) { throw 'the -Root directory does not exist' }

$utf8 = New-Object System.Text.UTF8Encoding($false)
$linkPattern = [regex]'\]\(attachments/([^)\s>]*)\)'
$cidPattern = [regex]'\]\(<?cid:'

$mdFiles = 0; $missingMeta = 0; $badMeta = 0
$links = 0; $resolving = 0; $missing = 0; $notRecorded = 0
$cidRemaining = 0
$rewrittenMeta = 0
$inlineTrue = 0; $inlineNoCid = 0

Get-ChildItem -LiteralPath $Root -Recurse -File -Filter 'message.md' | ForEach-Object {
    $mdFiles++
    $dir = $_.DirectoryName
    $text = [System.IO.File]::ReadAllText($_.FullName, $utf8)
    $metaPath = Join-Path $dir 'metadata.json'
    $recorded = @{}
    if (-not (Test-Path -LiteralPath $metaPath -PathType Leaf)) {
        $missingMeta++
    } else {
        try {
            $meta = [System.IO.File]::ReadAllText($metaPath, $utf8) | ConvertFrom-Json
            $rewrittenMeta += [int64]$meta.body.cid_references.rewritten
            foreach ($a in @($meta.attachments)) {
                if ($a.status -eq 'extracted' -and $a.file) { $recorded[[string]$a.file] = $true }
                if ($a.inline -eq $true) {
                    $inlineTrue++
                    if (-not $a.content_id) { $inlineNoCid++ }
                }
            }
        } catch {
            $badMeta++
        }
    }
    foreach ($m in $linkPattern.Matches($text)) {
        $links++
        try { $name = [System.Uri]::UnescapeDataString($m.Groups[1].Value) } catch { $name = $null }
        $target = if ($name) { Join-Path (Join-Path $dir 'attachments') $name } else { $null }
        if ($target -and (Test-Path -LiteralPath $target -PathType Leaf)) { $resolving++ } else { $missing++ }
        if (-not ($name -and $recorded.ContainsKey($name))) { $notRecorded++ }
    }
    $cidRemaining += $cidPattern.Matches($text).Count
}

$countMismatch = if ($links -ne $rewrittenMeta) { 1 } else { 0 }
$gate = $missing + $notRecorded + $inlineNoCid + $missingMeta + $badMeta + $countMismatch

Write-Output 'inventory=privacy_safe'
Write-Output "cid_check_message_md_files=$mdFiles"
Write-Output "cid_check_metadata_missing=$missingMeta"
Write-Output "cid_check_metadata_unreadable=$badMeta"
Write-Output "cid_check_links_to_attachments=$links"
Write-Output "cid_check_links_resolving=$resolving"
Write-Output "cid_check_links_missing_file=$missing"
Write-Output "cid_check_links_target_not_recorded_extracted=$notRecorded"
Write-Output "cid_check_cid_links_remaining=$cidRemaining"
Write-Output "cid_check_metadata_rewritten_total=$rewrittenMeta"
Write-Output "cid_check_links_equal_metadata_rewritten=$(if ($countMismatch -eq 0) { 'yes' } else { 'no' })"
Write-Output "cid_check_attachments_inline=$inlineTrue"
Write-Output "cid_check_inline_without_content_id=$inlineNoCid"
Write-Output "cid_check_gate_violations=$gate"
