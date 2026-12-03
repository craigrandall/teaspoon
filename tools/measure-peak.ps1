# Runs a program and reports its peak memory, for the M4h-0 memory gate. Prints numbers only.
#
# Example (same input, old build and new build; use a NEW output directory each time):
#   .\measure-peak.ps1 -Exe C:\builds\v0.1.32\tsp.exe -Arguments @('C:\big\corpus', '--out', 'C:\big\out-old')
#   .\measure-peak.ps1 -Exe .\target\release\tsp.exe  -Arguments @('C:\big\corpus', '--out', 'C:\big\out-new')
#
# Peak working set is what the process held in RAM at its highest; peak paged memory is its
# highest private (committed) memory. Both are read from the OS counters that Windows keeps for
# the process, polled until it exits, so a short spike between polls is still counted.

param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [Parameter(Mandatory = $true)][string[]]$Arguments,
    [int]$PollMilliseconds = 100
)

$ErrorActionPreference = 'Stop'
$stdout = [System.IO.Path]::GetTempFileName()
$stderr = [System.IO.Path]::GetTempFileName()
$clock = [System.Diagnostics.Stopwatch]::StartNew()

$process = Start-Process -FilePath $Exe -ArgumentList $Arguments -PassThru -NoNewWindow `
    -RedirectStandardOutput $stdout -RedirectStandardError $stderr

$peakWorkingSet = 0L
$peakPaged = 0L
while (-not $process.HasExited) {
    try {
        $process.Refresh()
        $peakWorkingSet = [Math]::Max($peakWorkingSet, $process.PeakWorkingSet64)
        $peakPaged = [Math]::Max($peakPaged, $process.PeakPagedMemorySize64)
    } catch {
        # The process ended between the check and the read.
    }
    Start-Sleep -Milliseconds $PollMilliseconds
}
$process.WaitForExit()
$clock.Stop()

Write-Host ('exit_code={0}' -f $process.ExitCode)
Write-Host ('elapsed_seconds={0:N1}' -f $clock.Elapsed.TotalSeconds)
Write-Host ('peak_working_set_mb={0:N0}' -f ($peakWorkingSet / 1MB))
Write-Host ('peak_paged_memory_mb={0:N0}' -f ($peakPaged / 1MB))

# Only the content-free counts that matter for these gates: the export keys (M4h-0), and the
# attachment-reach spike's report (M4i step 0: the `spike=` and `spike_` lines and `pst_` keys).
Get-Content -LiteralPath $stdout |
    Where-Object { $_ -match '^(export_tree_sha256|export_files_written|export_files_unchanged|export_readback_mismatches|export_result|plan_messages)=|^(spike=|spike_|pst_)' } |
    ForEach-Object { Write-Host $_ }

Remove-Item -LiteralPath $stdout, $stderr -ErrorAction SilentlyContinue
