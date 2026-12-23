using System.ComponentModel;
using System.Threading.Channels;

namespace Smd;

public sealed class Scanner
{
    sealed record Job(string Path, Node Node, Node? Owner, Marker Marks, string? Repo);
    sealed class Ledger
    {
        internal readonly Dictionary<Guid, (Node Node,long Size)> Seen = [];
        internal readonly Dictionary<Guid, (long Size, List<Node> Nodes)> Duplicates = [];
        internal readonly Dictionary<Guid, (int Links, long Size, List<Item> Names)> Shared = [];
    }
    readonly Ledger[] ledgers = Enumerable.Range(0, 64).Select(_ => new Ledger()).ToArray();
    readonly Channel<Job> queue = Channel.CreateUnbounded<Job>();
    readonly IProgress<ProgressInfo>? progress;
    readonly CancellationToken cancel;
    readonly Report report;
    int pending;
    long lastTick, files, dirs, skipped, denied, unknown;

    public static Task<Report> ScanAsync(string root, IProgress<ProgressInfo>? progress = null, CancellationToken cancel = default)
        => Task.Run(() => new Scanner(root, progress, cancel).Run(), cancel);

    Scanner(string path, IProgress<ProgressInfo>? observer, CancellationToken token)
    {
        if (string.IsNullOrWhiteSpace(path)) throw new ArgumentException("请选择扫描目录");
        string root = Path.TrimEndingDirectorySeparator(Path.GetFullPath(path));
        if (root.Length < 3 || root[1] != ':') throw new IOException("仅支持本地磁盘和文件夹");
        var drive = new DriveInfo(root[..3]);
        if (drive.DriveType is not (DriveType.Fixed or DriveType.Removable) || !drive.IsReady)
            throw new IOException("磁盘未就绪或不是本地磁盘");
        string current = root[..3];
        string? repo = null;
        foreach (var part in root[3..].Split('\\', StringSplitOptions.RemoveEmptyEntries))
        {
            current = Path.Join(current, part);
            if (Rules.Protected(part) || Native.Avoid(File.GetAttributes(current)))
                throw new IOException("该目录受保护，或包含链接与云端占位文件");
            if (Path.Exists(Path.Join(current, ".git"))) repo = current;
        }
        if (!Directory.Exists(root)) throw new IOException("找不到扫描目录");
        progress = observer;
        cancel = token;
        var tree = new Node(root) { Kind = Rules.Zone(root, Kind.Other) };
        report = new Report { Root = root, Tree = tree, Volume = Native.Volume(drive.Name), Format = drive.DriveFormat,
            Total = drive.TotalSize, Free = drive.AvailableFreeSpace };
        Push(new(root, tree, null, 0, repo));
    }

    void Push(Job job)
    {
        Interlocked.Increment(ref pending);
        queue.Writer.TryWrite(job);
    }

    async Task<Report> Run()
    {
        var tasks = Enumerable.Range(0, Math.Clamp(Environment.ProcessorCount / 2, 2, 6))
            .Select(_ => Task.Run(Worker, cancel)).ToArray();
        await Task.WhenAll(tasks);
        cancel.ThrowIfCancellationRequested();
        if (dirs == denied) throw new IOException("无法访问这个目录，请换一个位置");
        progress?.Report(new(report.Root, files, dirs, skipped + denied, true));
        report.Files = files;
        report.Directories = dirs;
        report.Skipped = skipped;
        report.Denied = denied;
        report.UnknownSizes = unknown;
        foreach (var ledger in ledgers)
        {
            // Split occupancy across all visible hard links. The first worker to see a file
            // must not decide which category owns the bytes in the timeline.
            foreach (var (bytes, nodes) in ledger.Duplicates.Values)
            {
                nodes[0].Bytes -= bytes;
                long share = Math.DivRem(bytes, nodes.Count, out var remainder);
                foreach (var node in nodes) node.Bytes += share;
                if (remainder > 0) nodes.MinBy(n => n.Path, StringComparer.Ordinal)!.Bytes += remainder;
            }
            foreach (var (_, (links, size, names)) in ledger.Shared)
            {
                if (names.Count != links || !report.Format.Equals("NTFS",StringComparison.OrdinalIgnoreCase)) continue;
                if (names.All(x => x == names[0])) names[0].Known += size;
                else report.Shared.Add(new(size, names.Select(x => x.Path).Distinct().ToArray()));
            }
            ledger.Seen.Clear();
            ledger.Duplicates.Clear();
            ledger.Shared.Clear();
        }
        Aggregate(report.Tree);
        foreach (var item in report.Items.Where(i => i.Treatment == Treatment.Rebuild))
        {
            long t = item.Owner?.SourceTime ?? 0;
            if (t > 0) item.IdleDays = Age(t);
            item.Suggested = item.Strong && item.IdleDays >= 30 && item.Warning == null && item.Estimate > 0;
        }
        await GitGuard.Check(report.Items, cancel);
        foreach (var item in report.Items.Where(i=>i.Selectable))
        {
            var reason = Cleanup.Restriction(report,item);
            if (reason != null)
            {
                item.Treatment=Treatment.Guide;
                item.Suggested=false;
                item.Estimate=0;
                item.Warning=reason;
            }
            else report.Approved.Add(item,item.Treatment);
        }
        report.Items.Sort((a,b) => a.Bytes == b.Bytes ? string.CompareOrdinal(a.Path,b.Path) : b.Bytes.CompareTo(a.Bytes));
        return report;
    }

    int Age(long fileTime) => Math.Max(0, (int)((report.At.UtcDateTime.ToFileTimeUtc() - fileTime) / TimeSpan.TicksPerDay));

    async Task Worker()
    {
        byte[] buffer = new byte[65536], info = new byte[24];
        try
        {
            await foreach (var job in queue.Reader.ReadAllAsync(cancel))
            {
                cancel.ThrowIfCancellationRequested();
                Visit(job, buffer, info);
                if (Interlocked.Decrement(ref pending) == 0) queue.Writer.TryComplete();
            }
        }
        catch (Exception ex) { queue.Writer.TryComplete(ex); throw; }
    }

    void Visit(Job job, byte[] buffer, byte[] info)
    {
        var node = job.Node;
        var owner = job.Owner;
        var repo = job.Repo;
        var todo = new Stack<string>();
        List<Entry>? deferredFiles = null;
        todo.Push(job.Path);
        while (todo.TryPop(out string? path))
        {
            cancel.ThrowIfCancellationRequested();
            long now = Environment.TickCount64, last = Interlocked.Read(ref lastTick);
            if (progress != null && now - last > 160 && Interlocked.CompareExchange(ref lastTick, now, last) == last)
                progress.Report(new(path, files, dirs, skipped + denied));
            Interlocked.Increment(ref dirs);
            bool folded = node.Item != null;
            Marker marks = 0;
            var children = new List<Entry>();
            int frames = 0;
            long frameBytes = 0;
            try
            {
                if (Native.Avoid(File.GetAttributes(path)))
                {
                    node.Partial = true; Interlocked.Increment(ref skipped); continue;
                }
                foreach (var e in Native.Entries(path, buffer))
                {
                    cancel.ThrowIfCancellationRequested();
                    if (folded)
                    {
                        node.Item!.Contents.Add(path,e);
                        if (!e.Folder && !Native.Avoid(e.Attr))
                            node.Item.BuildEvidence |= node.Item.Title.ToLowerInvariant() switch
                            {
                                "target" => path==job.Path && (e.Name=="CACHEDIR.TAG" || e.Name==".rustc_info.json"),
                                "obj" => path==job.Path && e.Name=="project.assets.json",
                                "bin" => e.Name.EndsWith(".deps.json",StringComparison.OrdinalIgnoreCase),
                                _ => false
                            };
                        if (e.Link && node.Item.Title.Equals("node_modules",StringComparison.OrdinalIgnoreCase) &&
                            !Rules.Protected(e.Name))
                        {
                            Interlocked.Increment(ref skipped);
                            continue;
                        }
                    }
                    if (e.Name.Equals(".git",StringComparison.OrdinalIgnoreCase))
                    {
                        marks |= Marker.Git;
                        if (folded) { node.Partial = true; node.Item!.Treatment = Treatment.Guide; }
                        Interlocked.Increment(ref skipped);
                        continue;
                    }
                    if (Native.Avoid(e.Attr) || e.Folder && Rules.Protected(e.Name))
                    {
                        node.Partial = true;
                        Interlocked.Increment(ref skipped);
                        continue;
                    }
                    if (e.Folder)
                    {
                        if (folded) todo.Push(Path.Join(path, e.Name));
                        else children.Add(e);
                        continue;
                    }
                    Interlocked.Increment(ref files);
                    if (folded) { Account(path, e, node, info); continue; }
                    marks |= Rules.Mark(e.Name);
                    if (Frame(e.Name)) { frames++; frameBytes += e.Length; }
                    (deferredFiles ??= []).Add(e);
                }
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or Win32Exception)
            {
                node.Partial = true; Interlocked.Increment(ref denied);
            }
            if (folded) continue;

            if (marks.HasFlag(Marker.Git)) repo = path;
            if ((marks & Rules.Projects) != 0) owner = node;
            var inherited = marks.HasFlag(Marker.Git) ? Marker.None : job.Marks;
            var locks = inherited & (Marker.Pnpm | Marker.Npm | Marker.Bun | Marker.Yarn | Marker.Uv | Marker.Poetry);
            if (marks.HasFlag(Marker.Env) && !marks.HasFlag(Marker.Git) && node.Parent != null && node.Kind == Kind.Other)
            {
                var command = locks.HasFlag(Marker.Uv) ? "uv sync" : locks.HasFlag(Marker.Poetry) ? "poetry install" : null;
                node.Kind = Kind.Project;
                node.Item = new() { Path = path, Title = node.Name, Group = (job.Owner ?? node.Parent).Path,
                    Kind = Kind.Project, Treatment = Treatment.Rebuild, Owner = job.Owner ?? node.Parent,
                    Repository = repo, Reason = "Python 虚拟环境", Restore = command, Strong = command != null,
                    Identity=node.Identity, LastWrite=node.Latest };
                foreach (var e in deferredFiles!) { node.Item.Contents.Add(path,e); Account(path,e,node,info); }
                foreach (var child in children) node.Item.Contents.Add(path,child);
                deferredFiles = null;
                foreach (var child in children) todo.Push(Path.Join(path,child.Name));
                continue;
            }
            if (frames >= 300 && frameBytes >= 50_000_000 && children.Count == 0 && node.Kind == Kind.Other)
            {
                node.Kind = Kind.Media;
                node.Item = new() { Path = path, Title = node.Name, Group = "图片序列", Kind = Kind.Media, Repository = repo,
                    Treatment = Treatment.Guide, Reason = $"发现 {frames:N0} 张编号图片，尚未核实成片，保留原始素材。" };
            }
            if (deferredFiles != null) foreach (var e in deferredFiles)
            {
                cancel.ThrowIfCancellationRequested();
                var target=node;
                if (e.Length >= 1_048_576)
                {
                    target=node.Add(e.Name,false);
                    target.Item = Rules.FileItem(Path.Join(path, e.Name), e.Length, node.Kind, repo);
                    if (target.Item!=null) { target.Item.Identity=e.Id; target.Item.LastWrite=e.Modified; }
                    target.Kind = target.Item?.Kind ?? node.Kind;
                }
                Account(path,e,target,info);
                node.SourceTime = Math.Max(node.SourceTime, e.Modified);
            }
            foreach (var child in children)
            {
                var childPath = Path.Join(path, child.Name);
                var n = node.Add(child.Name);
                n.Latest = child.Modified;
                n.Identity=child.Id;
                n.Kind = Rules.Zone(childPath, node.Kind);
                n.Item = Rules.DirectoryItem(childPath, owner, marks | locks, repo, n.Kind);
                if (n.Item != null)
                {
                    n.Kind = n.Item.Kind;
                    n.Item.Identity=child.Id; n.Item.LastWrite=child.Modified;
                }
                Push(new(childPath, n, owner, marks | locks, repo));
            }
        }
    }

    static bool Frame(string name)
    {
        var ext = Path.GetExtension(name);
        if (ext.Length < 4 || name.Length < ext.Length + 4 || !char.IsAsciiDigit(name[^(ext.Length+1)])) return false;
        return ext.ToLowerInvariant() is ".jpg" or ".png" or ".jpeg" or ".exr" or ".webp";
    }

    void Account(string path, Entry e, Node target, byte[] info)
    {
        target.Latest = Math.Max(target.Latest, e.Modified);
        target.Logical += e.Length;
        var item = target.Item;
        bool estimate = item?.Treatment == Treatment.Rebuild && e.Allocated != 0;
        bool verify = estimate || e.Allocated < 0 || (e.Attr & (FileAttributes.SparseFile | FileAttributes.Compressed)) != 0;
        var details = verify ? Native.Inspect(Path.Join(path, e.Name), info) : null;
        Guid id = details?.Id is Guid actual && actual != Guid.Empty ? actual : e.Id;
        long size = details?.Bytes ?? e.Allocated;
        if (size < 0)
        {
            Interlocked.Increment(ref unknown);
            if (item != null) item.Uncertain = true;
            return;
        }
        if (size == 0) return;
        target.Referenced += size;
        if (id == Guid.Empty) target.Bytes += size;
        else
        {
            var ledger = ledgers[id.GetHashCode() & 63];
            lock (ledger)
            {
                if (ledger.Seen.TryAdd(id,(target,size))) target.Bytes += size;
                else
                {
                    if (!ledger.Duplicates.TryGetValue(id,out var dup))
                    {
                        var first = ledger.Seen[id];
                        ledger.Duplicates[id] = dup = (first.Size,[first.Node]);
                    }
                    dup.Nodes.Add(target);
                }
                if (estimate && details is { Links: > 1 } d)
                {
                    if (!ledger.Shared.TryGetValue(id, out var shared))
                        ledger.Shared[id] = shared = (d.Links, size, []);
                    shared.Names.Add(item!);
                }
            }
        }
        if (!estimate) return;
        if (details == null || id == Guid.Empty || !report.Format.Equals("NTFS",StringComparison.OrdinalIgnoreCase))
            item!.Uncertain = true;
        else if (details.Value.Links == 1) item!.Known += size;
    }

    void Aggregate(Node root)
    {
        var stack = new Stack<(Node node,bool visited)>();
        stack.Push((root,false));
        while (stack.TryPop(out var pair))
        {
            cancel.ThrowIfCancellationRequested();
            var n = pair.node;
            if (!pair.visited)
            {
                stack.Push((n,true));
                foreach (var c in n.Children) stack.Push((c,false));
                continue;
            }
            if (n.Bytes > 0) report.Categories[n.Kind] = report.Categories.GetValueOrDefault(n.Kind) + n.Bytes;
            foreach (var c in n.Children)
            {
                n.Logical += c.Logical;
                n.Bytes += c.Bytes;
                n.Referenced += c.Referenced;
                n.Latest = Math.Max(n.Latest, c.Latest);
                n.Partial |= c.Partial;
                if (c.Item == null) n.SourceTime = Math.Max(n.SourceTime, c.SourceTime);
            }
            if (n.Item is { } i && (n.Logical != 0 || n.Referenced != 0))
            {
                i.Bytes = n.Referenced;
                i.Logical = n.Logical;
                i.Uncertain |= n.Partial;
                i.Estimate = i.Treatment switch
                {
                    Treatment.Rebuild when i.Uncertain && i.Known == 0 => null,
                    Treatment.Rebuild => i.Known, Treatment.Managed => null, _ => 0
                };
                if (i.Uncertain) i.Warning = "部分内容无法核实，仅统计已确认的空间";
                else if (i.Treatment == Treatment.Rebuild)
                {
                    if (n.Latest == 0 || Age(n.Latest) < 7) i.Warning = "近 7 天有改动或时间未知，未预选";
                    else if (!i.Strong) i.Warning = "需手动确认重建条件";
                    else if (i.Known < i.Bytes) i.Warning = "包含共享文件，单独移除可能无法释放空间";
                }
                report.Items.Add(i);
            }
            else if (n.Item != null) n.Item = null;
        }
    }
}
