//! قراءة وكتابة ملفات النص: UTF-8 بلا BOM وبفواصل أسطر LF، والامتداد الافتراضي `.nahj` (والقديمة `.noon` و`.l0` بتفتح عادي).
//! بدون أي اعتماد خارجي (std فقط) لأجل اختبارها وحدها: `rustc --test src/fsio.rs`.

use std::path::{Path, PathBuf};

/// نص الملف كما نحفظه: بدون BOM، و`\r\n` و`\r` تصير `\n`.
pub fn normalize(text: &str) -> String {
    let t = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    t.replace("\r\n", "\n").replace('\r', "\n")
}

/// يفكّ بايتات ملف: UTF-8 (مع BOM أو بدونه) أو UTF-16 (LE/BE بـBOM، كما يحفظ «دفتر الملاحظات» أحيانًا).
pub fn decode(bytes: &[u8]) -> Result<String, String> {
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return utf16(rest, u16::from_le_bytes);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return utf16(rest, u16::from_be_bytes);
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => Ok(normalize(s)),
        Err(e) => Err(format!("الملف ليس بترميز UTF-8 (خطأ عند البايت {}). احفظه بترميز UTF-8 وافتحه من جديد.", e.valid_up_to())),
    }
}

fn utf16(bytes: &[u8], f: fn([u8; 2]) -> u16) -> Result<String, String> {
    let units: Vec<u16> = bytes.chunks_exact(2).map(|c| f([c[0], c[1]])).collect();
    String::from_utf16(&units).map(|s| normalize(&s)).map_err(|_| "الملف ليس UTF-16 سليمًا.".to_string())
}

pub fn read_text(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("تعذّر فتح «{}»: {e}", path.display()))?;
    decode(&bytes)
}

/// يكتب النص UTF-8 بلا BOM وبـLF (يكتب لملف مؤقت بجانبه ثم يستبدل، فلا يضيع الملف لو انقطع الكتابة).
pub fn write_text(path: &Path, text: &str) -> Result<(), String> {
    let body = normalize(text);
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp-nahj");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, body.as_bytes()).map_err(|e| format!("تعذّرت كتابة «{}»: {e}", path.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("تعذّر حفظ «{}»: {e}", path.display())
    })
}

/// امتدادات ملفات نهج اللي بتنفتح: الحالي أولًا، وبعده القديمة (نفس `lang0/src/config.rs`).
pub const SOURCE_EXTS: [&str; 5] = ["nahj", "نهج", "noon", "نون", "l0"];

pub fn is_source_file(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| SOURCE_EXTS.contains(&e.to_lowercase().as_str()))
}

/// يضيف الامتداد الافتراضي إن ما كتب المستخدم امتدادًا.
pub fn with_default_ext(path: PathBuf, ext: &str) -> PathBuf {
    if path.extension().is_some() {
        path
    } else {
        let mut s = path.into_os_string();
        s.push(".");
        s.push(ext);
        PathBuf::from(s)
    }
}

pub fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("nahj-fsio-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    const CODE: &str = "-- علامات الطلاب\nليكن س = 125 + 7\nقل \"مرحبا يا مجدي\" و س\n";

    #[test]
    fn roundtrip_arabic_name_and_content_is_byte_identical() {
        let d = tmp_dir("rt");
        let p = d.join("برنامج مجدي ١.l0");
        write_text(&p, CODE).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), CODE.as_bytes()); // UTF-8 بلا BOM، LF
        assert_eq!(read_text(&p).unwrap(), CODE);
        // نكتب ما قرأناه من جديد: البايتات هي نفسها
        let p2 = d.join("نسخة.l0");
        write_text(&p2, &read_text(&p).unwrap()).unwrap();
        assert_eq!(std::fs::read(&p2).unwrap(), std::fs::read(&p).unwrap());
        assert_eq!(file_name(&p), "برنامج مجدي ١.l0");
        assert!(!d.join("برنامج مجدي ١.l0.tmp-nahj").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn crlf_and_bom_are_normalized_on_write_and_read() {
        let d = tmp_dir("crlf");
        let p = d.join("سطور.l0");
        write_text(&p, "\u{FEFF}أ\r\nب\rج\n").unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), "أ\nب\nج\n".as_bytes());
        std::fs::write(&p, b"\xEF\xBB\xBF\xD8\xA3\r\n\xD8\xA8").unwrap(); // BOM + CRLF من برنامج آخر
        assert_eq!(read_text(&p).unwrap(), "أ\nب");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn utf16_with_bom_opens() {
        let mut b = vec![0xFF, 0xFE];
        for u in "ليكن س = 1\r\n".encode_utf16() {
            b.extend_from_slice(&u.to_le_bytes());
        }
        assert_eq!(decode(&b).unwrap(), "ليكن س = 1\n");
    }

    #[test]
    fn non_utf8_gives_an_arabic_error() {
        let e = decode(b"\xFF\xFF\xFF").unwrap_err();
        assert!(e.contains("UTF-8"), "{e}");
    }

    #[test]
    fn default_extension() {
        assert_eq!(with_default_ext(PathBuf::from("C:/x/برنامج"), "l0"), PathBuf::from("C:/x/برنامج.l0"));
        assert_eq!(with_default_ext(PathBuf::from("C:/x/برنامج.py"), "l0"), PathBuf::from("C:/x/برنامج.py"));
    }
}
