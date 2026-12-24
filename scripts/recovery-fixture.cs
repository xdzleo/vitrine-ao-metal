// Disposable child of the recovery smoke test; never launches a real game.
using System;
using System.Diagnostics;
using System.IO;
using System.Threading;
using System.Windows.Forms;
class RecoveryFixture {
    [STAThread] static void Main(string[] args) {
        string mode=args.Length>0?args[0]:"normal";
        string data=Path.Combine(Environment.GetEnvironmentVariable("LOCALAPPDATA"),"Vitrine");
        if(mode=="game") {var game=new Form();game.Text="Vitrine Recovery Game Fixture";Application.Run(game);return;}
        File.AppendAllText(Path.Combine(data,"fixture.txt"),mode+" "+Process.GetCurrentProcess().Id+" "+String.Join(" ",args)+"\n");
        if(mode=="crash"){Environment.Exit(42);return;}
        if(mode=="normal"){Environment.Exit(0);return;}
        if(mode=="startup"){Thread.Sleep(60000);return;}
        string prefix=Environment.GetEnvironmentVariable("VITRINE_SUPERVISOR_EVENTS");
        using(var ready=EventWaitHandle.OpenExisting(prefix+".ready")) ready.Set();
        if(mode=="hang-game") {
            var start=new ProcessStartInfo(Application.ExecutablePath,"game");
            start.UseShellExecute=false;start.EnvironmentVariables.Remove("VITRINE_SUPERVISOR_EVENTS");
            var game=Process.Start(start);File.WriteAllText(Path.Combine(data,"game.pid"),game.Id.ToString());
            Thread.Sleep(60000);return;
        }
        if(mode=="hang"){Thread.Sleep(60000);return;}
        using(var pulse=EventWaitHandle.OpenExisting(prefix+".pulse")) {
            for(int i=0;i<30;i++){pulse.Set();Thread.Sleep(100);}
        }
    }
}
