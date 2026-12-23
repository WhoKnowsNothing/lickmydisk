using System.IO;
using System.Windows;
using System.Runtime.CompilerServices;

[assembly: InternalsVisibleTo("Tests")]
namespace Smd.Desktop;

public partial class App : Application
{
    internal bool LaunchWindow { get; init; } = true;
    protected override void OnStartup(StartupEventArgs e)
    {
        base.OnStartup(e);
        if(!LaunchWindow) return;
        var window = new Shell();
        MainWindow = window;
        window.Show();
        if (e.Args is ["--demo"]) window.ShowDemo();
        else if (e.Args is [var path] && Directory.Exists(path)) _ = window.Scan(path);
    }
}
