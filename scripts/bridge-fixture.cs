// Local UI Automation integration fixture. No network, accounts or real games.
using System;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Threading;
using System.Windows.Forms;
class BridgeFixture {
    static string log;
    static void Record(string s) { File.AppendAllText(log,s+"\n"); }
    [STAThread] static void Main(string[] args) {
        log=args.Length>0?args[0]:Environment.GetEnvironmentVariable("VITRINE_FIXTURE_LOG");
        Application.EnableVisualStyles();
        Form f=new Form {Text=args.Length>1?"Bridge Test Game":"Vitrine Launcher Fixture",Width=960,Height=650,StartPosition=FormStartPosition.CenterScreen};
        if(args.Length>1) { f.Shown+=(s,e)=>Record("game:"+Process.GetCurrentProcess().Id);Application.Run(f);return; }
        var label=new Label{Text="Faça login ou selecione Jogar",Left=35,Top=25,Width=600};f.Controls.Add(label);
        var play=new Button{Text="Jogar",Name="PlayButton",Left=35,Top=65,Width=260,Height=45};
        play.Click+=(s,e)=>{Record("play");label.Text="Jogar foi acionado";};f.Controls.Add(play);
        var disabled=new Button{Text="Não disponível",Left=320,Top=65,Width=200,Enabled=false};f.Controls.Add(disabled);
        var option=new CheckBox{Text="Lembrar minha conta",Name="Remember",Left=35,Top=130,Width=300};
        option.CheckedChanged+=(s,e)=>Record("checked:"+option.Checked);f.Controls.Add(option);
        f.Controls.Add(new Label{Text="Nome",Left=35,Top=175});
        var name=new TextBox{Name="UserName",AccessibleName="Nome",Left=35,Top=200,Width=300};
        name.HandleCreated+=(s,e)=>Record("name-window:"+name.Handle.ToInt64());
        name.TextChanged+=(s,e)=>Record("name:"+name.Text);f.Controls.Add(name);
        f.Controls.Add(new Label{Text="Senha",Left=35,Top=240});
        var password=new TextBox{Name="Password",AccessibleName="Senha",UseSystemPasswordChar=true,Text="DO_NOT_EXPOSE_THIS",Left=35,Top=270,Width=300};
        password.TextChanged+=(s,e)=>Record("password:"+(password.Text=="test-secret"));f.Controls.Add(password);
        var dialog=new Button{Text="Abrir opções",Name="Dialog",Left=35,Top=320,Width=260,Height=45};
        dialog.Click+=(s,e)=>{using(var d=new Form{Text="Opções do launcher",Width=400,Height=250}){
            var ok=new Button{Text="Concluir",Dock=DockStyle.Bottom};ok.Click+=(a,b)=>d.Close();d.Controls.Add(ok);d.ShowDialog(f);
        }};f.Controls.Add(dialog);
        var launch=new Button{Text="Iniciar jogo de teste",Name="LaunchGame",Left=35,Top=390,Width=300,Height=45};
        launch.Click+=(s,e)=>{Process.Start(Path.Combine(Path.GetDirectoryName(Application.ExecutablePath),"BridgeGame.exe"),"\""+log+"\" --game");f.Close();};f.Controls.Add(launch);
        var slow=new Button{Text="Simular aplicativo travado",Name="Slow",Left=35,Top=470,Width=300,Height=45};
        slow.Click+=(s,e)=>{Record("slow");Thread.Sleep(10000);};f.Controls.Add(slow);
        f.Shown+=(s,e)=>Record("window:"+f.Handle.ToInt64());
        Application.Run(f);
    }
}
