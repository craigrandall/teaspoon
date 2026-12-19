# reconcile-attachments.ps1
#
# Closes the M4f-1 corpus gate: checks every attachment record in an exported archive against
# what is on disk. Prints counts only (never a name, subject, or path). Exit code 0 when every
# check passes, 1 otherwise.
#
# Usage (after exporting the corpus with tsp):
#
#   .\reconcile-attachments.ps1 -Archive <out>\<archive name> [-PlanAttachmentFiles <n>]
#
# <out>\<archive name> is the directory that holds the root folder.json. Pass the value the
# export report printed as plan_attachment_files for -PlanAttachmentFiles to also check that
# the extracted and not-extracted counts add up to the plan.
#
# Checks, per message (every metadata.json):
#   - the "attachments" array exists;
#   - attachments_not_extracted equals the number of records whose status is not "extracted";
#   - every "extracted" record has its file under attachments\, of the recorded size and SHA-256;
#   - no file under attachments\ is missing from the records.
# And for the archive:
#   - the root folder.json counts.attachments_extracted equals the extracted records found;
#   - with -PlanAttachmentFiles: extracted + the root's attachments_not_extracted equals it.

param(
    [Parameter(Mandatory = $true)][string]$Archive,
    [int]$PlanAttachmentFiles = -1
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

if (-not (Test-Path -LiteralPath $Archive -PathType Container)) {
    throw 'Archive directory not found.'
}
$rootJson = Join-Path $Archive 'folder.json'
if (-not (Test-Path -LiteralPath $rootJson -PathType Leaf)) {
    throw 'No folder.json in the archive directory: pass the directory that holds the root folder.json.'
}

$messages = 0
$withoutArray = 0
$records = 0
$extracted = 0
$notExtracted = 0
$failed = 0
$extractedBytes = [int64]0
$missingFile = 0
$sizeMismatch = 0
$hashMismatch = 0
$countMismatch = 0
$unlisted = 0
$reasons = @{}

$metaFiles = Get-ChildItem -LiteralPath $Archive -Recurse -Filter 'metadata.json' -File
foreach ($metaFile in $metaFiles) {
    $meta = Get-Content -LiteralPath $metaFile.FullName -Raw -Encoding UTF8 | ConvertFrom-Json
    if ($meta.kind -ne 'message') { continue }
    $messages = $messages + 1

    $hasArray = $meta.PSObject.Properties.Name -contains 'attachments'
    if (-not $hasArray) {
        $withoutArray = $withoutArray + 1
        continue
    }
    $attachments = @($meta.attachments)
    $dir = $metaFile.DirectoryName
    $attachDir = Join-Path $dir 'attachments'
    $listed = New-Object System.Collections.Generic.List[string]
    $notExtractedHere = 0

    foreach ($rec in $attachments) {
        $records = $records + 1
        if ($rec.status -eq 'extracted') {
            $extracted = $extracted + 1
        }
        elseif ($rec.status -eq 'failed') {
            $failed = $failed + 1
            $notExtractedHere = $notExtractedHere + 1
        }
        else {
            $notExtracted = $notExtracted + 1
            $notExtractedHere = $notExtractedHere + 1
        }
        if ($null -ne $rec.reason) {
            $key = '{0}:{1}' -f $rec.status, $rec.reason
            if ($reasons.ContainsKey($key)) { $reasons[$key] = $reasons[$key] + 1 } else { $reasons[$key] = 1 }
        }
        if ($rec.status -ne 'extracted') { continue }

        $listed.Add([string]$rec.file)
        $path = Join-Path $attachDir ([string]$rec.file)
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
            $missingFile = $missingFile + 1
            continue
        }
        $length = (Get-Item -LiteralPath $path).Length
        $extractedBytes = $extractedBytes + $length
        if ($length -ne [int64]$rec.bytes) { $sizeMismatch = $sizeMismatch + 1 }
        $hash = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($hash -ne ([string]$rec.sha256).ToLowerInvariant()) { $hashMismatch = $hashMismatch + 1 }
    }

    if ($notExtractedHere -ne [int]$meta.attachments_not_extracted) {
        $countMismatch = $countMismatch + 1
    }
    if (Test-Path -LiteralPath $attachDir -PathType Container) {
        foreach ($file in Get-ChildItem -LiteralPath $attachDir -File) {
            if (-not $listed.Contains($file.Name)) { $unlisted = $unlisted + 1 }
        }
    }
}

$root = Get-Content -LiteralPath $rootJson -Raw -Encoding UTF8 | ConvertFrom-Json
$rootExtracted = [int]$root.root.counts.attachments_extracted
$rootNotExtracted = [int]$root.root.counts.attachment_files_not_written   # renamed in v0.1.47
$rootMismatch = 0
if ($rootExtracted -ne $extracted) { $rootMismatch = $rootMismatch + 1 }
$planMismatch = 0
if ($PlanAttachmentFiles -ge 0 -and ($rootExtracted + $rootNotExtracted) -ne $PlanAttachmentFiles) {
    $planMismatch = 1
}

$violations = $withoutArray + $missingFile + $sizeMismatch + $hashMismatch + $countMismatch + $unlisted + $rootMismatch + $planMismatch

Write-Host 'inventory=privacy_safe'
Write-Host "reconcile_messages=$messages"
Write-Host "reconcile_messages_without_attachments_array=$withoutArray"
Write-Host "reconcile_attachment_records=$records"
Write-Host "reconcile_records_extracted=$extracted"
Write-Host "reconcile_records_not_extracted=$notExtracted"
Write-Host "reconcile_records_failed=$failed"
Write-Host "reconcile_extracted_bytes=$extractedBytes"
foreach ($key in ($reasons.Keys | Sort-Object)) {
    Write-Host ("reconcile_reason_{0}={1}" -f ($key -replace ':', '_'), $reasons[$key])
}
Write-Host "reconcile_extracted_file_missing=$missingFile"
Write-Host "reconcile_extracted_size_mismatch=$sizeMismatch"
Write-Host "reconcile_extracted_hash_mismatch=$hashMismatch"
Write-Host "reconcile_not_extracted_count_mismatch=$countMismatch"
Write-Host "reconcile_unlisted_files=$unlisted"
Write-Host "reconcile_root_attachments_extracted=$rootExtracted"
Write-Host "reconcile_root_attachments_not_extracted=$rootNotExtracted"
Write-Host "reconcile_root_extracted_mismatch=$rootMismatch"
if ($PlanAttachmentFiles -ge 0) {
    Write-Host "reconcile_plan_attachment_files=$PlanAttachmentFiles"
    Write-Host "reconcile_plan_mismatch=$planMismatch"
}
Write-Host "reconcile_gate_violations=$violations"

if ($violations -gt 0) { exit 1 }
exit 0
