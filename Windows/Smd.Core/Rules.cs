using System.Diagnostics;

namespace Smd;

[Flags]
internal enum Marker
{
    None=0, Git=1, Node=2, Python=4, Rust=8, Maven=16, Gradle=32, Dotnet=64, Other=128,
    Pnpm=256, Bun=512, Yarn=1024, Npm=2048, Uv=4096, Poetry=8192, Env=16384
}

internal static class Rules
{
    internal const Marker Projects = Marker.Git | Marker.Node | Marker.Python | Marker.Rust |
        Marker.Maven | Marker.Gradle | Marker.Dotnet | Marker.Other;
    internal static Marker Mark(string name) => name.ToLowerInvariant() switch
    {
        ".git" => Marker.Git, "package.json" => Marker.Node, "pyproject.toml" or "setup.py" or "requirements.txt" => Marker.Python,
        "cargo.toml" => Marker.Rust, "pom.xml" => Marker.Maven, "build.gradle" or "build.gradle.kts" => Marker.Gradle,
        "go.mod" or "cmakelists.txt" or "package.swift" or "pubspec.yaml" => Marker.Other,
        "pnpm-lock.yaml" => Marker.Pnpm, "package-lock.json" => Marker.Npm,
        "yarn.lock" => Marker.Yarn, "bun.lockb" or "bun.lock" => Marker.Bun,
        "uv.lock" => Marker.Uv, "poetry.lock" => Marker.Poetry, "pyvenv.cfg" => Marker.Env,
        _ => Path.GetExtension(name).ToLowerInvariant() is ".csproj" or ".fsproj" or ".vbproj" or ".vcxproj" ? Marker.Dotnet : 0
    };

    static readonly Dictionary<string,string> Custom = CustomRoots();
    static Dictionary<string,string> CustomRoots()
    {
        var dict = new Dictionary<string,string>(StringComparer.OrdinalIgnoreCase);
        foreach (var key in new[]{"OLLAMA_MODELS","HF_HUB_CACHE","HUGGINGFACE_HUB_CACHE","MODELSCOPE_CACHE",
                     "UV_CACHE_DIR","PIP_CACHE_DIR","NUGET_PACKAGES","NPM_CONFIG_CACHE","YARN_CACHE_FOLDER"})
        {
            var path = Environment.GetEnvironmentVariable(key);
            if (path != null && Path.IsPathFullyQualified(path)) dict[Path.TrimEndingDirectorySeparator(path)] = key;
        }
        return dict;
    }

    internal static bool Protected(string name) => name.ToLowerInvariant() is
        ".ssh" or ".gnupg" or ".aws" or ".azure" or ".git" or "$recycle.bin" or "system volume information" or
        "onedrive" or "dropbox" or "google drive" or "icloud drive" or "icloudrive" or "icloudphotos" or
        "baidusyncdisk" or ".kube" || name.StartsWith("OneDrive - ", StringComparison.OrdinalIgnoreCase);

    internal static Kind Zone(string path, Kind inherited)
    {
        if (inherited != Kind.Other) return inherited;
        if (path.StartsWith(TempRoot,StringComparison.OrdinalIgnoreCase)) return Kind.Other;
        var p = path.ToLowerInvariant();
        if (p.Length >= 3 && p[1] == ':') p = p[2..];
        if (p == @"\windows" || p.StartsWith(@"\windows\")) return Kind.System;
        if (p == @"\program files" || p == @"\program files (x86)" || p.StartsWith(@"\program files\") || p.StartsWith(@"\program files (x86)\")) return Kind.App;
        if (p.Contains(@"\appdata\") || p.EndsWith(@"\appdata") || p == @"\programdata" || p.StartsWith(@"\programdata\")) return Kind.Data;
        return Kind.Other;
    }

    static readonly string TempRoot = Path.GetTempPath();
    internal static Item? DirectoryItem(string path, Node? owner, Marker marks, string? repo, Kind zone)
    {
        var name = Path.GetFileName(path);
        string lower = name.ToLowerInvariant();
        var p = path.ToLowerInvariant();
        Item Make(Kind kind, string label, Treatment action, string why, string? restore = null, bool strong = false) => new()
        {
            Path = path, Kind = kind, Treatment = action, Title = label, Reason = why, Restore = restore,
            Strong = strong, Owner = owner, Repository = repo, Group = kind == Kind.Project ? owner!.Path : label
        };
        if (zone is Kind.System or Kind.App) return null;
        Custom.TryGetValue(path, out var custom);
        var model = custom switch
        {
            "OLLAMA_MODELS" => "Ollama", "HF_HUB_CACHE" or "HUGGINGFACE_HUB_CACHE" => "Hugging Face",
            "MODELSCOPE_CACHE" => "ModelScope",
            _ when p.EndsWith(@"\.ollama\models") => "Ollama",
            _ when p.EndsWith(@"\.lmstudio\models") => "LM Studio",
            _ when p.EndsWith(@"\huggingface\hub") => "Hugging Face",
            _ when p.EndsWith(@"\modelscope\hub") => "ModelScope",
            _ => null
        };
        if (model != null) return Make(Kind.Model, model, Treatment.Managed, "模型仓库可能包含共享权重，建议通过模型管理器逐项管理。");
        var cache = custom switch
        {
            "NUGET_PACKAGES" => "NuGet", "UV_CACHE_DIR" => "uv", "PIP_CACHE_DIR" => "pip",
            "NPM_CONFIG_CACHE" => "npm", "YARN_CACHE_FOLDER" => "Yarn",
            _ when lower == "npm-cache" || p.EndsWith(@"\.npm\_cacache") => "npm",
            _ when p.EndsWith(@"\pnpm\store") || lower == ".pnpm-store" => "pnpm store",
            _ when p.EndsWith(@"\.nuget\packages") => "NuGet",
            _ when p.EndsWith(@"\.gradle\caches") => "Gradle",
            _ when p.EndsWith(@"\.cargo\registry") => "Cargo",
            _ when p.EndsWith(@"\.bun\install\cache") => "Bun",
            _ when p.EndsWith(@"\yarn\cache") => "Yarn",
            _ when p.EndsWith(@"\pip\cache") || p.EndsWith(@"\.cache\pip") => "pip",
            _ when p.EndsWith(@"\uv\cache") || p.EndsWith(@"\.cache\uv") => "uv",
            _ when p.EndsWith(@"\.cache\puppeteer") => "Puppeteer",
            _ when p.EndsWith(@"\microsoft\visualstudio\packages") => "Visual Studio",
            _ => null
        };
        if (cache != null) return Make(Kind.Cache, cache, Treatment.Managed, "由工具管理的下载及构建缓存。未引用的部分由工具判定，未计入可释放量。");
        if (owner == null || zone != Kind.Other) return null;
        Item Project(string why, string? command, bool strong) => Make(Kind.Project, name, Treatment.Rebuild, why, command, strong);
        if (lower == "node_modules" && marks.HasFlag(Marker.Node))
        {
            var command = marks.HasFlag(Marker.Pnpm) ? "pnpm install --frozen-lockfile" :
                marks.HasFlag(Marker.Bun) ? "bun install" : marks.HasFlag(Marker.Yarn) ? "yarn install" :
                marks.HasFlag(Marker.Npm) ? "npm ci" : null;
            return Project(command == null ? "没有发现锁文件，重装版本可能不同" : "可按项目锁文件重新安装依赖", command ?? "npm install", command != null);
        }
        if (lower == "target" && (marks & (Marker.Rust | Marker.Maven)) != 0)
            return Project("编译产物，可由源码重新构建", marks.HasFlag(Marker.Rust) ? "cargo build" : "mvn package", marks.HasFlag(Marker.Rust));
        if (lower is "bin" or "obj" && marks.HasFlag(Marker.Dotnet)) return Project(".NET 构建输出，请确认没有自行保存的文件", "dotnet build", false);
        if (lower is ".next" or ".nuxt" or ".turbo" or ".svelte-kit" or ".parcel-cache" && marks.HasFlag(Marker.Node))
            return Project("前端构建缓存", marks.HasFlag(Marker.Pnpm) ? "pnpm run build" : "npm run build", true);
        if (lower is "__pycache__" or ".pytest_cache" or ".mypy_cache" or ".ruff_cache")
            return Project("Python 缓存，运行相关工具后会自动重建", null, true);
        if (lower == ".gradle" && marks.HasFlag(Marker.Gradle)) return Project("Gradle 项目缓存", @".\gradlew.bat build", true);
        return null;
    }

    internal static Item? FileItem(string path, long bytes, Kind zone, string? repo)
    {
        string name = Path.GetFileName(path);
        var ext = Path.GetExtension(name).ToLowerInvariant();
        bool disk = ext is ".vhdx" or ".vhd" or ".vmdk" or ".vdi" or ".qcow2";
        var model = ext is ".gguf" or ".safetensors" or ".onnx" or ".pt" or ".ckpt";
        if (bytes < (ext is ".msi" or ".msix" or ".iso" ? 20_000_000 : 100_000_000)) return null;
        if (!disk && zone != Kind.Other || zone is Kind.System or Kind.App) return null;
        if (name.ToLowerInvariant() is "pagefile.sys" or "hiberfil.sys" or "swapfile.sys" or "memory.dmp") return null;
        string group = disk ? "虚拟磁盘" : model ? "独立模型权重" : ext switch
        {
            ".msi" or ".msix" or ".iso" or ".exe" => "程序与磁盘映像",
            ".mp4" or ".mov" or ".avi" or ".mkv" or ".webm" => "视频",
            ".zip" or ".7z" or ".tar" or ".gz" or ".rar" => "压缩包", _ => "其他大文件"
        };
        return new() { Path = path, Title = name, Group = group, Kind = model ? Kind.Model : Kind.Large,
            Treatment = disk ? Treatment.Guide : Treatment.Personal, Repository = repo,
            Reason = disk ? "虚拟磁盘可能包含 WSL、Docker 或虚拟机数据，请在所属工具中管理。" : "个人文件。移入回收站不会立即腾出空间。"};
    }
}

internal static class GitGuard
{
    // A missing or unreadable index never promotes an item to a cleanup candidate.
    public static async Task Check(List<Item> items, CancellationToken token)
    {
        var git = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), "Git", "cmd", "git.exe");
        foreach (var group in items.Where(x => x.Repository != null && x.Selectable).GroupBy(x => x.Repository!))
        {
            token.ThrowIfCancellationRequested();
            var paths = group.ToArray();
            var status = new bool[paths.Length];
            bool known = false;
            if (File.Exists(git) && Directory.Exists(Path.Combine(group.Key, ".git")) && File.Exists(Path.Combine(group.Key, ".git", "index")))
            {
                using var p = new Process { StartInfo = new(git) { WorkingDirectory = group.Key, UseShellExecute = false,
                    RedirectStandardOutput = true, RedirectStandardError = true, CreateNoWindow = true, StandardOutputEncoding = System.Text.Encoding.UTF8 }};
                foreach (var key in p.StartInfo.Environment.Keys.Where(k => k.StartsWith("GIT_", StringComparison.OrdinalIgnoreCase)).ToArray())
                    p.StartInfo.Environment.Remove(key);
                p.StartInfo.Environment["GIT_NO_LAZY_FETCH"] = "1";
                p.StartInfo.Environment["GIT_TERMINAL_PROMPT"] = "0";
                foreach (string arg in new[]{"--no-optional-locks","--no-pager","--literal-pathspecs","-c","core.fsmonitor=false","ls-files","--cached","-z","--"})
                    p.StartInfo.ArgumentList.Add(arg);
                string[] names = paths.Select(i => Path.GetRelativePath(group.Key, i.Path).Replace('\\','/')).ToArray();
                foreach (var name in names) p.StartInfo.ArgumentList.Add(name);
                try
                {
                    using var cts = CancellationTokenSource.CreateLinkedTokenSource(token);
                    cts.CancelAfter(TimeSpan.FromSeconds(6));
                    p.Start();
                    var output = p.StandardOutput.ReadToEndAsync(cts.Token);
                    var errors = p.StandardError.ReadToEndAsync(cts.Token);
                    await p.WaitForExitAsync(cts.Token);
                    known = p.ExitCode == 0 && (await errors).Length == 0;
                    foreach (var file in (await output).Split('\0', StringSplitOptions.RemoveEmptyEntries))
                        for (int i = 0; i < names.Length; i++)
                            if (file.Equals(names[i], StringComparison.OrdinalIgnoreCase) || file.StartsWith(names[i] + "/", StringComparison.OrdinalIgnoreCase))
                                status[i] = true;
                    // Generic .NET output names can also hold user files. Every file must be ignored.
                    var generic=Enumerable.Range(0,paths.Length).Where(i=>paths[i].Kind==Kind.Project &&
                        paths[i].Title.ToLowerInvariant() is "bin" or "obj").ToArray();
                    if(known && generic.Length>0)
                    {
                        var argv=p.StartInfo.ArgumentList;
                        while(argv.Count>0 && argv[^1]!="ls-files") argv.RemoveAt(argv.Count-1);
                        foreach(var arg in new[]{"--others","--exclude-standard","-z","--"}) argv.Add(arg);
                        foreach(int i in generic) argv.Add(names[i]);
                        p.Start();
                        output=p.StandardOutput.ReadToEndAsync(cts.Token);
                        errors=p.StandardError.ReadToEndAsync(cts.Token);
                        await p.WaitForExitAsync(cts.Token);
                        known=p.ExitCode==0 && (await errors).Length==0;
                        foreach(var file in (await output).Split('\0',StringSplitOptions.RemoveEmptyEntries))
                            foreach(int i in generic)
                                if(file.StartsWith(names[i]+"/",StringComparison.OrdinalIgnoreCase))
                                    status[i]=true;
                    }
                }
                catch (OperationCanceledException) { if (!p.HasExited) p.Kill(); token.ThrowIfCancellationRequested(); known = false; }
                catch (Exception ex) when (ex is IOException or System.ComponentModel.Win32Exception or InvalidOperationException) { known = false; }
            }
            for (int i = 0; i < paths.Length; i++)
                if (!known || status[i])
                {
                    paths[i].Treatment = Treatment.Guide;
                    paths[i].Warning = known ? "存在 Git 跟踪或未被忽略的文件，已保护" : "无法完整核对 Git，已保护";
                    paths[i].Suggested = false;
                    paths[i].Estimate = 0;
                }
        }
    }
}
