# A prova do quick resume com o joguinho (`examples/joguinho.rs`): abre, guarda e volta, N vezes.
#   prova.ps1 -Saida <pasta target\release> [-Vezes 3] [-Placa 256] [-Ram 512] [-Jogos 1] [-Nvidia] [-Nascem] [-Espera 5] [-Prova confere|falha-cedo|falha-tarde|cai-cedo|cai-tarde]
# Sem -Nvidia, só toca no vídeo integrado.
param([string]$Saida, [int]$Vezes = 3, [int]$Placa = 256, [int]$Ram = 512, [int]$Jogos = 1, [switch]$Nvidia, [int]$Espera = 5, [switch]$Nascem, [string]$Prova = '', [string]$Pasta = "$env:TEMP\matrix-retomar-prova")
$ErrorActionPreference = 'Stop'
$Pasta = [IO.Path]::GetFullPath($Pasta); $Saida = [IO.Path]::GetFullPath($Saida)
$env:MATRIX_RETOMAR_TESTE = '1'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
New-Item -ItemType Directory -Force "$Pasta\jogo", "$Pasta\guardados", "$env:LOCALAPPDATA\Vitrine\guardados" | Out-Null
Copy-Item "$Saida\examples\joguinho.exe" "$Pasta\jogo\joguinho.exe" -Force
$cond = "$Saida\matrix_retomar_host.exe"
function Pede([string[]]$a) {
    $r = Start-Process $cond -ArgumentList ($a | ForEach-Object { "`"$_`"" }) -NoNewWindow -Wait -PassThru -RedirectStandardOutput "$Pasta\o.txt" -RedirectStandardError "$Pasta\e.txt"
    Get-Content "$Pasta\e.txt" -Encoding utf8 | ForEach-Object { "      $_" }
    "   $($a[0]) $($a[1]): sai $($r.ExitCode) | $(Get-Content "$Pasta\o.txt" -Encoding utf8)"
    $script:codigo = $r.ExitCode
}
# Tarefas de fora nascendo no jogo parado, como as que o Windows e os overlays criam.
Add-Type -Namespace M -Name T -MemberDefinition @'
[DllImport("kernel32")] public static extern IntPtr CreateRemoteThread(IntPtr p, IntPtr a, IntPtr s, IntPtr f, IntPtr x, uint c, IntPtr id);
[DllImport("kernel32")] public static extern IntPtr GetModuleHandleA(string n);
[DllImport("kernel32")] public static extern IntPtr GetProcAddress(IntPtr m, string n);
'@
$sono = [M.T]::GetProcAddress([M.T]::GetModuleHandleA('kernel32.dll'), 'Sleep')
function Nasce($j) { if ($Nascem) { 1..8 | ForEach-Object { [void][M.T]::CreateRemoteThread($j.p.Handle, 0, 0, $sono, [IntPtr]1, 0, 0) } } }
$todos = 1..$Jogos | ForEach-Object {
    $a = @($Placa, $Ram, 3600); if ($Nvidia) { $a += 'nvidia' }
    $p = Start-Process "$Pasta\jogo\joguinho.exe" -ArgumentList $a -NoNewWindow -PassThru -RedirectStandardOutput "$Pasta\jogo$_.txt"
    [void]$p.Handle
    [pscustomobject]@{ p = $p; nasceu = $p.StartTime.ToFileTimeUtc(); n = $_; arq = "$Pasta\guardados\$_.mem" }
}
try {
    foreach ($j in $todos) { Pede @('entrar', $j.p.Id, $j.nasceu, "$Pasta\jogo\joguinho.exe", "$Pasta\jogo", "$Saida\matrix_retomar.dll"); if ($codigo) { return } }
    Start-Sleep 6
    foreach ($v in 1..$Vezes) {
        "volta $v"
        foreach ($j in $todos) { Pede (@('guardar', $j.p.Id, $j.nasceu, $j.arq) + @($Prova | Where-Object { $_ })); if ($codigo -and $j.p.HasExited) { return } }
        Start-Sleep 2
        foreach ($j in $todos) { $j.p.Refresh(); "      parado: $([math]::Round($j.p.WorkingSet64/1MB)) MB de RAM; $(@(Get-Content "$Pasta\jogo$($j.n).txt").Count) linhas" }
        foreach ($j in $todos) { Nasce $j; Pede @('voltar', $j.p.Id, $j.nasceu, $j.arq); if ($codigo) { return } }
        Start-Sleep $Espera
        foreach ($j in $todos) { "   jogo $($j.n): $(Get-Content "$Pasta\jogo$($j.n).txt" -Tail 1); $(@(Get-Content "$Pasta\jogo$($j.n).txt").Count) linhas" }
    }
} finally {
    foreach ($j in $todos) {
        "   RUIM no jogo $($j.n): $(@(Select-String 'RUIM' "$Pasta\jogo$($j.n).txt").Count); fechou sozinho: $($j.p.HasExited) $(if ($j.p.HasExited) { '0x{0:X8}' -f $j.p.ExitCode })"
        Select-String 'QUEDA|PILHA' "$Pasta\jogo$($j.n).txt" | ForEach-Object Line
        if (-not $j.p.HasExited) { Stop-Process -Id $j.p.Id -Force }
        Get-Content "$env:LOCALAPPDATA\Vitrine\guardados\jogo-$($j.p.Id).log" -ErrorAction SilentlyContinue | Select-Object -Last 14
        Remove-Item "$env:LOCALAPPDATA\Vitrine\guardados\jogo-$($j.p.Id).log" -ErrorAction SilentlyContinue
    }
}
