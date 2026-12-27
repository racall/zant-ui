# Rapid clicks without the screenshot delays in components-check.ps1.
# Measures framework dispatch to end of frame recording, not display scanout.
param([Parameter(Mandatory)][string]$Exe, [Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "ui-auto.ps1")
New-Item -ItemType Directory -Force $Out | Out-Null
$script:ResultFile = Join-Path $Out "report.txt"
Set-Content -Encoding UTF8 $script:ResultFile "Rapid click check"
Set-Location (Split-Path -Parent (Split-Path -Parent $PSScriptRoot))
$demo = Start-ZantApp $Exe $Out -Motion -Env @{ ZANT_FRAME_STATS = "1" }
try {
    $keys = @("btn-primary", "btn-default", "btn-text", "btn-link")
    $buttons = foreach ($key in $keys) {
        $box = Find-Key $demo $key
        if (!$box) { throw "Missing control: $key" }
        $box
    }
    # Activate the client in its empty page margin. A background window
    # may not paint again after launch until the first real mouse press.
    Click-At $demo 10 50
    Move-To $demo ($buttons[2].X + 3) ($buttons[2].Y + 16)
    Shot $demo "text-hover"
    # Keep the motion samples separate from the screenshot and start-up.
    Start-Sleep -Milliseconds 1100
    $warm = @(Get-Content $demo.Stderr | Where-Object { $_ -match "^\[frames" })
    $activation = ($warm | ForEach-Object { if ($_ -match "pointer_events=(\d+)") { [int]$Matches[1] } } | Measure-Object -Sum).Sum
    if ($activation -ne 2) { throw "Window did not finish activation before input sampling" }
    $warm | ForEach-Object { "warm-up $_" } | Add-Content -Encoding UTF8 $script:ResultFile
    $n = 60
    for ($i = 0; $i -lt $n; $i++) {
        $b = $buttons[$i % $buttons.Count]
        Move-To $demo ($b.X + $b.W / 2) ($b.Y + $b.H / 2)
        Start-Sleep -Milliseconds 22
        [ZantAuto]::mouse_event(0x2, 0, 0, 0, [IntPtr]::Zero)
        Start-Sleep -Milliseconds 36
        [ZantAuto]::mouse_event(0x4, 0, 0, 0, [IntPtr]::Zero)
        Start-Sleep -Milliseconds 38
    }
    Start-Sleep -Milliseconds 1300
    $lines = Get-Content $demo.Stderr
    $clicks = @($lines | Where-Object { $_ -match "^\[event\] click " })
    Write-Result ($clicks.Count -eq $n) "$($clicks.Count) of $n clicks delivered"
    $frames = @($lines | Where-Object { $_ -match "^\[frames" } | Select-Object -Skip $warm.Count | Where-Object { $_ -match "pointer_events=[1-9]" })
    $frames | Add-Content -Encoding UTF8 $script:ResultFile
    $events = ($frames | ForEach-Object { if ($_ -match "pointer_events=(\d+)") { [int]$Matches[1] } } | Measure-Object -Sum).Sum
    $latency = ($frames | ForEach-Object { if ($_ -match "max_pointer_ms=([\d.]+)") { [double]$Matches[1] } } | Measure-Object -Maximum).Maximum
    $slowest = ($frames | ForEach-Object { if ($_ -match "max_frame_ms=([\d.]+)") { [double]$Matches[1] } } | Measure-Object -Maximum).Maximum
    Write-Result ($events -eq 2 * $n) "press/release samples: $events"
    Write-Result ($latency -lt 33.4) "worst dispatch to frame recording: $latency ms"
    Write-Result ($slowest -lt 16.7) "worst frame recording: $slowest ms"
} finally {
    Stop-ZantApp $demo
}
if (Select-String -Quiet -Path $script:ResultFile -Pattern "^FAIL") { exit 1 }
