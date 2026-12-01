//! The system's open-file dialog (QFileDialog.getOpenFileName): 场景管理's 上传 picks a sound or video with it.
#![allow(unsafe_code)]

use std::path::PathBuf;

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, SIGDN_FILESYSPATH};

/// The file the player picks, over the window `owner` (0 for none), titled `title`, showing the files `patterns`
/// matches ("*.mp3 *.wav", one kind named `kind`); None when they cancel or the dialog cannot open.
pub fn open_file(owner: isize, title: &str, kind: &str, patterns: &str) -> Option<PathBuf> {
    // SAFETY: COM is started for this thread if it was not (and stopped again only then); the dialog and the shell
    // item are COM objects released when dropped; the path Windows gives is copied and its memory freed here.
    unsafe {
        let started = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let picked = (|| -> windows::core::Result<PathBuf> {
            let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            let title = HSTRING::from(title);
            dialog.SetTitle(PCWSTR(title.as_ptr()))?;
            let name = HSTRING::from(format!("{kind} ({patterns})"));
            let spec = HSTRING::from(patterns.split_whitespace().collect::<Vec<_>>().join(";"));
            dialog.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(name.as_ptr()), pszSpec: PCWSTR(spec.as_ptr()) }])?;
            dialog.SetOptions(dialog.GetOptions()? | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM)?;
            let parent = (owner != 0).then_some(HWND(owner as *mut core::ffi::c_void));
            dialog.Show(parent)?;
            let path = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let text = path.to_string();
            CoTaskMemFree(Some(path.0 as *const core::ffi::c_void));
            Ok(PathBuf::from(text.map_err(|_| windows::core::Error::from_win32())?))
        })();
        if started {
            CoUninitialize();
        }
        picked.ok()
    }
}
