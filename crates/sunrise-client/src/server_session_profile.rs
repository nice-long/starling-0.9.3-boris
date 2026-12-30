use serde_json::{Value, json};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Bản sao lưu tạm trạng thái local trước khi vào server.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SessionProfile {
    /// Các mod local đã tạm tắt để khớp server.
    pub disabled_mods: Vec<String>,
    /// Shader pack đang bật trên máy (chỉ lưu khi server có/bắt buộc shader riêng).
    pub saved_shader_pack: Option<String>,
}

/// Đường dẫn file backup: `<home>/server_mods/session_backup.json`
pub fn backup_path(home: &Path) -> PathBuf {
    home.join("server_mods").join("session_backup.json")
}

/// Kiểm tra có backup đang treo (chưa khôi phục sau khi out hoặc game bị crash) hay không.
pub fn has_backup(home: &Path) -> bool {
    backup_path(home).is_file()
}

/// Lưu bản sao lưu trạng thái xuống JSON.
pub fn save_backup(home: &Path, profile: &SessionProfile) -> io::Result<()> {
    let path = backup_path(home);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let val = json!({
        "disabled_mods": profile.disabled_mods,
        "saved_shader_pack": profile.saved_shader_pack,
    });
    let body = serde_json::to_vec_pretty(&val)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    fs::write(path, body)
}

/// Đọc bản sao lưu (chưa có file thì trả `Ok(None)`).
pub fn load_backup(home: &Path) -> io::Result<Option<SessionProfile>> {
    let path = backup_path(home);
    let raw = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let val: Value = serde_json::from_slice(&raw)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

    let disabled_mods = val
        .get("disabled_mods")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(ToOwned::to_owned)
                .collect()
        })
        .unwrap_or_default();

    let saved_shader_pack = val
        .get("saved_shader_pack")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);

    Ok(Some(SessionProfile {
        disabled_mods,
        saved_shader_pack,
    }))
}

/// Đọc và xóa file backup sau khi đã khôi phục xong.
pub fn take_backup(home: &Path) -> io::Result<Option<SessionProfile>> {
    let profile = load_backup(home)?;
    if profile.is_some() {
        let _ = fs::remove_file(backup_path(home));
    }
    Ok(profile)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_home(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "sunrise_session_profile_test_{tag}_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn save_load_and_take_backup_roundtrip() {
        let home = temp_home("roundtrip");
        assert!(!has_backup(&home));
        assert_eq!(load_backup(&home).unwrap(), None);

        let profile = SessionProfile {
            disabled_mods: vec!["boris".into(), "extra_local".into()],
            saved_shader_pack: Some("Complementary.zip".into()),
        };
        save_backup(&home, &profile).unwrap();
        assert!(has_backup(&home));
        assert_eq!(load_backup(&home).unwrap(), Some(profile.clone()));

        let restored = take_backup(&home).unwrap();
        assert_eq!(restored, Some(profile));
        assert!(!has_backup(&home));

        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn keeps_shader_when_server_has_none() {
        let home = temp_home("keep_shader");
        let profile = SessionProfile {
            disabled_mods: vec!["boris".into()],
            saved_shader_pack: None,
        };
        save_backup(&home, &profile).unwrap();
        assert_eq!(load_backup(&home).unwrap(), Some(profile));

        let _ = fs::remove_dir_all(&home);
    }
}
