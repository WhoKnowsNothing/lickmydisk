using System.Text.Encodings.Web;
using System.Text.Json;
using System.Text.Json.Serialization;

namespace Smd;

public enum Kind { Project, Media, Cache, Model, Large, App, Data, System, Other }
public enum Treatment { Rebuild, Managed, Personal, Guide }

public sealed class Node(string name, Node? parent = null, bool folder = true)
{
    public string Name { get; } = name;
    public Node? Parent { get; } = parent;
    public bool Folder { get; } = folder;
    public string Path
    {
        get
        {
            if(Parent==null) return Name;
            var parts = new Stack<string>();
            for(Node? p=this;p!=null;p=p.Parent) parts.Push(p.Name);
            return System.IO.Path.Combine(parts.ToArray());
        }
    }
    public List<Node> Children { get; } = [];
    public long Bytes, Logical, Referenced, Latest, SourceTime;
    public Kind Kind = Kind.Other;
    public bool Partial;
    internal Guid Identity;
    public Item? Item;
    public Node Add(string name, bool folder = true)
    {
        var child = new Node(name, this, folder);
        Children.Add(child);
        return child;
    }
}

public sealed class Item
{
    public required string Path { get; init; }
    public required string Title { get; init; }
    public required string Group { get; init; }
    public required Kind Kind { get; init; }
    public required Treatment Treatment { get; set; }
    public string Reason { get; set; } = "";
    public string? Restore { get; init; }
    public string? Warning { get; set; }
    public int? IdleDays { get; set; }
    public long Bytes { get; set; }
    public long Logical { get; set; }
    public long? Estimate { get; set; }
    public bool Suggested { get; set; }
    public bool Selectable => Treatment != Treatment.Guide;
    public string Action => Treatment switch
    {
        Treatment.Rebuild => "永久清除",
        Treatment.Personal => "移入回收站",
        Treatment.Managed => CacheTool?.Label ?? "工具管理",
        _ => "仅指引"
    };
    internal ToolSpec? CacheTool;
    internal Guid Identity;
    internal long LastWrite;
    internal Manifest Contents = new();
    internal bool BuildEvidence;
    [JsonIgnore] internal bool Strong;
    [JsonIgnore] internal Node? Owner;
    [JsonIgnore] internal string? Repository;
    [JsonIgnore] internal long Known;
    public bool Uncertain { get; internal set; }
}

public sealed record SharedFile(long Bytes, string[] Members);
public sealed record ProgressInfo(string Folder, long Files, long Directories, long Skipped, bool Finalizing = false);
public sealed record Estimate(long Immediate, long Recycled, int Unknown, long Additional);
public sealed record Point(DateTimeOffset At, long Free, long Total, Dictionary<Kind,long> Categories);

public sealed class Report
{
    public required string Root { get; init; }
    public required string Volume { get; init; }
    public required string Format { get; init; }
    public DateTimeOffset At { get; init; } = DateTimeOffset.Now;
    public required long Total { get; init; }
    public required long Free { get; init; }
    public long Files { get; internal set; }
    public long Directories { get; internal set; }
    public long Skipped { get; internal set; }
    public long Denied { get; internal set; }
    public long UnknownSizes { get; internal set; }
    public bool Demo { get; init; }
    public long AllocatedBytes => Tree.Bytes;
    public long LogicalBytes => Tree.Logical;
    public bool ReadOnly => Demo;
    internal readonly Dictionary<Item, Treatment> Approved = [];
    [JsonIgnore] public Node Tree { get; init; } = null!;
    public Dictionary<Kind,long> Categories { get; } = [];
    public List<Item> Items { get; } = [];
    [JsonIgnore] public List<SharedFile> Shared { get; } = [];
    public Point HistoryPoint() => new(At, Free, Total, Categories);
    public Estimate Plan(IEnumerable<Item> selected)
    {
        var items = selected.Where(x => x.Selectable).DistinctBy(x => x.Path, StringComparer.Ordinal).ToArray();
        long extra = 0;
        if (Shared.Count > 0)
        {
            var paths = items.Select(x => x.Path).ToHashSet(StringComparer.Ordinal);
            extra = Shared.Where(g => g.Members.All(paths.Contains)).Sum(g => g.Bytes);
        }
        return new(items.Sum(x => x.Estimate ?? 0) + extra,
            items.Where(x => x.Treatment == Treatment.Personal).Sum(x => x.Bytes),
            items.Count(x => x.Estimate == null || x.Uncertain), extra);
    }
    public string Json(IEnumerable<Item>? selection = null)
    {
        var picked = (selection ?? Items.Where(x => x.Suggested)).Where(x => x.Selectable).ToArray();
        return JsonSerializer.Serialize(new { schema = 2, preview = true, report = this, selected = picked.Select(i => i.Path),
            estimate = Plan(picked), top = Tree.Children.OrderByDescending(n => n.Bytes).Take(100)
                .Select(n => new { n.Name, n.Bytes, n.Logical, n.Folder, n.Partial }) }, JsonOptions);
    }
    internal static readonly JsonSerializerOptions JsonOptions = new()
    {
        WriteIndented = true, PropertyNamingPolicy = JsonNamingPolicy.CamelCase,
        Encoder = JavaScriptEncoder.UnsafeRelaxedJsonEscaping, Converters = { new JsonStringEnumConverter() }
    };
}

public static class Display
{
    public static string Unit(long bytes) => bytes switch
    {
        >= 1_000_000_000_000 => "TB", >= 1_000_000_000 => "GB",
        >= 1_000_000 => "MB", >= 1000 => "KB", _ => "B"
    };
    public static string Number(long bytes)
    {
        double n = bytes;
        for (var i = 0; i < 4 && n >= 1000; i++) n /= 1000;
        return n.ToString(n < 100 ? "0.#" : "0");
    }
    public static string Size(long bytes) => $"{Number(bytes)} {Unit(bytes)}";
    public static string Label(this Kind kind) => kind switch
    {
        Kind.Project => "项目", Kind.Media => "作品", Kind.Cache => "开发缓存", Kind.Model => "模型",
        Kind.Large => "大文件", Kind.App => "应用", Kind.Data => "应用数据", Kind.System => "系统", _ => "其他"
    };
    public static string Label(this Treatment action) => action switch
    {
        Treatment.Rebuild => "可再生", Treatment.Managed => "工具管理", Treatment.Personal => "个人文件", _ => "仅指引"
    };
}
