# 架構與程式碼分析

本文整理 `github_repo_backup_x64`（Rust x64 原生版）專案的檔案結構、建置方式、執行模型、各模組職責與實作細節。依專案慣例，Markdown 文件統一置於 `docs\` 目錄。

---

## 1. 專案定位與檔案結構

`github_repo_backup_x64` 是一個原生 Windows x64 桌面應用程式，使用 Rust（`x86_64-pc-windows-msvc`）搭配 `windows-sys` 直接呼叫 Win32 API 與 GDI+ Flat API 實作，透過呼叫外部 CLI 工具（`gh`、`git`、`7z` / `7za` / `7zr`）完成 GitHub 專案清單取得、複製、管理（改名／改公開狀態／刪除／下載 Release）與 `.7z` 壓縮備份，並支援多帳號、10 組深／淺佈景主題、排程與系統匣常駐。

| 檔案 / 目錄 | 用途說明 |
| --- | --- |
| `Cargo.toml` / `.cargo\config.toml` | Rust 套件設定（依賴 `windows-sys 0.61.2`）、Release 最佳化（LTO + strip）與靜態 CRT（`+crt-static`） |
| `build.rs` | 建置腳本：產生時間戳 `version.h`（`YYYYMMDD_HHMMSS`）、自動尋找 Windows SDK `rc.exe` 編譯 `src\app.rc` 並嵌入最終執行檔 |
| `src\winapi_ext.rs` | UTF-16 轉換、ListView / Header / TabCtrl / DateTimePicker 封裝、4-byte packed RichEdit 結構體（`EnLink` / `CharFormat2W` / `TextRangeW`）與視窗輔助函式 |
| `src\state.rs` | 控制項 ID、分頁／欄位索引（`PG_*` / `COL_*` / `HCOL_*`）、自訂視窗訊息常數、跨執行緒原子狀態、`thread_local!` UI 狀態（`UiState`）、`BgGuard` 與安全投遞（`post_safe` / `post_owned`） |
| `src\theme.rs` | 10 組佈景主題色票表（`THEMES`）、狀態色與對比色計算、GDI+ Flat API 雙緩衝圓角自繪、自繪控制項 subclass（`tab_proc` / `ctl_proc` / `list_proc` / `dtp_proc`）、DPI 字型套用與 `cleanup_theme_resources()` |
| `src\settings.rs` | XML 跳脫與解析（`esc_xml` / `unesc_xml` / `tag` / `patch_theme`）、`load_settings` / `save_settings` / `save_theme`、`sync_checked`、開機自啟（`apply_auto_start`）與單元測試 |
| `src\runner.rs` | Windows 引數安全跳脫 `quote_arg()`、Job Object 子行程引擎 `run_cmd()`、記錄檔 `log_to_file()` / `log_msg()`、剪貼簿與游標氣泡提示、`find_tool()`（僅搜 `PATH` 防劫持）、`check_env()`、`start_env_scan()`、`check_auth()`、`list_repos()`、`rel_scan()`、`login()`（Job Object + 15 分鐘逾時與取消）、`logout()`、`backup()`、`prune()`、`apply_jobs()`、`delete_jobs()`、`rel_download()` 與單元測試 |
| `src\main.rs` | 進入點 `main()`、單一執行個體防呆（Mutex）、7 分頁 UI 建立與響應式 DPI 排版、專案清單排序與就地改名、備份記錄頁與資源回收筒刪除、排程計時器與系統匣控制 |
| `src\app.rc` / `src\app.manifest` | 資源腳本與內嵌 manifest（Common Controls v6、`asInvoker`、`PerMonitorV2`）、嵌入 `github-one.ico`、`bob-logo.bmp` 與 `VERSIONINFO` |
| `build.bat` | 純 cmd 建置腳本：呼叫 `cargo build --release --target x86_64-pc-windows-msvc --offline`，複製輸出至 `build\github_repo_backup_x64.exe`，並執行可選簽章與 `.sha256` 產生 |
| `LICENSE` | `MIT License` 授權檔案 |

---

## 2. 建置與相依關係

透過 `build.bat`（或直接以 `cargo build --release --target x86_64-pc-windows-msvc`）建置：

1. `build.rs` 檢查目標架構為 `x86_64`，產生 `OUT_DIR\version.h`（`BUILD_VER_STR` = `YYYYMMDD_HHMMSS`、`BUILD_VER_NUM` = `年,月日,時分,秒`），自動定位 Windows SDK `x64\rc.exe` 編譯 `src\app.rc`（含圖示、Logo、`VERSIONINFO` 與 `app.manifest`）並以 `cargo:rustc-link-arg-bin` 僅連結至主執行檔（不干擾 `cargo test`）。
2. Cargo 以 `x86_64-pc-windows-msvc`、LTO、`strip = true`、`+crt-static` 編譯產出純 GUI 執行檔（`#![cfg_attr(not(test), windows_subsystem = "windows")]`），僅相依系統內建 Windows DLL，無需另裝 VC++ 可轉散發套件。
3. `build.bat` 將執行檔複製到 `build\github_repo_backup_x64.exe`，若偵測到 `GitHubRepoBackup Self-Signed` 憑證則以 `signtool` 簽章，最後以 `certutil` 產生 `build\github_repo_backup_x64.exe.sha256`。

---

## 3. 核心架構與執行模型

整體採用 **「Win32 GUI 主執行緒（`thread_local! UI` 零鎖存取） + 背景執行緒（`BgGuard` 追蹤）執行外部 CLI + 安全投遞（`post_safe` / `post_owned`）回傳 UI」** 的架構：

```mermaid
flowchart TD
    Main["Win32 主執行緒 (src/main.rs: wnd_proc / main)"] -->|thread::spawn + BgGuard| Auth["check_auth / login / logout (src/runner.rs)"]
    Main -->|thread::spawn + BgGuard| Repos["list_repos / rel_scan (src/runner.rs)"]
    Main -->|thread::spawn + BgGuard| Env["env_scan (src/runner.rs)"]
    Main -->|thread::spawn + BgGuard| Ops["backup / apply_jobs / delete_jobs / rel_download (src/runner.rs)"]
    Main -->|WM_TIMER 每 20 秒| Sched["sched_tick 排程檢查"]

    Auth -->|post_owned / post_safe| Main
    Repos -->|post_owned 帶世代編號 G_REL_GEN| Main
    Env -->|post_owned 帶世代編號 G_ENV_GEN| Main
    Ops -->|post_owned WM_LOG / WM_RENAMED / WM_DONE| Main
    Sched -->|符合條件| Ops
```

### 自訂視窗訊息（定義於 `src\state.rs`）

| 訊息 | 數值 | 用途 | 傳遞資料 |
| --- | --- | --- | --- |
| `WM_LOG` | `WM_APP + 1` | 附加一行訊息到「執行記錄」頁 | `Box<String>` |
| `WM_DONE` | `WM_APP + 2` | 通知背景作業結束，解除忙碌並刷新備份記錄 | 無 |
| `WM_REPOS` | `WM_APP + 3` | 更新「專案備份」頁清單與勾選狀態 | `Box<ReposPayload>` |
| `WM_AUTH` | `WM_APP + 4` | 更新右上角登入狀態文字與按鈕標題 | `Box<String>` |
| `WM_ENV` | `WM_APP + 5` | 啟動後觸發初始環境檢查、登入驗證與專案清單載入 | 無 |
| `WM_CODE` | `WM_APP + 6` | 複製 GitHub Device Flow 授權碼至剪貼簿並切至記錄頁（不覆蓋既有 `G_AUTH_OK`） | `Box<String>` |
| `WM_SAVE` | `WM_APP + 7` | 觸發 `save_settings()` 寫入 XML | 無 |
| `WM_TRAY` | `WM_APP + 8` | 處理系統匣圖示雙擊還原、點通知還原與右鍵選單 | `LOWORD(lParam)` 滑鼠／通知事件 |
| `WM_ENVROWS` | `WM_APP + 9` | 更新「環境需求」頁 4 欄檢查結果 | `WPARAM`：`G_ENV_GEN`；`LPARAM`：`Box<Vec<[String; 4]>>` |
| `WM_LOG_REDRAW` | `WM_APP + 20` | 執行記錄頁首次顯示延遲補重繪 | 無 |
| `WM_DEL_RESULT` | `WM_APP + 21` | 回報刪除專案摘要與是否缺少 `delete_repo` 權限 | `WPARAM`：成功數／失敗數；`LPARAM`：缺權限旗標 |
| `WM_REL_ITEM` | `WM_APP + 22` | 回報單一專案的 Release 執行檔查詢結果 | `WPARAM`：`G_REL_GEN`；`LPARAM`：`Box<String>` |
| `WM_RENAMED` | `WM_APP + 23` | 改名成功後同步更新勾選、原名稱與 Clone URL | `Box<String>`（`舊全名\t新全名`） |

---

## 4. 記憶體安全、併發與品質設計

- **無全域可變資料競爭**：所有跨執行緒共享旗標使用 `std::sync::atomic`（`G_AUTH_OK`、`G_RUN`、`G_STOP`、`G_CLOSING`、`G_ENV_GEN`、`G_REL_GEN` 等）與 `Mutex`（`G_ACCTS`、`G_INI_PATH`）；僅由主視窗執行緒操作的 UI 狀態集中於 `thread_local! { pub static UI: RefCell<UiState> }`，徹底杜絕 `static mut` 與跨執行緒 UI 狀態競爭。
- **零洩漏訊息傳遞**：所有堆積資料透過 `post_owned::<T>()` 轉為 raw pointer 傳入 `PostMessageW`，若程式正在關閉或投遞失敗立即回收 `Box`，主執行緒透過 `take_owned::<T>()` 唯一取得所有權並釋放。
- **GDI / GDI+ 資源完整釋放**：`WM_DESTROY` 觸發 `cleanup_theme_resources()` 釋放所有字型、筆刷、`HIMAGELIST`（含 `LVSIL_STATE` 與 1px 行高清單）、圖示與 `GpBitmap`；`main()` 離開前短暫等待 `G_BG_THREADS` 歸零再呼叫 `GdiplusShutdown` 與 `CloseHandle`。
- **自動化單元測試**：`cargo test` 涵蓋 Windows `CommandLineToArgvW` 往復跳脫驗證（`quote_arg`）、XML 跳脫／標籤解析／`patch_theme`、工具版本比對（`parse_ver` / `ver_less`）、備份檔過濾（`is_prunable_archive`）與本地時間格式轉換（`local_date`）。
