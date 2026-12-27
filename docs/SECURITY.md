# 安全檢查紀錄

## 2026-12-27 Rust 改寫與程式碼安全審計加固

範圍：Rust 改寫後全部原始碼（`Cargo.toml`、`build.rs`、`src\winapi_ext.rs`、`src\state.rs`、`src\theme.rs`、`src\settings.rs`、`src\runner.rs`、`src\main.cpp` 已移除並由 `src\main.rs` 取代）、`src\app.rc`、`src\app.manifest`、`build.bat`。

結果：**未發現惡意或木馬行為；PE 檢查確認僅相依系統內建 Windows DLL（無網路庫、無外部執行階段），並保留／實作下列安全加固項目：**

### 本次安全加固項目

1. **緩解工具搜尋路徑劫持（EXE Hijacking）**：
   - `FindTool()`（`src\runner.cpp`）針對不帶路徑分隔符的工具名稱（如 `gh`、`git`、`7za`、`7zr`），改為僅傳入環境變數 `PATH` 呼叫 `SearchPathW(pathEnv, ...)`，不再以 `nullptr` 優先搜尋 exe 所在目錄。即使執行檔置於共用資料夾，亦不會優先執行同目錄下被置入的偽造 `gh.exe` 或 `git.exe`。
2. **修正命令列引數跳脫（`Q()`）**：
   - 依 Windows `CommandLineToArgvW` 規範完整處理內含雙引號與尾端反斜線（例如 `D:\`、`D:\GitHubBackup\`），避免路徑結尾反斜線吃掉結束引號造成參數串接或指令解析錯位。
3. **登入與變更作業生命週期保護**：
   - `Login()` 納入 Job Object，並加上 15 分鐘逾時與手動取消機制，避免子程序殘留或鎖死。
   - `ApplyJobs()` 與 `IDC_VIS_SET` 補齊 `SetBusy(true)` 鎖定，防止變更倉庫公開狀態／改名期間併發觸發其他操作。
4. **防毒啟發式誤判降噪**：
   - `apply_auto_start()` 改為先以唯讀權限（`KEY_QUERY_VALUE`）檢查 `HKCU\...\Run` 現況，僅在實際需要變更或清理舊鍵名時才開啟 `KEY_SET_VALUE` 寫入／刪除，消除每次啟動皆嘗試異動自啟登錄鍵的行為。
   - 移除 `CREATE_SUSPENDED` 與 `ResumeThread`，改為直接建立子程序後立即納入 Job Object，避免觸發類 Process Hollowing 前置行為規則。
   - `Cargo.toml` 的 Release 改用 `strip = "debuginfo"`，減少無符號靜態二進位檔的靜態掃描誤報風險。

---

## 2026-12-23 木馬行為檢查

範圍：`src\main.cpp`（當時全部 2039 行）、`src\app.rc`、`build.bat`，以及當時本機的 `build\github_repo_backup_x64.exe`（SHA256 `831CF408A2FA3B9DFFB48B9580EDBADBC94E0E7F142D857BAE76BFE55DA1D97B`，未簽章版本）。

結果：**未發現木馬行為。**

| 項目 | 結果 |
|---|---|
| 網路 | exe 未匯入網路函式庫；連線透過外部 `gh`、`git` |
| exe 內網址 | `github.com` 與版權頁的 `web.ija.one` |
| 鍵盤側錄、程序注入 | 未發現 |
| 剪貼簿 | 只寫入（Clone URL、登入驗證碼），不讀取 |
| GitHub token | 由 `gh auth token` 取得，只以環境變數傳給子程序，不寫檔、不記錄 |
| 開機自啟 | 勾選時才寫入 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` |

### 會改動或刪除資料的功能

- 刪除 GitHub 專案（兩次確認）、改公開狀態、改名（確認後執行）。
- 備份超過保留份數時，直接永久刪除舊 `.7z`。
- 授權超過設定天數，自動登出全部帳號。

### 風險（非木馬行為）

- 工具名稱（`gh`、`git`）原以 `SearchPathW(0, ...)` 尋找，程式所在資料夾優先（**已於 2026-12-27 修正為僅搜尋 `PATH` 與指定完整路徑**）。
- 備份工具若以自簽憑證簽章或未簽章，Windows SmartScreen 仍可能提示未知發行者。

### 未檢查

- Trend Micro Apex One 手動掃描（本機目前由 Windows Defender 進行實機掃描：`MpCmdRun -Scan -ScanType 3` 針對 `v20261227_230647` 結果為 `found no threats`，`ExitCode=0`；已簽署自簽憑證 `CN=GitHubRepoBackup Self-Signed`，指紋 `0B8F7C551F25B3B9022449E38E62AE59BA2590B5`，含 DigiCert SHA256 時間戳記，SHA256 `65f547938e301565669c434cb66b59a951fd9e969997488a8fa6f3f4ae799c52`）。
- GitHub Release 上的執行檔，以及 `gh`、`git`、`7z` 本身。
