use std::{os::windows::ffi::OsStrExt, path::Path};
use windows::Win32::{
    Foundation::HWND,
    System::{
        Com::IDataObject,
        Ole::{DROPEFFECT_COPY, OleInitialize, OleUninitialize},
    },
    UI::Shell::{BHID_DataObject, IShellItem, SHCreateItemFromParsingName, SHDoDragDrop},
};
use windows_core::PCWSTR;

pub fn drag(hwnd: HWND, path: &Path) -> windows_core::Result<()> {
    // Drag-and-drop runs on the window STA, and OleInitialize is balanced even
    // when the thread was already initialized by the WebView.
    unsafe {
        OleInitialize(None)?;
    }
    let result = file_data(path).and_then(|data| unsafe {
        SHDoDragDrop(Some(hwnd), &data, None, DROPEFFECT_COPY).map(|_| ())
    });
    unsafe {
        OleUninitialize();
    }
    result
}

fn file_data(path: &Path) -> windows_core::Result<IDataObject> {
    let path: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(path.as_ptr()), None)?;
        item.BindToHandler(None, &BHID_DataObject)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::{
        Com::{DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL},
        Ole::CF_HDROP,
    };

    #[test]
    fn shell_exposes_the_file_drop_format() -> anyhow::Result<()> {
        let output = tempfile::NamedTempFile::new()?;
        let format = FORMATETC {
            cfFormat: CF_HDROP.0,
            ptd: std::ptr::null_mut(),
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
        };
        unsafe {
            OleInitialize(None)?;
        }
        let result =
            file_data(output.path()).and_then(|data| unsafe { data.QueryGetData(&format).ok() });
        unsafe {
            OleUninitialize();
        }
        result?;
        Ok(())
    }
}
