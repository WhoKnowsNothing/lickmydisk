using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Text.Json;

namespace Smd;

public enum Outcome { Started, Done, Skipped, Failed, Partial }
public sealed record LogEntry(Guid Id,DateTimeOffset At,string Path,string Group,string Action,
    string? Restore,Outcome Status,string Message,long? NetBytes)
{
    public string StatusText => Status switch
    {
        Outcome.Done=>"已完成",Outcome.Skipped=>"已跳过",Outcome.Partial=>"部分完成",Outcome.Failed=>"失败",_=>"结果待核实"
    };
}
public sealed record CleanProgress(int Index,int Total,string Path);
public sealed record Result(List<LogEntry> Entries,bool Stopped,long NetBytes)
{
    public int Completed => Entries.Count(e=>e.Status==Outcome.Done);
}

public static class Cleanup
{
    internal static string? Restriction(Report r, Item i)
    {
        if (r.Format!="NTFS" || i.Identity==Guid.Empty || r.Volume.Length!=8 ||
            new DriveInfo(r.Root[..3]).DriveType!=DriveType.Fixed) return "此磁盘只支持分析";
        if (i.Uncertain) return "目录中有未核实的内容，已保护";
        if (i.Kind is Kind.System or Kind.App or Kind.Data || Rules.Zone(i.Path,Kind.Other) is Kind.System or Kind.App)
            return "系统与安装目录受保护";
        if (i.Treatment==Treatment.Rebuild)
        {
            if(i.Owner==null) return "无法确认项目归属";
            if(i.Title.ToLowerInvariant() is "bin" or "obj" or "target")
            {
                if(!i.BuildEvidence) return "未发现可核实的构建标记，已保护";
                if(i.Title.ToLowerInvariant() is "bin" or "obj" && i.Repository==null)
                    return "需要 Git 忽略规则才能确认此构建目录";
            }
            else if(!i.Strong) return "没有充分的重建依据，已保护";
            if(i.Reason=="Python 虚拟环境" && Path.GetFileName(i.Path).ToLowerInvariant() is not (".venv" or "venv"))
                return "非标准虚拟环境，已保护";
        }
        if(i.Treatment==Treatment.Managed)
        {
            if(i.Kind!=Kind.Cache) return "请通过模型管理器管理共享权重";
            i.CacheTool=ToolSpec.For(i);
            if(i.CacheTool==null) return "未核实工具和缓存位置，请在对应工具中管理";
        }
        if(i.Treatment==Treatment.Personal && i.Kind is not (Kind.Large or Kind.Model)) return "个人数据受保护";
        return null;
    }

    public static Item[] Hibernate(Report r,string group) =>
        r.Items.Where(i=>i.Kind==Kind.Project && i.Treatment==Treatment.Rebuild && i.Group.Equals(group,StringComparison.OrdinalIgnoreCase)).ToArray();

    public static Task<Result> RunAsync(Report report,IEnumerable<Item> selection,IProgress<CleanProgress>? progress=null,
        CancellationToken cancel=default)
    {
        if(report.Demo) throw new InvalidOperationException("演示数据不能执行");
        var items=selection.Distinct().ToArray();
        if(items.Length==0 || items.Any(i=>!i.Selectable || !report.Approved.TryGetValue(i,out var a) || i.Treatment!=a))
            throw new InvalidOperationException("只能执行本次扫描中明确选定的可操作条目");
        return Task.Run(async ()=>
        {
            Directory.CreateDirectory(History.Home);
            using var lease=new FileStream(Path.Join(History.Home,"cleanup.lock"),FileMode.OpenOrCreate,FileAccess.ReadWrite,FileShare.None);
            var volume=new DriveInfo(report.Root[..3]);
            long initial=volume.AvailableFreeSpace;
            var entries=new List<LogEntry>();
            foreach(var i in items)
            {
                if(cancel.IsCancellationRequested) break;
                progress?.Report(new(entries.Count+1,items.Length,i.Path));
                var record=new LogEntry(Guid.NewGuid(),DateTimeOffset.Now,i.Path,i.Group,i.Action,i.Restore,Outcome.Started,"操作尚未确认完成",null);
                History.Write(record);
                record=await Perform(report,i,record,volume,cancel);
                History.Write(record);
                entries.Add(record);
            }
            return new Result(entries,entries.Count<items.Length,volume.AvailableFreeSpace-initial);
        });
    }

    static async Task<LogEntry> Perform(Report r,Item i,LogEntry log,DriveInfo drive,CancellationToken token)
    {
        using var target=new GuardedTarget(i);
        bool started=false;
        long before=0;
        try
        {
            target.Validate(r,token);
            var fresh=new Item { Path=i.Path,Title=i.Title,Kind=i.Kind,Group=i.Group,Treatment=i.Treatment,Repository=target.Repo };
            await GitGuard.Check([fresh],token);
            if (!fresh.Selectable) throw new IOException(fresh.Warning);
            token.ThrowIfCancellationRequested();
            before=drive.AvailableFreeSpace;
            switch(i.Treatment)
            {
                case Treatment.Rebuild:
                    started=true;
                    target.Remove();
                    break;
                case Treatment.Managed when i.CacheTool!=null:
                    target.ReleaseTree();
                    started=true;
                    await i.CacheTool.Run(i,token);
                    break;
                case Treatment.Personal:
                    started=true;
                    await Recycle.Send(i);
                    break;
                default: throw new IOException("未授权的操作类型");
            }
            return log with {Status=Outcome.Done,Message=i.Treatment==Treatment.Personal?"可从 Windows 回收站还原":
                i.Treatment==Treatment.Managed?target.CacheResult():"已移除可重建产物", NetBytes=drive.AvailableFreeSpace-before};
        }
        catch(Exception ex) when(ex is not OutOfMemoryException)
        {
            string reason=ex switch {
                OperationCanceledException=>"已停止",
                Win32Exception { NativeErrorCode:32 or 33 }=>"文件正被占用，请关闭相关程序后重试",
                _=>ex.Message };
            return log with { Status=target.Removed>0 ? Outcome.Partial : started ? Outcome.Failed : Outcome.Skipped,
                Message=reason,NetBytes=null };
        }
    }
}

public static partial class History
{
    static T WithLog<T>(Func<IntPtr,T> callback)
    {
        Directory.CreateDirectory(Home);
        int rc=sqlite3_open(Path.Join(Home,"history.db"),out var db);
        try
        {
            CheckLog(rc);
            CheckLog(sqlite3_busy_timeout(db,2000));
            CheckLog(sqlite3_exec(db,"CREATE TABLE IF NOT EXISTS journal(id TEXT PRIMARY KEY,data TEXT NOT NULL)",0,0,0));
            return callback(db);
        }
        finally { sqlite3_close(db); }
    }
    static void CheckLog(int value)
    {
        if (value!=0) throw new IOException("无法读写操作日志，SQLite "+value);
    }
    internal static void Write(LogEntry log) => WithLog(db=>
    {
        CheckLog(sqlite3_prepare_v2(db,"INSERT OR REPLACE INTO journal(id,data) VALUES(?,?)",-1,out var cmd,0));
        try
        {
            CheckLog(sqlite3_bind_text(cmd,1,log.Id.ToString(),-1,-1));
            CheckLog(sqlite3_bind_text(cmd,2,JsonSerializer.Serialize(log),-1,-1));
            int rc=sqlite3_step(cmd);
            if(rc!=101) CheckLog(rc);
            return 0;
        }
        finally { sqlite3_finalize(cmd); }
    });
    public static List<LogEntry> Journal(string? project=null,int limit=200) => WithLog(db=>
    {
        CheckLog(sqlite3_prepare_v2(db,"SELECT data FROM journal ORDER BY rowid DESC",-1,out var cmd,0));
        try
        {
            var result=new List<LogEntry>();
            while(result.Count<limit)
            {
                int rc=sqlite3_step(cmd);
                if(rc==101) break;
                if(rc!=100) CheckLog(rc);
                string json=Marshal.PtrToStringUTF8(sqlite3_column_text(cmd,0))!;
                if (JsonSerializer.Deserialize<LogEntry>(json) is {} entry &&
                    (project==null || project.Equals(entry.Group,StringComparison.OrdinalIgnoreCase))) result.Add(entry);
            }
            return result;
        }
        finally { sqlite3_finalize(cmd); }
    });
}
