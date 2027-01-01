# Mod Sync Builds

Nhật ký các commit và lần chạy GitHub Actions cho nhánh `feat/server-mod-sync` (tự tải mod server, chống vòng lặp reconnect, tách profile mod & shader theo phiên server).

| Ngày (UTC) | Commit | Nhánh | Thay đổi chính | Workflow / Run | Kết quả | Ghi chú |
| --- | --- | --- | --- | --- | --- | --- |
| 2026-12-30 | `84330616` | `feat/server-mod-sync` | Thêm nền tảng mod sync server-to-client và auto-reconnect | — | base | Commit nền có sẵn trên nhánh |
| 2026-12-30 | `27e7e528` | `feat/server-mod-sync` | Cập nhật định nghĩa protocol `mod_download` | — | base | Commit nền có sẵn trên nhánh |
| 2027-01-01 | `5957c13b` | `feat/server-mod-sync` | Khai báo `server_session_profile` trong `client_lib.rs`; chống loop reconnect ở `connection_client.rs`/`net.rs`/`conn.rs`; tách & khôi phục profile mod (và shader chỉ khi server có shader riêng) khi vào/thoát server/map thường/startup | `android` [53078989714](https://github.com/nice-long/starling-0.9.3-boris/actions/runs/53078989714) | **PASS** (18m24s) | Artifact `starling-apk-arm64-v8a` + `starling-symbols-arm64-v8a` |
| 2027-01-01 | `5957c13b` | `feat/server-mod-sync` | (cùng commit trên) | `checks` [53078992984](https://github.com/nice-long/starling-0.9.3-boris/actions/runs/53078992984) | **FAIL** (`lint`, `verify`) | `lint`: chỉ lỗi `cargo fmt` (chưa tới `clippy`); `verify`: 5/5 test `server_mod_cache` & `server_session_profile` **PASS**, chỉ fail 4 test có sẵn ở `sunrise-client-render` (`dynamic_light` x2, `graphics::FullPerformance` x2) |
| 2027-01-01 | `(fmt fix)` | `feat/server-mod-sync` | Chạy `rustfmt --edition 2024 --config skip_children=true` trên 8 file mod-sync (`client_lib.rs`, `lib.rs`, `net.rs`, `server_mod_cache.rs`, `session_client.rs`, `mod_download.rs`, `mod_list.rs`, `conn.rs`) | pending | pending | Chưa đụng `dynamic_light`, `graphics_preset`, `inventory` hay các file fmt có sẵn ngoài scope |
