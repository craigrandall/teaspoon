<#
.SYNOPSIS
Counts folders, items and attachments of a PST as Classic Outlook reads them, and compares the
attachment count of every message with a tsp export. Read-only. Prints counts, message classes,
file extensions and attachment types; no names, subjects or paths from the mailbox.
.DESCRIPTION
Open the PST in Outlook by hand first (File > Open & Export > Open Outlook Data File), using a copy.
#>
param(
    [Parameter(Mandatory)][string]$PstPath,
    [Parameter(Mandatory)][string]$Export
)
$ErrorActionPreference = 'Stop'

function Ext($name) {
    $e = [IO.Path]::GetExtension([string]$name).ToLower()
    if ($e -match '^\.[a-z0-9]{1,5}$') { $e } else { '(other)' }
}
function List($values) { (@($values) | Sort-Object) -join ',' }

$ns = (New-Object -ComObject Outlook.Application).GetNamespace('MAPI')
$full = [IO.Path]::GetFullPath($PstPath)
$store = $ns.Stores | Where-Object { $_.FilePath -ieq $full }
if (-not $store) { throw "store not found: open the file in Outlook first (file_exists=$(Test-Path -LiteralPath $full))" }

$exported = @{}
Get-ChildItem -LiteralPath $Export -Recurse -File -Filter metadata.json | ForEach-Object {
    $m = Get-Content -LiteralPath $_.FullName -Raw -Encoding UTF8 | ConvertFrom-Json
    if ($m.kind -eq 'message') { $exported[[uint32]$m.pst_identity.node_id] = @($m.attachments) }
}

$queue = [System.Collections.Queue]::new()
$queue.Enqueue($store.GetRootFolder())
$folders = 0; $items = 0; $visited = 0; $attachments = 0; $unread = 0
$joined = 0; $unjoined = 0; $diff = @()
while ($queue.Count) {
    $folder = $queue.Dequeue()
    $items += $folder.Items.Count
    foreach ($item in @($folder.Items)) {
        $visited++
        $list = $item.Attachments
        if ($null -eq $list) { $unread++; continue }
        $attachments += $list.Count
        $id = $item.EntryID
        $h = $id.Substring($id.Length - 8)
        $node = [Convert]::ToUInt32($h.Substring(6, 2) + $h.Substring(4, 2) + $h.Substring(2, 2) + $h.Substring(0, 2), 16)
        if (-not $exported.ContainsKey($node)) { $unjoined++; continue }
        $joined++
        $ours = $exported[$node]
        $theirs = @($list)
        if ($ours.Count -ne $theirs.Count) {
            $diff += "export=$($ours.Count) outlook=$($theirs.Count) class=$($item.MessageClass)" +
                " | export_ext=$(List ($ours | ForEach-Object { Ext $_.name.original }))" +
                " export_method=$(List $ours.method) export_inline=$(List $ours.inline)" +
                " | outlook_ext=$(List ($theirs | ForEach-Object { Ext $_.FileName }))" +
                " outlook_type=$(List ($theirs | ForEach-Object { $_.Type }))"
        }
    }
    foreach ($sub in $folder.Folders) { $folders++; $queue.Enqueue($sub) }
}
"folders=$folders items=$items visited=$visited attachments=$attachments unread=$unread"
"exported_messages=$($exported.Count) joined=$joined unjoined=$unjoined messages_differing=$($diff.Count)"
$diff | Group-Object | ForEach-Object { "$($_.Count) x $($_.Name)" }
