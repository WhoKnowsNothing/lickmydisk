using System.Diagnostics;
using System.Text;

namespace Smd;

// Match known tool installations and cache locations. Never use a command from a
// scanned manifest, the current working directory, or a saved report.
internal sealed record ToolSpec(string Label,string Exe,string? Script,string[] Query,string[] Clean)
{
    static readonly string Local=Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
    static readonly string User=Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
    static readonly string Programs=Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles);
    static readonly string Roaming=Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData);

    static bool Trusted(string path)
    {
        if (!Path.IsPathFullyQualified(path) || !File.Exists(path) || !Path.IsPathRooted(path) || path[1]!=':') return false;
        for(string? p=path;p!=null;p=Path.GetDirectoryName(p))
            if (Native.Avoid(File.GetAttributes(p))) return false;
        return true;
    }
    static string? Resolve(string name)
    {
        var roots=(Environment.GetEnvironmentVariable("PATH")??"").Split(';')
            .Select(d=>d.Trim().Trim('"')).Where(d=>d.Length>=3 && d[1]==':' && Path.IsPathFullyQualified(d));
        foreach(var dir in roots)
        {
            var d=Path.TrimEndingDirectorySeparator(dir);
            bool python=Path.GetFileName(d).StartsWith("Python",StringComparison.OrdinalIgnoreCase);
            bool valid=name switch
            {
                "dotnet.exe"=>d.Equals(Path.Join(Programs,"dotnet"),StringComparison.OrdinalIgnoreCase),
                "node.exe"=>Path.GetFileName(d).ToLowerInvariant() is "nodejs" or "node",
                "python.exe"=>python,
                "uv.exe"=>d.Equals(Path.Join(User,".local","bin"),StringComparison.OrdinalIgnoreCase) ||
                    d.EndsWith(@"\Scripts",StringComparison.OrdinalIgnoreCase) && File.Exists(Path.Join(Path.GetDirectoryName(d),"python.exe")) ||
                    d.Equals(Path.Join(Programs,"uv"),StringComparison.OrdinalIgnoreCase),
                _=>false
            };
            var path=Path.Join(d,name);
            if(valid && Trusted(path)) return path;
        }
        return null;
    }

    internal static ToolSpec? For(Item i)
    {
        try
        {
            bool At(string env,string normal)
            {
                var actual=Environment.GetEnvironmentVariable(env);
                if(string.IsNullOrWhiteSpace(actual)) actual=normal;
                return Path.IsPathFullyQualified(actual) && !Path.GetPathRoot(actual)!.Equals(actual,StringComparison.OrdinalIgnoreCase)
                    && Path.TrimEndingDirectorySeparator(Path.GetFullPath(actual)).Equals(i.Path,StringComparison.OrdinalIgnoreCase);
            }
            var path=i.Path;
            if(i.Title=="uv" && At("UV_CACHE_DIR",Path.Join(Local,@"uv\cache")) && Resolve("uv.exe") is { } uv)
                return new("uv cache prune",uv,null,["cache","dir","--no-config","--cache-dir",path],
                    ["cache","prune","--no-config","--offline","--cache-dir",path]);
            if(i.Title=="pip" && At("PIP_CACHE_DIR",Path.Join(Local,@"pip\Cache")) && Resolve("python.exe") is { } python)
                return new("pip cache purge",python,null,["-I","-m","pip","--isolated","--cache-dir",path,"cache","dir"],
                    ["-I","-m","pip","--isolated","--disable-pip-version-check","--cache-dir",path,"cache","purge"]);
            if(i.Title=="NuGet" && At("NUGET_PACKAGES",Path.Join(User,@".nuget\packages")) && Resolve("dotnet.exe") is { } dotnet)
                return new("dotnet nuget locals global-packages --clear",dotnet,null,
                    ["nuget","locals","global-packages","--list","--force-english-output"],
                    ["nuget","locals","global-packages","--clear"]);
            if(i.Title=="npm" && At("NPM_CONFIG_CACHE",Path.Join(Local,"npm-cache")) && Resolve("node.exe") is { } node)
            {
                var cli=Path.Join(Path.GetDirectoryName(node),@"node_modules\npm\bin\npm-cli.js");
                if(Trusted(cli) && Directory.Exists(Path.Join(path,"_cacache")))
                    return new("npm cache clean --force",node,cli,["config","get","cache","--cache",path,"--logs-max=0"],
                        ["cache","clean","--force","--cache",path,"--logs-max=0","--offline"]);
            }
            if(i.Title=="pnpm store" && path.Equals(Path.Join(Local,@"pnpm\store"),StringComparison.OrdinalIgnoreCase)
                && Resolve("node.exe") is { } pnpmNode)
            {
                foreach(var location in new[]{Path.Join(Roaming,"npm"),Path.GetDirectoryName(pnpmNode)!})
                foreach(var ext in new[]{"mjs","cjs"})
                {
                    var script=Path.Join(location,@"node_modules\pnpm\bin\pnpm."+ext);
                    if(Trusted(script)) return new("pnpm store prune",pnpmNode,script,["store","path"],["store","prune"]);
                }
            }
        }
        catch(Exception ex) when(ex is IOException or UnauthorizedAccessException or ArgumentException) {}
        return null;
    }

    internal async Task Run(Item item,CancellationToken cancel)
    {
        var live=For(item);
        if(live==null || live.Exe!=Exe || live.Script!=Script || live.Label!=Label) throw new IOException("工具位置已改变");
        using var exe=Native.Pin(Exe,false);
        using var script=Script==null?null:Native.Pin(Script,false);
        var result=(await Invoke(Query,cancel)).Trim();
        if (item.Title=="NuGet" && result.StartsWith("global-packages:",StringComparison.OrdinalIgnoreCase))
            result=result["global-packages:".Length..].Trim();
        if (!Path.IsPathFullyQualified(result) || result.Contains('\n')) throw new IOException("工具未报告有效缓存位置");
        var actual=Path.TrimEndingDirectorySeparator(Path.GetFullPath(result));
        if (item.Title=="pnpm store" && Path.GetFileName(actual).StartsWith('v') && int.TryParse(Path.GetFileName(actual).AsSpan(1),out _))
            actual=Path.GetDirectoryName(actual)!;
        if (!actual.Equals(item.Path,StringComparison.OrdinalIgnoreCase)) throw new IOException("工具使用的目录与清单不一致");
        cancel.ThrowIfCancellationRequested();
        await Invoke(Clean,CancellationToken.None);
    }

    async Task<string> Invoke(string[] args,CancellationToken cancel)
    {
        var start=new ProcessStartInfo(Exe) { UseShellExecute=false, WorkingDirectory=Environment.SystemDirectory,
            RedirectStandardOutput=true, RedirectStandardError=true, StandardOutputEncoding=Encoding.UTF8,CreateNoWindow=true };
        foreach (var key in new[]{"NODE_OPTIONS","NODE_PATH","PYTHONPATH","PYTHONHOME","DOTNET_STARTUP_HOOKS","DOTNET_ADDITIONAL_DEPS"})
            start.Environment.Remove(key);
        start.Environment["DOTNET_CLI_TELEMETRY_OPTOUT"]="1";
        start.Environment["UV_LOCK_TIMEOUT"]="2";
        start.Environment["NPM_CONFIG_UPDATE_NOTIFIER"]="false";
        if(Script!=null) start.ArgumentList.Add(Script);
        foreach(var arg in args) start.ArgumentList.Add(arg);
        using var process=Process.Start(start)??throw new IOException("无法启动清理工具");
        using var timeout=CancellationTokenSource.CreateLinkedTokenSource(cancel);
        timeout.CancelAfter(TimeSpan.FromMinutes(3));
        try
        {
            var output=process.StandardOutput.ReadToEndAsync(timeout.Token);
            var errors=process.StandardError.BaseStream.CopyToAsync(Stream.Null,timeout.Token);
            await process.WaitForExitAsync(timeout.Token);
            await errors;
            if(process.ExitCode!=0) throw new IOException($"工具返回代码 {process.ExitCode}，请核对缓存状态");
            return await output;
        }
        catch(OperationCanceledException)
        {
            if(!process.HasExited) process.Kill();
            cancel.ThrowIfCancellationRequested();
            throw new IOException("工具超时，请核对缓存状态");
        }
    }
}
