global using System.IO;
global using System.Windows;
global using System.Windows.Controls;
global using System.Windows.Media;
global using System.Windows.Input;
global using System.Windows.Controls.Primitives;
global using static Smd.Desktop.Ui;
global using static System.Windows.HorizontalAlignment;
using System.Windows.Media.Imaging;
using System.Windows.Automation;

namespace Smd.Desktop;

internal static class Ui
{
    internal const string Ink="#27282D", Sub="#737781", Blue="#1874ED", Paper="#F6F6F8", Line="#ECECF0", White="#FFFFFF";
    internal static readonly FontFamily Font = new("Segoe UI, Microsoft YaHei UI");
    internal static readonly FontFamily Symbols = new("Segoe MDL2 Assets");
    static readonly Dictionary<string,SolidColorBrush> BrushesByName = [];
    internal static SolidColorBrush B(string hex)
    {
        if (!BrushesByName.TryGetValue(hex,out var b))
        {
            b = new SolidColorBrush((Color)ColorConverter.ConvertFromString(hex));
            b.Freeze();
            BrushesByName[hex] = b;
        }
        return b;
    }
    internal static string ColorOf(Kind k) => k switch
    {
        Kind.Project => "#2686FA", Kind.Media => "#FF305B", Kind.Cache => "#FF9020",
        Kind.Model => "#C631E1", Kind.Large => "#B08967", Kind.Data => "#14BECC",
        Kind.App => "#6A5DF6", Kind.System => "#898A92", _ => "#B9BCC3"
    };
    internal static string Glyph(Kind k) => k switch
    {
        Kind.Project => "\uE90F", Kind.Media => "\uE8B2", Kind.Cache => "\uE7B8",
        Kind.Model => "\uE950", Kind.Large => "\uE8A5", Kind.App => "\uE71D",
        Kind.Data => "\uE8F1", Kind.System => "\uE770", _ => "\uE8B7"
    };
    internal static TextBlock T(string text,double size=14,string color=Ink,bool bold=false,bool wrap=false)
    {
        var t = new TextBlock { Text = text, FontSize=size, FontFamily=Font, Foreground=B(color),
            FontWeight=bold ? FontWeights.SemiBold : FontWeights.Normal, VerticalAlignment=VerticalAlignment.Center,
            TextTrimming=wrap ? TextTrimming.None : TextTrimming.CharacterEllipsis,
            TextWrapping=wrap ? TextWrapping.Wrap : TextWrapping.NoWrap };
        return t;
    }
    internal static TextBlock Icon(string glyph,string color=Blue,double size=16)
    {
        var t = T(glyph,size,color);
        t.FontFamily = Symbols;
        return t;
    }
    internal static Image Logo(double size) => new() { Width=size, Height=size, Source=new BitmapImage(new Uri("pack://application:,,,/SuckMyDisk;component/App.png")) };
    internal static T Gap<T>(this T view,double l=0,double t=0,double r=0,double b=0) where T:FrameworkElement
    {
        view.Margin = new(l,t,r,b); return view;
    }
    internal static StackPanel Col(params UIElement[] parts) => Stack(Orientation.Vertical,parts);
    internal static StackPanel Row(params UIElement[] parts) => Stack(Orientation.Horizontal,parts);
    static StackPanel Stack(Orientation direction,UIElement[] parts)
    {
        var s = new StackPanel { Orientation=direction, VerticalAlignment=VerticalAlignment.Center };
        foreach (var part in parts) s.Children.Add(part);
        return s;
    }
    internal static DockPanel Pair(UIElement content,UIElement? right=null,UIElement? left=null)
    {
        var result = new DockPanel();
        if (right != null) { DockPanel.SetDock(right,Dock.Right); result.Children.Add(right); }
        if (left != null) { DockPanel.SetDock(left,Dock.Left); result.Children.Add(left); }
        result.Children.Add(content);
        return result;
    }
    internal static DockPanel Frame(UIElement main,UIElement? top=null,UIElement? bottom=null)
    {
        var d=new DockPanel();
        if(top != null) { DockPanel.SetDock(top,Dock.Top); d.Children.Add(top); }
        if(bottom != null) { DockPanel.SetDock(bottom,Dock.Bottom); d.Children.Add(bottom); }
        d.Children.Add(main);
        return d;
    }
    internal static Border Box(UIElement? child,string color=Paper,double radius=14,double pad=0) =>
        new() { Child=child, Background=B(color), CornerRadius=new(radius), Padding=new(pad) };
    internal static Border Rule() => new() { Height=1, Background=B(Line) };
    internal static Border TagText(string text,string color=Blue,string bg="#E6F1FF") =>
        new() { Child=T(text,12,color,true),Padding=new(8,3,8,3),Background=B(bg),CornerRadius=new(14),VerticalAlignment=VerticalAlignment.Center };
    internal static Button Btn(object content, Action click, string? tip=null,string? background=null, bool stretch=false, double pad=10, double radius=10)
    {
        var button = new Button { Content=content, HorizontalContentAlignment=stretch ? HorizontalAlignment.Stretch : Center,
            Padding=new Thickness(pad, pad*0.78,pad,pad*0.78), Tag=new CornerRadius(radius),ToolTip=tip };
        if (background != null) button.Background=B(background);
        if (tip != null) AutomationProperties.SetName(button,tip);
        button.Click += (_,_) => click();
        return button;
    }
    internal static Button ActionButton(string label,Action click,string? icon=null,bool primary=true)
    {
        string fg = primary ? White : Ink;
        var text = T(label,14,fg,true);
        var btn=Btn(icon == null ? text : Row(Icon(icon,fg,15).Gap(r:8),text),click,label,primary ? "#2383FC" : "#EDEEF2",radius:22);
        btn.Padding=new(19,10,19,11);
        return btn;
    }
    internal static ScrollViewer Scroll(UIElement child) => new() { Content=child, VerticalScrollBarVisibility=ScrollBarVisibility.Auto,
        HorizontalScrollBarVisibility=ScrollBarVisibility.Disabled, PanningMode=PanningMode.VerticalOnly };
    internal static StackPanel SizeText(long bytes,double size=44)
    {
        var number=T(Display.Number(bytes),size,Ink,true);
        var unit=T(Display.Unit(bytes),size*0.45,Sub,true).Gap(6, size*.39);
        return Row(number,unit);
    }
    internal static UIElement Legend(string label,string color,string? size=null)
    {
        var dot=Box(null,color,6); dot.Width=dot.Height=9;
        var row=Row(dot.Gap(r:6),T(label,13,Sub));
        if (size != null) row.Children.Add(T(size,13,Ink,true).Gap(7));
        return row.Gap(r:17,b:6);
    }
    internal static Border Bar(IEnumerable<(long bytes,string color,string label)> parts,double height=17)
    {
        var grid=new Grid();
        foreach (var (bytes,color,label) in parts.Where(p=>p.bytes>0))
        {
            var rect=Box(null,color,0);
            rect.ToolTip=label+"  "+Display.Size(bytes);
            Grid.SetColumn(rect,grid.ColumnDefinitions.Count);
            if(grid.ColumnDefinitions.Count>0) rect.Margin=new(1,0,0,0);
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength((double)bytes,GridUnitType.Star) });
            grid.Children.Add(rect);
        }
        var host=Box(grid,"#EDEDF0",6);
        host.Height=height;
        host.SizeChanged+=(_,_)=>host.Clip=new RectangleGeometry(new Rect(host.RenderSize),6,6);
        return host;
    }
    internal static void Copy(string text)
    {
        try { Clipboard.SetText(text); }
        catch (System.Runtime.InteropServices.COMException) { MessageBox.Show("无法访问剪贴板"); }
    }
}
