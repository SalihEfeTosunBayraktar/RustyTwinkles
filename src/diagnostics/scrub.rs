// Cihaz yolunda makineye özgü bölümden önceki önek / Prefix before the machine-specific part of a device id
const DEVICE_ID_PREFIX: &str = "DISPLAY\\";
const HIDDEN: &str = "*";
const USER_DIR: &str = "%USERPROFILE%";
// Bu kadar kısa adlar sıradan sözcüklerin içinde de geçer / Names this short also occur inside ordinary words
const MIN_NAME_CHARS: usize = 3;

// Rapordan çıkarılacak kişisel değerler / Personal values to keep out of a report
#[derive(Debug, Clone, Default)]
pub(super) struct Private {
    pub(super) profile_dir: String,
    pub(super) names: Vec<String>,
}

impl Private {
    pub(super) fn from_env() -> Self {
        let read = |key: &str| std::env::var(key).unwrap_or_default();
        Self { profile_dir: read("USERPROFILE"), names: vec![read("USERNAME"), read("COMPUTERNAME")] }
    }
}

// Kullanıcı klasörünü, adları ve monitör kimliğinin makineye özgü bölümünü siler; model kodu kalır
// Removes the user folder, the names and the machine-specific part of monitor ids; the model code stays
pub(super) fn scrub(line: &str, private: &Private) -> String {
    let mut out = hide_device_instances(line);
    if !private.profile_dir.is_empty() {
        // Hata ayıklama biçimi ters bölüleri ikiler / Debug formatting doubles the backslashes
        out = replace_ignoring_case(&out, &private.profile_dir.replace('\\', "\\\\"), USER_DIR);
        out = replace_ignoring_case(&out, &private.profile_dir, USER_DIR);
    }
    for name in private.names.iter().filter(|n| n.chars().count() >= MIN_NAME_CHARS) {
        out = replace_ignoring_case(&out, name, HIDDEN);
    }
    out
}

fn hide_device_instances(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(start) = find_ignoring_case(rest, DEVICE_ID_PREFIX) {
        let after_prefix = start + DEVICE_ID_PREFIX.len();
        out.push_str(&rest[..after_prefix]);
        rest = rest[after_prefix..].trim_start_matches('\\');
        let model_end = rest.find('\\').unwrap_or(rest.len());
        let token_end = rest.find(|c: char| c.is_whitespace() || matches!(c, '\'' | '"' | ',')).unwrap_or(rest.len());
        if model_end >= token_end {
            continue;
        }
        out.push_str(&rest[..=model_end]);
        out.push_str(HIDDEN);
        rest = &rest[token_end..];
    }
    out.push_str(rest);
    out
}

fn replace_ignoring_case(text: &str, needle: &str, with: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = find_ignoring_case(rest, needle) {
        out.push_str(&rest[..start]);
        out.push_str(with);
        rest = &rest[start + needle.len()..];
    }
    out.push_str(rest);
    out
}

// Yalnız ASCII harflerde büyük/küçük ayrımı yapmaz; bayt konumları metinle aynı kalır
// Ignores case for ASCII letters only, so byte positions stay those of the text
fn find_ignoring_case(text: &str, needle: &str) -> Option<usize> {
    (!needle.is_empty()).then(|| text.to_ascii_lowercase().find(&needle.to_ascii_lowercase())).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn private() -> Private {
        Private { profile_dir: r"C:\Users\Ayşe".into(), names: vec!["Ayşe".into(), "DESKTOP-42".into(), "ab".into()] }
    }

    #[test]
    fn the_user_folder_and_names_are_removed_in_any_case() {
        let line = r"failed: c:\users\ayşe\AppData\x.json on desktop-42 by AyşE, above";
        let out = scrub(line, &private());
        assert_eq!(out, r"failed: %USERPROFILE%\AppData\x.json on * by *, above");
        assert_eq!(scrub(r#"path="C:\\Users\\Ayşe\\x""#, &private()), r#"path="%USERPROFILE%\\x""#);
    }

    #[test]
    fn monitor_ids_keep_only_the_model_code() {
        let line = r"monitor=DISPLAY\GBT270D\5&2A1B&0&UID4353 error=write failed for '\\.\DISPLAY2': DISPLAY\BOE0B9E\4&1&0&UID8388688_0, next";
        let out = scrub(line, &private());
        assert_eq!(out, r"monitor=DISPLAY\GBT270D\* error=write failed for '\\.\DISPLAY2': DISPLAY\BOE0B9E\*, next");
        assert_eq!(scrub(r"no id: DISPLAY\ only", &private()), r"no id: DISPLAY\ only");
    }
}
