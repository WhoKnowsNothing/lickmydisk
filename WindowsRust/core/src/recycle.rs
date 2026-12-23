use crate::native::*;
use anyhow::{Context, Result, bail, ensure};
use std::{
    fs,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
    },
};
use windows::{
    Win32::{Foundation::E_ABORT, System::Com::*, UI::Shell::*},
    core::{HRESULT, HSTRING, PCWSTR, Ref, Result as ComResult, implement},
};

const READY: u8 = 0;
const ALLOWED: u8 = 1;
const RECEIVED: u8 = 2;
const REFUSED: u8 = 3;

#[implement(IFileOperationProgressSink)]
struct Sink {
    path: String,
    entry: Entry,
    receipt: Arc<AtomicU8>,
}
impl Sink {
    fn allow(&self, flags: u32) -> bool {
        flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 != 0
            && pin(&self.path, false, Some(&self.entry), false, true).is_ok()
            && self
                .receipt
                .compare_exchange(READY, ALLOWED, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
    }
}
type Shell<'a> = Ref<'a, IShellItem>;
#[allow(non_snake_case)]
impl IFileOperationProgressSink_Impl for Sink_Impl {
    fn PreDeleteItem(&self, flags: u32, item: Shell<'_>) -> ComResult<()> {
        let matches = item.as_ref().is_some_and(|file| unsafe {
            let Ok(p) = file.GetDisplayName(SIGDN_FILESYSPATH) else {
                return false;
            };
            let name = p.to_string();
            CoTaskMemFree(Some(p.0.cast()));
            name.is_ok_and(|s| s.eq_ignore_ascii_case(&self.path))
        });
        if matches && self.allow(flags) {
            Ok(())
        } else {
            self.receipt.store(REFUSED, Ordering::SeqCst);
            Err(E_ABORT.into())
        }
    }
    fn PostDeleteItem(
        &self,
        _: u32,
        _: Shell<'_>,
        result: HRESULT,
        created: Shell<'_>,
    ) -> ComResult<()> {
        if result.is_ok() && created.as_ref().is_some() {
            let _ = self.receipt.compare_exchange(
                ALLOWED,
                RECEIVED,
                Ordering::SeqCst,
                Ordering::SeqCst,
            );
        }
        Ok(())
    }
    fn StartOperations(&self) -> ComResult<()> {
        Ok(())
    }
    fn FinishOperations(&self, _: HRESULT) -> ComResult<()> {
        Ok(())
    }
    fn PreRenameItem(&self, _: u32, _: Shell<'_>, _: &PCWSTR) -> ComResult<()> {
        Err(E_ABORT.into())
    }
    fn PostRenameItem(
        &self,
        _: u32,
        _: Shell<'_>,
        _: &PCWSTR,
        _: HRESULT,
        _: Shell<'_>,
    ) -> ComResult<()> {
        Ok(())
    }
    fn PreMoveItem(&self, _: u32, _: Shell<'_>, _: Shell<'_>, _: &PCWSTR) -> ComResult<()> {
        Err(E_ABORT.into())
    }
    fn PostMoveItem(
        &self,
        _: u32,
        _: Shell<'_>,
        _: Shell<'_>,
        _: &PCWSTR,
        _: HRESULT,
        _: Shell<'_>,
    ) -> ComResult<()> {
        Ok(())
    }
    fn PreCopyItem(&self, _: u32, _: Shell<'_>, _: Shell<'_>, _: &PCWSTR) -> ComResult<()> {
        Err(E_ABORT.into())
    }
    fn PostCopyItem(
        &self,
        _: u32,
        _: Shell<'_>,
        _: Shell<'_>,
        _: &PCWSTR,
        _: HRESULT,
        _: Shell<'_>,
    ) -> ComResult<()> {
        Ok(())
    }
    fn PreNewItem(&self, _: u32, _: Shell<'_>, _: &PCWSTR) -> ComResult<()> {
        Err(E_ABORT.into())
    }
    fn PostNewItem(
        &self,
        _: u32,
        _: Shell<'_>,
        _: &PCWSTR,
        _: &PCWSTR,
        _: u32,
        _: HRESULT,
        _: Shell<'_>,
    ) -> ComResult<()> {
        Ok(())
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> ComResult<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> ComResult<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> ComResult<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> ComResult<()> {
        Ok(())
    }
}
struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

pub(crate) fn send(path: &str, entry: &Entry) -> Result<()> {
    std::thread::scope(|scope| {
        scope
            .spawn(|| recycle(path, entry))
            .join()
            .map_err(|_| anyhow::anyhow!("无法核实回收站结果"))?
    })
}
fn recycle(path: &str, entry: &Entry) -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
    }
    let _apartment = Apartment;
    let receipt = Arc::new(AtomicU8::new(READY));
    let sink: IFileOperationProgressSink = Sink {
        path: path.into(),
        entry: entry.clone(),
        receipt: receipt.clone(),
    }
    .into();
    let op: IFileOperation =
        unsafe { CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)? };
    let file: IShellItem = unsafe { SHCreateItemFromParsingName(&HSTRING::from(path), None)? };
    unsafe {
        op.SetOperationFlags(
            FOFX_RECYCLEONDELETE
                | FOFX_EARLYFAILURE
                | FOF_NOERRORUI
                | FOF_SILENT
                | FOF_NOCONFIRMATION,
        )?;
        op.DeleteItem(&file, &sink)?;
    }
    let (id, _, links) = inspect(path)?;
    ensure!(id == entry.id, "文件身份已变化");
    let guard =
        Path::new(path).with_file_name(format!(".lmd-recover-{}", uuid::Uuid::new_v4().simple()));
    let guard = guard.to_str().context("无法构造保护路径")?;
    fs::hard_link(extended(path), extended(guard)).context("无法创建临时保护链接，未执行")?;
    // Keep one independent name until both the Shell receipt and the NTFS
    // link count agree that the Recycle Bin has taken ownership.
    let guarded = inspect(guard).is_ok_and(|(other, _, n)| other == id && n > links);
    let success = guarded
        && unsafe {
            op.PerformOperations().is_ok()
                && op.GetAnyOperationsAborted().is_ok_and(|v| !v.as_bool())
        }
        && receipt.load(Ordering::SeqCst) == RECEIVED
        && fs::symlink_metadata(extended(path))
            .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
        && inspect(guard).is_ok_and(|(other, _, n)| other == id && n > links);
    if success || inspect(path).is_ok_and(|(other, _, _)| other == id) {
        let f = pin(guard, false, Some(entry), true, true)
            .with_context(|| format!("请核实保护链接 {guard}"))?;
        dispose(f).with_context(|| format!("请核实保护链接 {guard}"))?;
    } else {
        // hard_link is create-new. Never replace a file that appeared at the original path.
        ensure!(
            inspect(guard).is_ok_and(|(other, _, _)| other == id)
                && fs::hard_link(extended(guard), extended(path)).is_ok(),
            "请从保护链接恢复文件 {guard}"
        );
        dispose(pin(guard, false, Some(entry), true, true)?)?;
    }
    if !success {
        bail!("回收站未确认接收，已取消并保留原文件")
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_permanent_fallback() {
        let sink = Sink {
            path: String::new(),
            entry: Entry::default(),
            receipt: Arc::new(AtomicU8::new(READY)),
        };
        assert!(!sink.allow(0));
    }
}
