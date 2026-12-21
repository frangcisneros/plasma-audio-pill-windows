param(
    [string]$ProcessName = "FluentFlyoutNative",
    [int]$Seconds = 6
)
$p = Get-Process -Name $ProcessName -ErrorAction Stop | Select-Object -First 1
$c1 = $p.CPU
$t0 = Get-Date
Start-Sleep -Seconds $Seconds
$p.Refresh()
$elapsed = ((Get-Date) - $t0).TotalSeconds
$cpuPct = [math]::Round((($p.CPU - $c1) / $elapsed / [Environment]::ProcessorCount) * 100, 3)
$exe = $p.Path
$sizeMb = if ($exe -and (Test-Path $exe)) { [math]::Round((Get-Item $exe).Length / 1MB, 3) } else { 0 }
[pscustomobject]@{
    Process   = $ProcessName
    Id        = $p.Id
    WorkingSetMB = [math]::Round($p.WorkingSet64 / 1MB, 2)
    PrivateMB = [math]::Round($p.PrivateMemorySize64 / 1MB, 2)
    Threads   = $p.Threads.Count
    Handles   = $p.HandleCount
    CpuPctAvg = $cpuPct
    ExeMB     = $sizeMb
} | Format-List
