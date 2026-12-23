# Um controle Xbox virtual do próprio Windows (InputInjector): nada é instalado, e ele some ao
# sair. Lê comandos da entrada: "botao <GamepadButtons>", "solta", "vara <x>", "fim".
[void][Windows.UI.Input.Preview.Injection.InputInjector,Windows.UI.Input.Preview.Injection,ContentType=WindowsRuntime]
$i=[Windows.UI.Input.Preview.Injection.InputInjector]::TryCreate()
if($null -eq $i){'sem injetor';exit 2}
$i.InitializeGamepadInjection()
function Enviar([string]$b,[double]$x,[double]$t){
  $g=New-Object Windows.UI.Input.Preview.Injection.InjectedInputGamepadInfo
  if($b){$g.Buttons=[Windows.Gaming.Input.GamepadButtons]$b}
  $g.LeftThumbstickX=$x;$g.LeftTrigger=$t;$i.InjectGamepadInput($g)
}
Enviar '' 0 0
'pronto'
try{ while($null -ne ($l=[Console]::In.ReadLine())){
  $p=$l.Trim().Split(' ')
  switch($p[0]){ 'botao'{Enviar $p[1] 0 0} 'tudo'{Enviar $p[1] 0.9 0.9} 'solta'{Enviar '' 0 0} 'fim'{return} }
  'ok'
} } finally { Enviar '' 0 0; $i.UninitializeGamepadInjection() }
