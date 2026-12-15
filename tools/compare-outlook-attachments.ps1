<#
.SYNOPSIS
Compares the bytes of the attachment files in a tsp export of a PST with what Classic Outlook saves
for the same messages. Prints counts, file extensions and sizes; no names or content.
.DESCRIPTION
Open the PST in Outlook by hand first (File > Open & Export > Open Outlook Data File), using a copy.
Outlook saves each by-value attachment, one at a time, under one fixed name in a new folder inside
-WorkDir; the file is hashed and deleted, and the folder is removed at the end. Those files hold real
content, so keep -WorkDir on this machine. The export is only read. Attachments are matched per
message (joined on node ID) by SHA-256; the exported file on disk is hashed, not trusted from
metadata.json, and is also checked against the recorded hash.
The walk is checked against Outlook's own item counts (walk_complete). If Outlook stops answering
(StopAfterUnread items in a row with no attachment list, after retries), the run stops and says so;
restart Outlook, open the copy again and rerun.
result=pass means every attachment matched on both sides. Outlook does not list file types it blocks
(such as .py), so those show as export_unmatched.
#>
param(
    [Parameter(Mandatory)][string]$PstPath,
    [Parameter(Mandatory)][string]$Export,
    [string]$WorkDir = (Join-Path ([IO.Path]::GetTempPath()) 'tsp-outlook'),
    [int]$StopAfterUnread = 25
)
$ErrorActionPreference = 'Stop'

function Ext($name) {
    $e = [IO.Path]::GetExtension([string]$name).ToLower()
    if ($e -match '^\.[a-z0-9]{1,5}$') { $e } else { '(other)' }
}
function Release($o) { try { [void][Runtime.InteropServices.Marshal]::ReleaseComObject($o) } catch { } }
function Fail($e) { 'error_hresult_{0:X8}' -f $e.Exception.HResult }
function Hash($path) { (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLower() }

$ns = (New-Object -ComObject Outlook.Application).GetNamespace('MAPI')
$full = [IO.Path]::GetFullPath($PstPath)
$store = $ns.Stores | Where-Object { $_.FilePath -ieq $full }
if (-not $store) { throw "store not found: open the file in Outlook first (file_exists=$(Test-Path -LiteralPath $full))" }

$exported = @{}
Get-ChildItem -LiteralPath $Export -Recurse -File -Filter metadata.json | ForEach-Object {
    $m = Get-Content -LiteralPath $_.FullName -Raw -Encoding UTF8 | ConvertFrom-Json
    if ($m.kind -eq 'message') {
        $exported[[uint32]$m.pst_identity.node_id] = @{ dir = $_.DirectoryName; records = @($m.attachments | Where-Object { $_ }) }
    }
}

$work = Join-Path ([IO.Path]::GetFullPath($WorkDir)) ([Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work -Force | Out-Null
$saved = Join-Path $work 'a.bin'

$c = [ordered]@{
    folders = 0; items_expected = 0; items = 0; joined = 0; unjoined = 0; items_unread = 0
    export_files = 0; export_file_missing = 0; export_file_differs_from_metadata = 0
    export_records_not_compared = 0; outlook_saved = 0; outlook_save_errors = 0; outlook_not_by_value = 0
    matched = 0; export_unmatched = 0; outlook_unmatched = 0
    aborted = 0
}
$notes = @()

try {
    $queue = [System.Collections.Queue]::new()
    $queue.Enqueue($store.GetRootFolder())
    $unreadRun = 0
    while ($queue.Count -and -not $c.aborted) {
        $folder = $queue.Dequeue()
        try { $c.items_expected += $folder.Items.Count; $itemList = @($folder.Items) }
        catch { $notes += "folder_items $(Fail $_)"; $itemList = @() }
        foreach ($item in $itemList) {
            $c.items++
            if ($c.items % 500 -eq 0) { Write-Host "items=$($c.items) matched=$($c.matched)"; [GC]::Collect(); [GC]::WaitForPendingFinalizers() }
            $list = $null
            for ($try = 0; $try -lt 3 -and $null -eq $list; $try++) {
                try { $list = $item.Attachments } catch { $notes += "attachments $(Fail $_)" }
                if ($null -eq $list) { Start-Sleep -Seconds 2 }
            }
            if ($null -eq $list) {
                $c.items_unread++; $unreadRun++
                if ($unreadRun -ge $StopAfterUnread) { $c.aborted = 1; break }
                Release $item; continue
            }
            $unreadRun = 0
            $id = $item.EntryID
            $h = $id.Substring($id.Length - 8)
            $node = [Convert]::ToUInt32($h.Substring(6, 2) + $h.Substring(4, 2) + $h.Substring(2, 2) + $h.Substring(0, 2), 16)
            if (-not $exported.ContainsKey($node)) { $c.unjoined++; Release $list; Release $item; continue }
            $c.joined++

            $ours = [System.Collections.Generic.List[object]]::new()
            foreach ($r in $exported[$node].records) {
                if ($r.status -ne 'extracted' -or $r.method -ne 'by_value') { $c.export_records_not_compared++; continue }
                $path = Join-Path (Join-Path $exported[$node].dir 'attachments') $r.file
                if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { $c.export_file_missing++; continue }
                $c.export_files++
                $hash = Hash $path
                if ($hash -ne $r.sha256) { $c.export_file_differs_from_metadata++ }
                $ours.Add([pscustomobject]@{ hash = $hash; ext = Ext $r.name.original; bytes = (Get-Item -LiteralPath $path).Length })
            }

            foreach ($a in @($list)) {
                if ($a.Type -ne 1) { $c.outlook_not_by_value++; Release $a; continue }
                try {
                    $a.SaveAsFile($saved)
                    $hash = Hash $saved
                    $bytes = (Get-Item -LiteralPath $saved).Length
                    Remove-Item -LiteralPath $saved -Force
                } catch {
                    $c.outlook_save_errors++; $notes += "save $(Fail $_)"
                    Release $a; continue
                }
                $c.outlook_saved++
                $at = -1
                for ($i = 0; $i -lt $ours.Count; $i++) { if ($ours[$i].hash -eq $hash) { $at = $i; break } }
                if ($at -ge 0) { $c.matched++; $ours.RemoveAt($at) }
                else { $c.outlook_unmatched++; $notes += "outlook_unmatched ext=$(Ext $a.FileName) bytes=$bytes" }
                Release $a
            }
            foreach ($left in $ours) { $c.export_unmatched++; $notes += "export_unmatched ext=$($left.ext) bytes=$($left.bytes)" }
            Release $list; Release $item
        }
        try { foreach ($sub in $folder.Folders) { $c.folders++; $queue.Enqueue($sub) } }
        catch { $notes += "folder_folders $(Fail $_)" }
    }
} finally {
    Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
}

"exported_messages=$($exported.Count)"
$c.GetEnumerator() | ForEach-Object { "$($_.Key)=$($_.Value)" }
$notes | Group-Object | Sort-Object Name | ForEach-Object { "$($_.Count) x $($_.Name)" }
$walkComplete = [int]($c.items -eq $c.items_expected -and -not $c.aborted)
"walk_complete=$walkComplete"
$clean = $walkComplete -and $c.joined -gt 0 -and $c.joined -eq $exported.Count -and
    ($c.unjoined + $c.items_unread + $c.export_file_missing + $c.export_file_differs_from_metadata +
     $c.outlook_save_errors + $c.export_unmatched + $c.outlook_unmatched) -eq 0
"work_folder_removed=$([int](-not (Test-Path -LiteralPath $work)))"
"result=$(if ($clean) { 'pass' } else { 'triage' })"
