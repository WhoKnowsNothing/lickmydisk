using System.Windows.Automation;
using static Smd.Display;

namespace Smd.Desktop;

internal sealed partial class Shell
{
    bool executing;
    Result? last;
    internal Window Confirmation(Item[] targets)
    {
        var estimate=R.Plan(targets);
        var dlg=new Window {
            Title="确认清理", Owner=this, WindowStartupLocation=WindowStartupLocation.CenterOwner,
            Width=Math.Min(700,ActualWidth-50),Height=Math.Min(Math.Clamp(320+targets.Length*47,380,640),ActualHeight-32),MinWidth=520,MinHeight=380,
            FontFamily=Font,FontSize=14,Background=B(White),ShowInTaskbar=false,ResizeMode=ResizeMode.CanResize };
        var header=Col(Pair(T($"清理 {targets.Length:N0} 项",21,Ink,true),T("预计释放 "+Size(estimate.Immediate),15,Sub,true)),
            T("执行前将重新核对每个目标，发生变化或正被占用的项目会跳过。",13,Sub,wrap:true).Gap(t:9,b:12),Rule());
        var list=Col(); list.VerticalAlignment=VerticalAlignment.Top;
        foreach(var g in targets.GroupBy(x=>x.Action))
        {
            list.Children.Add(Pair(T(g.Key,15,Ink,true),T($"{g.Count():N0} 项",13,Sub)).Gap(t:14,b:5));
            foreach(var i in g.OrderByDescending(x=>x.Bytes))
                list.Children.Add(Pair(T(i.Path,13,Ink,wrap:true),T(Size(i.Bytes),13,Sub).Gap(14)).Gap(t:4,b:5));
        }
        var accept=ActionButton("确认清理",()=>dlg.DialogResult=true);
        accept.Background=B("#D63A33");
        var cancel=ActionButton("取消",()=>dlg.DialogResult=false,primary:false);
        cancel.IsCancel=true;
        var foot=Col(Rule());
        if(targets.Any(x=>x.Treatment is Treatment.Rebuild or Treatment.Managed))
        {
            var box=new CheckBox { VerticalAlignment=VerticalAlignment.Center };
            AutomationProperties.SetName(box,"我已了解永久清除不能撤销");
            var note=T("我已了解项目产物和工具缓存清除后不能撤销。",14,Ink,true,true);
            note.Cursor=Cursors.Hand;
            note.MouseLeftButtonDown+=(_,_)=>box.IsChecked=box.IsChecked!=true;
            accept.IsEnabled=false;
            box.Checked+=(_,_)=>accept.IsEnabled=true;
            box.Unchecked+=(_,_)=>accept.IsEnabled=false;
            foot.Children.Add(Pair(note,null,box.Gap(r:6)).Gap(t:13,b:4));
        }
        if(targets.Any(x=>x.Treatment==Treatment.Personal))
            foot.Children.Add(T("个人文件可从回收站还原。不会清空回收站。",13,Sub).Gap(t:8));
        var controls=Row(cancel,accept.Gap(10));
        controls.HorizontalAlignment=HorizontalAlignment.Right;
        foot.Children.Add(controls.Gap(t:15));
        dlg.Content=Box(Frame(Scroll(list),header,foot).Gap(22,20,22,20),White,0);
        return dlg;
    }

    async void ConfirmCleanup()
    {
        if(report==null || R.Demo || current!=Preview || executing || scanning!=null || selected.Count==0) return;
        var targets=selected.OrderBy(i=>i.Treatment).ThenBy(i=>i.Path).ToArray();
        if(Confirmation(targets).ShowDialog()!=true) return;
        await ExecuteSelection(targets);
    }

    internal async Task ExecuteSelection(Item[] targets)
    {
        if(report==null || R.Demo || executing || scanning!=null) return;
        var origin=R;
        executing=true;
        using var cts=new CancellationTokenSource();
        scanning=cts;
        sidebar.IsEnabled=false; tools.Content=null;footer.Child=null;
        var title=T("正在核对清单",23,Ink,true);
        var target=T("",14,Sub,wrap:true);
        var bar=new ProgressBar {Height=7,Maximum=targets.Length,Background=B(Line),Foreground=B(Blue),BorderThickness=new(0)};
        var stop=ActionButton("停止后续操作",cts.Cancel,primary:false);
        stop.HorizontalAlignment=HorizontalAlignment.Left;
        cts.Token.Register(()=>{stop.IsEnabled=false; title.Text="正在结束当前操作…";});
        page.Child=Col(title,target.Gap(t:12,b:18),bar,stop.Gap(t:24)).Gap(64,0,64);
        var progress=new Progress<CleanProgress>(p=>{
            if(!cts.IsCancellationRequested) title.Text=$"清理 {p.Index} / {p.Total}";
            target.Text=p.Path;
            bar.Value=p.Index-.5;
        });
        last=null;
        try { last=await Cleanup.RunAsync(origin,targets,progress,cts.Token); }
        catch(Exception e) { MessageBox.Show(this,"已停止后续操作。请查看清理记录。\n\n"+e.Message,"清理未完成"); }
        finally { executing=false;scanning=null;sidebar.IsEnabled=true; }
        report=null;selected.Clear();current=Start;focus=null;
        await Scan(origin.Root);
        if(!closed) Navigate(Journal);
    }

    void DrawJournal()
    {
        var sheet=Sheet(890);
        if(last!=null)
        {
            var delta=last.NetBytes;
            var text=(delta<0?"−":"+")+Size(Math.Abs(delta));
            var count=last.Entries.Count;
            var header=Col(T(last.Stopped?"清理已停止":"清理结果",18,Ink,true),
                T($"完成 {last.Completed} 项  ·  跳过或未完成 {count-last.Completed} 项  ·  磁盘可用空间变化 {text}",14,Sub,wrap:true).Gap(t:8));
            sheet.Children.Add(Box(Pair(header,report==null?null:ActionButton("查看概览",()=>Navigate(Overview))),Paper,16,19).Gap(b:20));
        }
        sheet.Children.Add(T("操作与恢复",20,Ink,true));
        sheet.Children.Add(T("恢复命令仅供复制。请在对应项目中运行，并先核实项目来源。",13,Sub,wrap:true).Gap(t:6,b:15));
        List<LogEntry> entries;
        try { entries=History.Journal(); }
        catch(Exception e) {sheet.Children.Add(T(e.Message,14,"#C74D2A",wrap:true));page.Child=Scroll(sheet);return;}
        if(entries.Count==0) sheet.Children.Add(Box(T("暂无清理记录",14,Sub),Paper,14,20));
        foreach(var entry in entries)
        {
            var good=entry.Status==Outcome.Done;
            var status=TagText(entry.StatusText,good?"#187645":"#AA5716",good?"#DCF6E7":"#FFF0D8");
            var heading=Pair(T(entry.Action,14,Ink,true),T($"{entry.At.LocalDateTime:yyyy-MM-dd HH:mm:ss}",12,Sub),status.Gap(r:8));
            var line=Col(heading,T(entry.Path,14,Ink,wrap:true).Gap(t:6),T(entry.Message,13,Sub,wrap:true).Gap(t:4));
            if(entry.Restore!=null && entry.Status is Outcome.Done or Outcome.Partial or Outcome.Started)
            {
                var command=entry.Restore;
                line.Children.Add(Box(Pair(T(command,13,Blue,true,wrap:true),
                    Btn(Row(Ui.Icon("\uE8C8",Blue,13).Gap(r:7),T("复制恢复命令",13,Blue)),()=>Copy(command))),Paper,8,6).Gap(t:9));
            }
            var menu=new ContextMenu();
            var copy=new MenuItem { Header="复制路径" };
            copy.Click+=(_,_)=>Copy(entry.Path);menu.Items.Add(copy);line.ContextMenu=menu;
            sheet.Children.Add(line.Gap(t:12,b:12));sheet.Children.Add(Rule());
        }
        page.Child=Scroll(sheet);
    }
}
