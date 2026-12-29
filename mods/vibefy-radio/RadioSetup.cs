using System;
using System.IO;
using System.Reflection;
using System.Linq;
using System.Diagnostics;
using System.Windows.Forms;
using System.Security.Cryptography;
using System.Web.Script.Serialization;
using System.Collections.Generic;

class RadioSetup {
    static readonly string[] Engines = {"victory-amd.exe","victory.exe","vodka.exe","vodka-continued.exe","vodka-znver5.exe","larpcity.exe"};
#if CUTS
    const string Station="JuiceWrld_Vault gta 6 radio";
    const string Plugin="JuiceVault_Cuts_Radio.asi";
#else
    const string Station="Vibefy gta 6 radio";
    const string Plugin="Vibefy_Radio.asi";
#endif
    static readonly string[] Files = {@"VibefyRadio\yt-dlp.exe",@"VibefyRadio\VibefyRadio.exe",Plugin};
    static string Bogdy = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"VIctoryBogdy");
    static bool Engine(string dir) { return Engines.Any(e=>File.Exists(Path.Combine(dir,e))); }
    static string Selected(string root) {
        string launcher=Path.Combine(root,"launcher"), file=Path.Combine(launcher,"config.json");
        if(!File.Exists(file)) return root;
        var cfg=new JavaScriptSerializer().Deserialize<Dictionary<string,object>>(File.ReadAllText(file));
        object tag, custom;
        if(!cfg.TryGetValue("selected",out tag) || !System.Text.RegularExpressions.Regex.IsMatch(Convert.ToString(tag),@"^v[\w.-]{1,48}$")) return root;
        string library=cfg.TryGetValue("install_dir",out custom)? Convert.ToString(custom):"";
        foreach(string dir in new[]{library,Path.Combine(launcher,"versions")}) {
            if(!System.Text.RegularExpressions.Regex.IsMatch(dir,@"^[A-Za-z]:[\\/]")) continue;
            var path=Path.Combine(dir,tag.ToString());
            if(Engine(path))return path;
        }
        throw new IOException("Selected version missing. Choose the installed game folder.");
    }
    static bool Named(string dir,string name){return String.Equals(Path.GetFileName(dir),name,StringComparison.OrdinalIgnoreCase);}
    static string Resolve(string dir) {
        dir=Path.GetFullPath(dir).TrimEnd('\\');
        if(Named(dir,"mods") || Named(dir,"launcher"))dir=Path.GetDirectoryName(dir);
        if(Named(dir,"VIctoryBogdy"))dir=Selected(dir);
        if(!Engine(dir)) throw new IOException("Choose the folder containing victory-amd.exe, victory.exe, vodka.exe, vodka-continued.exe, vodka-znver5.exe or larpcity.exe.");
        return dir;
    }
    static void Regular(string path){
        try{if((File.GetAttributes(path)&FileAttributes.ReparsePoint)!=0)throw new IOException("Linked folder or file: "+path);}
        catch(FileNotFoundException){} catch(DirectoryNotFoundException){}
    }
    static string Hash(Stream stream){using(stream)using(var sha=SHA256.Create())return BitConverter.ToString(sha.ComputeHash(stream)).Replace("-","");}
    static string Digest(string f){return Hash(File.OpenRead(f));}
    static Stream Resource(int i){return Assembly.GetExecutingAssembly().GetManifestResourceStream("file"+i);}
    static bool Hook(string root){return new[]{"ViceHook.dll",@"mods\ViceHook.dll"}.Any(f=>File.Exists(Path.Combine(root,f)));}
    static void Install(string root) {
        if(Engines.Concat(new[]{"game_scarlett_master.exe","VibefyRadio.exe"}).Any(e=>Process.GetProcessesByName(Path.GetFileNameWithoutExtension(e)).Length>0))
            throw new IOException("Close the game and radio before installing.");
        string mods=Path.Combine(root,"mods"), player=Path.Combine(mods,"VibefyRadio");
        foreach(var p in new[]{root,mods,player})Regular(p);
        if(File.Exists(Path.Combine(mods,"vi_radio.asi")))throw new IOException("Move legacy vi_radio.asi outside mods before installing.");
        var changes=new List<int>();
        var expected=new string[3];
        var prior=new string[3];
        for(int i=0;i<3;i++){
            string f=Path.Combine(mods,Files[i]);Regular(f);
            expected[i]=Hash(Resource(i));
            if(File.Exists(f)){
                prior[i]=Digest(f);
                if(prior[i]==expected[i])continue;
                if(!Known(i).Contains(prior[i]))
                    throw new IOException("Unrecognized file. Move it outside mods before installing: "+f);
            }
            changes.Add(i);
        }
        if(changes.Count==0)return;
        Directory.CreateDirectory(player);
        string backup=Path.Combine(root,"VibefyRadioBackup");
        Regular(backup);
        backup=Path.Combine(backup,DateTime.UtcNow.ToString("yyyyMMdd-HHmmss")+"-"+Guid.NewGuid().ToString("N"));
        var done=new Stack<int>();
        try{
            foreach(int i in changes){
                string f=Path.Combine(mods,Files[i]),tmp=f+"."+Guid.NewGuid().ToString("N")+".tmp";
                try{
                    using(var dst=new FileStream(tmp,FileMode.CreateNew,FileAccess.Write))
                    using(var src=Resource(i))src.CopyTo(dst);
                    if(Digest(tmp)!=expected[i]) throw new IOException("Verification failed.");
                    if(prior[i]!=null){
                        Directory.CreateDirectory(backup);
                        if(Digest(f)!=prior[i])throw new IOException("Existing file changed.");
                        File.Replace(tmp,f,Path.Combine(backup,Path.GetFileName(f)));
                    } else File.Move(tmp,f);
                    done.Push(i);
                    if(Digest(f)!=expected[i])throw new IOException("Install verification failed.");
                }finally{if(File.Exists(tmp))File.Delete(tmp);}
            }
        }catch{
            foreach(int i in done){
                string f=Path.Combine(mods,Files[i]);
                if(prior[i]!=null)File.Replace(Path.Combine(backup,Path.GetFileName(f)),f,null);
                else if(Digest(f)==expected[i])File.Delete(f);
            }
            throw;
        }
    }
    static string[] Known(int i){
        using(var reader=new StreamReader(Assembly.GetExecutingAssembly().GetManifestResourceStream("known")))
            return reader.ReadToEnd().Split('\n').Where(s=>s.StartsWith(i+" ")).Select(s=>s.Substring(2).Trim()).ToArray();
    }
    [STAThread] static int Main(string[] args){
        try{
            if(args.Length>0){
                if(args.Length!=2 || (args[0]!="/install" && args[0]!="/check"))return 2;
                string dir=Resolve(args[1]);
                if(args[0]=="/install")Install(dir);
                return 0;
            }
            Application.EnableVisualStyles();
            var form=new Form{Text=Station+" 0.4.14",Width=540,Height=254,StartPosition=FormStartPosition.CenterScreen,MaximizeBox=false,FormBorderStyle=FormBorderStyle.FixedDialog};
            var label=new Label{Left=18,Top=16,Width=480,Height=24,Text="Choose your game folder or drop it here"};
            var path=new TextBox{Left=18,Top=48,Width=382,ReadOnly=true};
            var browse=new Button{Left=410,Top=46,Width=92,Text="Browse..."};
            var status=new Label{Left=18,Top=85,Width=484,Height=60};
            var install=new Button{Left=322,Top=153,Width=180,Height=38,Text="Install / Update",Enabled=false};
            Action<string> choose=p=>{
                install.Enabled=false;
                try{path.Text=Resolve(p);status.Text=Hook(path.Text)?"ViceHook detected. Close the game before installing.":"ViceHook not detected. The tablet requires ViceHook with pixel texture support. Radio playback also requires ASI support.";install.Enabled=true;}
                catch(Exception e){path.Text="";status.Text=e.Message;}
            };
            browse.Click+=(s,e)=>{using(var dialog=new FolderBrowserDialog{ShowNewFolderButton=false})if(dialog.ShowDialog()==DialogResult.OK)choose(dialog.SelectedPath);};
            install.Click+=(s,e)=>{
                try{install.Enabled=false;Install(Resolve(path.Text));status.Text="Installed. Select "+Station+" in a vehicle. "+(Hook(path.Text)?"Press T for the tablet.":"Add ViceHook for tablet controls.");}
                catch(Exception ex){status.Text=ex.Message;install.Enabled=true;}
            };
            form.AllowDrop=true;
            form.DragEnter+=(s,e)=>{if(e.Data.GetDataPresent(DataFormats.FileDrop))e.Effect=DragDropEffects.Copy;};
            form.DragDrop+=(s,e)=>choose(((string[])e.Data.GetData(DataFormats.FileDrop))[0]);
            form.Controls.AddRange(new Control[]{label,path,browse,status,install});
            if(Directory.Exists(Bogdy))choose(Bogdy);
            Application.Run(form);return 0;
        }catch(Exception e){Console.Error.WriteLine(e.Message);return 1;}
    }
}
