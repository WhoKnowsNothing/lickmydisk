using System.Buffers.Binary;
using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text;
using Microsoft.Win32.SafeHandles;

namespace Smd;

// Entry identities, names, timestamps and lengths form an order-independent directory snapshot.
// No file contents are opened to build it.
internal sealed class Manifest
{
    long count;
    ulong a,b,c,d;
    internal void Add(string parent,Entry e)
    {
        var path=Path.Join(parent,e.Name);
        int length=44+Encoding.Unicode.GetByteCount(path);
        Span<byte> data=length<=2048?stackalloc byte[length]:new byte[length];
        e.Id.TryWriteBytes(data);
        BinaryPrimitives.WriteInt64LittleEndian(data[16..],e.Modified);
        BinaryPrimitives.WriteInt64LittleEndian(data[24..],e.Length);
        BinaryPrimitives.WriteInt32LittleEndian(data[32..],(int)e.Attr);
        BinaryPrimitives.WriteUInt32LittleEndian(data[36..],e.Tag);
        BinaryPrimitives.WriteInt32LittleEndian(data[40..],path.Length);
        Encoding.Unicode.GetBytes(path,data[44..]);
        Span<byte> digest=stackalloc byte[32];
        SHA256.HashData(data,digest);
        unchecked
        {
            a+=BitConverter.ToUInt64(digest); b+=BitConverter.ToUInt64(digest[8..]);
            c+=BitConverter.ToUInt64(digest[16..]); d+=BitConverter.ToUInt64(digest[24..]);
        }
        count++;
    }
    internal bool Matches(Manifest m) => (count,a,b,c,d)==(m.count,m.a,m.b,m.c,m.d);
}

internal static partial class Native
{
    [DllImport("kernel32.dll",SetLastError=true)]
    static extern bool SetFileInformationByHandle(SafeFileHandle handle,int kind,ref uint data,int length);
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)]
    static extern uint GetFinalPathNameByHandleW(SafeFileHandle handle,StringBuilder path,uint count,uint flags);

    internal static SafeFileHandle Pin(string path, bool folder, Guid expected=default, bool delete=false,
        bool exclusive=false, bool link=false, long? modified=null, long? length=null)
    {
        var handle=CreateFileW(@"\\?\"+path,0x80u | (delete?0x10000u:0),
            exclusive ? FileShare.None : FileShare.ReadWrite,0,3,OpenReparse | BackupSemantics,0);
        try
        {
            if(handle.IsInvalid) throw new Win32Exception();
            var data=new byte[40];
            if(!GetFileInformationByHandleEx(handle,0,data,40)) throw new Win32Exception();
            var attr=(FileAttributes)BitConverter.ToInt32(data,32);
            if(attr.HasFlag(FileAttributes.Directory)!=folder || (!link && Avoid(attr)) ||
               link!=attr.HasFlag(FileAttributes.ReparsePoint) || modified!=null && BitConverter.ToInt64(data,16)!=modified)
                throw new IOException("文件类型或修改时间已变化，请重新扫描");
            if(expected!=Guid.Empty)
            {
                if(!GetFileInformationByHandleEx(handle,18,data,24)) throw new Win32Exception();
                if(new Guid(data.AsSpan(8,16))!=expected) throw new IOException("文件身份已改变，请重新扫描");
            }
            if (length.HasValue)
            {
                if(!GetFileInformationByHandleEx(handle,1,data,24)) throw new Win32Exception();
                if(BitConverter.ToInt64(data,8)!=length) throw new IOException("文件长度已改变");
            }
            if(!link)
            {
                var name=new StringBuilder(path.Length+1024);
                var n=GetFinalPathNameByHandleW(handle,name,(uint)name.Capacity,0);
                if (n==0 || n>=name.Capacity || !name.ToString().Equals(@"\\?\"+path,StringComparison.OrdinalIgnoreCase))
                    throw new IOException("实际位置和扫描路径不一致");
            }
            return handle;
        }
        catch { handle.Dispose(); throw; }
    }

    internal static void RemoveByHandle(SafeFileHandle handle)
    {
        // Disposition acts on this opened name only, without following a path again.
        uint remove=1;
        if(!SetFileInformationByHandle(handle,4,ref remove,4)) throw new Win32Exception();
    }
}

internal sealed class GuardedTarget : IDisposable
{
    readonly List<SafeFileHandle> pins=[];
    readonly List<(string Path, Entry Entry)> files=[];
    readonly List<SafeFileHandle> tree=[];
    readonly Item item;
    internal int Removed { get; private set; }
    internal string? Repo { get; private set; }
    internal GuardedTarget(Item target) { item=target; }

    internal void Validate(Report report,CancellationToken token)
    {
        var path=item.Path;
        var drive=new DriveInfo(path[..3]);
        if(!drive.IsReady || drive.DriveType!=DriveType.Fixed || drive.DriveFormat!="NTFS" ||
           Native.Volume(drive.Name)!=report.Volume || report.Volume.Length!=8)
            throw new IOException("仅允许在扫描时的本机 NTFS 固定磁盘执行");
        if (!Path.IsPathFullyQualified(path) || Path.GetFullPath(path)!=path ||
            !path.StartsWith(Path.EndsInDirectorySeparator(report.Root)?report.Root:report.Root+"\\",StringComparison.Ordinal) ||
            path.Equals(report.Root,StringComparison.OrdinalIgnoreCase) || SameOrUnder(History.Home,path) ||
            SameOrUnder(path,History.Home) || SameOrUnder(AppContext.BaseDirectory,path) ||
            SameOrUnder(Environment.CurrentDirectory,path) || SameOrUnder(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile),path))
            throw new IOException("位置受保护或超出扫描范围");
        string parent=drive.Name;
        DetectRepo(parent);
        var parts=path[3..].Split('\\');
        for(int j=0;j<parts.Length;j++)
        {
            token.ThrowIfCancellationRequested();
            CheckName(parts[j]);
            if(j==parts.Length-1) break;
            parent=Path.Join(parent,parts[j]);
            pins.Add(Native.Pin(parent,true));
            DetectRepo(parent);
        }
        if (!string.Equals(Repo,item.Repository,StringComparison.OrdinalIgnoreCase))
            throw new IOException("Git 工作区已改变，请重新扫描");
        if(item.Identity==Guid.Empty) throw new IOException("无法验证目标身份");
        if(item.Treatment==Treatment.Personal)
        {
            using var h=Native.Pin(path,false,item.Identity,exclusive:true,modified:item.LastWrite,length:item.Logical);
            return;
        }
        bool permanent=item.Treatment==Treatment.Rebuild;
        var root=Native.Pin(path,true,item.Identity,delete:permanent,modified:item.LastWrite);
        pins.Add(root); tree.Add(root);
        if(permanent) VerifyProject();
        var stack=new Stack<string>();
        stack.Push(path);
        var observed=new Manifest();
        var buffer=new byte[65536];
        while(stack.TryPop(out var dir))
        {
            token.ThrowIfCancellationRequested();
            // NuGet clears the entire configured root. Check the package/version
            // layout even for a location returned by the installed tool.
            var packageLevel=item.CacheTool!=null && item.Title=="NuGet"
                ? dir.AsSpan(path.Length).Count('\\') : -1;
            string? archive=packageLevel==2
                ? Path.GetFileName(Path.GetDirectoryName(dir))+"."+Path.GetFileName(dir)+".nupkg" : null;
            bool verifiedPackage=false;
            foreach(var entry in Native.Entries(dir,buffer))
            {
                token.ThrowIfCancellationRequested();
                CheckName(entry.Name);
                if(packageLevel is 0 or 1)
                {
                    if(!entry.Folder) throw new IOException("NuGet 缓存混有非包文件，已保护");
                    verifiedPackage=true;
                }
                if(archive!=null && !entry.Folder && entry.Name.Equals(archive,StringComparison.OrdinalIgnoreCase))
                    verifiedPackage=true;
                var child=Path.Join(dir,entry.Name);
                if(entry.Id==Guid.Empty || Native.Avoid(entry.Attr) && !(entry.Link && permanent &&
                    item.Title.Equals("node_modules",StringComparison.OrdinalIgnoreCase)))
                    throw new IOException("目录中存在受保护的链接或云文件");
                observed.Add(dir,entry);
                if(entry.Folder && !entry.Link)
                {
                    var pin=Native.Pin(child,true,entry.Id,delete:permanent);
                    pins.Add(pin);tree.Add(pin);
                    stack.Push(child);
                }
                else
                {
                    if(permanent && entry.Attr.HasFlag(FileAttributes.ReadOnly)) throw new IOException("包含只读文件");
                    if(permanent && item.Title.Equals("__pycache__",StringComparison.OrdinalIgnoreCase) &&
                       !entry.Name.EndsWith(".pyc",StringComparison.OrdinalIgnoreCase)) throw new IOException("包含非 Python 缓存文件");
                    using var test=OpenFile(child,entry,permanent);
                    files.Add((child,entry));
                }
            }
            if(packageLevel is >=0 and <=2 && !verifiedPackage)
                throw new IOException("无法确认 NuGet 包目录结构，已保护");
        }
        if(!item.Contents.Matches(observed)) throw new IOException("目录内容已变化，请重新扫描");
    }

    static SafeFileHandle OpenFile(string path,Entry e,bool delete) =>
        Native.Pin(path,e.Folder,e.Id,delete:delete,exclusive:true,link:e.Link,
            modified:e.Modified,length:e.Folder || e.Link?null:e.Length);

    internal void Remove()
    {
        foreach(var (path,e) in files)
        {
            using var h=OpenFile(path,e,true);
            Native.RemoveByHandle(h);
            Removed++;
        }
        for(int i=tree.Count-1;i>=0;i--)
        {
            Native.RemoveByHandle(tree[i]);
            tree[i].Dispose();
            Removed++;
        }
    }

    internal void ReleaseTree()
    {
        // Tools operate below the cache root. Keep the root and its ancestors pinned.
        for(int i=1;i<tree.Count;i++) tree[i].Dispose();
    }
    internal string CacheResult()
    {
        long bytes=0;
        int count=0;
        try
        {
            var folders=new Stack<string>();
            folders.Push(item.Path);
            byte[] buffer=new byte[65536];
            while(folders.TryPop(out var dir))
            {
                if(Native.Avoid(File.GetAttributes(dir))) throw new IOException();
                foreach(var e in Native.Entries(dir,buffer))
                {
                    if(Native.Avoid(e.Attr) || Rules.Protected(e.Name)) throw new IOException();
                    if(e.Folder) folders.Push(Path.Join(dir,e.Name));
                    else { bytes+=e.Length; count++; }
                }
            }
            if(bytes==item.Logical && count==files.Count) return "工具已运行，缓存文件数和总大小未变化";
            return $"缓存文件 {files.Count:N0} → {count:N0}，逻辑大小 {Display.Size(item.Logical)} → {Display.Size(bytes)}";
        }
        catch(Exception e) when(e is IOException or Win32Exception or UnauthorizedAccessException)
        { return "工具已运行，无法完整核实剩余缓存"; }
    }
    internal static bool SameOrUnder(string path,string root) =>
        Path.TrimEndingDirectorySeparator(Path.GetFullPath(path)).Equals(Path.TrimEndingDirectorySeparator(Path.GetFullPath(root)),StringComparison.OrdinalIgnoreCase)
        || Path.GetFullPath(path).StartsWith(Path.TrimEndingDirectorySeparator(Path.GetFullPath(root))+"\\",StringComparison.OrdinalIgnoreCase);

    static void CheckName(string name)
    {
        if(string.IsNullOrWhiteSpace(name) || name.Contains(':') || name.EndsWith(' ') || name.EndsWith('.') ||
           Rules.Protected(name) || name.ToLowerInvariant() is ".hg" or ".svn" or ".env" or "id_rsa" or ".codex" or ".claude")
            throw new IOException("路径中包含受保护的目录或文件");
    }

    void DetectRepo(string dir)
    {
        try
        {
            var git=File.GetAttributes(Path.Join(dir,".git"));
            if (Native.Avoid(git) || !git.HasFlag(FileAttributes.Directory)) throw new IOException("无法核实 Git 仓库位置");
            Repo=dir;
        }
        catch(FileNotFoundException) {}
        catch(DirectoryNotFoundException) {}
    }

    void VerifyProject()
    {
        var parent=Path.GetDirectoryName(item.Path)!;
        var marks=Marker.None;
        foreach(var entry in Native.Entries(parent,new byte[65536]))
            if(!entry.Folder && !Native.Avoid(entry.Attr)) marks|=Rules.Mark(entry.Name);
        var name=Path.GetFileName(item.Path).ToLowerInvariant();
        if(name is ".venv" or "venv")
        {
            var cfg=Path.Join(item.Path,"pyvenv.cfg");
            if (!File.Exists(cfg) || Native.Avoid(File.GetAttributes(cfg)) ||
                !(marks.HasFlag(item.Restore=="uv sync"?Marker.Uv:Marker.Poetry)))
                throw new IOException("虚拟环境标记或依赖锁文件已经改变");
            return;
        }
        if(item.Owner==null || !SameOrUnder(parent,item.Owner.Path)) throw new IOException("无法核实项目归属");
        if(name=="node_modules")
        {
            string filename=item.Restore switch
            {
                "pnpm install --frozen-lockfile"=>"pnpm-lock.yaml","bun install"=>"bun.lock",
                "npm ci"=>"package-lock.json","yarn install"=>"yarn.lock",_=>throw new IOException("无重建锁文件")
            };
            for(string? p=parent;p!=null;p=Path.GetDirectoryName(p))
            {
                var marker=Path.Join(p,filename);
                if(filename=="bun.lock" && !File.Exists(marker)) marker+="b";
                if(File.Exists(marker) && !Native.Avoid(File.GetAttributes(marker))) {marks|=Rules.Mark(filename);break;}
                if(p.Equals(Repo,StringComparison.OrdinalIgnoreCase)) break;
            }
        }
        var recheck=Rules.DirectoryItem(item.Path,item.Owner,marks,Repo,Kind.Other);
        if(recheck==null || recheck.Treatment!=Treatment.Rebuild || recheck.Restore!=item.Restore ||
           recheck.Strong!=item.Strong || !(marks.HasFlag(Marker.Git) || (marks & Rules.Projects)!=0 ||
           item.Title.StartsWith('_') || item.Title.StartsWith('.')))
            throw new IOException("无法确认当前项目的重建方式");
    }

    public void Dispose()
    {
        for(int i=pins.Count-1;i>=0;i--) pins[i].Dispose();
    }
}
