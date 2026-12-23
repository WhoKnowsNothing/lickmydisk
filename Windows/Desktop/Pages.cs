using System.Windows.Automation;
using static Smd.Display;

namespace Smd.Desktop;

internal sealed partial class Shell
{
    int limit=60;
    string query="";
    static readonly Kind[] Sections = Enum.GetValues<Kind>().Where(k=>k!=Kind.Other).ToArray();
    static string Description(Kind kind) => kind switch
    {
        Kind.Project=>"项目依赖和编译产物。沉睡 30 天、近期未修改且能重建的项目产物才会预选。",
        Kind.Cache=>"开发工具的缓存与共享仓库。可清空间由各工具判断，不把整个仓库计入预估。",
        Kind.Media=>"按文件名和体积识别的图片序列。此版本不核实成片，所有素材都保留。",
        Kind.Large=>"未归入其他分类的大文件。一般文件从 100 MB 起，安装包和磁盘映像从 20 MB 起。",
        Kind.Model=>"本地模型仓库和独立权重。多个模型可能共用相同的数据层，默认不选。",
        Kind.App=>"按安装目录统计占用。卸载请使用 Windows 设置中的“已安装的应用”。",
        Kind.Data=>"应用数据目录可能包含个人文件。请在对应应用中管理。",
        _=>"Windows 系统目录占用。请使用系统存储设置管理。"
    };

    static StackPanel Sheet(double max=940)
    {
        var panel=Col();
        panel.MaxWidth=max; panel.VerticalAlignment=VerticalAlignment.Top;
        return panel.Gap(42,14,42,30);
    }

    UIElement OverviewPage()
    {
        var content=Sheet(920);
        bool disk=R.Root.Length==3;
        var caption=T(disk ? "可用空间" : "文件夹占用",15,Sub,true);
        var count=SizeText(disk ? R.Free : R.AllocatedBytes,58);
        var info=Col(T(disk ? $"磁盘  {Size(R.Total)}" : $"逻辑大小  {Size(R.LogicalBytes)}",13,Sub),
            T(disk ? $"已用  {Size(R.Total-R.Free)}" : $"磁盘可用  {Size(R.Free)}",13,Sub).Gap(t:3),
            Row(Box(null,"#2AC85C",5).Gap(r:6),T($"扫描于 {R.At:HH:mm}  ·  {R.Format}",12,Sub)).Gap(t:5));
        foreach(FrameworkElement c in info.Children) c.HorizontalAlignment=HorizontalAlignment.Right;
        var dot=(Border)((StackPanel)info.Children[2]).Children[0]; dot.Height=dot.Width=7;
        content.Children.Add(Pair(Col(caption,count),info));
        var segments=R.Categories.Where(p=>p.Value>0).OrderBy(p=>p.Key)
            .Select(p=>(bytes:p.Value,color:ColorOf(p.Key),label:p.Key.Label())).ToList();
        if(disk)
        {
            var unseen=R.Total-R.Free-R.AllocatedBytes;
            if(unseen>0) segments.Add((unseen,"#DCDDE1","未扫描 / 保留"));
            segments.Add((R.Free,"#EFF0F2","可用"));
        }
        content.Children.Add(Bar(segments,18).Gap(t:19,b:11));
        var legends=new WrapPanel();
        foreach(var s in segments) legends.Children.Add(Legend(s.label,s.color,Size(s.bytes)));
        content.Children.Add(legends);

        var estimate=R.Plan(selected);
        var msg=selected.Count>0 ? $"已选 {selected.Count:N0} 项，只计入可确认的释放量。" : "尚未选择，可在分类中勾选后查看估算。";
        var call=Col(T("预计可释放",15,Sub,true),SizeText(estimate.Immediate,40),T(msg,13,Sub,wrap:true).Gap(t:4));
        var preview=ActionButton("清理预演",()=>Navigate(Preview),"\uE9F9");
        preview.VerticalAlignment=VerticalAlignment.Center;
        content.Children.Add(Box(Pair(call,preview.Gap(14)),"#F5F5F7",19,21).Gap(t:17,b:16));

        if(!disk && R.Categories.GetValueOrDefault(Kind.Other)>R.AllocatedBytes*.5)
        {
            var top=R.Tree.Children.Where(n=>n.Bytes>0).OrderByDescending(n=>n.Bytes).Take(5).ToList();
            if (top.Count!=0)
            {
                content.Children.Add(Pair(T("占用最多",16,Ink,true),Btn(T("查看方块图",13,Blue),()=>Navigate(Map))));
                foreach(var n in top)
                {
                    var name=Pair(T(n.Name,14,Ink,true),T(Size(n.Bytes),14,Ink,true),Ui.Icon(n.Folder?"\uE8B7":"\uE8A5",Blue).Gap(r:10));
                    var bar=Bar([(n.Bytes,ColorOf(n.Kind),n.Name),(R.AllocatedBytes-n.Bytes,"#F0F1F3","其他")],5);
                    var row=Btn(Col(name,bar.Gap(t:8)),()=>{Navigate(Map);DrawMap(n.Folder && n.Children.Count>0?n:R.Tree);},
                        n.Path,stretch:true,pad:9);
                    content.Children.Add(row);
                }
            }
        }
        var cards=new UniformGrid {Columns=3};
        void Card(string title,string glyph,string color,string big,string hint,int id)
        {
            var top=Pair(T(title,14,Ink,true),Ui.Icon("\uE76C","#AFB2B8",12),Ui.Icon(glyph,color,17).Gap(r:9));
            var body=Col(top,T(big,26,Ink,true).Gap(t:6,b:5),T(hint,12.5,Sub));
            var button=Btn(body,()=>Navigate(id),title,Paper,true,18,16);
            cards.Children.Add(button.Gap(6,6,6,6));
        }
        var stats=R.Items.GroupBy(i=>i.Kind).ToDictionary(g=>g.Key,g=>g.Count());
        foreach(var kind in Sections)
        {
            int n=stats.GetValueOrDefault(kind);
            long bytes=R.Categories.GetValueOrDefault(kind);
            string label = kind switch
            {
                Kind.App=>"按安装目录统计",Kind.Data=>"在对应应用中管理",Kind.System=>"Windows 系统文件",
                Kind.Media=>$"{n:N0} 组图片序列",Kind.Project=>$"{n:N0} 项依赖与构建产物",
                Kind.Cache=>$"{n:N0} 个缓存位置",Kind.Model=>$"{n:N0} 个仓库与权重",_=>$"{n:N0} 个文件"
            };
            Card(kind.Label(),Glyph(kind),ColorOf(kind),Size(bytes),bytes==0 && n==0 ? "当前范围未发现" : label,(int)kind);
        }
        Card(disk?"全盘":"目录分布","\uECA5",Blue,Size(R.AllocatedBytes),"查看空间方块图",Map);
        content.Children.Add(cards.Gap(-6,0,-6,10));
        var status=$"{R.Files:N0} 个文件  ·  {R.Directories:N0} 个目录  ·  跳过 {R.Skipped:N0} 项  ·  无法访问 {R.Denied:N0} 个目录";
        if (R.UnknownSizes>0) status+=$"  ·  {R.UnknownSizes:N0} 项分配量未知";
        content.Children.Add(T(status,12,Sub,wrap:true));
        if (historyError!=null) content.Children.Add(T("时间线未保存  "+historyError,12,"#BD5D11",wrap:true));
        return Scroll(content);
    }

    UIElement SearchBox()
    {
        var input=new TextBox { FontFamily=Font,FontSize=14,Foreground=B(Ink),Background=Brushes.Transparent,BorderThickness=new(0),
            VerticalContentAlignment=VerticalAlignment.Center,Width=155,ToolTip="搜索名称或路径" };
        var hint=T("搜索",13,Sub);
        hint.IsHitTestVisible=false;
        var grid=new Grid();
        grid.Children.Add(hint); grid.Children.Add(input);
        input.TextChanged+=(_,_)=> {
            query=input.Text.Trim(); hint.Visibility=input.Text.Length==0?Visibility.Visible:Visibility.Hidden;
            limit=60; searchDelay.Stop(); searchDelay.Start();
        };
        AutomationProperties.SetName(input,"搜索名称或路径");
        var result=Box(Row(Ui.Icon("\uE721",Sub,14).Gap(r:8),grid,Btn(Ui.Icon("\uE711",Sub,11),input.Clear,"清空搜索",pad:3)),Paper,18);
        result.Padding=new(12,6,9,6);
        return result;
    }

    void ListItems()
    {
        var kind=(Kind)current;
        var body=Sheet();
        var heading=Row(SizeText(R.Categories.GetValueOrDefault(kind),40),T("占用空间",14,Sub).Gap(11,17));
        if (!R.Demo && kind is Kind.App or Kind.System)
        {
            var settings=ActionButton(kind==Kind.App?"管理已安装的应用":"打开存储设置",()=>{
                try
                {
                    var url=kind==Kind.App?"ms-settings:appsfeatures":"ms-settings:storagesense";
                    System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo(url){ UseShellExecute=true });
                }
                catch(Exception e) { MessageBox.Show(this,e.Message,"无法打开 Windows 设置"); }
            },"\uE713",false);
            settings.VerticalAlignment=VerticalAlignment.Center;
            body.Children.Add(Pair(heading,settings));
        }
        else body.Children.Add(heading);
        body.Children.Add(T(Description(kind),14,Sub,wrap:true).Gap(t:6,b:20));
        if (kind is Kind.App or Kind.Data or Kind.System)
        {
            var nodes=new List<Node>();
            var todo=new Stack<Node>();
            todo.Push(R.Tree);
            while(todo.TryPop(out Node? n))
            {
                if(n.Kind==kind && n.Children.Count>0 && n.Name.ToLowerInvariant() is not ("program files" or "program files (x86)" or "appdata" or "local" or "locallow" or "roaming" or "windows" or "programdata") && n!=R.Tree)
                { nodes.Add(n); continue; }
                if(n.Kind==kind && n.Children.Count==0) { nodes.Add(n); continue; }
                if(n.Kind is Kind.Other || n.Kind==kind) foreach(var child in n.Children) todo.Push(child);
            }
            var visible=nodes.Where(n=>n.Bytes>0 && n.Path.Contains(query,StringComparison.OrdinalIgnoreCase))
                .OrderByDescending(n=>n.Bytes).ToArray();
            foreach(var n in visible.Take(limit))
            {
                var label=Col(T(n.Name,15,Ink,true),PathLabel(n.Path).Gap(t:4));
                body.Children.Add(Btn(Pair(label,T(Size(n.Bytes),15,Ink,true),Ui.Icon(Glyph(kind),ColorOf(kind),18).Gap(r:14)),
                    ()=>{ Navigate(Map); DrawMap(n); },n.Path,stretch:true,pad:12));
                body.Children.Add(Rule());
            }
            More(body,visible.Length);
        }
        else
        {
            var items=R.Items.Where(i=>i.Kind==kind && (i.Path.Contains(query,StringComparison.OrdinalIgnoreCase) ||
                i.Title.Contains(query,StringComparison.OrdinalIgnoreCase) || i.Group.Contains(query,StringComparison.OrdinalIgnoreCase)))
                .GroupBy(i=>i.Group).OrderByDescending(g=>g.Sum(i=>i.Bytes)).ToArray();
            int k=0;
            foreach(var group in items)
            {
                if (k>=limit) break;
                var parts=group.Take(limit-k).ToArray();
                var list=Col();
                foreach(var item in parts) list.Children.Add(ItemRow(item,kind==Kind.Project));
                if (kind==Kind.Project || group.Count()>1)
                {
                    string name=kind==Kind.Project ? Path.GetFileName(group.Key) : group.Key;
                    var left=Row(T(name,16,Ink,true));
                    if (parts[0].IdleDays is >=30 and var days) left.Children.Add(TagText($"沉睡 {days} 天","#5D58E9","#EDEBFF").Gap(9));
                    var groupLabel=Col(left);
                    if(kind==Kind.Project) groupLabel.Children.Add(PathLabel(group.Key).Gap(t:4));
                    var chevron=Ui.Icon("\uE70D",Sub,13);
                    var head=Pair(groupLabel,T(Size(group.Sum(i=>i.Bytes)),16,Ink,true),chevron.Gap(r:14));
                    list.Visibility=k<10 || query.Length>0 ? Visibility.Visible : Visibility.Collapsed;
                    void Sync() => chevron.Text=list.Visibility==Visibility.Visible?"\uE70D":"\uE76C";
                    Sync();
                    var toggle=Btn(head,()=>{list.Visibility=list.Visibility==Visibility.Visible?Visibility.Collapsed:Visibility.Visible;Sync();},
                        group.Key,stretch:true,pad:11);
                    if(kind==Kind.Project && group.Any(i=>i.Treatment==Treatment.Rebuild))
                    {
                        var sleep=Btn(T("休眠…",13,Blue,true),()=>{
                            selected.Clear();
                            selected.UnionWith(Cleanup.Hibernate(R,group.Key));
                            Navigate(Preview);
                        },"仅将本项目可重建的产物加入清单",Paper);
                        sleep.VerticalAlignment=VerticalAlignment.Center;
                        body.Children.Add(Pair(toggle,sleep.Gap(7)));
                    }
                    else body.Children.Add(toggle);
                }
                body.Children.Add(list);
                body.Children.Add(Rule().Gap(t:5,b:4));
                k+=parts.Length;
            }
            More(body,items.Sum(g=>g.Count()));
        }
        page.Child=Scroll(body);
    }

    void More(StackPanel body,int count)
    {
        if(count==0)
        {
            var text=T(query.Length>0?"没有匹配的项目":"当前扫描范围内没有此类内容",15,Sub);
            text.HorizontalAlignment=HorizontalAlignment.Center;
            body.Children.Add(Box(text,Paper,14,32).Gap(t:15));
        }
        if(count>limit)
            body.Children.Add(ActionButton($"显示更多（剩余 {count-limit:N0} 项）",()=>{
                double offset=(page.Child as ScrollViewer)?.VerticalOffset ?? 0;
                limit+=60; ListItems(); (page.Child as ScrollViewer)?.ScrollToVerticalOffset(offset);
            },primary:false).Gap(t:10));
    }

    UIElement ItemRow(Item i,bool indent=false)
    {
        var check=new CheckBox { IsChecked=selected.Contains(i), VerticalAlignment=VerticalAlignment.Top,
            IsEnabled=i.Selectable,Visibility=i.Selectable?Visibility.Visible:Visibility.Hidden };
        AutomationProperties.SetName(check,"选择 "+i.Title);
        check.Click+=(_,_)=>{
            if (check.IsChecked==true) selected.Add(i); else selected.Remove(i);
            if (current==Preview) DrawPreview();
            UpdateFooter();
        };
        var title=Pair(T(i.Title,15,Ink,true),null,TagText(i.Treatment.Label(),i.Selectable?Blue:Sub,i.Selectable?"#E7F1FF":Paper).Gap(r:8));
        var note=i.Reason+(i.Restore!=null ? "  ·  恢复  "+i.Restore : "");
        var column=Col(title,T(note,13,Sub,wrap:true).Gap(t:4),PathLabel(i.Path).Gap(t:4));
        if(i.Warning!=null) column.Children.Add(T(i.Warning,12.5,"#BD620B",wrap:true).Gap(t:4));
        var size=Col(T(Size(i.Bytes),15,Ink,true));
        if(i.Treatment==Treatment.Rebuild && i.Estimate!=i.Bytes)
            size.Children.Add(T(i.Estimate==null ? "释放量未知" : "预计 "+Size(i.Estimate.Value),12,Sub).Gap(t:3));
        size.VerticalAlignment=VerticalAlignment.Top;
        var row=Pair(column,size.Gap(12),check.Gap(r:9)).Gap(indent?33:0,11,10,11);
        var menu=new ContextMenu();
        var copy=new MenuItem { Header="复制路径" };
        copy.Click+=(_,_)=>Copy(i.Path);
        menu.Items.Add(copy);
        if(i.Restore!=null)
        {
            var command=new MenuItem { Header="复制恢复命令" };
            command.Click+=(_,_)=>Copy(i.Restore); menu.Items.Add(command);
        }
        row.Background=Brushes.Transparent; row.ContextMenu=menu;
        return row;
    }

    void UpdateFooter()
    {
        if(current is Overview or Start or Timeline or Journal) { footer.Child=null; return; }
        var plan=R.Plan(selected);
        var nav=current==Preview ? ActionButton("返回",()=>Navigate(backPage),"\uE72B",false) :
            ActionButton("清理预演",()=>Navigate(Preview),"\uE9F9");
        var controls=Row();
        if(selected.Count>0) controls.Children.Add(Btn(T("清空选择",13,Sub),()=>{
            selected.Clear();
            if(current==Preview) DrawPreview();
            else if (current>=0) ListItems();
            UpdateFooter();
        }).Gap(r:12));
        controls.Children.Add(nav);
        if(current==Preview && selected.Count>0 && !R.Demo)
            controls.Children.Add(ActionButton("清理…",ConfirmCleanup,"\uE74D").Gap(8));
        var label=Col(T($"已选 {selected.Count:N0} 项",14,Ink,true),T($"预计释放 {Size(plan.Immediate)}",12,Sub));
        footer.Child=Box(Pair(label,controls),Paper,15,12).Gap(15,6,15,13);
    }

    internal void DrawPreview()
    {
        var plan=R.Plan(selected);
        var sheet=Sheet(810);
        sheet.Children.Add(T("预计可释放",15,Sub,true));
        sheet.Children.Add(SizeText(plan.Immediate,44));
        sheet.Children.Add(T(R.Demo?"演示模式仅供预览，不会修改文件。":"请核对路径和处理方式。可重建的产物将永久清除，个人文件只进回收站。",14,Sub,wrap:true).Gap(b:12));
        if (plan.Additional>0) sheet.Children.Add(T($"组合选择额外计入 {Size(plan.Additional)} 的共享文件。",14,Blue,wrap:true));
        if (plan.Unknown>0) sheet.Children.Add(T($"有 {plan.Unknown} 项无法完整估算，仅计入已确认的空间。",14,Sub));
        if (plan.Recycled>0) sheet.Children.Add(T($"个人文件共 {Size(plan.Recycled)}，移入回收站后仍然占用磁盘。",14,Sub));
        if(selected.Count==0)
        {
            sheet.Children.Add(Box(Col(T("还没有选择项目",18,Ink,true),T("从分类页勾选，或查看全盘方块图。",14,Sub).Gap(t:6,b:16),
                Row(ActionButton("查看项目",()=>Navigate((int)Kind.Project)),ActionButton("全盘",()=>Navigate(Map),primary:false).Gap(10))),Paper,18,24).Gap(t:24));
        }
        foreach(var g in selected.GroupBy(i=>i.Action).OrderBy(g=>g.Key))
        {
            sheet.Children.Add(Pair(T(g.Key,16,Ink,true),T($"{g.Count():N0} 项",14,Sub)).Gap(t:18,b:5));
            sheet.Children.Add(Rule());
            foreach(var i in g.OrderByDescending(i=>i.Bytes)) sheet.Children.Add(ItemRow(i));
        }
        page.Child=Scroll(sheet);
    }
}
