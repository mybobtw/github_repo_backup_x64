# github_Backup

備份自己 GitHub 專案的 Windows 小程式。可勾選要備份的專案，每個專案壓縮成 `.7z`。

- 原生 Win32 程式，用 MSVC 編譯，介面為正體中文。
- 靠外部工具 `gh`、`git`、`7z` 運作，程式本身不存 token。

## 功能

- 列出你帳號下的專案（含私人專案），有標題列：「專案名稱」「公開狀態」（公開／私人／內部），可勾選、全選、全不選。
- 備份檔名：`YYYYMMDD_HHMMSS_專案名稱.7z`，例如 `20261213_095251_my-repo.7z`。每次備份都是新檔，不會覆蓋。
- 每個專案只保留最新 N 份備份（預設 7，可在設定頁調整），超過的舊檔在備份成功後自動刪除；只會刪除檔名完全符合 `YYYYMMDD_HHMMSS_專案名稱.7z`（或舊格式 `YYYYMMDD_專案名稱.7z`）的檔案。
- 程式內登入／登出 GitHub（右上角按鈕，每個頁籤都看得到）。
- 授權逾期：超過設定天數（預設 7 天）自動登出，要求重新授權。
- 排程：每日或每週，指定時間，備份已勾選的專案。
- 系統匣：排程啟用時，關閉視窗會縮到系統匣繼續待命。
- 開機自動啟動：縮在系統匣待命。
- 啟動時檢查環境，缺工具會提示安裝指令。
- 「環境需求」頁：列出所需工具（gh、git、7-Zip）的安裝狀態與版本、GitHub 登入、備份資料夾與磁碟空間，缺少時顯示安裝指令。
- 記錄頁每個專案處理完會顯示累計進度，例如「進度：成功 3 / 10」。

## 需求

| 工具 | 用途 | 安裝 |
| --- | --- | --- |
| GitHub CLI (`gh`) | 登入、列專案、複製專案 | `winget install --id GitHub.cli` |
| Git | `gh` 複製專案時使用 | `winget install --id Git.Git` |
| 7-Zip (`7z.exe`) | 壓縮成 `.7z` | `winget install --id 7zip.7zip` |

## 使用

1. 執行 `github_Backup.exe`。
2. 按右上角「登入 GitHub」，在瀏覽器輸入程式顯示並複製好的代碼完成授權。
3. 在「專案備份」頁勾選專案，按「開始備份」。進度在「執行記錄」頁。
4. 「設定」頁可改備份資料夾（預設 `D:\GitHubBackup`）、各工具路徑、授權有效天數、開機自動啟動。
5. 「排程」頁可設定自動備份。程式需保持開啟（或縮在系統匣）才會執行；開啟時若已過排程時間且當天尚未備份，會立即補跑一次。

## 設定檔

設定存在 exe 旁、與程式同主檔名的 `github_Backup.xml`。

| 欄位 | 說明 |
| --- | --- |
| `outputDir` | 備份資料夾 |
| `gitPath` / `ghPath` / `sevenZipPath` | 工具路徑，找不到時程式會自動搜尋 |
| `authDays` | 授權有效天數，1–365 |
| `keepCount` | 每個專案保留幾份備份，1–999，預設 7 |
| `authTime` | 授權時間（Unix 秒），程式自動寫入 |
| `autoStart` | 開機自動啟動，0 或 1 |
| `schedEnabled` / `schedFreq` / `schedDay` / `schedTime` | 排程：啟用、頻率（0 每日、1 每週）、星期（0 週一 … 6 週日）、`HH:mm` |
| `lastRun` | 上次排程執行日期 `YYYYMMDD`，程式自動寫入 |
| `repos` | 上次勾選的專案 |

此檔不納入版本控制。

## 編譯

需要 Visual Studio Build Tools 2022（C++ 桌面開發工作負載）。

```powershell
powershell -File build.ps1
```

`build.ps1` 內的 Visual Studio 路徑是寫死的（`C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools`），安裝位置不同請自行修改。輸出 `github_Backup.exe`，使用靜態 C 執行階段，不需另裝 VC++ 可轉散發套件。

## 注意

- `gh auth logout` 會移除這台電腦上 `gh` 的 token，其他用 `gh` 的工具也會一起登出。
- 專案清單最多取前 1000 個，只含登入帳號自己的專案，不含組織專案。
- 同時只會執行一個程式實例，再開一次只會喚回原視窗。
