using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Text;
using Microsoft.Win32.SafeHandles;

namespace Smd;

internal readonly record struct Entry(string Name, long Length, long Allocated, Guid Id, FileAttributes Attr, long Modified, uint Tag=0)
{
    public bool Folder => Attr.HasFlag(FileAttributes.Directory);
    public bool Link => Attr.HasFlag(FileAttributes.ReparsePoint) && Tag is 0xA0000003 or 0xA000000C;
}

internal static partial class Native
{
    const uint OpenReparse = 0x00200000, BackupSemantics = 0x02000000;
    const FileShare Share = FileShare.ReadWrite | FileShare.Delete;
    const FileAttributes Excluded = FileAttributes.ReparsePoint | FileAttributes.Offline | (FileAttributes)0x440000;
    public static bool Avoid(FileAttributes attrs) => (attrs & Excluded) != 0;

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern SafeFileHandle CreateFileW(string path, uint access, FileShare share, IntPtr sa, uint mode, uint flags, IntPtr template);

    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool GetFileInformationByHandleEx(SafeFileHandle handle, int kind, [Out] byte[] bytes, int length);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern bool GetVolumeInformationW(string path, IntPtr name, uint size, out uint serial,
        out uint maxLength, out uint flags, IntPtr fs, uint fsSize);

    public static string Volume(string root) =>
        GetVolumeInformationW(root, IntPtr.Zero, 0, out var serial, out _, out _, IntPtr.Zero, 0)
            ? serial.ToString("X8") : root;

    // FILE_ID_EXTD_DIR_INFO followed by a variable-length UTF-16 name.
    [StructLayout(LayoutKind.Sequential)]
    struct Header
    {
        public uint Next, Index;
        public long Created, Accessed, Written, Changed, Length, Allocation;
        public FileAttributes Attributes;
        public uint NameBytes, EaSize, Tag;
        public Guid Id;
    }
    static readonly int Prefix = Marshal.SizeOf<Header>();

    public static IEnumerable<Entry> Entries(string path, byte[] buffer)
    {
        using var handle = CreateFileW(@"\\?\" + path, 1, Share, IntPtr.Zero, 3, BackupSemantics | OpenReparse, IntPtr.Zero);
        if (handle.IsInvalid) throw new Win32Exception();
        bool first = true;
        while (GetFileInformationByHandleEx(handle, 19, buffer, buffer.Length))
        {
            first = false;
            int offset = 0;
            while (true)
            {
                var h = MemoryMarshal.Read<Header>(buffer.AsSpan(offset));
                if (h.NameBytes > buffer.Length - offset - Prefix || h.NameBytes % 2 != 0)
                    throw new InvalidDataException("无法读取目录项");
                string name = Encoding.Unicode.GetString(buffer, offset + Prefix, (int)h.NameBytes);
                if (name is not ("." or ".."))
                    yield return new(name, h.Length, h.Allocation, h.Id, h.Attributes, h.Written,h.Tag);
                if (h.Next == 0) break;
                offset = checked(offset + (int)h.Next);
            }
        }
        int error = Marshal.GetLastWin32Error();
        if (error == 18) yield break;
        if (!first || error is not (1 or 50 or 87 or 124)) throw new Win32Exception(error);

        // Some removable file systems lack extended IDs. Keep logical size even when allocation is unknown.
        foreach (var f in new DirectoryInfo(path).EnumerateFileSystemInfos())
        {
            long length = f is FileInfo file && !Avoid(f.Attributes) ? file.Length : 0;
            yield return new(f.Name, length, -1, Guid.Empty, f.Attributes, f.LastWriteTimeUtc.ToFileTimeUtc());
        }
    }

    public static (long Bytes, int Links, Guid Id)? Inspect(string path, byte[] data)
    {
        using var h = CreateFileW(@"\\?\" + path, 0x80, Share, IntPtr.Zero, 3, OpenReparse, IntPtr.Zero);
        if (h.IsInvalid || !GetFileInformationByHandleEx(h, 1, data, 24)) return null;
        var size = BitConverter.ToInt64(data, 0);
        int links = BitConverter.ToInt32(data, 16);
        var id = GetFileInformationByHandleEx(h, 18, data, 24) ? new Guid(data.AsSpan(8,16)) : Guid.Empty;
        return size >= 0 && links > 0 ? (size, links, id) : null;
    }
}
