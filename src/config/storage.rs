use super::AppConfig;
use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// 시작 시 설정 파일을 읽지 못했으면(파일 없음 제외) 이번 세션 동안 설정 파일 저장을 막아 원본을 보존한다
static CONFIG_SAVE_DISABLED: AtomicBool = AtomicBool::new(false);

pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn config_path() -> PathBuf {
    exe_dir().join("keyhud_config.json")
}

pub fn profiles_dir() -> PathBuf {
    exe_dir().join("profiles")
}

pub fn records_dir() -> PathBuf {
    exe_dir().join("records")
}

/// [M-4] 설정 및 프로필 공통 무결성 검증/보정
pub fn sanitize_config(cfg: &mut AppConfig) {
    if cfg.themes.is_empty() {
        cfg.themes = super::presets::default_themes();
    }
    if cfg.active_theme >= cfg.themes.len() {
        cfg.active_theme = 0;
    }
    // IME VK_PROCESSKEY (229) 제거
    cfg.keys.retain(|k| k.vk != 229);

    // 0 또는 중복 ID 완벽 보정
    let mut used_ids = HashSet::new();
    let mut next_id = cfg
        .next_key_id
        .max(cfg.keys.iter().map(|k| k.id).max().unwrap_or(0) + 1)
        .max(1);
    for k in &mut cfg.keys {
        if k.id == 0 || !used_ids.insert(k.id) {
            while !used_ids.insert(next_id) {
                next_id += 1;
            }
            k.id = next_id;
            next_id += 1;
        }
        k.width = k.width.clamp(24.0, 500.0);
        k.height = k.height.clamp(24.0, 300.0);
    }
    cfg.next_key_id = next_id;
    cfg.fps = cfg.fps.clamp(24, 240);
    cfg.overlay_opacity = cfg.overlay_opacity.clamp(0.05, 1.0);
    cfg.bpm_note_div = match cfg.bpm_note_div {
        8 | 16 | 32 | 64 => cfg.bpm_note_div,
        _ => 16,
    };
}

/// [M-4] 임시 파일 작성 후 원자적 교체(rename)로 크래시 시 설정 손상 방지
/// rename 전에 sync_all로 임시 파일 내용을 디스크에 내려, 전원 차단 시 빈 파일로 교체되는 일을 막는다
fn write_file_atomic(path: &Path, content: &str) -> std::io::Result<()> {
    let tmp_path = path.with_extension("json.tmp");
    let mut tmp = fs::File::create(&tmp_path)?;
    tmp.write_all(content.as_bytes())?;
    tmp.sync_all()?;
    drop(tmp);
    if fs::rename(&tmp_path, path).is_err() {
        // 일부 환경에서 rename 실패 시 직접 쓰기 폴백
        fs::write(path, content)?;
        let _ = fs::remove_file(&tmp_path);
    }
    Ok(())
}

pub fn load_config() -> AppConfig {
    let (cfg, save_allowed) = load_config_from(&config_path());
    if !save_allowed {
        CONFIG_SAVE_DISABLED.store(true, Ordering::Release);
    }
    cfg
}

/// 설정을 읽고, 이후 이 경로에 저장해도 되는지 함께 돌려준다
/// - 파일 없음: 기본값을 저장하고 저장 허용
/// - 파싱 실패: 원본을 `<파일명>.corrupt-<시각>`으로 옮긴 뒤 기본값 저장. 옮기지 못하면 저장 금지
/// - 그 밖의 읽기 오류: 원본을 덮어쓰지 않도록 저장 금지
fn load_config_from(path: &Path) -> (AppConfig, bool) {
    match fs::read(path) {
        Ok(bytes) => match serde_json::from_slice::<AppConfig>(&bytes) {
            Ok(mut cfg) => {
                sanitize_config(&mut cfg);
                (cfg, true)
            }
            Err(_) => {
                let preserved = preserve_corrupt_config(path);
                let cfg = AppConfig::default();
                if preserved {
                    let _ = save_config_to(path, &cfg);
                }
                (cfg, preserved)
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let cfg = AppConfig::default();
            let _ = save_config_to(path, &cfg);
            (cfg, true)
        }
        Err(_) => (AppConfig::default(), false),
    }
}

fn preserve_corrupt_config(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let ts = chrono::Local::now().format("%Y%m%d_%H%M%S");
    fs::rename(path, path.with_file_name(format!("{name}.corrupt-{ts}"))).is_ok()
}

pub fn save_config(cfg: &AppConfig) -> std::io::Result<()> {
    if CONFIG_SAVE_DISABLED.load(Ordering::Acquire) {
        return Err(std::io::Error::other(
            "config file was unreadable at startup; saving disabled to keep the original",
        ));
    }
    save_config_to(&config_path(), cfg)
}

fn save_config_to(path: &Path, cfg: &AppConfig) -> std::io::Result<()> {
    let json = serde_json::to_string_pretty(cfg).map_err(std::io::Error::other)?;
    write_file_atomic(path, &json)
}

pub fn list_profiles() -> Vec<String> {
    let dir = profiles_dir();
    let mut names = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) == Some("json") {
                if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                    names.push(stem.to_string());
                }
            }
        }
    }
    names.sort();
    names
}

fn sanitize_profile_name(name: &str) -> String {
    let cleaned: String = name
        .trim()
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            _ => c,
        })
        .collect();
    if cleaned.is_empty() {
        "profile".to_string()
    } else {
        cleaned
    }
}

pub fn save_profile(name: &str, cfg: &AppConfig) -> std::io::Result<String> {
    let dir = profiles_dir();
    fs::create_dir_all(&dir)?;
    let safe = sanitize_profile_name(name);
    let path = dir.join(format!("{safe}.json"));
    let json = serde_json::to_string_pretty(cfg)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
    write_file_atomic(&path, &json)?;
    Ok(safe)
}

pub fn load_profile(name: &str) -> Option<AppConfig> {
    let safe = sanitize_profile_name(name);
    let path = profiles_dir().join(format!("{safe}.json"));
    let text = fs::read_to_string(path).ok()?;
    let mut cfg: AppConfig = serde_json::from_str(&text).ok()?;
    cfg.active_profile = safe;
    sanitize_config(&mut cfg);
    Some(cfg)
}

pub fn delete_profile(name: &str) -> std::io::Result<()> {
    let safe = sanitize_profile_name(name);
    let path = profiles_dir().join(format!("{safe}.json"));
    if Path::new(&path).exists() {
        fs::remove_file(path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("keyhud_storage_test_{tag}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn corrupt_backups(dir: &Path) -> Vec<PathBuf> {
        fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("keyhud_config.json.corrupt-"))
            })
            .collect()
    }

    #[test]
    fn missing_file_writes_default_and_allows_save() {
        let dir = temp_dir("missing");
        let path = dir.join("keyhud_config.json");
        let (_, allowed) = load_config_from(&path);
        assert!(allowed);
        assert!(path.exists());
        assert!(!dir.join("keyhud_config.json.tmp").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn valid_file_is_loaded_and_left_untouched() {
        let dir = temp_dir("valid");
        let path = dir.join("keyhud_config.json");
        let cfg = AppConfig {
            fps: 77,
            ..Default::default()
        };
        save_config_to(&path, &cfg).unwrap();
        let before = fs::read(&path).unwrap();
        let (loaded, allowed) = load_config_from(&path);
        assert!(allowed);
        assert_eq!(loaded.fps, 77);
        assert_eq!(fs::read(&path).unwrap(), before);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_file_is_preserved_before_default_is_written() {
        let dir = temp_dir("corrupt");
        let path = dir.join("keyhud_config.json");
        let garbage = b"{ \"fps\": 60, broken";
        fs::write(&path, garbage).unwrap();
        let (_, allowed) = load_config_from(&path);
        assert!(allowed);
        let backups = corrupt_backups(&dir);
        assert_eq!(backups.len(), 1);
        assert_eq!(fs::read(&backups[0]).unwrap(), garbage);
        assert!(serde_json::from_slice::<AppConfig>(&fs::read(&path).unwrap()).is_ok());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_utf8_is_treated_as_corrupt() {
        let dir = temp_dir("utf8");
        let path = dir.join("keyhud_config.json");
        fs::write(&path, [0xFFu8, 0xFE, 0x00, 0x7B]).unwrap();
        let (_, allowed) = load_config_from(&path);
        assert!(allowed);
        assert_eq!(corrupt_backups(&dir).len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_error_other_than_not_found_disallows_save() {
        let dir = temp_dir("readerr");
        let path = dir.join("keyhud_config.json");
        // 같은 이름의 디렉터리를 두면 파일 없음이 아닌 읽기 오류가 난다
        fs::create_dir_all(path.join("keep")).unwrap();
        let (_, allowed) = load_config_from(&path);
        assert!(!allowed);
        assert!(path.join("keep").is_dir());
        assert!(corrupt_backups(&dir).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
