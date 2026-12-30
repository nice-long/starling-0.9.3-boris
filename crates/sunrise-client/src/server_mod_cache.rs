use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Thư mục chứa file mod dùng chung: `<home>/server_mods/cache/<sha256>.smod`
pub fn cache_dir(home: &Path) -> PathBuf {
    home.join("server_mods").join("cache")
}

/// Thư mục chứa danh sách hash theo từng server: `<home>/server_mods/servers/<host_port>.json`
pub fn servers_dir(home: &Path) -> PathBuf {
    home.join("server_mods").join("servers")
}

/// Đường dẫn file mod trong cache theo mã băm SHA-256 (64 ký tự hex thường).
pub fn cache_path(home: &Path, sha256: &str) -> PathBuf {
    cache_dir(home).join(format!("{sha256}.smod"))
}

/// Kiểm tra mod có sẵn trong cache chưa.
pub fn has_cached(home: &Path, sha256: &str) -> bool {
    cache_path(home, sha256).is_file()
}

/// Tính mã băm SHA-256 dạng chuỗi hex chữ thường.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// Lưu file mod vào cache theo SHA-256.
/// Nếu file cùng hash đã tồn tại thì bỏ qua, không ghi trùng.
pub fn store(home: &Path, bytes: &[u8]) -> io::Result<String> {
    let hash = sha256_hex(bytes);
    let target = cache_path(home, &hash);
    if target.is_file() {
        return Ok(hash);
    }
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&target, bytes)?;
    Ok(hash)
}

fn sanitize_host(host_port: &str) -> String {
    host_port
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect()
}

pub fn manifest_path(home: &Path, host_port: &str) -> PathBuf {
    servers_dir(home).join(format!("{}.json", sanitize_host(host_port)))
}

/// Lưu danh sách mã SHA-256 mà một server yêu cầu.
pub fn save_server_manifest(home: &Path, host_port: &str, hashes: &[String]) -> io::Result<()> {
    let path = manifest_path(home, host_port);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let body = serde_json::to_vec_pretty(hashes)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    fs::write(path, body)
}

/// Đọc danh sách mã SHA-256 đã lưu của một server (chưa có file thì trả Vec rỗng).
pub fn load_server_manifest(home: &Path, host_port: &str) -> io::Result<Vec<String>> {
    let path = manifest_path(home, host_port);
    let raw = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let val: serde_json::Value = serde_json::from_slice(&raw)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    let Some(arr) = val.as_array() else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "server mod manifest is not a JSON array",
        ));
    };
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        if let Some(s) = item.as_str() {
            out.push(s.to_owned());
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_home(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "sunrise_mod_cache_test_{tag}_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn shared_mod_across_two_servers_stored_once() {
        let home = temp_home("shared");
        let mod_bytes = b"fake-smod-content-v1";

        let h1 = store(&home, mod_bytes).unwrap();
        let h2 = store(&home, mod_bytes).unwrap();
        assert_eq!(h1, h2);
        assert!(has_cached(&home, &h1));

        save_server_manifest(&home, "sv1.example.com:25565", &[h1.clone()]).unwrap();
        save_server_manifest(&home, "sv2.example.com:25565", &[h2.clone()]).unwrap();

        let files: Vec<_> = fs::read_dir(cache_dir(&home))
            .unwrap()
            .filter_map(Result::ok)
            .collect();
        assert_eq!(files.len(), 1);
        assert_eq!(
            load_server_manifest(&home, "sv1.example.com:25565").unwrap(),
            vec![h1.clone()]
        );
        assert_eq!(
            load_server_manifest(&home, "sv2.example.com:25565").unwrap(),
            vec![h1]
        );

        let _ = fs::remove_dir_all(&home);
    }
}
