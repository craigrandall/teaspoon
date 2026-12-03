<#
.SYNOPSIS
  Dumps the raw MAPI envelope properties of every mail item in a PST, as Classic Outlook reads
  them, to a local file (one JSON object per line). The independent oracle for teaspoon's PST
  envelope (drop B).

.DESCRIPTION
  Reads through Outlook's PropertyAccessor with raw property tags (DASL), so the values are what
  Outlook's own decoder returns, not Outlook's normalized object-model properties.

  The PST must already be in the Classic Outlook profile (File > Open & Export > Open Outlook
  Data File), or pass -AttachIfMissing to add it for the run (it is removed again with
  -DetachAfter). New Outlook (the web-based one) has no COM object model and will not work.

  -MinRecipients N dumps only the messages that have at least N recipients (every message is
  still visited, but only those are read in full). Use -MinRecipients 2 on a large PST to check
  recipient order quickly.

  Outputs real addresses and names. The file stays on this machine: do not paste, upload, or
  commit it. The script itself prints counts only.

.EXAMPLE
  .\dump-outlook-envelope.ps1 -PstPath C:\dev\csr\main\teaspoon\_NOTES\test-fixtures\tsp-tester.pst -OutFile C:\o.tester-dump.jsonl
#>
param(
  [Parameter(Mandatory = $true)][string]$PstPath,
  [Parameter(Mandatory = $true)][string]$OutFile,
  [switch]$AttachIfMissing,
  [switch]$DetachAfter,
  [int]$MinRecipients = 0
)

$ErrorActionPreference = 'Stop'
$PstPath = (Resolve-Path -LiteralPath $PstPath).Path

$outlook = New-Object -ComObject Outlook.Application
$ns = $outlook.GetNamespace('MAPI')

function Find-Store([string]$path) {
  foreach ($s in $ns.Stores) {
    try { if ($s.FilePath -ieq $path) { return $s } } catch { }
  }
  return $null
}

$store = Find-Store $PstPath
$attached = $false
if ($null -eq $store) {
  if (-not $AttachIfMissing) {
    Write-Output 'store_found=0'
    Write-Output 'The PST is not in the Outlook profile. Open it in Classic Outlook, or rerun with -AttachIfMissing.'
    exit 2
  }
  $ns.AddStoreEx($PstPath, 3)   # olStoreUnicode
  $attached = $true
  $store = Find-Store $PstPath
  if ($null -eq $store) { Write-Output 'store_found=0'; Write-Output 'AddStoreEx did not attach the PST.'; exit 2 }
}
Write-Output 'store_found=1'

# Raw property tags: 0xPPPP then the type (001F string, 0003 long, 0040 time, 0102 binary).
$Tags = [ordered]@{
  sender_name = '0C1A001F'; sender_type = '0C1E001F'; sender_email = '0C1F001F'; sender_smtp = '5D01001F'
  rep_name = '0042001F'; rep_type = '0064001F'; rep_email = '0065001F'; rep_smtp = '5D02001F'
  importance = '00170003'; sensitivity = '00360003'
  topic = '0070001F'; index = '00710102'; headers = '007D001F'; message_id = '1035001F'
}
$RecipientTags = [ordered]@{
  name = '3001001F'; type = '3002001F'; email = '3003001F'; smtp = '39FE001F'; kind = '0C150003'
}

function Get-Raw($accessor, [string]$tag) {
  try { return $accessor.GetProperty("http://schemas.microsoft.com/mapi/proptag/0x$tag") }
  catch { return $null }
}

function To-Hex($value) {
  if ($null -eq $value) { return $null }
  return ([BitConverter]::ToString([byte[]]$value)).Replace('-', '').ToLowerInvariant()
}

# Whether PropertyAccessor hands back a raw time as UTC or as local time is not something this
# script assumes: it records both readings (the value taken as UTC, and the value converted from
# local time to UTC) as FILETIME ticks, and the comparer says which one matches.
function Get-TicksPair($accessor, [string]$tag) {
  $value = Get-Raw $accessor $tag
  $asUtc = $null
  $fromLocal = $null
  if ($null -ne $value) {
    try { $asUtc = [DateTime]::SpecifyKind([datetime]$value, [DateTimeKind]::Utc).ToFileTimeUtc() } catch { }
    try {
      $converted = $outlook.Session.PropertyAccessor.LocalTimeToUTC([datetime]$value)
      $fromLocal = [DateTime]::SpecifyKind($converted, [DateTimeKind]::Utc).ToFileTimeUtc()
    } catch { }
  }
  return [ordered]@{ utc = $asUtc; local = $fromLocal }
}

$count = 0
$skippedNotMail = 0
$skippedFewRecipients = 0
$entryIdLengths = @{}
$writer = New-Object System.IO.StreamWriter($OutFile, $false, (New-Object System.Text.UTF8Encoding($false)))

function Walk-Folder($folder) {
  foreach ($item in @($folder.Items)) {
    $class = $null
    try { $class = $item.Class } catch { continue }
    if ($class -ne 43) { $script:skippedNotMail++; continue }   # olMail
    $total = $item.Recipients.Count
    if ($total -lt $MinRecipients) { $script:skippedFewRecipients++; continue }
    $pa = $item.PropertyAccessor
    $entryId = [string]$item.EntryID
    $script:entryIdLengths[$entryId.Length] = 1 + [int]$script:entryIdLengths[$entryId.Length]

    $record = [ordered]@{ entry_id = $entryId }
    foreach ($name in @('sender_name','sender_type','sender_email','sender_smtp','rep_name','rep_type','rep_email','rep_smtp','topic','headers','message_id')) {
      $record[$name] = Get-Raw $pa $Tags[$name]
    }
    $record['importance'] = Get-Raw $pa $Tags['importance']
    $record['sensitivity'] = Get-Raw $pa $Tags['sensitivity']
    $record['index_hex'] = To-Hex (Get-Raw $pa $Tags['index'])
    $submit = Get-TicksPair $pa '00390040'
    $record['submit_ticks_as_utc'] = $submit.utc
    $record['submit_ticks_from_local'] = $submit.local
    $delivery = Get-TicksPair $pa '0E060040'
    $record['delivery_ticks_as_utc'] = $delivery.utc
    $record['delivery_ticks_from_local'] = $delivery.local

    $recipients = @()
    for ($i = 1; $i -le $total; $i++) {
      $r = $item.Recipients.Item($i)
      $rpa = $r.PropertyAccessor
      $recipients += [ordered]@{
        kind  = Get-Raw $rpa $RecipientTags['kind']
        name  = Get-Raw $rpa $RecipientTags['name']
        type  = Get-Raw $rpa $RecipientTags['type']
        email = Get-Raw $rpa $RecipientTags['email']
        smtp  = Get-Raw $rpa $RecipientTags['smtp']
      }
    }
    $record['recipients'] = $recipients
    $script:writer.WriteLine(($record | ConvertTo-Json -Depth 6 -Compress))
    $script:count++
  }
  foreach ($sub in $folder.Folders) { Walk-Folder $sub }
}

try {
  Walk-Folder $store.GetRootFolder()
} finally {
  $writer.Dispose()
  if ($attached -and $DetachAfter) { $ns.RemoveStore($store.GetRootFolder()) }
}

Write-Output "mail_items_dumped=$count"
Write-Output "non_mail_items_skipped=$skippedNotMail"
Write-Output "skipped_below_min_recipients=$skippedFewRecipients"
foreach ($length in ($entryIdLengths.Keys | Sort-Object)) {
  Write-Output "entry_id_hex_length_$length=$($entryIdLengths[$length])"
}
Write-Output 'The comparer takes the node ID from the last four bytes of the EntryID and the store UID from the 16 bytes before them.'
