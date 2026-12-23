using System.IO;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text.Json;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using Smd.Desktop;

namespace Smd.Tests;
internal class Program
{
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern bool CreateHardLinkW(string path,string target,IntPtr unused);
    static void Expect(bool value,string message)
    {
        if(!value) throw new Exception(message);
    }
    static void MainLoop() => Dispatcher.CurrentDispatcher.Invoke(()=>{},DispatcherPriority.ApplicationIdle);
    [STAThread]
    static int Main(string[] args)
    {
        string area=Directory.CreateTempSubdirectory("smd-tests-").FullName;
        var storage=Path.Combine(area,"history");
        Environment.SetEnvironmentVariable("SMD_HOME",storage);
        var root=Directory.CreateDirectory(Path.Combine(area,"fixture")).FullName;
        try
        {
            var old=DateTime.UtcNow.AddDays(-90);
            string FileAt(string path,int length=0)
            {
                string full=Path.Join(root,path);
                Directory.CreateDirectory(Path.GetDirectoryName(full)!);
                using(var f=new FileStream(full,FileMode.CreateNew)) { if(length>0) f.Write(new byte[length]); }
                File.SetLastWriteTimeUtc(full,old);
                return full;
            }
            FileAt(@"工程\package.json");
            FileAt(@"工程\pnpm-lock.yaml");
            var source=FileAt(@"工程\node_modules\common",2<<20);
            FileAt(@"工程\node_modules\own",1<<20);
            FileAt(@"other\Cargo.toml");
            FileAt(@"other\target\CACHEDIR.TAG");
            var other=Directory.CreateDirectory(Path.Join(root,"other","target")).FullName;
            Expect(CreateHardLinkW(Path.Join(other,"common"),source,0),"NTFS hard link");
            string outside=Path.Join(area,"external");
            Expect(CreateHardLinkW(outside, FileAt(@"other\target\outside",1<<20),0),"external hard link");
            FileAt(@"old\package.json");
            FileAt(@"old\package-lock.json");
            FileAt(@"old\node_modules\x",3<<20);
            FileAt(@"active\package.json");
            FileAt(@"active\pnpm-lock.yaml");
            File.SetLastWriteTimeUtc(FileAt(@"active\node_modules\x",1<<20),DateTime.UtcNow);
            FileAt(@"python\pyproject.toml");
            FileAt(@"python\uv.lock");
            FileAt(@"python\.venv\pyvenv.cfg",4096);
            FileAt(@"python\.venv\Lib\blob",1<<20);
            FileAt(@"other\.ssh\key",1<<20);
            FileAt(@"OneDrive\private.xlsx",1<<20);
            FileAt(@"unrelated\bin\personal",1<<20);
            FileAt(@".ollama\models\blobs\part",1<<20);
            if(args.Contains("--cache"))
            {
                var location=Path.Join(root,"isolated-uv-cache");
                Environment.SetEnvironmentVariable("UV_CACHE_DIR",location);
                FileAt(@"isolated-uv-cache\CACHEDIR.TAG",48);
                FileAt(@"isolated-uv-cache\archive-v0\unused\file.bin",4096);
                Environment.SetEnvironmentVariable("PIP_CACHE_DIR",Path.Join(root,"isolated-pip-cache"));
                FileAt(@"isolated-pip-cache\wheels\aa\test\sample-1.0-py3-none-any.whl",4096);
                Environment.SetEnvironmentVariable("NPM_CONFIG_CACHE",Path.Join(root,"isolated-npm-cache"));
                Environment.SetEnvironmentVariable("NPM_CONFIG_USERCONFIG",Path.Join(area,"empty.npmrc"));
                FileAt(@"isolated-npm-cache\_cacache\index-v5\dummy",4096);
                Environment.SetEnvironmentVariable("NUGET_PACKAGES",Path.Join(root,"isolated-nuget-cache"));
                FileAt(@"isolated-nuget-cache\sample\1.0.0\sample.1.0.0.nupkg",4096);
            }
            var cache=FileAt(@".nuget\packages\a",1<<20);
            Expect(CreateHardLinkW(Path.Join(root,"same-package"),cache,0),"cross-category hard link");
            FileAt(@"test.csproj");
            FileAt(@"obj\temp",2<<20);
            FileAt(@"repo\package.json");
            FileAt(@"repo\package-lock.json");
            FileAt(@"repo\node_modules\keep",2<<20);
            FileAt(@"repo\web.csproj");
            FileAt(@"repo\bin\Debug\sample.deps.json",4096);
            FileAt(@"repo\obj\project.assets.json",4096);
            File.WriteAllText(FileAt(@"repo\.gitignore"),"bin/\r\n#\n");
            string repo=Path.Join(root,"repo");
            void Git(params string[] command)
            {
                var psi=new ProcessStartInfo("git.exe"){ CreateNoWindow=true,UseShellExecute=false,WorkingDirectory=repo };
                foreach(var arg in command) psi.ArgumentList.Add(arg);
                using var p=Process.Start(psi)!;
                p.WaitForExit(); Expect(p.ExitCode==0,"git");
            }
            Git("init","-q");Git("add","--force","node_modules/keep");
            foreach(var path in Directory.EnumerateDirectories(root,"*",SearchOption.AllDirectories))
                Directory.SetLastWriteTimeUtc(path,old);
            var before=Directory.GetFiles(root,"*",SearchOption.AllDirectories).Select(f=>(f,File.GetLastWriteTimeUtc(f),new FileInfo(f).Length)).ToArray();
            Report Read() => Scanner.ScanAsync(root).GetAwaiter().GetResult();
            var r=Read();
            Item Find(string suffix) => r.Items.Single(i=>i.Path.EndsWith(suffix,StringComparison.Ordinal));
            var a=Find(@"工程\node_modules");var b=Find(@"other\target");
            Expect(r.AllocatedBytes==r.Categories.Values.Sum(),"category sum");
            Expect(r.AllocatedBytes==r.LogicalBytes-(3<<20),"shared allocation sum");
            Expect(r.Categories[Kind.Cache]>=(1<<19),"shared allocation split");
            Expect(Find(@"python\.venv").Estimate==(1<<20)+4096 && Find(@"python\.venv").Suggested, "venv metadata");
            Expect(a.Restore=="pnpm install --frozen-lockfile" && a.Estimate==1<<20,"pnpm");
            Expect(b.Estimate==0 && r.Plan([a,b,a]).Immediate==3<<20,"selection includes hard link once and excludes external");
            Expect(Find(@"old\node_modules").Suggested && !Find(@"active\node_modules").Suggested,"activity");
            Expect(!Find(@"repo\node_modules").Selectable,"tracked file");
            Expect(Find(@"repo\bin").Selectable && !Find(@"repo\obj").Selectable,"ignored build outputs");
            Expect(!r.Items.Any(i=>i.Path.Contains("unrelated")) && r.Skipped>=3,"exclusions");
            Expect(Find(@".ollama\models").Kind==Kind.Model && Find(@".nuget\packages").Kind==Kind.Cache,"recognizers");
            Expect(JsonDocument.Parse(r.Json()).RootElement.GetProperty("preview").GetBoolean(),"JSON");
            Expect(History.Save(r).Count==1,"first snapshot");
            var points=History.Save(Read());
            Expect(points.Count==2 && points[0].Categories.All(kv=>points[1].Categories[kv.Key]==kv.Value),"stable history");
            Expect(before.SequenceEqual(Directory.GetFiles(root,"*",SearchOption.AllDirectories).Select(f=>(f,File.GetLastWriteTimeUtc(f),new FileInfo(f).Length))),"scan modified fixture");
            var scope=Scanner.ScanAsync(other).GetAwaiter().GetResult();
            Expect(History.Save(scope).Count==1,"separate scope");
            using var cancel=new CancellationTokenSource();
            cancel.Cancel();
            try { Scanner.ScanAsync(root,cancel:cancel.Token).GetAwaiter().GetResult(); throw new Exception("cancellation ignored"); }
            catch(OperationCanceledException){}
            Result Run(Report report,params Item[] chosen) => Cleanup.RunAsync(report,chosen).GetAwaiter().GetResult();
            void Done(Report report, params Item[] chosen)
            {
                var result=Run(report,chosen);
                Expect(result.Completed==chosen.Length,string.Join("\n",result.Entries.Select(x=>$"{x.Path}: {x.Message}")));
            }
            bool Reject(Report report,Item item)
            {
                try { Run(report,item);return false; }
                catch(InvalidOperationException){return true;}
            }
            Expect(Reject(r,Find(@"repo\node_modules")) && File.Exists(Path.Join(repo,@"node_modules\keep")),"tracked");
            Expect(Reject(scope,a) && Reject(Samples.Create().Item1,a),"forged or demo");
            var active=Find(@"active\node_modules");
            using (var locked=File.Open(Path.Join(active.Path,"x"),FileMode.Open,FileAccess.Read,FileShare.None))
                Expect(Run(r,active).Entries.Single().Status==Outcome.Skipped && File.Exists(locked.Name),"locking");
            FileAt(@"active\node_modules\added",5120);
            Expect(Run(r,active).Entries.Single().Status==Outcome.Skipped && File.Exists(Path.Join(active.Path,"x")),"stale");
            var oldItem=Find(@"old\node_modules");
            Directory.Move(oldItem.Path,oldItem.Path+".previous");
            FileAt(@"old\node_modules\x",3<<20);
            Directory.SetLastWriteTimeUtc(oldItem.Path,old);
            Expect(Run(r,oldItem).Entries.Single().Status==Outcome.Skipped && File.Exists(Path.Join(oldItem.Path,"x")),"replaced root");
            Done(r,a,b,Find(@"python\.venv"));
            Done(r,Find(@"repo\bin"));
            Expect(!Directory.Exists(Path.Join(repo,"bin")) && File.Exists(Path.Join(repo,@"obj\project.assets.json")),"scoped .NET removal");
            Expect(!Directory.Exists(a.Path) && !Directory.Exists(b.Path) && File.Exists(outside) &&
                File.Exists(Path.Join(root,@"工程\pnpm-lock.yaml")) && File.Exists(Path.Join(root,@"python\pyproject.toml")),"protected data");
            Expect(History.Journal(a.Group).Single().Restore==a.Restore && History.Journal().All(x=>x.Status!=Outcome.Started),"journal");
            var newReport=Read();
            var hibernate=Cleanup.Hibernate(newReport,Path.Join(root,"active"));
            Expect(hibernate.Length==1,"hibernate targets");
            Done(newReport,hibernate);
            Expect(!Directory.Exists(active.Path) && Directory.Exists(oldItem.Path),"hibernate");
            FileAt(@"repo\node_modules_second\package.json");
            FileAt(@"repo\node_modules_second\package-lock.json");
            FileAt(@"repo\node_modules_second\node_modules\added",1024);
            var tracked=Read();
            var added=tracked.Items.Single(x=>x.Path.EndsWith(@"node_modules_second\node_modules"));
            Git("add","--force","node_modules_second/node_modules/added");
            Expect(Run(tracked,added).Entries.Single().Status==Outcome.Skipped && Directory.Exists(added.Path),"git changed");
            if(args.Contains("--cache"))
            {
                var fake=Find("isolated-uv-cache");
                Expect(fake.Path==Environment.GetEnvironmentVariable("UV_CACHE_DIR") && fake.Selectable,"isolated tool");
                Done(r,fake);
                Expect(!File.Exists(Path.Join(fake.Path,@"archive-v0\unused\file.bin")),"uv orphan not purged");
                var pip=Find("isolated-pip-cache");
                var npm=Find("isolated-npm-cache");
                Expect(pip.Selectable && npm.Selectable,"cache command locations");
                Done(r,pip,npm);
                Expect(!File.Exists(Path.Join(pip.Path,@"wheels\aa\test\sample-1.0-py3-none-any.whl")),"isolated pip wheel");
                Expect(!File.Exists(Path.Join(npm.Path,@"_cacache\index-v5\dummy")),"isolated npm cache");
                var nuget=Find("isolated-nuget-cache");
                Expect(nuget.Selectable && nuget.Path==Environment.GetEnvironmentVariable("NUGET_PACKAGES"),"isolated NuGet");
                Done(r,nuget);
                Expect(!File.Exists(Path.Join(nuget.Path,@"sample\1.0.0\sample.1.0.0.nupkg")),"isolated NuGet cache");
                var personal=FileAt(@"isolated-nuget-cache\notes.txt",1024);
                var mixedReport=Read();
                var mixed=mixedReport.Items.Single(x=>x.Path==nuget.Path);
                Expect(Run(mixedReport,mixed).Entries.Single().Status==Outcome.Skipped && File.Exists(personal),"mixed NuGet cache protected");
                Expect(File.Exists(cache),"other cache not touched");
            }
            if(args.Contains("--recycle"))
            {
                var f=FileAt("smd-recycle-check-"+Guid.NewGuid().ToString("N")+".txt",64);
                var id=Native.Inspect(f,new byte[24])!.Value.Id;
                var item=new Item { Identity=id,Path=f,LastWrite=File.GetLastWriteTimeUtc(f).ToFileTimeUtc(),Logical=64,
                    Title="sample",Group="test",Kind=Kind.Large,Treatment=Treatment.Personal };
                Expect(new RecycleSink(item).PreDeleteItem(0,0)<0 && File.Exists(f),"refuse permanent deletion");
                Recycle.Send(item).GetAwaiter().GetResult();
                Expect(!File.Exists(f),"recycle");
            }
            if(args.Length>0 && !args[0].StartsWith("--"))
            {
                FileAt(@"design-kit\package.json"); FileAt(@"design-kit\package-lock.json");
                FileAt(@"design-kit\node_modules\demo.js",2<<20);
                Directory.SetLastWriteTimeUtc(Path.Join(root,@"design-kit\node_modules"),old);
                Render(Path.GetFullPath(args[0]),root);
            }
            Console.WriteLine("Cleanup smoke test completed");
            return 0;
        }
        catch(Exception e) { Console.Error.WriteLine(e); return 1; }
        finally
        {
            var full=Path.GetFullPath(area);
            if(Path.GetDirectoryName(full)==Path.TrimEndingDirectorySeparator(Path.GetFullPath(Path.GetTempPath())) &&
               Path.GetFileName(full).StartsWith("smd-tests-",StringComparison.Ordinal))
            {
                foreach(var file in Directory.EnumerateFiles(full,"*",SearchOption.AllDirectories))
                    if(File.GetAttributes(file).HasFlag(FileAttributes.ReadOnly)) File.SetAttributes(file, FileAttributes.Normal);
                Directory.Delete(full,true);
            }
        }
    }

    static void Render(string output,string root)
    {
        Directory.CreateDirectory(output);
        var app=new App { ShutdownMode=ShutdownMode.OnExplicitShutdown, LaunchWindow=false };
        app.InitializeComponent();
        SynchronizationContext.SetSynchronizationContext(new DispatcherSynchronizationContext(app.Dispatcher));
        var win=new Shell { ShowActivated=false, ShowInTaskbar=false, WindowStartupLocation=WindowStartupLocation.Manual,
            Left=-16000,Top=-16000,Width=1240,Height=840 };
        win.Show();
        void Save(string name,Window? target=null)
        {
            MainLoop();(target??win).UpdateLayout();MainLoop();
            var view=(FrameworkElement)(target??win).Content;
            var bmp=new RenderTargetBitmap((int)view.ActualWidth,(int)view.ActualHeight,96,96,PixelFormats.Pbgra32);
            bmp.Render(view);
            var png=new PngBitmapEncoder(); png.Frames.Add(BitmapFrame.Create(bmp));
            using var file=File.Create(Path.Join(output,name+".png"));
            png.Save(file);
        }
        Save("start");
        win.ShowDemo(); Save("overview");
        foreach(var v in new[]{(0,"projects"),(Shell.Map,"map"),(Shell.Timeline,"history"),(Shell.Preview,"preview")})
        { win.Navigate(v.Item1);Save(v.Item2); }
        win.Width=960;win.Height=690;win.Navigate(Shell.Overview);Save("compact");
        var scan=win.Scan(root);
        while(!scan.IsCompleted) { MainLoop();Thread.Sleep(10); }
        scan.GetAwaiter().GetResult();
        Save("fixture");
        for(int i=0;i<8;i++) {win.Navigate(i);MainLoop();}
        win.Navigate(Shell.Map);Save("fixture-map");
        static IEnumerable<T> All<T>(DependencyObject d) where T: DependencyObject
        {
            for(int i=0; i<VisualTreeHelper.GetChildrenCount(d); i++)
            {
                var child=VisualTreeHelper.GetChild(d,i);
                if(child is T t) yield return t;
                foreach(var c in All<T>(child)) yield return c;
            }
        }
        static Button ButtonNamed(Window w,string title) => All<Button>(w).Single(x=>System.Windows.Automation.AutomationProperties.GetName(x)==title);
        var plugin=Path.Join(root,@"design-kit\node_modules");
        win.Width=1240;win.Height=840;
        win.Navigate(Shell.Preview);Save("chosen");
        foreach(var execute in new[]{false,true})
        {
            win.Dispatcher.BeginInvoke(DispatcherPriority.ApplicationIdle, ()=>
            {
                var dialog=app.Windows.Cast<Window>().Single(w=>w!=win);
                var button=ButtonNamed(dialog,"确认清理");
                Expect(!button.IsEnabled,"default action");
                if(execute)
                {
                    All<CheckBox>(dialog).Single().IsChecked=true;
                    Expect(button.IsEnabled,"acknowledgement");
                    button.RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
                }
                else
                {
                    Save("confirm",dialog);
                    ButtonNamed(dialog,"取消").RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
                }
            });
            ButtonNamed(win,"清理…").RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
            MainLoop();
            if(!execute) Expect(Directory.Exists(plugin),"cancelled confirmation");
        }
        var timer=Stopwatch.StartNew();
        while(!All<TextBlock>(win).Any(x=>x.Text=="操作与恢复") && timer.Elapsed.TotalSeconds<12) {MainLoop();Thread.Sleep(20);}
        Expect(!Directory.Exists(plugin) && File.Exists(Path.Join(root,@"design-kit\package.json")),"WPF confirmed action");
        Save("journal");
        win.Close();
        app.Shutdown();
    }
}
