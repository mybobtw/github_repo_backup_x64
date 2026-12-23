# 安全檢查紀錄

## 2026-12-23 木馬行為檢查

範圍：`src\main.cpp`（全部 2039 行）、`src\app.rc`、`build.bat`，以及當時本機的 `build\github_repo_backup_x64.exe`（SHA256 `831CF408A2FA3B9DFFB48B9580EDBADBC94E0E7F142D857BAE76BFE55DA1D97B`，未簽章版本）。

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

- 工具名稱（`gh`、`git`）以 `SearchPathW` 尋找，程式所在資料夾優先。同資料夾若被放入假的 `gh.exe` 會被執行，並可能取得 token。exe 應放在他人無法寫入的資料夾。

### 未檢查

- 防毒掃描：Defender 因 Trend Micro Apex One 而停用，`MpCmdRun` 掃描失敗；尚未以 Trend Micro 掃描。
- GitHub Release 上的執行檔，以及 `gh`、`git`、`7z` 本身。
