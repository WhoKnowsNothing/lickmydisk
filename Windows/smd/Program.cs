using System.Text;
using System.Text.Json;
using Smd;

Console.OutputEncoding=new UTF8Encoding(false);
if(args is ["--license"])
{
    using var reader=new StreamReader(typeof(Program).Assembly.GetManifestResourceStream("License")!);
    Console.WriteLine(reader.ReadToEnd());
    return 0;
}
int Usage()
{
    Console.WriteLine("""
        SuckMyDisk 0.2.0
        smd (scan|things|top) <folder> [--json]
        smd reclaim <folder> [--item <absolute-path> ...] [--yes] [--json]
        smd hibernate <project> [--yes] [--json]
        smd wake <project> [--json]
        smd journal [--json]
        smd --license
        清理和休眠默认只预演。--yes 才执行，永久清除不能撤销。
        Cleanup defaults to a preview. --yes executes the plan.
        """);
    return args.Length==0 || args is ["--help"] ? 0 : 2;
}
if(args.Length==0 || args[0] is not ("things" or "top" or "scan" or "reclaim" or "hibernate" or "wake" or "journal")) return Usage();
string command=args[0];
bool write=command is "reclaim" or "hibernate";
if(command!="journal" && (args.Length<2 || args[1].StartsWith("--") || string.IsNullOrWhiteSpace(args[1]))) return Usage();
bool json=false,yes=false;
var filters=new List<string>();
using var cts=new CancellationTokenSource();
Console.CancelKeyPress+=(_,ev)=>{ ev.Cancel=true;cts.Cancel(); };
var options=new JsonSerializerOptions { WriteIndented=true,Converters={new System.Text.Json.Serialization.JsonStringEnumConverter()} };
try
{
    for(int n=command=="journal"?1:2;n<args.Length;n++)
    {
        switch(args[n])
        {
            case "--json" when !json: json=true; break;
            case "--yes" when write && !yes: yes=true; break;
            case "--item" when command=="reclaim" && n+1<args.Length && Path.IsPathFullyQualified(args[n+1]):
                filters.Add(Path.TrimEndingDirectorySeparator(Path.GetFullPath(args[++n])));break;
            default:return Usage();
        }
    }
    if(command is "journal" or "wake")
    {
        string? path=command=="wake"?Path.TrimEndingDirectorySeparator(Path.GetFullPath(args[1])):null;
        var log=History.Journal(path);
        if(path!=null)
            log=log.Where(i=>i.Restore!=null && i.Status is Outcome.Done or Outcome.Partial or Outcome.Started)
                .DistinctBy(i=>(i.Path,i.Restore)).ToList();
        if(json) Console.WriteLine(JsonSerializer.Serialize(log,options));
        else
        {
            if(log.Count==0) Console.WriteLine("暂无记录");
            foreach(var entry in log)
            {
                Console.WriteLine($"{entry.At.LocalDateTime:g}  {entry.StatusText}  {entry.Action}  {entry.Path}  {entry.Message}");
                if(entry.Restore!=null && entry.Status!=Outcome.Skipped) Console.WriteLine($"  在 {entry.Group} 恢复  {entry.Restore}");
            }
        }
        return 0;
    }
    var r=await Scanner.ScanAsync(args[1],cancel:cts.Token);
    Item[] selected=command=="hibernate" ? Cleanup.Hibernate(r,r.Root) : r.Items.Where(i=>i.Suggested).ToArray();
    if(filters.Count!=0)
    {
        var chosen=new List<Item>();
        foreach(var filter in filters.Distinct(StringComparer.Ordinal))
        {
            var item=r.Items.SingleOrDefault(i=>i.Path.Equals(filter,StringComparison.Ordinal) && i.Selectable);
            if(item==null) throw new ArgumentException("清单中没有此可操作路径，已取消整个计划  "+filter);
            chosen.Add(item);
        }
        selected=chosen.ToArray();
    }
    if(yes)
    {
        if(selected.Length==0)
        {
            Console.WriteLine(json?"{\"entries\":[],\"completed\":0}":"没有可执行的条目");
            return 0;
        }
        var result=await Cleanup.RunAsync(r,selected,cancel:cts.Token);
        if(json) Console.WriteLine(JsonSerializer.Serialize(result,options));
        else
        {
            foreach(var entry in result.Entries) Console.WriteLine($"{entry.StatusText}  {entry.Path}  {entry.Message}");
            Console.WriteLine($"完成 {result.Completed}/{selected.Length}，磁盘可用空间变化 {result.NetBytes:+0;-0;0} B");
        }
        return result.Stopped?130:result.Completed==selected.Length?0:1;
    }
    if(json) Console.WriteLine(r.Json(selected));
    else
    {
        Console.WriteLine($"{r.Root}    {Display.Size(r.AllocatedBytes)}    {r.Files:N0} 个文件    跳过 {r.Skipped+r.Denied:N0} 项");
        if(command=="top")
            foreach(var n in r.Tree.Children.OrderByDescending(n=>n.Bytes).Take(25)) Console.WriteLine($"{Display.Size(n.Bytes),12}  {n.Name}");
        if(command=="things" || write)
        {
            foreach(var i in write?selected:r.Items.ToArray())
                Console.WriteLine($"{(i.Suggested?"*":" ")} {Display.Size(i.Bytes),12}  {i.Action}  {i.Path}  {i.Warning??i.Reason}");
            Console.WriteLine($"预演 {selected.Length} 项 · 预计释放 {Display.Size(r.Plan(selected).Immediate)}");
        }
    }
    return 0;
}
catch(OperationCanceledException) { return 130; }
catch(Exception e) { Console.Error.WriteLine(e.Message);return 1; }
