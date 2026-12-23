using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading.Tasks;
using Microsoft.Win32.SafeHandles;

// Metadata probes for the synthetic directory created by Test-Ntfs.ps1.
public static class NtfsProbe
{
    const uint OpenExisting = 3, BackupSemantics = 0x02000000, OpenReparsePoint = 0x00200000;
    const uint ListDirectory = 1, GenericRead = 0x80000000;
    const int FileStandardInfo = 1, FileIdExtdDirectoryInfo = 19, NoMoreFiles = 18;
    const uint SetSparse = 0x900c4, QueryUsnJournal = 0x900f4;

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern SafeFileHandle CreateFileW(string path, uint access, FileShare share, IntPtr security,
        uint creation, uint flags, IntPtr template);

    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool GetFileInformationByHandleEx(SafeFileHandle handle, int kind, [Out] byte[] bytes, int length);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern uint GetCompressedFileSizeW(string file, out uint high);

    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool DeviceIoControl(SafeFileHandle handle, uint code, IntPtr input, int inputSize,
        [Out] byte[] output, int outputSize, out int returned, IntPtr overlapped);

    // FILE_ID_EXTD_DIR_INFO up to its variable-length UTF-16 name.
    [StructLayout(LayoutKind.Sequential)]
    struct Header
    {
        public uint Next, Index;
        public long Created, Accessed, Written, Changed, Length, Allocation;
        public FileAttributes Attributes;
        public uint NameBytes, EaSize, Tag;
        public Guid Id;
    }

    public sealed record Entry(string Name, long Length, long Allocated, Guid FileId,
                               FileAttributes Attributes, uint ReparseTag);

    public static IEnumerable<Entry> Entries(string directory)
    {
        // The fixture is on a local drive. Native calls need the extended path even if File.Open works.
        string path = @"\\?\" + Path.GetFullPath(directory);
        using var handle = CreateFileW(path, ListDirectory, FileShare.ReadWrite | FileShare.Delete,
            IntPtr.Zero, OpenExisting, BackupSemantics | OpenReparsePoint, IntPtr.Zero);
        if (handle.IsInvalid) throw new Win32Exception();
        var buffer = new byte[65536];
        int prefix = Marshal.SizeOf<Header>();
        while (GetFileInformationByHandleEx(handle, FileIdExtdDirectoryInfo, buffer, buffer.Length))
        {
            int offset = 0;
            while (true)
            {
                var h = MemoryMarshal.Read<Header>(buffer.AsSpan(offset));
                string name = Encoding.Unicode.GetString(buffer, offset + prefix, checked((int)h.NameBytes));
                if (name != "." && name != "..")
                    yield return new Entry(name, h.Length, h.Allocation, h.Id, h.Attributes, h.Tag);
                if (h.Next == 0) break;
                offset = checked(offset + (int)h.Next);
            }
        }
        int error = Marshal.GetLastWin32Error();
        if (error != NoMoreFiles) throw new Win32Exception(error);
    }

    public sealed record StandardInfo(long Allocated, long Length, uint LinkCount);

    public static StandardInfo Standard(string file)
    {
        using var handle = File.OpenHandle(file);
        var info = new byte[24]; // FILE_STANDARD_INFO starts with AllocationSize and EndOfFile.
        if (!GetFileInformationByHandleEx(handle, FileStandardInfo, info, info.Length))
            throw new Win32Exception();
        return new StandardInfo(BitConverter.ToInt64(info, 0), BitConverter.ToInt64(info, 8),
            BitConverter.ToUInt32(info, 16));
    }

    public static long SparseStorage(string file)
    {
        uint low = GetCompressedFileSizeW(@"\\?\" + Path.GetFullPath(file), out uint high);
        if (low == uint.MaxValue && Marshal.GetLastWin32Error() != 0) throw new Win32Exception();
        return ((long)high << 32) | low;
    }

    public static void CreateSparseSample(string path)
    {
        using var file = new FileStream(path, FileMode.CreateNew, FileAccess.Write);
        if (!DeviceIoControl(file.SafeFileHandle, SetSparse, IntPtr.Zero, 0, null, 0, out _, IntPtr.Zero))
            throw new Win32Exception();
        file.SetLength(64L << 20);
        file.Position = file.Length - 4096;
        file.Write(System.Security.Cryptography.RandomNumberGenerator.GetBytes(4096));
        file.Flush(true);
    }

    public static bool ObserveCreation(string directory)
    {
        const string name = "change.txt";
        using var watcher = new FileSystemWatcher(directory, name);
        var seen = new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);
        watcher.Created += (_, e) => seen.TrySetResult(e.Name == name);
        watcher.Error += (_, e) => seen.TrySetException(e.GetException());
        watcher.EnableRaisingEvents = true;
        using (File.Open(Path.Combine(directory, name), FileMode.CreateNew)) { }
        return seen.Task.Wait(TimeSpan.FromSeconds(5)) && seen.Task.Result;
    }

    // Check access to the volume and journal metadata only. Never read change records.
    public static string JournalAccess(string drive, bool readAccess)
    {
        using var handle = CreateFileW(@"\\.\" + drive, readAccess ? GenericRead : 0,
            FileShare.ReadWrite, IntPtr.Zero, OpenExisting, 0, IntPtr.Zero);
        if (handle.IsInvalid) return "open-error-" + Marshal.GetLastWin32Error();
        var data = new byte[128];
        if (!DeviceIoControl(handle, QueryUsnJournal, IntPtr.Zero, 0, data, data.Length, out _, IntPtr.Zero))
            return "query-error-" + Marshal.GetLastWin32Error();
        return "metadata-accessible";
    }
}
