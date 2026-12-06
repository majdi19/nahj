// مستكشف الملفات (سطح المكتب): المستخدم بيختار مجلدًا، وكل الباقي بيشتغل جوّاه بس.
// الواجهة ما بتبعت أبدًا مسارًا مطلقًا: بتبعت مسارًا نسبيًا للمجلد المختار، وهون بنرفض أي محاولة تطلع منه
// («..»، مسار مطلق، حرف قرص، أو رابط رمزي يشاور برّا المجلد).
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;
use tauri_plugin_dialog::DialogExt;

use crate::fsio;

/// المجلد اللي اختاره المستخدم (بصيغته القانونية بعد canonicalize)
static ROOT: Mutex<Option<PathBuf>> = Mutex::new(None);

const MAX_ENTRIES: usize = 2000;
const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Serialize)]
pub struct FolderInfo {
    name: String,
}

#[derive(Serialize)]
pub struct Entry {
    name: String,
    /// المسار نسبةً للمجلد المختار، بفواصل «/»
    rel: String,
    dir: bool,
}

#[derive(Serialize)]
pub struct FolderFile {
    path: String,
    name: String,
    text: String,
}

fn is_nahj_file(p: &Path) -> bool {
    crate::fsio::is_source_file(p)
}

/// يحوّل مسارًا نسبيًا إلى مسار حقيقي جوّا `root`، أو يرفضه.
fn resolve(root: &Path, rel: &str) -> Result<PathBuf, String> {
    if rel.contains('\0') {
        return Err("مسار غير مسموح".into());
    }
    let p = Path::new(rel);
    // فقط أسماء عادية: لا «..» ولا جذر ولا حرف قرص
    for c in p.components() {
        match c {
            Component::Normal(_) | Component::CurDir => {}
            _ => return Err("مسار غير مسموح (خارج المجلد المفتوح)".into()),
        }
    }
    let full = root.join(p);
    let canon = full.canonicalize().map_err(|e| format!("تعذّر الوصول إلى المسار: {e}"))?;
    // canonicalize بيحلّ الروابط الرمزية، فرابط يشاور برّا المجلد بينرفض هون
    if !canon.starts_with(root) {
        return Err("مسار غير مسموح (خارج المجلد المفتوح)".into());
    }
    Ok(canon)
}

fn current_root() -> Result<PathBuf, String> {
    ROOT.lock().map_err(|_| "خطأ داخلي".to_string())?.clone().ok_or_else(|| "لا يوجد مجلد مفتوح".to_string())
}

fn show(p: &Path) -> String {
    p.display().to_string().trim_start_matches(r"\\?\").to_string()
}

/// حوار «اختر مجلدًا». يرجّع اسمه، أو null إن ألغى المستخدم.
#[tauri::command(async)]
pub fn pick_folder(app: tauri::AppHandle) -> Result<Option<FolderInfo>, String> {
    let picked = app.dialog().file().blocking_pick_folder();
    let Some(fp) = picked else { return Ok(None) };
    let path = fp.into_path().map_err(|e| e.to_string())?.canonicalize().map_err(|e| e.to_string())?;
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| show(&path));
    *ROOT.lock().map_err(|_| "خطأ داخلي".to_string())? = Some(path);
    Ok(Some(FolderInfo { name }))
}

/// محتوى مجلد جوّا المجلد المختار (rel = "" للجذر): مجلدات أول، وبعدها ملفات نهج فقط (*.noon، *.نون، *.l0).
#[tauri::command]
pub fn list_folder(rel: String) -> Result<Vec<Entry>, String> {
    let root = current_root()?;
    let dir = resolve(&root, &rel)?;
    let mut out = Vec::new();
    for e in std::fs::read_dir(&dir).map_err(|e| format!("تعذّرت قراءة المجلد: {e}"))?.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        // نتأكد إن الهدف الحقيقي (بعد حلّ الرابط) لسا جوّا المجلد المختار
        let Ok(real) = e.path().canonicalize() else { continue };
        if !real.starts_with(&root) {
            continue;
        }
        let is_dir = real.is_dir();
        if !is_dir && !is_nahj_file(&real) {
            continue;
        }
        let child = if rel.is_empty() || rel == "." { name.clone() } else { format!("{}/{}", rel.trim_end_matches('/'), name) };
        out.push(Entry { name, rel: child, dir: is_dir });
        if out.len() >= MAX_ENTRIES {
            break;
        }
    }
    out.sort_by(|a, b| b.dir.cmp(&a.dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(out)
}

/// يفتح ملف نهج جوّا المجلد المختار (حد 2 م.ب).
#[tauri::command]
pub fn open_in_folder(rel: String) -> Result<FolderFile, String> {
    let root = current_root()?;
    let path = resolve(&root, &rel)?;
    if !path.is_file() || !is_nahj_file(&path) {
        return Err("ليس ملف نهج".into());
    }
    let size = std::fs::metadata(&path).map_err(|e| e.to_string())?.len();
    if size > MAX_FILE_BYTES {
        return Err("الملف كبير جدًّا".into());
    }
    Ok(FolderFile { path: show(&path), name: fsio::file_name(&path), text: fsio::read_text(&path)? })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("nahj-folder-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("فرعي")).unwrap();
        std::fs::write(d.join("أ.nahj"), "قل 1").unwrap();
        std::fs::write(d.join("فرعي").join("ب.nahj"), "قل 2").unwrap();
        std::fs::write(d.parent().unwrap().join(format!("nahj-secret-{tag}-{}.txt", std::process::id())), "سر").unwrap();
        d.canonicalize().unwrap()
    }

    #[test]
    fn inside_paths_resolve() {
        let root = tmp("ok");
        assert!(resolve(&root, "").is_ok());
        assert!(resolve(&root, "أ.nahj").is_ok());
        assert!(resolve(&root, "فرعي/ب.nahj").is_ok());
        assert!(resolve(&root, "./فرعي").is_ok());
    }

    #[test]
    fn traversal_is_refused() {
        let root = tmp("trav");
        assert!(resolve(&root, "..").is_err());
        assert!(resolve(&root, "../x").is_err());
        assert!(resolve(&root, "فرعي/../../x").is_err());
        assert!(resolve(&root, "فرعي/..").is_err());
        assert!(resolve(&root, "a\0b").is_err());
    }

    #[test]
    fn absolute_paths_are_refused() {
        let root = tmp("abs");
        assert!(resolve(&root, "/etc/passwd").is_err());
        assert!(resolve(&root, r"\Windows").is_err());
        assert!(resolve(&root, r"C:\Windows").is_err());
        assert!(resolve(&root, root.to_str().unwrap()).is_err());
    }

    #[test]
    fn only_nahj_files_count() {
        assert!(is_nahj_file(Path::new("a.nahj")));
        assert!(is_nahj_file(Path::new("a.نهج")));
        assert!(is_nahj_file(Path::new("a.nahj")));
        assert!(is_nahj_file(Path::new("a.L0")));
        assert!(is_nahj_file(Path::new("a.نهج")));
        assert!(!is_nahj_file(Path::new("a.txt")));
        assert!(!is_nahj_file(Path::new("nahj")));
    }
}
