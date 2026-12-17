<#
.SYNOPSIS
  Mede RAM e CPU do ocs-clips em idle, somando o processo principal e os filhos (WebView2).
.EXAMPLE
  pwsh scripts/measure-idle.ps1 -Seconds 30
  Imprime uma linha pronta para colar na tabela de docs/perf.md.
#>
param(
  [string]$Name = "ocs-clips",
  [int]$Seconds = 30,
  [string]$Note = "idle (só tray)"
)

$ErrorActionPreference = "Stop"

$root = Get-Process -Name $Name -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $root) { throw "Processo '$Name' não está rodando." }

function Get-ProcessTreeIds([int]$RootId) {
  $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId
  $ids = [System.Collections.Generic.List[int]]::new()
  $ids.Add($RootId)
  $i = 0
  while ($i -lt $ids.Count) {
    $parent = $ids[$i]
    foreach ($p in $all) { if ($p.ParentProcessId -eq $parent -and -not $ids.Contains([int]$p.ProcessId)) { $ids.Add([int]$p.ProcessId) } }
    $i++
  }
  return $ids
}

function Get-Snapshot([int[]]$Ids) {
  $procs = $Ids | ForEach-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue } | Where-Object { $_ }
  [pscustomobject]@{
    Count   = @($procs).Count
    WS      = ($procs | Measure-Object WorkingSet64 -Sum).Sum
    Private = ($procs | Measure-Object PrivateMemorySize64 -Sum).Sum
    Cpu     = ($procs | ForEach-Object { $_.TotalProcessorTime.TotalMilliseconds } | Measure-Object -Sum).Sum
  }
}

$ids = Get-ProcessTreeIds $root.Id
$before = Get-Snapshot $ids
Start-Sleep -Seconds $Seconds
$ids = Get-ProcessTreeIds $root.Id
$after = Get-Snapshot $ids

$cores = [Environment]::ProcessorCount
$cpuPct = [math]::Round((($after.Cpu - $before.Cpu) / ($Seconds * 1000 * $cores)) * 100, 3)
$wsMb = [math]::Round($after.WS / 1MB, 1)
$privMb = [math]::Round($after.Private / 1MB, 1)

$version = (git describe --tags --always --dirty 2>$null)
if (-not $version) { $version = "?" }
$date = Get-Date -Format "yyyy-MM-dd"

Write-Host "Processos: $($after.Count) | Working set: $wsMb MB | Private: $privMb MB | CPU: $cpuPct % ($Seconds s, $cores núcleos)"
Write-Output "| $date | $version | $Note | $wsMb | $privMb | $cpuPct | $($after.Count) |"
