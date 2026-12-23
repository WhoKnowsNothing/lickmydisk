using Microsoft.Win32;
using System.Windows.Threading;
using System.Windows.Media.Imaging;
using System.Diagnostics;
using static Smd.Display;

namespace Smd.Desktop;

internal sealed partial class Shell : Window
{
    internal const int Overview = -1, Map = -2, Timeline = -3, Preview = -4, Start = -5, Journal = -6;
    readonly DockPanel layout = new() { Background=B(White) };
    readonly Border sidebar = Box(null,"#F8F8FA",0);
    readonly Border page = Box(null,White,0);
    readonly Border footer = Box(null,White,0);
    readonly ContentControl tools = new() { HorizontalContentAlignment=HorizontalAlignment.Stretch };
    readonly HashSet<Item> selected = [];
    readonly DispatcherTimer searchDelay = new() { Interval=TimeSpan.FromMilliseconds(220) };
    CancellationTokenSource? scanning;
    Report? report;
    Report R => report!;
    List<Point> history = [];
    string? historyError;
    int current = Start;
    bool closed;
    int backPage = Overview;
    internal Shell()
    {
        Title="SuckMyDisk  ·  磁盘空间管理";
        Icon = new BitmapImage(new Uri("pack://application:,,,/SuckMyDisk;component/App.png"));
        Width = Math.Min(1240,SystemParameters.WorkArea.Width*.94);
        Height = Math.Min(820,SystemParameters.WorkArea.Height*.93);
        MinWidth=880; MinHeight=560;
        FontFamily=Font;
        FontSize=14;
        WindowStartupLocation=WindowStartupLocation.CenterScreen;
        UseLayoutRounding=true; SnapsToDevicePixels=true;
        TextOptions.SetTextFormattingMode(this,TextFormattingMode.Display);
        Background=B(White);
        sidebar.Width=208;
        sidebar.BorderBrush=B(Line);
        sidebar.BorderThickness=new(0,0,1,0);
        DockPanel.SetDock(sidebar,Dock.Left);
        layout.Children.Add(sidebar);
        layout.Children.Add(Frame(page,tools,footer));
        Content=layout;
        AllowDrop=true;
        DragOver+=(_,e)=>{ e.Effects=scanning==null && e.Data.GetDataPresent(DataFormats.FileDrop) ? DragDropEffects.Copy : DragDropEffects.None; e.Handled=true; };
        Drop+=(_,e)=>{ if(scanning==null && e.Data.GetData(DataFormats.FileDrop) is string[] { Length:>0 } paths && Directory.Exists(paths[0])) _=Scan(paths[0]); };
        PreviewKeyDown+=(_,e)=>
        {
            if (e.Key==Key.Escape)
            {
                if(scanning!=null) scanning.Cancel();
                else if(current==Preview) Navigate(backPage);
                else if(current==Map && focus?.Parent!=null) DrawMap(focus.Parent);
                else if(current==Start && report!=null) Navigate(Overview);
                else if (current!=Start) Navigate(Overview);
            }
            if (scanning!=null) return;
            if (e.Key==Key.F5 && report!=null && !R.Demo) _=Scan(R.Root);
            if (Keyboard.Modifiers==ModifierKeys.Control && e.Key==Key.O) Pick();
        };
        Closing+=(_,e)=>{if(executing){ e.Cancel=true; scanning?.Cancel(); }};
        Closed+=(_,_)=>{ closed=true; scanning?.Cancel(); searchDelay.Stop(); };
        searchDelay.Tick+=(_,_)=> { searchDelay.Stop(); if (current>=0) ListItems(); };
        Navigate(Start);
    }

    void Pick()
    {
        var dialog=new OpenFolderDialog {Title="选择要分析的文件夹或磁盘", Multiselect=false};
        if (dialog.ShowDialog(this)==true) _=Scan(dialog.FolderName);
    }
    static Button HeadingButton(string glyph,string tip,Action click) =>
        Btn(Icon(glyph,Ink,16),click,tip,Paper,pad:11,radius:18).Gap(7);

    internal void Navigate(int id)
    {
        if (scanning!=null) return;
        if(report==null && id!=Journal) id=Start;
        if(id!=Map) focus=null;
        if (id==Preview && current!=Preview) backPage=current;
        searchDelay.Stop();
        current=id;
        footer.Child=null;
        tools.Content=null;
        page.Child=null;
        BuildSidebar();
        var actions=Row();
        if (id>=0) actions.Children.Add(SearchBox());
        if (id is not (Start or Journal))
        {
            if (!R.Demo) actions.Children.Add(HeadingButton("\uE72C","重新扫描  F5",()=>_=Scan(R.Root)));
            actions.Children.Add(HeadingButton("\uE74E","导出 JSON 报告",Export));
        }
        actions.Children.Add(HeadingButton("\uE8B7","选择文件夹  Ctrl+O",Pick));
        string title = id switch { Start=>"选择位置",Overview=>"概览",Map=>"全盘",Timeline=>"时间线",Preview=>"清理清单",Journal=>"清理记录",_=>((Kind)id).Label() };
        var header=Row(T(title,16,Ink,true));
        if (id is not (Start or Journal) && R.Demo) header.Children.Add(TagText("演示数据","#925500","#FFF0D7").Gap(10));
        tools.Content=Pair(id is Start or Journal ? T("",1) : PathLabel(R.Root),actions,header.Gap(r:14)).Gap(22,12,19,11);
        if(id==Start) page.Child=Landing();
        else if(id==Journal) DrawJournal();
        else if(id==Overview) page.Child=OverviewPage();
        else if(id==Map) DrawMap(R.Tree);
        else if(id==Timeline) DrawHistory(history.Count-1);
        else if(id==Preview) DrawPreview();
        else { limit=60; query=""; ListItems(); }
        UpdateFooter();
    }

    static TextBlock PathLabel(string path)
    {
        var label=T(path,13,Sub);
        label.ToolTip=path;
        return label;
    }

    void BuildSidebar()
    {
        var stack=Col();
        stack.VerticalAlignment=VerticalAlignment.Top;
        var logo=Row(Logo(36),T("SuckMyDisk",16,Ink,true).Gap(7));
        stack.Children.Add(logo.Gap(6,12,0,15));
        void Label(string label) => stack.Children.Add(T(label,12,"#878B95",true).Gap(12,17,0,5));
        void Nav(int id,string label,string glyph,string color=Blue,long? bytes=null)
        {
            bool active=id==current;
            var right=bytes.HasValue ? T(Size(bytes.Value),12,active?"#E1EDFF":Sub) : null;
            var panel=Pair(T(label,14,active?White:Ink,active),right,Ui.Icon(glyph,active?White:color).Gap(r:10));
            stack.Children.Add(Btn(panel,()=>Navigate(id),label,active?"#2867E6":null,true,11,9).Gap(b:2));
        }
        if (report!=null)
        {
            Nav(Overview,"概览","\uE9D9");
            Label("空间分类");
            foreach(Kind kind in Enum.GetValues<Kind>().Where(k=>k!=Kind.Other))
                Nav((int)kind,kind.Label(),Glyph(kind),ColorOf(kind),R.Categories.GetValueOrDefault(kind));
            Label("透视");
            Nav(Map,"全盘","\uECA5");
            Nav(Timeline,"时间线","\uE9D2");
            Nav(Preview,"清理清单","\uE9F9");
            Nav(Journal,"清理记录","\uE81C");
            Label("扫描");
        }
        Nav(Start,"选择位置","\uEDA2");
        if(report==null) Nav(Journal,"清理记录","\uE81C");
        if(report==null || !R.Demo)
            stack.Children.Add(Btn(Row(Ui.Icon("\uE768").Gap(r:10),T("查看演示")),ShowDemo,"使用虚构数据",stretch:true,pad:11));
        var bottom=Btn(Pair(T("SuckMyDisk  0.2.0",13,Sub),Ui.Icon("\uE946",Sub,14)),About,"关于 SuckMyDisk",stretch:true);
        sidebar.Child=Frame(Scroll(stack),bottom:bottom.Gap(t:6,b:9)).Gap(10,0,10);
    }

    void About()
    {
        using var reader=new StreamReader(typeof(Shell).Assembly.GetManifestResourceStream("License")!);
        MessageBox.Show(this,"SuckMyDisk for Windows  0.2.0\n基于 kadaliao/suck-my-disk v0.12.0\n\n"+reader.ReadToEnd(),"关于 SuckMyDisk",MessageBoxButton.OK);
    }

    static List<DriveInfo> Drives()
    {
        var result=new List<DriveInfo>();
        foreach(var drive in DriveInfo.GetDrives())
            try { if(drive.DriveType is DriveType.Fixed or DriveType.Removable && drive.IsReady && drive.TotalSize>0) result.Add(drive); }
            catch(Exception e) when(e is IOException or UnauthorizedAccessException) {}
        return result;
    }

    UIElement Landing()
    {
        var top = Col(Logo(98), T("选择要分析的位置",28,Ink,true).Gap(t:8),
            T("扫描不会修改文件。核对清单并确认后才会清理。",15,Sub).Gap(t:10));
        foreach (FrameworkElement element in top.Children) element.HorizontalAlignment=HorizontalAlignment.Center;
        var list=Col(top.Gap(b:26));
        list.MaxWidth=690;
        var buttons=Row(ActionButton("选择文件夹",Pick,"\uE8B7"),ActionButton("查看演示",ShowDemo,"\uE768",false).Gap(12));
        buttons.HorizontalAlignment=HorizontalAlignment.Center;
        list.Children.Add(buttons.Gap(b:34));
        list.Children.Add(T("本地磁盘与移动设备",14,Sub,true).Gap(6,0,0,9));
        foreach(var d in Drives())
        {
            try
            {
                var free=d.AvailableFreeSpace;
                long total=d.TotalSize;
                var title=string.IsNullOrWhiteSpace(d.VolumeLabel) ? "本地磁盘" : d.VolumeLabel;
                var line=Pair(T($"{title}  ({d.Name[..2]})",16,Ink,true),T($"{Size(free)} 可用，共 {Size(total)}",13,Sub));
                var bar=Bar([(total-free,free<total*.1?"#FF644E":"#378CFF","已用"),(free,"#E2E5EA","可用")],8);
                var btn=Btn(Pair(Col(line,bar.Gap(t:11)),Ui.Icon("\uE76C",Sub,13).Gap(20),Ui.Icon("\uEDA2",Blue,24).Gap(r:18)),
                    ()=>_=Scan(d.Name),"分析 "+d.Name,Paper,true,20,16);
                list.Children.Add(btn.Gap(b:10));
            }
            catch(Exception ex) when(ex is IOException or UnauthorizedAccessException) {}
        }
        var hint=T("也可以将文件夹拖到窗口中",13,Sub);
        hint.HorizontalAlignment=HorizontalAlignment.Center;
        list.Children.Add(hint.Gap(t:15));
        return Scroll(list.Gap(40,42,40,36));
    }

    internal async Task Scan(string path)
    {
        if(scanning!=null) return;
        int previous=current;
        searchDelay.Stop();
        using var cts=new CancellationTokenSource();
        scanning=cts;
        sidebar.IsEnabled=false;
        tools.Content=null;
        footer.Child=null;
        var numbers=T("正在读取目录…",15,Sub);
        var folder=PathLabel(path);
        var cancel=ActionButton("取消扫描",cts.Cancel,primary:false);
        var progress=new ProgressBar { IsIndeterminate=true,Height=5,BorderThickness=new(0),Foreground=B(Blue),Background=B(Line) };
        var body=Col(Logo(72),T("正在分析空间",26,Ink,true).Gap(t:16),numbers.Gap(t:10),
            progress.Gap(0,25,0,16), folder,cancel.Gap(t:30));
        body.MaxWidth=550;
        foreach(var element in new FrameworkElement[]{(FrameworkElement)body.Children[1],numbers,cancel}) element.HorizontalAlignment=HorizontalAlignment.Center;
        folder.TextAlignment=TextAlignment.Center;
        page.Child=body.Gap(30,0,30);
        var progressInfo=new Progress<ProgressInfo>(p=>
        {
            numbers.Text=p.Finalizing ? "正在核对项目与共享文件…" : $"{p.Files:N0} 个文件   ·   {p.Directories:N0} 个目录   ·   跳过 {p.Skipped:N0} 项";
            folder.Text=p.Folder;
        });
        string? error=null;
        try
        {
            var result=await Scanner.ScanAsync(path,progressInfo,cts.Token);
            cts.Token.ThrowIfCancellationRequested();
            if (closed) return;
            cancel.IsEnabled=false;
            historyError=null;
            try { history=await Task.Run(()=>History.Save(result)); }
            catch(Exception e) { history=[result.HistoryPoint()]; historyError=e.Message; }
            report=result;
            selected.Clear(); selected.UnionWith(R.Items.Where(i=>i.Suggested));
            previous=Overview;
        }
        catch(OperationCanceledException) {}
        catch(Exception ex) { error=ex.Message; }
        finally { scanning=null; sidebar.IsEnabled=true; }
        if(closed) return;
        Navigate(previous);
        if(error!=null) MessageBox.Show(this,error,"无法扫描",MessageBoxButton.OK,MessageBoxImage.Information);
    }

    internal void ShowDemo()
    {
        (report,history)=Samples.Create();
        historyError=null;
        selected.Clear(); selected.UnionWith(R.Items.Where(i=>i.Suggested));
        Navigate(Overview);
    }

    async void Export()
    {
        var dialog=new SaveFileDialog { Title="导出分析报告",FileName=$"SuckMyDisk-{R.At:yyyyMMdd-HHmmss}.json",
            DefaultExt=".json",Filter="JSON 报告|*.json",OverwritePrompt=false };
        if(dialog.ShowDialog(this)!=true) return;
        if(File.Exists(dialog.FileName)) { MessageBox.Show(this,"请选择新文件名，已有文件不会被覆盖。"); return; }
        try
        {
            var source=R;
            var choice=selected.ToArray();
            string json=await Task.Run(()=>source.Json(choice));
            await using var file=new FileStream(dialog.FileName,FileMode.CreateNew,FileAccess.Write,FileShare.None);
            await using var writer=new StreamWriter(file);
            await writer.WriteAsync(json);
        }
        catch(Exception ex) { MessageBox.Show(this,ex.Message,"导出失败"); }
    }
}
