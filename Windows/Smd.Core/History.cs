using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;
using System.Security.Cryptography;

namespace Smd;

// Only category totals and a scope digest are persisted. No indexed filenames go into history.
public static partial class History
{
    const string Lib = "winsqlite3.dll";
    [DllImport(Lib, CallingConvention=CallingConvention.Cdecl)] static extern int sqlite3_open([MarshalAs(UnmanagedType.LPUTF8Str)] string path, out IntPtr db);
    [DllImport(Lib, CallingConvention=CallingConvention.Cdecl)] static extern int sqlite3_close(IntPtr db);
    [DllImport(Lib, CallingConvention=CallingConvention.Cdecl)] static extern int sqlite3_busy_timeout(IntPtr db, int ms);
    [DllImport(Lib, CallingConvention=CallingConvention.Cdecl)] static extern int sqlite3_exec(IntPtr db, [MarshalAs(UnmanagedType.LPUTF8Str)] string sql, IntPtr fn, IntPtr arg, IntPtr error);
    [DllImport(Lib, CallingConvention=CallingConvention.Cdecl)] static extern int sqlite3_prepare_v2(IntPtr db, [MarshalAs(UnmanagedType.LPUTF8Str)] string sql, int count, out IntPtr stmt, IntPtr tail);
    [DllImport(Lib, CallingConvention=CallingConvention.Cdecl)] static extern int sqlite3_step(IntPtr stmt);
    [DllImport(Lib, CallingConvention=CallingConvention.Cdecl)] static extern IntPtr sqlite3_column_text(IntPtr stmt,int i);
    [DllImport(Lib, CallingConvention=CallingConvention.Cdecl)] static extern int sqlite3_finalize(IntPtr stmt);
    [DllImport(Lib, CallingConvention=CallingConvention.Cdecl)] static extern int sqlite3_bind_text(IntPtr stmt, int idx, [MarshalAs(UnmanagedType.LPUTF8Str)] string value, int len, IntPtr destructor);

    public static string Home => Environment.GetEnvironmentVariable("SMD_HOME") is { Length: >0 } home ? home :
        Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "SuckMyDisk");

    public static List<Point> Save(Report report)
    {
        if (report.Demo) throw new InvalidOperationException();
        Directory.CreateDirectory(Home);
        string scope = Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(report.Volume+"|"+report.Root[2..])));
        int rc = sqlite3_open(Path.Combine(Home,"history.db"),out var db);
        try
        {
            static void Check(int code)
            {
                if (code != 0) throw new IOException("无法存取时间线，SQLite " + code);
            }
            Check(rc);
            Check(sqlite3_busy_timeout(db, 2000));
            void Execute(string sql) => Check(sqlite3_exec(db,sql,0,0,0));
            Execute("CREATE TABLE IF NOT EXISTS snapshots (id INTEGER PRIMARY KEY, scope TEXT, data TEXT); CREATE INDEX IF NOT EXISTS by_scope ON snapshots(scope,id); BEGIN IMMEDIATE");
            Check(sqlite3_prepare_v2(db,"INSERT INTO snapshots(scope,data) VALUES(?,?)",-1,out var insert,0));
            try
            {
                Check(sqlite3_bind_text(insert,1,scope,-1,-1));
                Check(sqlite3_bind_text(insert,2,JsonSerializer.Serialize(report.HistoryPoint()),-1,-1));
                int result = sqlite3_step(insert);
                if (result != 101) Check(result);
            }
            finally { sqlite3_finalize(insert); }
            Execute($"DELETE FROM snapshots WHERE scope='{scope}' AND id NOT IN (SELECT id FROM snapshots WHERE scope='{scope}' ORDER BY id DESC LIMIT 60)");
            Check(sqlite3_prepare_v2(db,$"SELECT data FROM snapshots WHERE scope='{scope}' ORDER BY id",-1,out var query,0));
            var points = new List<Point>();
            try
            {
                while ((rc=sqlite3_step(query)) == 100)
                {
                    var value = Marshal.PtrToStringUTF8(sqlite3_column_text(query,0));
                    if (JsonSerializer.Deserialize<Point>(value!) is { Categories: not null } point) points.Add(point);
                }
                if (rc != 101) Check(rc);
            }
            finally { sqlite3_finalize(query); }
            Execute("COMMIT");
            return points;
        }
        finally { sqlite3_close(db); }
    }
}
