using System.Runtime.InteropServices;

namespace Smd;

[ComVisible(true), Guid("04B0F1A7-9490-44BC-96E1-4296A31252E2"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IRecycleSink
{
    [PreserveSig] int StartOperations();
    [PreserveSig] int FinishOperations(int result);
    [PreserveSig] int PreRenameItem(uint flags,IntPtr item,IntPtr name);
    [PreserveSig] int PostRenameItem(uint flags,IntPtr item,IntPtr name,int result,IntPtr created);
    [PreserveSig] int PreMoveItem(uint flags,IntPtr item,IntPtr dest,IntPtr name);
    [PreserveSig] int PostMoveItem(uint flags,IntPtr item,IntPtr dest,IntPtr name,int result,IntPtr created);
    [PreserveSig] int PreCopyItem(uint flags,IntPtr item,IntPtr dest,IntPtr name);
    [PreserveSig] int PostCopyItem(uint flags,IntPtr item,IntPtr dest,IntPtr name,int result,IntPtr created);
    [PreserveSig] int PreDeleteItem(uint flags,IntPtr item);
    [PreserveSig] int PostDeleteItem(uint flags,IntPtr item,int result,IntPtr created);
    [PreserveSig] int PreNewItem(uint flags,IntPtr dest,IntPtr name);
    [PreserveSig] int PostNewItem(uint flags,IntPtr dest,IntPtr name,IntPtr template,uint attrs,int result,IntPtr created);
    [PreserveSig] int UpdateProgress(uint total,uint done);
    [PreserveSig] int ResetTimer();
    [PreserveSig] int PauseTimer();
    [PreserveSig] int ResumeTimer();
}

[ComVisible(true),ClassInterface(ClassInterfaceType.None)]
public sealed class RecycleSink(Item expected): IRecycleSink
{
    const int Refuse=unchecked((int)0x80004004);
    const uint RecycleFlag=0x80;
    internal bool Allowed,Completed;
    internal string? Reason;
    public int PreDeleteItem(uint flags,IntPtr item)
    {
        if(Allowed || (flags & RecycleFlag)==0)
        {
            Reason="系统不能回收此文件，已取消";
            return Refuse;
        }
        try
        {
            using var check=Native.Pin(expected.Path,false,expected.Identity,exclusive:true,modified:expected.LastWrite,length:expected.Logical);
            Allowed=true;
            return 0;
        }
        catch(Exception e) { Reason=e.Message;return Refuse; }
    }
    public int PostDeleteItem(uint flags,IntPtr item,int result,IntPtr created)
    {
        Completed=Allowed && result>=0 && created!=0;
        if (!Completed) Reason=$"回收站回执异常 0x{result:X8}，标志 0x{flags:X}，目标 {created!=0}";
        return 0;
    }
    public int StartOperations()=>0;
    public int FinishOperations(int result)=>0;
    public int PreRenameItem(uint flags,IntPtr item,IntPtr name)=>Refuse;
    public int PostRenameItem(uint flags,IntPtr item,IntPtr name,int result,IntPtr created)=>0;
    public int PreMoveItem(uint flags,IntPtr item,IntPtr dest,IntPtr name)=>Refuse;
    public int PostMoveItem(uint flags,IntPtr item,IntPtr dest,IntPtr name,int result,IntPtr created)=>0;
    public int PreCopyItem(uint flags,IntPtr item,IntPtr dest,IntPtr name)=>Refuse;
    public int PostCopyItem(uint flags,IntPtr item,IntPtr dest,IntPtr name,int result,IntPtr created)=>0;
    public int PreNewItem(uint flags,IntPtr dest,IntPtr name)=>Refuse;
    public int PostNewItem(uint flags,IntPtr dest,IntPtr name,IntPtr template,uint attrs,int result,IntPtr created)=>0;
    public int UpdateProgress(uint total,uint done)=>0;
    public int ResetTimer()=>0;
    public int PauseTimer()=>0;
    public int ResumeTimer()=>0;
}

internal static class Recycle
{
    [ComImport,Guid("947AAB5F-0A5C-4C13-B4D6-4BF7836FC9F8"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IFileOperation
    {
        void Advise(); void Unadvise(); void SetOperationFlags(uint flags);
        void SetProgressMessage(); void SetProgressDialog(); void SetProperties(); void SetOwnerWindow();
        void ApplyPropertiesToItem(); void ApplyPropertiesToItems(); void RenameItem(); void RenameItems();
        void MoveItem(); void MoveItems(); void CopyItem(); void CopyItems();
        void DeleteItem(IntPtr item,[MarshalAs(UnmanagedType.Interface)] IRecycleSink sink);
        void DeleteItems(); void NewItem();
        [PreserveSig] int PerformOperations();
        [return:MarshalAs(UnmanagedType.Bool)] bool GetAnyOperationsAborted();
    }

    [DllImport("shell32.dll", CharSet=CharSet.Unicode, PreserveSig=false)]
    static extern void SHCreateItemFromParsingName(string name,IntPtr ctx,ref Guid iid,out IntPtr item);
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)]
    static extern bool CreateHardLinkW(string name,string target,IntPtr unused);

    internal static Task Send(Item item)
    {
        var done=new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        var thread=new Thread(()=>
        {
            IntPtr file=0;
            IFileOperation? op=null;
            try
            {
                var shellItem=new Guid("43826D1E-E718-42EE-BC55-A1E261C37BFE");
                var operation=Type.GetTypeFromCLSID(new Guid("3AD05575-8857-4850-9277-11B85BDB8E09"),true)!;
                SHCreateItemFromParsingName(item.Path,0,ref shellItem,out file);
                op=(IFileOperation)Activator.CreateInstance(operation)!;
                var sink=new RecycleSink(item);
                // RECYCLEONDELETE, EARLYFAILURE, NOERRORUI, SILENT, NOCONFIRMATION.
                op.SetOperationFlags(0x80000 | 0x100000 | 0x400 | 4 | 0x10);
                op.DeleteItem(file,sink);
                var guard=Path.Join(Path.GetDirectoryName(item.Path),$".smd-recover-{Guid.NewGuid():N}");
                var info=new byte[24];
                var original=Native.Inspect(item.Path,info);
                if(original==null || original.Value.Id!=item.Identity || !CreateHardLinkW(guard,item.Path,0))
                    throw new IOException("无法为个人文件创建临时保护链接，未执行");
                bool confirmed=false;
                try
                {
                    int hr=op.PerformOperations();
                    var after=Native.Inspect(guard,info);
                    confirmed=hr>=0 && !op.GetAnyOperationsAborted() && sink.Completed && !File.Exists(item.Path)
                        && after?.Id==item.Identity && after.Value.Links>original.Value.Links;
                    if(!confirmed) throw new IOException(sink.Reason??$"回收站未确认接收文件 (0x{hr:X8})");
                }
                finally
                {
                    if(confirmed || Native.Inspect(item.Path,info)?.Id==item.Identity)
                    {
                        using var pin=Native.Pin(guard,false,item.Identity,delete:true);
                        Native.RemoveByHandle(pin);
                    }
                    else
                    {
                        try { File.Move(guard,item.Path,false); }
                        catch { throw new IOException("请从保护链接恢复文件  "+guard); }
                    }
                }
                done.SetResult();
            }
            catch(Exception ex) { done.SetException(ex); }
            finally
            {
                if(file!=0) Marshal.Release(file);
                if(op!=null) Marshal.FinalReleaseComObject(op);
            }
        });
        thread.SetApartmentState(ApartmentState.STA);
        thread.Start();
        return done.Task;
    }
}
