# Mod Sync Builds

Nhật ký các commit và lần chạy GitHub Actions cho nhánh `feat/server-mod-sync` (tự tải mod server, chống vòng lặp reconnect, tách profile mod & shader theo phiên server).

| Ngày (UTC) | Commit | Nhánh | Thay đổi chính | Workflow / Run | Kết quả | Ghi chú |
| --- | --- | --- | --- | --- | --- | --- |
| 2026-12-30 | `84330616` | `feat/server-mod-sync` | Thêm nền tảng mod sync server-to-client và auto-reconnect | — | base | Commit nền có sẵn trên nhánh |
| 2026-12-30 | `27e7e528` | `feat/server-mod-sync` | Cập nhật định nghĩa protocol `mod_download` | — | base | Commit nền có sẵn trên nhánh |
| 2027-01-01 | `(pending)` | `feat/server-mod-sync` | Khai báo `server_session_profile` trong `client_lib.rs`; chống loop reconnect ở `connection_client.rs`/`net.rs`/`conn.rs`; tách & khôi phục profile mod (và shader chỉ khi server có shader riêng) khi vào/thoát server/map thường/startup | pending | pending | Chưa đụng inventory, `dynamic_lights`, `graphics_preset`; giữ nguyên `reload_resources` |
