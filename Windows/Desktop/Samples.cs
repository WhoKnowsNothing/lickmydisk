namespace Smd.Desktop;

internal static class Samples
{
    public static (Report,List<Point>) Create()
    {
        var tree=new Node(@"D:\");
        const long gb=1_000_000_000;
        var r=new Report { Tree=tree,Root=tree.Name,Volume="Demo",Total=995*gb, Free=61_400_000_000,
            Format="NTFS",Demo=true };
        void Add(string path,Kind kind,double amount,Treatment action=Treatment.Guide,string? restore=null,int? days=null,string? label=null)
        {
            long bytes=(long)(amount*gb);
            var n=tree;
            var parts=path.Split('\\');
            foreach (string part in parts)
            {
                n=n.Children.FirstOrDefault(c=>c.Name==part)??n.Add(part);
                n.Bytes+=bytes;n.Logical+=bytes;n.Referenced+=bytes;
            }
            n.Kind=kind;
            tree.Bytes+=bytes;tree.Logical+=bytes;
            r.Categories[kind]=r.Categories.GetValueOrDefault(kind)+bytes;
            if(kind is Kind.App or Kind.System or Kind.Other or Kind.Data) return;
            var group=kind==Kind.Project ? n.Parent!.Path : kind.Label();
            string reason=kind switch
            {
                Kind.Project => n.Name switch { "node_modules"=>"依赖可按锁文件重新安装", "target"=>"Rust 编译产物，可重新编译", ".venv"=>"Python 虚拟环境，可重新创建", _=>"前端构建缓存" },
                Kind.Cache=>"工具管理的共享缓存，实际释放量由工具决定。",
                Kind.Large=>"个人文件。移入回收站不会立即腾出空间。",
                Kind.Model=>"模型仓库可能包含共享权重，请通过模型管理器管理。",
                _=>"编号图片序列，保留原始素材。"
            };
            n.Item=new() { Path=n.Path,Kind=kind,Group=group,Title=label??n.Name,Reason=reason,Restore=restore,
                IdleDays=days,Warning=days is <7?"最近 7 天还有改动，未预选":null, Treatment=action,Bytes=bytes,Logical=bytes,
                Estimate=action==Treatment.Rebuild?bytes:action==Treatment.Managed?null:0,Suggested=days>=30 };
            r.Items.Add(n.Item);
        }
        Add(@"workspace\pixel-forge\target",Kind.Project,18.4,Treatment.Rebuild,"cargo build",74);
        Add(@"workspace\pixel-forge\node_modules",Kind.Project,1.3,Treatment.Rebuild,"pnpm install --frozen-lockfile",74);
        Add(@"workspace\pixel-forge\.next",Kind.Project,.62,Treatment.Rebuild,"pnpm run build",74);
        Add(@"workspace\comfy-workflows\.venv",Kind.Project,4.6,Treatment.Rebuild,"uv sync",9);
        Add(@"workspace\storyboard-ai\node_modules",Kind.Project,2.9,Treatment.Rebuild,"pnpm install --frozen-lockfile",2);
        Add(@"workspace\storyboard-ai\.next",Kind.Project,.5,Treatment.Rebuild,"pnpm run build",2);
        Add(@"workspace\voice-clone-lab\.venv",Kind.Project,8.58,Treatment.Rebuild,"uv sync",46);
        Add(@"workspace\promo-video\frames",Kind.Media,21.6);
        Add(@"workspace\intro\render",Kind.Media,11.3);
        Add(@"Development\uv\cache",Kind.Cache,31.5,Treatment.Managed,label:"uv");
        Add(@"Development\pnpm\store",Kind.Cache,28.1,Treatment.Managed,label:"pnpm store");
        Add(@"Development\.nuget\packages",Kind.Cache,24.1,Treatment.Managed,label:"NuGet");
        Add(@"Models\Ollama",Kind.Model,30.7,Treatment.Managed);
        Add(@"Models\Hugging Face",Kind.Model,27.1,Treatment.Managed);
        Add(@"Models\LM Studio",Kind.Model,15.6,Treatment.Managed);
        Add(@"Downloads\archive-2026.7z",Kind.Large,39.1,Treatment.Personal);
        Add(@"Downloads\scene-01.mov",Kind.Large,24.6,Treatment.Personal);
        Add(@"Downloads\Studio.iso",Kind.Large,15.3,Treatment.Personal);
        Add(@"Program Files\Visual Studio",Kind.App,54.2);
        Add(@"Program Files\Blender",Kind.App,7.8);
        Add(@"Program Files\Unity",Kind.App,26.8);
        Add(@"AppData\Local\Video Studio",Kind.Data,73);
        Add(@"AppData\Local\Browser",Kind.Data,27);
        Add(@"Windows\System32",Kind.System,32.5);
        Add(@"Windows\WinSxS",Kind.System,19.2);
        Add(@"Pictures\Films",Kind.Other,122);
        Add(@"Pictures\Travel",Kind.Other,98);
        Add(@"Documents\Assets",Kind.Other,128);
        var history=Enumerable.Range(0,12).Select(i=>
        {
            var amounts=r.Categories.ToDictionary(x=>x.Key,x=>(long)(x.Value*(1-(11-i)*.013)));
            return new Point(r.At.AddDays(i-11),r.Free+r.AllocatedBytes-amounts.Values.Sum(),r.Total,amounts);
        }).ToList();
        return (r,history);
    }
}
