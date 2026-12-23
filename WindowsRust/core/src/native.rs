use crate::Cancel;
use anyhow::{Context, Result, bail, ensure};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    mem::{offset_of, size_of},
    os::windows::{
        fs::MetadataExt,
        io::{AsRawHandle, FromRawHandle},
    },
    path::Path,
};
use windows::{
    Win32::{Foundation::HANDLE, Storage::FileSystem::*},
    core::HSTRING,
};

pub(crate) type Id = [u8; 16];
pub(crate) fn join(parent: &str, name: &str) -> String {
    format!("{}\\{name}", parent.trim_end_matches('\\'))
}
pub(crate) fn extended(path: &str) -> String {
    format!(r"\\?\{path}")
}
pub fn absolute(path: &str) -> Result<String> {
    ensure!(!path.trim().is_empty(), "请选择扫描目录");
    let path = std::path::absolute(path)?;
    let s = path.to_str().context("无法识别的路径编码")?;
    ensure!(
        s.len() >= 3
            && s.as_bytes()[0].is_ascii_alphabetic()
            && &s.as_bytes()[1..3] == b":\\"
            && !s[3..].contains(':'),
        "仅支持本地盘符路径"
    );
    let trimmed = s.trim_end_matches('\\');
    Ok(if trimmed.len() == 2 {
        s[..3].into()
    } else {
        trimmed.into()
    })
}
pub(crate) fn under(path: &str, base: &str) -> bool {
    Path::new(&path.to_lowercase()).starts_with(base.to_lowercase())
}

#[derive(Debug, Clone, Default)]
pub struct Drive {
    pub root: String,
    pub label: String,
    pub format: String,
    pub serial: String,
    pub total: u64,
    pub free: u64,
    pub fixed: bool,
}
impl Drive {
    pub(crate) fn get(path: &str) -> Result<Self> {
        let root = path.get(..3).context("无效盘符")?.to_owned();
        let wide = HSTRING::from(&root);
        let (mut name, mut format) = ([0; 261], [0; 261]);
        let (mut sn, mut total, mut free) = (0, 0, 0);
        let kind = unsafe { GetDriveTypeW(&wide) };
        ensure!(matches!(kind, 2 | 3), "仅支持本地固定磁盘和移动设备");
        unsafe {
            GetVolumeInformationW(
                &wide,
                Some(&mut name),
                Some(&mut sn),
                None,
                None,
                Some(&mut format),
            )?;
            GetDiskFreeSpaceExW(&wide, Some(&mut free), Some(&mut total), None)?;
        }
        let decode = |buf: &[u16]| {
            String::from_utf16_lossy(buf.split(|&v| v == 0).next().unwrap_or_default())
        };
        Ok(Self {
            label: decode(&name),
            format: decode(&format),
            serial: format!("{sn:08X}"),
            root,
            total,
            free,
            fixed: kind == 3,
        })
    }
}
pub fn drives() -> Vec<Drive> {
    let mask = unsafe { GetLogicalDrives() };
    (0..26)
        .filter(|n| mask & (1 << n) != 0)
        .filter_map(|n| Drive::get(&format!("{}:\\", (b'A' + n) as char)).ok())
        .collect()
}

pub(crate) fn avoid(attr: u32) -> bool {
    attr & (FILE_ATTRIBUTE_REPARSE_POINT.0 | FILE_ATTRIBUTE_OFFLINE.0 | 0x440000) != 0
}
#[derive(Debug, Clone, Default)]
pub(crate) struct Entry {
    pub name: String,
    pub len: u64,
    pub allocation: i64,
    pub id: Id,
    pub attr: u32,
    pub modified: i64,
    pub tag: u32,
    pub links: Option<u32>,
}
impl Entry {
    pub fn folder(&self) -> bool {
        self.attr & FILE_ATTRIBUTE_DIRECTORY.0 != 0
    }
    pub fn link(&self) -> bool {
        self.attr & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0
            && matches!(self.tag, 0xA0000003 | 0xA000000C)
    }
    pub fn avoided(&self) -> bool {
        avoid(self.attr)
    }
    // The parent index can retain an old NTFS directory timestamp until the
    // directory is opened. Use handle metadata for both sides of a manifest.
    pub fn refresh_dir(&mut self, path: &str) -> Result<()> {
        let f = open(
            path,
            FILE_READ_ATTRIBUTES.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
        )?;
        ensure!(identity(&f)? == self.id, "目录身份已变化");
        let b = basic(&f)?;
        ensure!(
            !avoid(b.FileAttributes) && b.FileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0,
            "目录类型已变化"
        );
        self.attr = b.FileAttributes;
        self.modified = b.LastWriteTime;
        Ok(())
    }
    pub fn verify_size(&mut self, parent: &str, estimate: bool) {
        if self.folder() || self.avoided() {
            return;
        }
        if ((estimate && self.allocation != 0)
            || self.allocation < 0
            || self.attr & (FILE_ATTRIBUTE_COMPRESSED.0 | FILE_ATTRIBUTE_SPARSE_FILE.0) != 0)
            && let Ok((id, size, links)) = inspect(&join(parent, &self.name))
            && (self.id == [0; 16] || id == self.id)
        {
            self.id = id;
            self.allocation = size;
            self.links = Some(links);
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Manifest {
    count: u64,
    sum: [u64; 4],
}
impl Manifest {
    // Directory enumeration order is unspecified. Include the parent to detect moves within a tree.
    pub fn add(&mut self, parent: &str, e: &Entry) {
        let mut h = Sha256::new();
        h.update(e.id);
        h.update(e.modified.to_le_bytes());
        h.update(e.len.to_le_bytes());
        h.update(e.attr.to_le_bytes());
        h.update(e.tag.to_le_bytes());
        h.update(parent.as_bytes());
        h.update([0]);
        h.update(e.name.as_bytes());
        for (v, part) in self.sum.iter_mut().zip(h.finalize().chunks_exact(8)) {
            *v = v.wrapping_add(u64::from_le_bytes(part.try_into().unwrap()));
        }
        self.count += 1;
    }
}

fn open(path: &str, access: u32, share: FILE_SHARE_MODE) -> Result<File> {
    let name = HSTRING::from(extended(path));
    let h = unsafe {
        CreateFileW(
            &name,
            access,
            share,
            None,
            OPEN_EXISTING,
            FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS,
            None,
        )
    }
    .map_err(|e| match e.code().0 as u32 {
        0x80070020 | 0x80070021 => anyhow::anyhow!("文件正被占用，请关闭相关程序后重试"),
        _ => e.into(),
    })?;
    // CreateFileW has transferred ownership of a valid handle.
    Ok(unsafe { File::from_raw_handle(h.0) })
}
fn handle(f: &File) -> HANDLE {
    HANDLE(f.as_raw_handle())
}
fn basic(f: &File) -> Result<FILE_BASIC_INFO> {
    let mut b = FILE_BASIC_INFO::default();
    unsafe {
        GetFileInformationByHandleEx(
            handle(f),
            FileBasicInfo,
            (&raw mut b).cast(),
            size_of_val(&b) as u32,
        )?
    };
    Ok(b)
}
fn standard(f: &File) -> Result<FILE_STANDARD_INFO> {
    let mut s = FILE_STANDARD_INFO::default();
    unsafe {
        GetFileInformationByHandleEx(
            handle(f),
            FileStandardInfo,
            (&raw mut s).cast(),
            size_of_val(&s) as u32,
        )?
    };
    Ok(s)
}
pub(crate) fn identity(f: &File) -> Result<Id> {
    let mut id = FILE_ID_INFO::default();
    unsafe {
        GetFileInformationByHandleEx(
            handle(f),
            FileIdInfo,
            (&raw mut id).cast(),
            size_of_val(&id) as u32,
        )?
    };
    ensure!(id.FileId.Identifier != [0; 16], "无法取得文件身份");
    Ok(id.FileId.Identifier)
}
pub(crate) fn inspect(path: &str) -> Result<(Id, i64, u32)> {
    let f = open(
        path,
        FILE_READ_ATTRIBUTES.0,
        FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
    )?;
    let s = standard(&f)?;
    ensure!(
        s.NumberOfLinks > 0 && s.AllocationSize >= 0,
        "无法取得分配量"
    );
    Ok((identity(&f)?, s.AllocationSize, s.NumberOfLinks))
}

pub(crate) fn pin(
    path: &str,
    folder: bool,
    expected: Option<&Entry>,
    delete: bool,
    exclusive: bool,
) -> Result<File> {
    let share = if exclusive {
        FILE_SHARE_MODE(0)
    } else {
        FILE_SHARE_READ | FILE_SHARE_WRITE
    };
    let f = open(
        path,
        FILE_READ_ATTRIBUTES.0 | if delete { DELETE.0 } else { 0 },
        share,
    )?;
    let info = basic(&f)?;
    let link = expected.is_some_and(Entry::link);
    ensure!(
        (info.FileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0) == folder
            && if link {
                info.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0
            } else {
                !avoid(info.FileAttributes)
            },
        "文件类型已改变或包含重解析点"
    );
    if let Some(e) = expected {
        ensure!(identity(&f)? == e.id, "文件身份已改变，请重新扫描");
        ensure!(
            info.LastWriteTime == e.modified,
            "修改时间已变化，请重新扫描"
        );
        if !folder && !link {
            ensure!(standard(&f)?.EndOfFile == e.len as i64, "文件长度已变化");
        }
        if link {
            let mut tag = FILE_ATTRIBUTE_TAG_INFO::default();
            unsafe {
                GetFileInformationByHandleEx(
                    handle(&f),
                    FileAttributeTagInfo,
                    (&raw mut tag).cast(),
                    size_of_val(&tag) as u32,
                )?
            };
            ensure!(tag.ReparseTag == e.tag, "链接类型已改变");
        }
    }
    if !link {
        let actual = extended(path);
        let mut buf = vec![0; actual.len() + 256];
        let n = unsafe {
            GetFinalPathNameByHandleW(handle(&f), &mut buf, GETFINALPATHNAMEBYHANDLE_FLAGS(0))
        } as usize;
        ensure!(
            n > 0 && n < buf.len() && String::from_utf16(&buf[..n])?.eq_ignore_ascii_case(&actual),
            "实际位置与扫描路径不一致"
        );
    }
    Ok(f)
}
pub(crate) fn dispose(f: File) -> Result<()> {
    let info = FILE_DISPOSITION_INFO { DeleteFile: true };
    unsafe {
        SetFileInformationByHandle(
            handle(&f),
            FileDispositionInfo,
            (&raw const info).cast(),
            size_of_val(&info) as u32,
        )?
    };
    Ok(())
}

const BUFFER: usize = 65536;
pub(crate) struct Reader(Vec<u64>);
impl Default for Reader {
    fn default() -> Self {
        Self(vec![0; BUFFER / 8 + 1])
    }
}
impl Reader {
    pub fn list(&mut self, path: &str, cancel: &Cancel) -> Result<Vec<Entry>> {
        let dir = open(
            path,
            FILE_LIST_DIRECTORY.0 | FILE_READ_ATTRIBUTES.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
        )?;
        ensure!(!avoid(basic(&dir)?.FileAttributes), "跳过链接或云文件");
        let mut result = Vec::new();
        loop {
            cancel.check()?;
            let start = self.0.as_mut_ptr().cast::<u8>();
            let read = unsafe {
                GetFileInformationByHandleEx(
                    handle(&dir),
                    FileIdExtdDirectoryInfo,
                    start.cast(),
                    BUFFER as u32,
                )
            };
            if let Err(error) = read {
                match error.code().0 as u32 {
                    0x80070012 => return Ok(result),
                    0x80070001 | 0x80070032 | 0x80070057 | 0x8007007C if result.is_empty() => {
                        return Self::fallback(path, cancel);
                    }
                    _ => return Err(error.into()),
                }
            }
            let mut offset = 0;
            loop {
                const PREFIX: usize = offset_of!(FILE_ID_EXTD_DIR_INFO, FileName);
                // The SDK struct includes one UTF-16 unit and tail padding. The buffer
                // reserves an extra word for the final unaligned header read.
                ensure!(
                    offset + size_of::<FILE_ID_EXTD_DIR_INFO>() <= BUFFER + 8 && offset % 2 == 0,
                    "无效目录项"
                );
                let h = unsafe {
                    start
                        .add(offset)
                        .cast::<FILE_ID_EXTD_DIR_INFO>()
                        .read_unaligned()
                };
                let len = h.FileNameLength as usize;
                ensure!(
                    len > 0 && len.is_multiple_of(2) && offset + PREFIX + len <= BUFFER,
                    "无效文件名长度"
                );
                let units = unsafe {
                    std::slice::from_raw_parts(start.add(offset + PREFIX).cast::<u16>(), len / 2)
                };
                let name = String::from_utf16(units)?;
                if name != "." && name != ".." {
                    ensure!(!name.contains(['\\', '/', '\0', ':']), "无效目录项名称");
                    result.push(Entry {
                        name,
                        len: h.EndOfFile.max(0) as u64,
                        allocation: h.AllocationSize,
                        id: h.FileId.Identifier,
                        attr: h.FileAttributes,
                        modified: h.LastWriteTime,
                        tag: h.ReparsePointTag,
                        links: None,
                    });
                }
                if h.NextEntryOffset == 0 {
                    break;
                }
                if (h.NextEntryOffset as usize) < PREFIX + len {
                    bail!("无效目录项偏移")
                }
                offset += h.NextEntryOffset as usize;
            }
        }
    }
    fn fallback(path: &str, cancel: &Cancel) -> Result<Vec<Entry>> {
        let mut entries = vec![];
        for e in fs::read_dir(extended(path))? {
            cancel.check()?;
            let e = e?;
            let m = e.metadata()?;
            entries.push(Entry {
                name: e
                    .file_name()
                    .into_string()
                    .map_err(|_| anyhow::anyhow!("文件名编码无效"))?,
                len: m.file_size(),
                attr: m.file_attributes(),
                modified: m.last_write_time() as i64,
                allocation: -1,
                ..Default::default()
            });
        }
        Ok(entries)
    }
}
