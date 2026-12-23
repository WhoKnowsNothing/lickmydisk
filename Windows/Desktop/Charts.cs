using System.Windows.Shapes;
using static Smd.Display;

namespace Smd.Desktop;

internal sealed partial class Shell
{
    Node? focus;
    internal void DrawMap(Node node)
    {
        focus=node;
        var up=HeadingButton("\uE72B","上一级",()=>DrawMap(node.Parent??node));
        up.IsEnabled=node.Parent!=null;
        var root=Btn(T("根目录",14,Blue,true),()=>DrawMap(R.Tree));
        var bar=Pair(PathLabel(node.Path),T(Size(node.Bytes),15,Ink,true),Row(up,root)).Gap(10,0,22,9);
        var canvas=new Canvas { Background=B(White),ClipToBounds=true };
        var note=T("点击目录进入，右键查看选项，按 Esc 返回上一级。小文件按目录合并。",12,Sub);
        var tip=Col(note).Gap(20,6,15,2);
        canvas.SizeChanged+=(_,_)=>{
            canvas.Children.Clear();
            var bounds=new Rect(0,0,canvas.ActualWidth,canvas.ActualHeight);
            if(node.Bytes==0 || node.Children.All(n=>n.Bytes==0))
            {
                var hint=Col(T(node.Name,17,Ink,true),T("此处只有小文件、折叠目录或未分配的空间。",14,Sub).Gap(t:8));
                canvas.Children.Add(hint.Gap(18,20)); return;
            }
            Tiles(canvas,node,bounds,0,note);
        };
        page.Child=Frame(canvas.Gap(16,0,16),bar,tip);
    }

    void Tiles(Canvas canvas,Node parent,Rect bounds,int depth,TextBlock note)
    {
        var sorted=parent.Children.Where(x=>x.Bytes>0).OrderByDescending(x=>x.Bytes).Take(170).ToList();
        long other=parent.Bytes-sorted.Sum(x=>x.Bytes);
        Node? rest=null;
        if(other>0)
        {
            rest=new Node("其余文件",parent,false){ Bytes=other,Kind=parent.Kind };
            sorted.Add(rest);
        }
        if(sorted.Count==0) return;
        void Divide(int first,int end,long total,Rect rect)
        {
            if (rect.Width<5 || rect.Height<5 || total<=0) return;
            if(end-first>1)
            {
                int mid=first+1; long a=sorted[first].Bytes;
                while(mid<end-1 && Math.Abs(2*(a+sorted[mid].Bytes)-total)<Math.Abs(2*a-total))
                    a+=sorted[mid++].Bytes;
                var ratio=Math.Clamp((double)a/total,0,1);
                if(rect.Width>=rect.Height)
                {
                    var w=rect.Width*ratio;
                    Divide(first,mid,a,new(rect.X,rect.Y,w,rect.Height));
                    Divide(mid,end,total-a,new(rect.X+w,rect.Y,rect.Width-w,rect.Height));
                }
                else
                {
                    var h=rect.Height*ratio;
                    Divide(first,mid,a,new(rect.X,rect.Y,rect.Width,h));
                    Divide(mid,end,total-a,new(rect.X,rect.Y+h,rect.Width,rect.Height-h));
                }
                return;
            }
            var n=sorted[first];
            bool nested=depth==0 && n.Children.Count>0 && rect.Height>84 && rect.Width>90;
            var colour=n.Kind;
            if(colour==Kind.Other && n.Children.Count>0)
            {
                var dominant=n.Children.MaxBy(c=>c.Bytes);
                if(dominant!=null && dominant.Bytes>=n.Bytes*.5) colour=dominant.Kind;
            }
            var tint=B(ColorOf(colour)).Color;
            double mix=nested?.72:.39;
            byte Pale(byte c) => (byte)(c+(255-c)*mix);
            var fill=new SolidColorBrush(Color.FromRgb(Pale(tint.R),Pale(tint.G),Pale(tint.B)));
            var label=T(n.Name+"   "+Size(n.Bytes),12.5,Ink,nested);
            label.Visibility=rect.Width<48 || rect.Height<24 ? Visibility.Collapsed : Visibility.Visible;
            var tile=Btn(label,()=> {
                if(n!=rest && n.Children.Any(c=>c.Bytes>0)) DrawMap(n);
                else if(n.Item?.Selectable==true) ToggleMap(n.Item,note);
                else note.Text=n==rest ? $"其余文件  ·  {Size(n.Bytes)}" : $"{n.Path}   ·   {Size(n.Bytes)}";
            },n==rest?"其余文件（含小文件）" : n.Path+"\n"+Size(n.Bytes)+(n.Item?.Selectable==true?"  ·  点击切换选择":""),stretch:true,pad:0,radius:5);
            tile.Background=fill;
            tile.VerticalContentAlignment=VerticalAlignment.Top;
            tile.Padding=new(6,4,6,0);
            tile.Width=rect.Width-3; tile.Height=rect.Height-3;
            Canvas.SetLeft(tile,rect.Left+1.5); Canvas.SetTop(tile,rect.Top+1.5);
            canvas.Children.Add(tile);
            if(n!=rest)
            {
                var menu=new ContextMenu();
                var copy=new MenuItem { Header="复制路径" };
                copy.Click+=(_,_)=>Copy(n.Path); menu.Items.Add(copy);
                if(n.Item?.Selectable==true)
                {
                    var choose=new MenuItem();
                    menu.Opened+=(_,_)=>choose.Header=selected.Contains(n.Item) ? "从预演移除" : "加入清理预演";
                    choose.Click+=(_,_)=>ToggleMap(n.Item,note);
                    menu.Items.Add(choose);
                }
                tile.ContextMenu=menu;
            }
            if(nested) Tiles(canvas,n,new(rect.X+4,rect.Y+24,rect.Width-8,rect.Height-28),1,note);
        }
        Divide(0,sorted.Count,parent.Bytes,bounds);
    }

    void ToggleMap(Item item,TextBlock note)
    {
        if(!selected.Add(item)) selected.Remove(item);
        note.Text=(selected.Contains(item)?"已加入预演   ":"已移出预演   ")+item.Path;
        UpdateFooter();
    }

    internal void DrawHistory(int index)
    {
        var body=Sheet(1020);
        var active=history[index];
        var previous=index==0?null:history[index-1];
        var buttons=Row();
        var earlier=HeadingButton("\uE76B","上一次",()=>DrawHistory(index-1)); earlier.IsEnabled=index>0;
        var later=HeadingButton("\uE76C","下一次",()=>DrawHistory(index+1)); later.IsEnabled=index<history.Count-1;
        buttons.Children.Add(earlier);buttons.Children.Add(later);
        body.Children.Add(Pair(T("谁在吃磁盘",21,Ink,true),buttons));
        string hint=history.Count>1 ? "点击柱形，查看相邻两次扫描的变化。" : "这是第一次扫描。再次扫描相同位置后，就能比较空间变化。";
        body.Children.Add(T(historyError ?? hint,14,Sub,wrap:true).Gap(b:10));
        var kinds=Enum.GetValues<Kind>().Where(k=>history.Any(p=>p.Categories.ContainsKey(k))).ToArray();
        int start=Math.Max(0,Math.Min(index-6,history.Count-12));
        var shown=history.Skip(start).Take(12).ToList();
        var chart=new Canvas { Height=198,ClipToBounds=true };
        var free=new Canvas { Height=132,ClipToBounds=true };
        void Paint(Canvas canvas,bool line)
        {
            canvas.Children.Clear();
            double h=canvas.Height-30,w=canvas.ActualWidth-75;
            if(w<40) return;
            double unit=w/shown.Count;
            var max=Math.Max(1,shown.Max(p=>line?p.Free:p.Categories.Values.Sum())*1.1);
            void Put(FrameworkElement element,double x,double y)
            {
                Canvas.SetTop(element,y);Canvas.SetLeft(element,x);canvas.Children.Add(element);
            }
            for(int j=0;j<=4;j++)
            {
                double y=h*(4-j)/4+6;
                Put(new Line { X2=w,Stroke=B("#E2E3E7"),StrokeThickness=1 },0,y);
                Put(T(Size((long)(max*j/4)),11.5,Sub),w+7,y-9);
            }
            var curve=new Polyline { Stroke=B("#21B64D"), StrokeThickness=1.8 };
            if(line) canvas.Children.Add(curve);
            bool sameDay=shown.All(p=>p.At.Date==shown[0].At.Date);
            for(int j=0;j<shown.Count;j++)
            {
                var p=shown[j]; int target=start+j;
                double center=unit*(j+.5),width=Math.Min(80,unit*.73);
                var time=T(p.At.ToString(sameDay?"HH:mm":"MM-dd"),11.5,index==target?Ink:Sub,index==target);
                time.Width=unit; time.TextAlignment=TextAlignment.Center;
                Put(time,center-unit/2,h+9);
                if(line)
                {
                    var point=new System.Windows.Point(center,h-h*p.Free/max+6);
                    curve.Points.Add(point);
                    Put(new Ellipse { Width=8,Height=8,Fill=B(index==target?"#21B64D":White),Stroke=curve.Stroke,StrokeThickness=2 },point.X-4,point.Y-4);
                }
                else
                {
                    double bottom=h+6;
                    foreach(var kind in kinds)
                    {
                        var height=h*p.Categories.GetValueOrDefault(kind)/max;
                        if(height<=0) continue;
                        var rect=Box(null,ColorOf(kind),1);
                        rect.Width=width;rect.Height=height;rect.Opacity=index==target?1:.52;
                        bottom-=height;
                        Put(rect,center-width/2,bottom);
                    }
                }
                var button=Btn("",()=>DrawHistory(target),$"{p.At:yyyy-MM-dd HH:mm:ss}   {Size(line?p.Free:p.Categories.Values.Sum())}",pad:0);
                button.Width=unit;button.Height=h+7;
                Put(button,center-unit/2,0);
            }
        }
        chart.SizeChanged+=(_,_)=>Paint(chart,false);
        free.SizeChanged+=(_,_)=>Paint(free,true);
        body.Children.Add(chart);
        var legend=new WrapPanel();
        foreach(var kind in kinds) legend.Children.Add(Legend(kind.Label(),ColorOf(kind)));
        body.Children.Add(legend.Gap(t:6,b:8));
        body.Children.Add(T("磁盘可用空间",15,Ink,true).Gap(t:12,b:10));
        body.Children.Add(free);
        body.Children.Add(T($"{active.At:yyyy-MM-dd HH:mm:ss}  的明细",16,Ink,true).Gap(t:18,b:8));
        foreach (var kind in kinds.OrderByDescending(k=>active.Categories.GetValueOrDefault(k)))
        {
            long value=active.Categories.GetValueOrDefault(kind);
            long change=previous==null?0:value-previous.Categories.GetValueOrDefault(kind);
            var delta=T(change==0?"—":(change>0?"+":"−")+Size(Math.Abs(change)),13,change==0?Sub:change>0?"#DA7600":"#0B963F",true);
            delta.Width=105; delta.TextAlignment=TextAlignment.Right;
            body.Children.Add(Pair(T(kind.Label(),14,Ink,true),Row(T(Size(value),14,Ink,true),delta),
                Box(null,ColorOf(kind),5).Gap(r:9)).Gap(t:9,b:9));
            var d=(Border)((DockPanel)body.Children[^1]).Children[1]; d.Width=d.Height=9;
            body.Children.Add(Rule());
        }
        page.Child=Scroll(body);
    }
}
