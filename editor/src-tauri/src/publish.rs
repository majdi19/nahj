// «انشر» بسطح المكتب: الصفحة بتنكتب على سطح مكتب المستخدم باسم المشروع وبتنفتح بمتصفحه الافتراضي.
// ما بنكتب فوق ملف مش إلنا: بنستبدل بس صفحة نشرناها قبل لنفس المشروع (سطر nahj-project براسها)، وإلا اسم جديد «اسم (2)».
// للفحص الآلي: NAHJ_PUBLISH_DIR بدل سطح المكتب، وNAHJ_PUBLISH_NO_OPEN بيمنع فتح المتصفح.
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::Manager;

use crate::fsio;

#[derive(Serialize)]
pub struct Published {
    path: String,
    name: String,
    opened: bool,
}

/// سطر المشروع كما بيكتبه publish/page.js براس الصفحة
fn mark(project: &str) -> String {
    format!("<meta name=\"nahj-project\" content=\"{project}\">")
}

fn same_project(path: &Path, mark: &str) -> bool {
    let mut head = Vec::new();
    std::fs::File::open(path).is_ok_and(|f| f.take(2048).read_to_end(&mut head).is_ok()) && String::from_utf8_lossy(&head).contains(mark)
}

/// أول اسم فاضي أو إلنا: «اسم.html»، «اسم (2).html»...
fn target(dir: &Path, stem: &str, project: &str) -> Option<PathBuf> {
    let mark = mark(project);
    (1..100)
        .map(|i| dir.join(if i == 1 { format!("{stem}.html") } else { format!("{stem} ({i}).html") }))
        .find(|p| p.symlink_metadata().is_err() || (p.is_file() && same_project(p, &mark)))
}

#[cfg(windows)]
fn open_in_browser(path: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(hwnd: *mut std::ffi::c_void, op: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> isize;
    }
    let file: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let op: Vec<u16> = "open".encode_utf16().chain([0]).collect();
    // 1 = SW_SHOWNORMAL. أكبر من 32 = انفتح
    unsafe { ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), 1) > 32 }
}
#[cfg(not(windows))]
fn open_in_browser(_path: &Path) -> bool {
    false
}

#[tauri::command(async)]
pub fn publish_to_desktop(app: tauri::AppHandle, stem: String, project: String, html: String) -> Result<Published, String> {
    let stem: String = stem.chars().filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') && !c.is_control()).collect();
    let stem = match stem.trim().trim_end_matches('.') {
        "" => "برنامج",
        s => s,
    };
    if project.is_empty() || !project.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("رقم المشروع غير صالح".into());
    }
    let dir = match std::env::var_os("NAHJ_PUBLISH_DIR").or_else(|| std::env::var_os("NOON_PUBLISH_DIR")) {
        Some(d) => PathBuf::from(d),
        None => app.path().desktop_dir().map_err(|e| format!("تعذّر العثور على سطح المكتب: {e}"))?,
    };
    let path = target(&dir, stem, &project).ok_or("على سطح المكتب ملفات كثيرة بالاسم نفسه. غيّر اسم برنامجك.")?;
    fsio::write_text(&path, &html)?;
    let opened = std::env::var_os("NAHJ_PUBLISH_NO_OPEN").or_else(|| std::env::var_os("NOON_PUBLISH_NO_OPEN")).is_none() && open_in_browser(&path);
    Ok(Published { name: fsio::file_name(&path), path: path.display().to_string(), opened })
}
