# Uso: powershell -File scripts\real-game-smoke.ps1 -Mode hang|crash [-AppId 814380 -GameExe sekiro]
# ABRE UM JOGO DE VERDADE NA TELA: rodar só quando a pessoa pediu.
param([int]$AppId = 814380, [string]$GameExe = 'sekiro', [string]$Mode = 'hang',
      [string]$Vitrine = (Join-Path $PSScriptRoot '..\target\release\vitrine.exe'))
# Teste real: a Vitrine abre um jogo da Steam e o roteiro confere, a cada 25 ms,
# quem está em primeiro plano. "Área de trabalho" = Progman/WorkerW/Shell_TrayWnd
# ou explorer.exe em primeiro plano, ou nenhuma janela.
$ErrorActionPreference = 'Stop'
Add-Type -Path (Join-Path $PSScriptRoot 'real-game-win.cs')
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
$artifacts = Join-Path $PSScriptRoot '..\artifacts\real-game'
$out = Join-Path $artifacts $Mode; Remove-Item $out -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $out -Force | Out-Null
$timeline = New-Object System.Collections.Generic.List[string]
$t0 = [Diagnostics.Stopwatch]::StartNew()
$WM_APP = 0x8000

function Shot($name) {
    $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
    $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
    $small = New-Object System.Drawing.Bitmap 1280, ([int](1280 * $b.Height / $b.Width))
    $g2 = [System.Drawing.Graphics]::FromImage($small); $g2.InterpolationMode = 'HighQualityBicubic'; $g2.DrawImage($bmp, 0, 0, $small.Width, $small.Height)
    $small.Save("$out\$name.png"); $g.Dispose(); $g2.Dispose(); $bmp.Dispose(); $small.Dispose()
}
function Front() {
    $h = [Win]::GetAncestor([Win]::GetForegroundWindow(), 2)
    if ($h -eq [IntPtr]::Zero) { return [pscustomobject]@{ hwnd = 0; pid = 0; proc = '(nenhuma)'; cls = ''; desktop = $true } }
    $procId = [Win]::Pid($h); $cls = [Win]::Class($h)
    $name = try { (Get-Process -Id $procId -ErrorAction Stop).ProcessName } catch { '?' }
    $desk = ($cls -in 'Progman', 'WorkerW', 'Shell_TrayWnd') -or $name -eq 'explorer'
    [pscustomobject]@{ hwnd = [int64]$h; pid = $procId; proc = $name; cls = $cls; desktop = $desk }
}
$script:last = ''
function Sample() {
    $f = Front
    $key = "$($f.proc)|$($f.cls)"
    if ($key -ne $script:last) { $timeline.Add(("{0,7} ms  {1} [{2}]{3}" -f $t0.ElapsedMilliseconds, $f.proc, $f.cls, $(if ($f.desktop) { '  <-- AREA DE TRABALHO' } else { '' }))); $script:last = $key }
    $f
}
function WaitFor([scriptblock]$cond, [int]$seconds, [string]$what) {
    $deadline = $t0.ElapsedMilliseconds + $seconds * 1000
    while ($t0.ElapsedMilliseconds -lt $deadline) { $null = Sample; $v = & $cond; if ($v) { return $v }; Start-Sleep -Milliseconds 25 }
    throw "tempo esgotado esperando: $what"
}
function Hold([int]$ms) { $end = $t0.ElapsedMilliseconds + $ms; while ($t0.ElapsedMilliseconds -lt $end) { $null = Sample; Start-Sleep -Milliseconds 25 } }
function Press([int]$kind) { [void][Win]::PostMessage($script:vit, $WM_APP + 12, [IntPtr]$kind, [IntPtr]0); Hold 250 }

$report = [ordered]@{ mode = $Mode; app = $AppId }
$env:LOCALAPPDATA = Join-Path $artifacts 'profile'
$app = Start-Process $Vitrine -ArgumentList '--session-test-steam', $AppId -PassThru -RedirectStandardError "$out\vitrine.err" -RedirectStandardOutput "$out\vitrine.out"
try {
    $script:vit = WaitFor { $h = [Win]::MainOf($app.Id, 'Vitrine'); if ($h -ne [IntPtr]::Zero) { $h } } 30 'janela da Vitrine'
    # A Steam pode reabrir o executável (outro PID): vale o processo dono da
    # janela do jogo em primeiro plano.
    $f = WaitFor { $x = Front; if ($x.proc -eq $GameExe) { $x } } 180 "jogo $GameExe em primeiro plano"
    $game = Get-Process -Id $f.pid; $gameWin = [IntPtr]$f.hwnd
    $report.game_front_ms = $t0.ElapsedMilliseconds
    Hold 20000   # deixa o jogo passar das telas de abertura
    $below = [Win]::Below($gameWin)
    $report.dashboard_minimized = [Win]::IsIconic($script:vit)
    $report.window_below_game = "$([Win]::Class($below)) pid=$([Win]::Pid($below)) vitrine=$([Win]::Pid($below) -eq $app.Id)"
    Shot '1-jogo'

    # Guide durante o jogo -> menu da Vitrine.
    $s = $t0.ElapsedMilliseconds; [void][Win]::PostMessage($script:vit, $WM_APP + 10, [IntPtr]0, [IntPtr]0)
    WaitFor { (Front).pid -eq $app.Id } 5 'menu da Vitrine após Guide' | Out-Null
    $report.guide_to_menu_ms = $t0.ElapsedMilliseconds - $s; Hold 600; Shot '2-menu'

    # Guide de novo -> volta ao mesmo jogo.
    $s = $t0.ElapsedMilliseconds; [void][Win]::PostMessage($script:vit, $WM_APP + 10, [IntPtr]0, [IntPtr]0)
    WaitFor { (Front).pid -eq $game.Id } 8 'retomar o jogo' | Out-Null
    $report.guide_resume_ms = $t0.ElapsedMilliseconds - $s; Hold 1500; Shot '3-retomado'

    if ($Mode -eq 'hang') {
        # O jogo trava: todas as threads suspensas.
        [void][Win]::NtSuspendProcess($game.Handle)
        Hold 7000
        $report.game_hung = [Win]::IsHungAppWindow($gameWin)
        Shot '4-travado'
        $s = $t0.ElapsedMilliseconds; [void][Win]::PostMessage($script:vit, $WM_APP + 10, [IntPtr]0, [IntPtr]0)
        WaitFor { (Front).pid -eq $app.Id } 8 'menu com o jogo travado' | Out-Null
        $report.guide_on_hung_ms = $t0.ElapsedMilliseconds - $s; Hold 800; Shot '5-menu-travado'
        # Fechar jogo: desce até o item 5, confirma, escolhe "Sim", confirma.
        1..5 | ForEach-Object { Press 7 }; Press 0; Press 9; Hold 300; Shot "6-confirmar"; Press 0
        $s = $t0.ElapsedMilliseconds
        WaitFor { $game.HasExited } 15 'jogo travado encerrado' | Out-Null
        $report.close_hung_ms = $t0.ElapsedMilliseconds - $s
    } else {
        # Win+D (mostrar a área de trabalho) no meio do jogo.
        $sw = [Diagnostics.Stopwatch]::StartNew(); [Win]::WinD(); $deskMs = 0.0; $lastT = 0.0; $owner = $null
        while ($sw.ElapsedMilliseconds -lt 3000) {
            $f = Front; $now = $sw.Elapsed.TotalMilliseconds
            if ($f.desktop) { $deskMs += $now - $lastT }
            elseif (($f.pid -eq $app.Id -or $f.pid -eq $game.Id) -and -not $owner) { $owner = "{0} em {1:N1} ms" -f $f.proc, $now }
            $lastT = $now
        }
        $report.win_d_desktop_ms = [math]::Round($deskMs, 1); $report.win_d_owner = $owner
        Shot '3b-depois-win-d'
        # Volta ao jogo para o teste da queda.
        if ((Front).pid -ne $game.Id) {
            [void][Win]::PostMessage($script:vit, $WM_APP + 10, [IntPtr]0, [IntPtr]0); Hold 400
            if ((Front).pid -eq $app.Id) { [void][Win]::PostMessage($script:vit, $WM_APP + 10, [IntPtr]0, [IntPtr]0) }
        }
        WaitFor { (Front).pid -eq $game.Id } 8 'jogo de volta depois do Win+D' | Out-Null; Hold 1500
        # O jogo cai: processo morto à força, sem aviso.
        # Laço apertado (sem dormir): quanto tempo a tela fica sem dono.
        $sw = [Diagnostics.Stopwatch]::StartNew(); Stop-Process -Id $game.Id -Force; $killed = $sw.Elapsed.TotalMilliseconds
        $noOwner = 0.0; $lastT = $sw.Elapsed.TotalMilliseconds; $back = $null; $foreign = @()
        while ($sw.ElapsedMilliseconds -lt 3000) {
            $h = [Win]::GetAncestor([Win]::GetForegroundWindow(), 2); $now = $sw.Elapsed.TotalMilliseconds
            if ($h -eq [IntPtr]::Zero) { $noOwner += $now - $lastT }
            else { $p = [Win]::Pid($h); if ($p -eq $app.Id) { $back = $now; break }; if ($p -ne $game.Id) { $foreign += [Win]::Class($h) } }
            $lastT = $now
        }
        $report.crash_kill_returned_ms = [math]::Round($killed, 1)
        $report.crash_dashboard_front_ms = [math]::Round($back, 1)
        $report.crash_no_owner_ms = [math]::Round($noOwner, 1)
        $report.crash_foreign_windows = ($foreign | Select-Object -Unique) -join ","
        Shot "4-logo-apos-queda"
    }
    WaitFor { (Front).pid -eq $app.Id } 10 'Vitrine na frente depois do fim do jogo' | Out-Null
    $report.after_game_front = (Front).proc
    Hold 2500; Shot '7-depois'
}
catch { $report.error = $_.ToString(); Shot 'erro' }
finally {
    $report.desktop_ever_front = ($timeline | Where-Object { $_ -match 'AREA DE TRABALHO' }).Count -gt 0
    $timeline | Set-Content "$out\timeline.txt" -Encoding utf8
    $report | ConvertTo-Json | Set-Content "$out\report.json" -Encoding utf8
    Get-Process $GameExe -ErrorAction SilentlyContinue | ForEach-Object { [void][Win]::NtResumeProcess($_.Handle); Stop-Process -Id $_.Id -Force }
    if (-not $app.HasExited) { Stop-Process -Id $app.Id -Force }
    $report | ConvertTo-Json
    "--- linha do tempo ---"; $timeline
}
