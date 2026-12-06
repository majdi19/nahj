#[cfg(windows)]
use std::path::PathBuf;

#[cfg(windows)]
const RUNTIME_FOLDER: &str = "WEBVIEW2_BROWSER_EXECUTABLE_FOLDER";

#[cfg(windows)]
fn program_files(csidl: i32) -> Option<PathBuf> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt, ptr::null_mut};
    #[link(name = "shell32")]
    extern "system" {
        fn SHGetFolderPathW(window: *mut std::ffi::c_void, csidl: i32, token: *mut std::ffi::c_void, flags: u32, path: *mut u16) -> i32;
    }
    let mut buffer = [0; 260];
    let status = unsafe { SHGetFolderPathW(null_mut(), csidl, null_mut(), 0, buffer.as_mut_ptr()) };
    if status < 0 { return None; }
    let len = buffer.iter().position(|&unit| unit == 0)?;
    (len != 0).then(|| PathBuf::from(OsString::from_wide(&buffer[..len])))
}

#[cfg(windows)]
fn versions(root: PathBuf) -> Vec<([u32; 4], PathBuf)> {
    let Ok(entries) = root.join("Microsoft").join("EdgeWebView").join("Application").read_dir() else {
        return Vec::new();
    };
    entries.flatten().filter_map(|entry| {
        if !entry.file_type().ok()?.is_dir() { return None; }
        let name = entry.file_name();
        let fields = name.to_str()?.split('.').map(str::parse::<u32>).collect::<Result<Vec<_>, _>>().ok()?;
        let version: [u32; 4] = fields.try_into().ok()?;
        let folder = entry.path();
        let exe = folder.join("msedgewebview2.exe");
        (version[0] != 0 && exe.symlink_metadata().ok()?.file_type().is_file()).then_some((version, folder))
    }).collect()
}

#[cfg(windows)]
fn has_webview_policy() -> bool {
    use std::{ffi::c_void, ptr::null_mut};
    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(key: *mut c_void, name: *const u16, options: u32, access: u32, result: *mut *mut c_void) -> i32;
        fn RegCloseKey(key: *mut c_void) -> i32;
    }
    let path: Vec<u16> = r"Software\Policies\Microsoft\Edge\WebView2".encode_utf16().chain([0]).collect();
    // The predefined keys are sign-extended on 64-bit Windows.
    [0x8000_0001_u32, 0x8000_0002_u32].into_iter().any(|root| {
        let mut key = null_mut();
        let status = unsafe { RegOpenKeyExW(root as i32 as isize as *mut c_void, path.as_ptr(), 0, 0x101, &mut key) };
        if status == 0 {
            unsafe { RegCloseKey(key); }
        }
        // Treat access failures conservatively as configured policy.
        status != 2 && status != 3
    })
}

/// Preflight for Setup and for regular app launches. Use the registered runtime
/// first. Some Windows images contain Evergreen in Program Files before it is
/// registered, so try the Windows-owned location locally for this process.
pub fn available() -> bool {
    if tauri::webview_version().is_ok() { return true; }
    #[cfg(windows)]
    {
        // An explicit application or user override belongs to its owner.
        if std::env::var_os(RUNTIME_FOLDER).is_some() || has_webview_policy() { return false; }
        const PROGRAM_FILES: i32 = 0x26;
        const PROGRAM_FILES_X86: i32 = 0x2a;
        let mut candidates: Vec<_> = [PROGRAM_FILES_X86, PROGRAM_FILES].into_iter()
            .filter_map(program_files).flat_map(versions).collect();
        candidates.sort_unstable_by(|a, b| b.0.cmp(&a.0));
        // This happens before Tauri starts any worker threads.
        for (_, path) in candidates {
            std::env::set_var(RUNTIME_FOLDER, path);
            if tauri::webview_version().is_ok() { return true; }
        }
        std::env::remove_var(RUNTIME_FOLDER);
    }
    false
}
