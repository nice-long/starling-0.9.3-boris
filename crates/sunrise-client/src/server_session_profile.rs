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
    let val: Value =
        serde_json::from_slice(&raw).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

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

/// Tạm tách profile mod (và shader chỉ khi server có shader riêng) trước khi reconnect vào server.
/// Tuyệt đối không xóa file mod gốc; chỉ chuyển mod client khỏi `enabled` sang `disabled` trong
/// `ModList` sau khi đã ghi `session_backup.json`.
pub fn begin_session(
    home: &Path,
    options_dir: &Path,
    server_mod_ids: &[String],
    server_has_shader: bool,
) -> io::Result<Option<SessionProfile>> {
    if has_backup(home) {
        return Ok(None);
    }
    let shared_dir = sunrise_level::logging::shared_dir(options_dir);
    let mut mods = crate::mod_list::ModList::load(&shared_dir);
    let disabled_mods: Vec<String> = mods
        .enabled
        .iter()
        .filter(|id| !server_mod_ids.iter().any(|server_id| server_id == *id))
        .cloned()
        .collect();

    let mut graphics = None;
    let saved_shader_pack = if server_has_shader {
        let mut g = sunrise_client_render::graphics::Graphics::load(options_dir);
        if g.shader_pack.is_empty() {
            None
        } else {
            let saved = std::mem::take(&mut g.shader_pack);
            graphics = Some(g);
            Some(saved)
        }
    } else {
        None
    };

    if disabled_mods.is_empty() && saved_shader_pack.is_none() {
        return Ok(None);
    }

    let profile = SessionProfile {
        disabled_mods,
        saved_shader_pack,
    };
    save_backup(home, &profile)?;

    if !profile.disabled_mods.is_empty() {
        for id in &profile.disabled_mods {
            mods.enabled.remove(id);
            mods.disabled.insert(id.clone());
        }
        if let Err(err) = mods.save(&shared_dir) {
            let _ = fs::remove_file(backup_path(home));
            return Err(err);
        }
    }
    if let Some(g) = graphics {
        g.save(options_dir);
    }
    Ok(Some(profile))
}

/// Khôi phục profile mod và shader từ `session_backup.json` (khi thoát server, mở map thường,
/// hoặc startup sau crash).
pub fn restore_session(home: &Path, options_dir: &Path) -> io::Result<Option<SessionProfile>> {
    if !has_backup(home) {
        return Ok(None);
    }
    let Some(profile) = take_backup(home)? else {
        return Ok(None);
    };
    if !profile.disabled_mods.is_empty() {
        let shared_dir = sunrise_level::logging::shared_dir(options_dir);
        let mut mods = crate::mod_list::ModList::load(&shared_dir);
        for id in &profile.disabled_mods {
            mods.disabled.remove(id);
            mods.enabled.insert(id.clone());
        }
        if let Err(err) = mods.save(&shared_dir) {
            let _ = save_backup(home, &profile);
            return Err(err);
        }
    }
    if let Some(ref shader_pack) = profile.saved_shader_pack {
        let mut g = sunrise_client_render::graphics::Graphics::load(options_dir);
        g.shader_pack = shader_pack.clone();
        g.save(options_dir);
    }
    Ok(Some(profile))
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

    #[test]
    fn begin_and_restore_keeps_shader_by_default_and_never_deletes_mods() {
        let home = temp_home("session_keep_shader");
        let options_dir = home.join("game");
        fs::create_dir_all(options_dir.join("mods")).unwrap();
        let mod_file = options_dir.join("mods").join("local_mod.smod");
        fs::write(&mod_file, b"keep-me").unwrap();

        let mut mods = crate::mod_list::ModList::default();
        mods.enabled.insert("local_mod".into());
        mods.enabled.insert("shared_mod".into());
        mods.save(&options_dir).unwrap();

        let mut graphics = sunrise_client_render::graphics::Graphics::default();
        graphics.shader_pack = "Complementary.zip".into();
        graphics.save(&options_dir);

        let started = begin_session(&home, &options_dir, &["shared_mod".into()], false)
            .unwrap()
            .expect("backup created");
        assert_eq!(started.disabled_mods, vec!["local_mod".to_owned()]);
        assert_eq!(started.saved_shader_pack, None);
        assert!(mod_file.is_file());

        // Shader untouched when server has no shader.
        let g_during = sunrise_client_render::graphics::Graphics::load(&options_dir);
        assert_eq!(g_during.shader_pack, "Complementary.zip");

        let m_during = crate::mod_list::ModList::load(&options_dir);
        assert!(!m_during.enabled.contains("local_mod"));
        assert!(m_during.disabled.contains("local_mod"));
        assert!(m_during.enabled.contains("shared_mod"));

        let restored = restore_session(&home, &options_dir)
            .unwrap()
            .expect("backup restored");
        assert_eq!(restored, started);
        assert!(!has_backup(&home));
        assert!(mod_file.is_file());

        let m_after = crate::mod_list::ModList::load(&options_dir);
        assert!(m_after.enabled.contains("local_mod"));
        assert!(!m_after.disabled.contains("local_mod"));
        assert!(m_after.enabled.contains("shared_mod"));

        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn begin_and_restore_swaps_shader_only_when_server_has_shader() {
        let home = temp_home("session_server_shader");
        let options_dir = home.join("game");
        fs::create_dir_all(&options_dir).unwrap();

        let mut mods = crate::mod_list::ModList::default();
        mods.enabled.insert("local_only".into());
        mods.save(&options_dir).unwrap();

        let mut graphics = sunrise_client_render::graphics::Graphics::default();
        graphics.shader_pack = "UserShader.zip".into();
        graphics.save(&options_dir);

        let started = begin_session(&home, &options_dir, &[], true)
            .unwrap()
            .expect("backup created");
        assert_eq!(started.saved_shader_pack.as_deref(), Some("UserShader.zip"));
        assert_eq!(
            sunrise_client_render::graphics::Graphics::load(&options_dir).shader_pack,
            ""
        );

        // Second call must not clobber the active backup.
        assert_eq!(begin_session(&home, &options_dir, &[], true).unwrap(), None);

        restore_session(&home, &options_dir).unwrap();
        assert_eq!(
            sunrise_client_render::graphics::Graphics::load(&options_dir).shader_pack,
            "UserShader.zip"
        );
        assert!(
            crate::mod_list::ModList::load(&options_dir)
                .enabled
                .contains("local_only")
        );

        let _ = fs::remove_dir_all(&home);
    }
}
