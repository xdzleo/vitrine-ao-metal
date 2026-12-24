# Uso: powershell -File scripts\tv-popup-smoke.ps1 -Tv <caminho do monitor> [-AppId 750920 -GameExe SOTTR]
# ABRE JANELAS E UM JOGO DE VERDADE NA TELA DO CONSOLE: rodar só quando pedido.
# 1) Uma caixa de teste aparece na tela do console: a Vitrine deve trazê-la para
#    o meio, com "LB + RB  Fechar janela"; LB+RB fecha e volta ao menu.
# 2) Um jogo com launcher próprio: o launcher deve vir para o meio da tela do
#    console, e LB+RB fecha. Capturas só da tela do console.
param([string]$Tv, [int]$AppId = 750920, [string]$GameExe = 'SOTTR', [string]$LauncherAction = 'close',
      [string]$Vitrine = (Join-Path $PSScriptRoot '..\target\release\vitrine.exe'))
$ErrorActionPreference = 'Stop'
Add-Type -Path (Join-Path $PSScriptRoot 'real-game-win.cs')
Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public static class Dpi { [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v); [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; } [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r); }'
[void][Dpi]::SetProcessDpiAwarenessContext([IntPtr]-4)
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
$artifacts = Join-Path $PSScriptRoot '..\artifacts\tv-popup'
Remove-Item $artifacts -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $artifacts -Force | Out-Null
$testProfile = Join-Path $artifacts 'profile'; New-Item -ItemType Directory (Join-Path $testProfile 'Vitrine') -Force | Out-Null
"som=1`nicones_controle=auto`nassistente_apps=1`ntela=$Tv`njogos_na_tela=1`n" | Set-Content (Join-Path $testProfile 'Vitrine\preferencias.txt') -Encoding ascii -NoNewline
$env:LOCALAPPDATA = $testProfile
$WM_APP = 0x8000
$report = [ordered]@{}
$monitor = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$console = ([System.Windows.Forms.Screen]::AllScreens | Where-Object { -not $_.Primary } | Select-Object -First 1).Bounds
$report.console_screen = "$console"
function Shot($name) {
    $b = New-Object System.Drawing.Bitmap $console.Width, $console.Height
    $g = [System.Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($console.Location, [System.Drawing.Point]::Empty, $console.Size)
    $s = New-Object System.Drawing.Bitmap 1280, ([int](1280 * $console.Height / $console.Width))
    $g2 = [System.Drawing.Graphics]::FromImage($s); $g2.InterpolationMode = 'HighQualityBicubic'; $g2.DrawImage($b, 0, 0, $s.Width, $s.Height)
    $s.Save((Join-Path $artifacts "$name.png")); $g.Dispose(); $g2.Dispose(); $b.Dispose(); $s.Dispose()
}
function RectOf($h) { $r = New-Object Dpi+R; [void][Dpi]::GetWindowRect($h, [ref]$r); $r }
function OnMonitor($r) { $r.l -lt $monitor.Right -and $r.r -gt $monitor.Left -and $r.t -lt $monitor.Bottom -and $r.b -gt $monitor.Top }
function WaitFor([scriptblock]$cond, [int]$seconds, [string]$what) {
    $end = (Get-Date).AddSeconds($seconds)
    while ((Get-Date) -lt $end) { $v = & $cond; if ($v) { return $v }; Start-Sleep -Milliseconds 100 }
    throw "tempo esgotado: $what"
}
function Chord($vit) { [void][Win]::PostMessage($vit, $WM_APP + 12, [IntPtr]4, [IntPtr]0); Start-Sleep -Milliseconds 80; [void][Win]::PostMessage($vit, $WM_APP + 12, [IntPtr]5, [IntPtr]0) }
function StartVitrine($tag, $extra) {
    $p = Start-Process $Vitrine -ArgumentList $extra -PassThru -RedirectStandardError (Join-Path $artifacts "$tag.err") -RedirectStandardOutput (Join-Path $artifacts "$tag.out")
    $h = WaitFor { $w = [Win]::MainOf($p.Id, 'Vitrine'); if ($w -ne [IntPtr]::Zero) { $w } } 30 'janela da Vitrine'
    Start-Sleep -Milliseconds 1500
    $r = RectOf $h; $report["${tag}_vitrine_rect"] = "($($r.l),$($r.t))-($($r.r),$($r.b))"
    $report["${tag}_vitrine_on_console"] = ($r.l -eq $console.Left -and $r.t -eq $console.Top)
    return @($p, $h)
}
try {
    # ---------- 1) caixa de teste ----------
    $vp, $vit = StartVitrine 'janela' @('--bridge-window', '0')
    $x = $console.Left + 300; $y = $console.Top + 300
    $dialogScript = @"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public static class F { [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v); [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e); [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h); }'
[void][F]::SetProcessDpiAwarenessContext([IntPtr]-4)
`$f = New-Object Windows.Forms.Form; `$f.Text = 'Erro de teste da Vitrine'; `$f.FormBorderStyle = 'FixedDialog'; `$f.StartPosition = 'Manual'
`$f.Location = New-Object Drawing.Point($x, $y); `$f.Size = New-Object Drawing.Size(900, 360)
`$l = New-Object Windows.Forms.Label; `$l.Text = 'Janela de teste. Feche com LB + RB.'; `$l.Font = New-Object Drawing.Font('Segoe UI', 18); `$l.AutoSize = `$true; `$l.Location = New-Object Drawing.Point(40, 60); `$f.Controls.Add(`$l)
`$f.Add_Shown({ [F]::keybd_event(0x12,0,0,[UIntPtr]::Zero); [F]::keybd_event(0x12,0,2,[UIntPtr]::Zero); [void][F]::SetForegroundWindow(`$f.Handle) })
# -WindowStyle Hidden vale para a PRIMEIRA janela do processo: gasta numa invisível.
`$d = New-Object Windows.Forms.Form; `$d.Opacity = 0; `$d.ShowInTaskbar = `$false; `$d.Show(); `$d.Close()
[Windows.Forms.Application]::Run(`$f)
"@
    $dialogFile = Join-Path $artifacts 'dialogo.ps1'; $dialogScript | Set-Content $dialogFile -Encoding utf8
    $dp = Start-Process powershell -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $dialogFile -PassThru -WindowStyle Hidden
    $dh = WaitFor { $w = [Win]::MainOf($dp.Id, 'Erro de teste da Vitrine'); if ($w -ne [IntPtr]::Zero) { $w } } 40 'caixa de teste'
    Start-Sleep -Seconds 3
    $r = RectOf $dh
    $report.dialog_rect = "($($r.l),$($r.t))-($($r.r),$($r.b))"
    $cx = ($r.l + $r.r) / 2 - $console.Left; $report.dialog_centered_on_console = ([math]::Abs($cx - $console.Width / 2) -lt 40)
    $report.dialog_presented_log = [bool](Select-String -Path (Join-Path $artifacts 'janela.err') -Pattern 'janela por cima' -Quiet)
    Shot '1-caixa-no-meio'
    Chord $vit
    $report.dialog_closed_by_lb_rb = [bool](WaitFor { $dp.HasExited } 8 'caixa fechar')
    Start-Sleep -Milliseconds 800
    $report.after_close_foreground_vitrine = ([Win]::Pid([Win]::GetForegroundWindow()) -eq $vp.Id)
    Shot '2-depois-de-fechar'
    Stop-Process -Id $vp.Id -Force; Start-Sleep -Seconds 1

    # ---------- 2) jogo com launcher ----------
    $vp, $vit = StartVitrine 'jogo' @('--session-test-steam', $AppId)
    # A Steam pode reabrir o executável (outro PID): vale qualquer processo do
    # jogo que tenha janela visível.
    $gh = WaitFor { $p = Get-Process $GameExe -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne [IntPtr]::Zero } | Select-Object -First 1; if ($p) { $script:game = $p; $p.MainWindowHandle } } 150 'janela do jogo'
    Start-Sleep -Seconds 6
    $r = RectOf $gh
    $report.game_window = "$([Win]::Class($gh)) '$([Win]::Title($gh))' ($($r.l),$($r.t))-($($r.r),$($r.b))"
    $report.game_window_on_monitor = OnMonitor $r
    $report.game_presented_log = [bool](Select-String -Path (Join-Path $artifacts 'jogo.err') -Pattern 'janela por cima|bridge snapshot' -Quiet)
    Shot '3-launcher-no-meio'
    if ($LauncherAction -eq 'close') {
        Chord $vit
        $closed = $false; try { $closed = [bool](WaitFor { $game.HasExited -or -not [Win]::IsWindowVisible($gh) } 10 'launcher fechar') } catch {}
        $report.launcher_closed_by_lb_rb = $closed
        Start-Sleep -Seconds 1
        Shot '4-depois-do-launcher'
    } else {
        # Direcional no launcher: baixo, cima, e A em "Jogar".
        $press = { param($kind) [void][Win]::PostMessage($vit, $WM_APP + 12, [IntPtr]$kind, [IntPtr]0); Start-Sleep -Milliseconds 900 }
        & $press 7; Shot '3b-direcional-baixo'
        & $press 6; Shot '3c-direcional-cima'
        & $press 0
        $started = $false; try { $started = [bool](WaitFor { Select-String -Path (Join-Path $artifacts 'jogo.err') -Pattern 'sessão: Started' -Quiet } 90 'jogo iniciar') } catch {}
        $report.game_started_from_launcher = $started
        Start-Sleep -Seconds 20
        $r = RectOf $game.MainWindowHandle
        $report.game_running_window = "($($r.l),$($r.t))-($($r.r),$($r.b)) no_monitor=$(OnMonitor $r)"
        Shot '4-jogo-na-tela-do-console'
    }
}
catch { $report.error = $_.ToString(); Shot 'erro' }
finally {
    Get-Process $GameExe -ErrorAction SilentlyContinue | Stop-Process -Force
    Get-Process vitrine, vitrine_shell -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq (Resolve-Path $Vitrine).Path -or $_.Path -like '*vitrine_shell*' -and $_.Path -like ((Split-Path (Resolve-Path $Vitrine).Path) + '*') } | Stop-Process -Force
    Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object { $_.CommandLine -like '*dialogo.ps1*' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
    $report | ConvertTo-Json | Set-Content (Join-Path $artifacts 'report.json') -Encoding utf8
    $report | ConvertTo-Json
}
