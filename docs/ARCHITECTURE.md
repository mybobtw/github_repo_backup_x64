# 架構與程式碼分析

本文整理 `github_repo_backup_x64` 專案的檔案結構、建置方式、執行模型、各模組職責與實作細節。依專案慣例，Markdown 文件統一置於 `docs\` 目錄。

---

## 1. 專案定位與檔案結構

`github_repo_backup_x64` 是一個原生 Windows 桌面應用程式，以單一主要原始檔搭配 Win32 API 實作，透過呼叫外部 CLI 工具（`gh`、`git`、`7z` / `7za` / `7zr`）完成 GitHub 專案清單取得、複製與 `.7z` 壓縮備份，並支援排程與系統匣常駐。

| 檔案 / 目錄 | 用途說明 |
| --- | --- |
| `src\main.cpp` | 核心程式（約 2000 行），涵蓋 Win32 UI、XML 設定、外部程式呼叫、備份與排程邏輯 |
| `build.bat` | MSVC 建置腳本，編譯 `src\app.rc` 與 `src\main.cpp` 產出獨立執行檔 |
| `src\app.rc` | 資源腳本，嵌入圖示資源 `1 ICON "github-one.ico"`、logo 點陣圖 `2 BITMAP "bob-logo.bmp"` 與 `VERSIONINFO` 版本資源（引入由 `build.bat` 產生的 `version.h`） |
| `src\bob-logo.bmp` | 版權頁 bob.tw logo（220x220，背景已轉為視窗底色 RGB 240,240,240），由 `app.rc` 以 `2 BITMAP` 內嵌；原圖 `Bob.tw-logo.webp` 不在倉庫內 |
| `src\github-one.ico` / `src\github-one_github-one.svg` | 應用程式圖示與原始向量圖 |
| `build\github_repo_backup_x64.exe` | 建置產出的執行檔（列於 `.gitignore`） |
| `github_repo_backup_x64.xml` | 執行期設定檔，儲存路徑、保留份數、排程與已勾選專案（列於 `.gitignore`） |
| `docs/README.md` | 使用說明與設定欄位文件 |
| `docs/REQUIREMENTS.md` | 需求清單與目前實作狀態 |
| `docs/ARCHITECTURE.md` | 架構與程式碼分析文件 |
| `docs/CHANGELOG.md` | 專案異動與建置紀錄 |

---

## 2. 建置與相依關係

透過 `build.bat` 使用 Visual Studio 2022 Build Tools（`vcvars64.bat`）編譯：

0. 建置前產生 `build\version.h`：`BUILD_VER_STR`（`YYYYMMDD_HHMMSS`）與 `BUILD_VER_NUM`（`年,月日,時分,秒`），建置後刪除（列於 `.gitignore`）。
1. `rc /nologo /i build /fo build\app.res src\app.rc` 編譯圖示與版本資源 `build\app.res`。
2. `cl /nologo /EHsc /std:c++17 /utf-8 /O2 /MT /W4 /DUNICODE /D_UNICODE src\main.cpp build\app.res /Fo:build\main.obj /Fe:build\github_repo_backup_x64.exe /link /MACHINE:X64 /MANIFEST:EMBED /SUBSYSTEM:WINDOWS ...`
   - 於 `main.cpp` 加上 `#ifndef _WIN64` 編譯期防呆，搭配 `/MACHINE:X64` 明確鎖定 64 位元（x64）目標。
   - 採用 `/MT` 靜態連結 C 執行階段，目標機器無需另裝 VC++ 可轉散發套件。
   - 連結系統函式庫：`user32.lib`、`gdi32.lib`、`comctl32.lib`、`shell32.lib`、`ole32.lib`、`advapi32.lib`、`comdlg32.lib`。
   - 透過 `#pragma comment(linker, ...)` 啟用 `Microsoft.Windows.Common-Controls` 6.0.0.0；`/MANIFEST:EMBED` 將 manifest（`asInvoker`、Common Controls v6）內嵌於 exe，單獨散佈 exe 也有視覺樣式。
   - 除 `Msftedit.dll`（於執行期以 `LoadLibraryW` 載入 RichEdit 控制項）外，無其他第三方 C++ 函式庫相依。
3. 簽章：`CurrentUser\My` 有 `GitHubRepoBackup Self-Signed` 憑證時，以 `signtool`（SHA256、DigiCert 時間戳記）簽署 exe，簽章失敗回傳 exit code 1；找不到憑證只警告，不簽章。自簽憑證不受其他電腦信任。版本資源另含 `CompanyName`、`LegalCopyright`、`Comments`。
4. 簽章後以 `certutil` 產生 `build\github_repo_backup_x64.exe.sha256`（`sha256sum` 格式）；失敗時刪除舊檔並回傳 exit code 1。

---

## 3. 核心架構與執行模型

整體採用 **「Win32 GUI 主執行緒 + 背景 `std::thread` 執行外部 CLI + 自訂視窗訊息回傳 UI」** 的架構：

```mermaid
flowchart TD
    Main["Win32 主執行緒 (Proc / wWinMain)"] -->|std::thread detach| Auth["CheckAuth / Login / Logout (gh auth)"]
    Main -->|std::thread detach| Repos["ListRepos (gh repo list)"]
    Main -->|std::thread detach| Env["EnvScan (版本與磁碟檢查)"]
    Main -->|std::thread detach| Bak["Backup / Prune (gh repo clone + 7z)"]
    Main -->|WM_TIMER 每 20 秒| Sched["SchedTick 排程檢查"]

    Auth -->|PostMessageW WM_AUTH / WM_CODE / WM_SAVE / WM_LOG| Main
    Repos -->|PostMessageW WM_REPOS / WM_LOG| Main
    Env -->|PostMessageW WM_ENVROWS / WM_AUTH| Main
    Bak -->|PostMessageW WM_LOG / WM_DONE| Main
    Sched -->|符合條件| Bak
```

### 自訂視窗訊息（`main.cpp` 第 44 行）

| 訊息 | 用途 | 傳遞資料 |
| --- | --- | --- |
| `WM_LOG` (`WM_APP + 1`) | 附加一行訊息到「執行記錄」頁 | `LPARAM`：`new wstring*`（由 `Proc` 釋放） |
| `WM_DONE` (`WM_APP + 2`) | 通知備份結束，解除忙碌狀態並視情況顯示系統匣氣球通知 | 無 |
| `WM_REPOS` (`WM_APP + 3`) | 更新「專案備份」頁的 ListView 專案清單與勾選狀態 | `LPARAM`：`new std::vector<wstring>*` |
| `WM_AUTH` (`WM_APP + 4`) | 更新右上角登入狀態文字與登入／登出按鈕標題 | `LPARAM`：`new wstring*` |
| `WM_ENV` (`WM_APP + 5`) | 啟動後觸發初始環境檢查、登入驗證與專案清單載入 | 無 |
| `WM_CODE` (`WM_APP + 6`) | 複製 GitHub Device Flow 授權碼至剪貼簿並切至記錄頁 | `LPARAM`：`new wstring*` |
| `WM_SAVE` (`WM_APP + 7`) | 觸發 `SaveSettings()` 將目前狀態寫入 XML | 無 |
| `WM_TRAY` (`WM_APP + 8`) | 處理系統匣圖示雙擊還原與右鍵選單（開啟／結束） | `LOWORD(lParam)` 滑鼠事件 |
| `WM_ENVROWS` (`WM_APP + 9`) | 更新「環境需求」頁 4 欄檢查結果清單 | `LPARAM`：`new std::vector<std::array<wstring, 4>>*` |

---

## 4. 主要模組職責（`main.cpp`）

### 4.1 進入點與單一實例管理（`wWinMain`，L888–L908）
- 建立具名互斥鎖 `github_repo_backup_x64_SingleInstance`；若 `ERROR_ALREADY_EXISTS`，以 `FindWindowW(L"github_repo_backup_x64", 0)` 找到既有視窗並送出 `WM_TRAY` 喚回前景。
- 將 `g_ini` 設為與 exe 同目錄同主檔名的 `.xml`；若偵測到舊檔名 `backup_settings.xml` 且新檔尚不存在，自動更名沿用。
- 檢查命令列是否含 `/tray`：若同時已啟用排程（`g_schEn`），啟動時不顯示主視窗，直接呼叫 `TrayAdd()` 常駐於系統匣。

### 4.2 UI 與自繪控制項（L487–L576、L657–L754）
- **佈景主題**：所有色票集中於 `THEMES` 表（`struct Theme`，含 `isDark`）；狀態色由 `CRun()` / `CWarn()` / `CStop()` 依 `isDark` 決定，實色底上的文字由 `OnColor()` 依亮度選黑或白，深色邊框為白色 10% 疊在卡片色上，其他淡色以 `Mix()` 從主題色推算。`ApplyTheme()` 更新筆刷、清單、RichEdit 後整窗重繪。
- **自繪**：`PaintMain()` 畫標題、卡片、輸入框與清單外框、版權頁 logo；`TabProc` 畫頁籤；`DrawItem` 畫按鈕、下拉項目、選單、排程時間；`CtlProc` 追蹤懸停並自繪核取方塊與下拉選單；`ListProc` 自繪清單標題列。圓角用 GDI+，以 `Buffered()` 雙緩衝。
- **系統外觀的處理**：深色標題列用 `DwmSetWindowAttribute`；捲軸用 `SetWindowTheme(DarkMode_Explorer)`；清單格線（`DrawGrid`）畫於 `CDDS_POSTPAINT`；核取方塊由 `SetCheckImages()` 提供依主題與 DPI 產生的狀態圖示清單（`LVSIL_STATE`，順序：未勾選、已勾選），套用主題、DPI 改變及 `ListProc` 收到系統佈景／色彩／DPI 訊息時重建，舊清單隨即銷毀（勾選狀態與點擊仍由系統處理）；時間選擇器深色時由 `DtpProc` 轉換像素顏色；logo 在深色主題加淺色襯底。
- **高 DPI**：per-monitor v2；尺寸經 `S()` 縮放，`ApplyDpi()` 於建立與 `WM_DPICHANGED` 時重建字型。
- **五個分頁（由 `g_pg[5]` 管理顯示切換）**：
  1. **專案備份（index 0）**：`WC_LISTVIEWW`（`LVS_EX_CHECKBOXES | LVS_EX_FULLROWSELECT`，`NM_CUSTOMDRAW` 依公開狀態著色：公開紅、私人綠、內部藍）顯示「序號」「專案名稱（雙擊改名）」「公開狀態（勾選＝公開）」三欄；公開狀態以 `☑ 公開／☐ 私人` 呈現，`NM_CLICK` 點該格只切換待套用值（`g_visNew`），`NM_DBLCLK` 點名稱格以 `BeginEdit()` 就地編輯（`g_nameNew`），待套用的格子以黃底標示；`LVN_COLUMNCLICK` 點標題由 `SortRepos()` 排序（名稱或公開狀態，勾選與待套用值隨列重排、序號重編）；按橘色「設定」鈕（`IDC_VIS_SET`）並確認後，`ApplyJobs()` 於背景先執行 `gh repo edit <repo> --visibility <v> --accept-visibility-change-consequences`，再執行 `gh repo rename <新名> -R <舊全名> --yes`，最後呼叫 `ListRepos()` 重新載入（勾選框在序號欄；名稱在 subitem 1，`CheckedNames()` 由此欄讀取；狀態在 subitem 2），搭配重新整理、全選、全不選、開始備份、停止按鈕。
  2. **設定（index 1）**：備份資料夾（含 `SHBrowseForFolderW` 瀏覽按鈕）、`git` / `gh` / `7z` 路徑（各有「瀏覽…」按鈕，以 `GetOpenFileNameW` 選 `.exe`）、授權有效天數（1–365）、保留備份份數（1–999）、開機自動啟動核取方塊、儲存設定、檢查環境。
  3. **執行記錄（index 2）**：`RICHEDIT50W`（`Msftedit.dll`），啟用 `EM_AUTOURLDETECT` 與 `EN_LINK`，在 `WM_NOTIFY` 攔截滑鼠左鍵放開事件並用 `ShellExecuteW` 開啟 `https://` 網址；切至該頁時強制 `EM_SCROLLCARET` 與 `RedrawWindow`。
  4. **排程（index 3）**：啟用排程核取方塊、頻率（每日／每週）、星期（週一～週日）、時間（`SysDateTimePick32`，格式 `HH:mm`）、下次執行時間預覽文字、立即執行備份按鈕。
  5. **環境需求（index 4）**：4 欄 `WC_LISTVIEWW`（項目、用途、狀態、版本／位置／說明），切入該頁或點擊「重新檢查」時觸發 `StartEnvScan()`。
  6. **備份記錄（index 5）**：`WC_LISTVIEWW`（`LVS_EX_CHECKBOXES | LVS_EX_FULLROWSELECT`，可多選）列出備份資料夾內的 `.7z`。`RefreshHistory()` 掃描目錄後交給 `FillHistory()` 排序並填入，於切頁、手動重新整理與 `WM_DONE` 時呼叫。預設排序為「專案名稱 A→Z、備份時間舊到新」；`LVN_COLUMNCLICK` 點標題切換主排序與升降（標題顯示 `HDF_SORTUP/DOWN` 箭頭），同值時仍依專案名稱、時間。`NM_CUSTOMDRAW` 依專案名稱以 7 色循環著底色。按鈕：重新整理、全選、全不選、開啟備份資料夾、刪除所選（亦可按 Delete 鍵）；`DeleteHistory()` 確認後以 `SHFileOperationW`（`FOF_ALLOWUNDO`）將已勾選檔案移到資源回收筒。
  7. **版權（index 6）**：三列：「作　　者：嘸用」、「授權說明：」（`SysLink`，兩行，連到 `https://web.ija.one`）、「專案網址：」（`SysLink` 連到 `https://github.com/mybobtw`）；右下角顯示 bob.tw logo（`bob-logo.bmp`，`app.rc` 內嵌 `BITMAP` 資源 id 2，`IDC_CR_PIC`）；連結使用 `ICC_LINK_CLASS`，`NM_CLICK` / `NM_RETURN` → `ShellExecuteW`。標籤欄寬以 `GetTextExtentPoint32W` 量測，內容欄左移 14px 留間距。頁籤寬度 72 → 64 以容納 7 個頁籤。
- **全域頂部列**：不屬於任何分頁，常駐顯示認證狀態 `IDC_AUTH`、桃紅色 `登入 GitHub` / `登出 GitHub` 按鈕（`IDC_LOGIN`）與 Logo 圖示（`IDC_LOGO`）。

### 4.3 XML 設定讀寫（L74–L202）
- 不使用第三方 XML 解析器，自行實作 `ToU8` / `FromU8`（UTF-8 與 UTF-16 轉換）、`Esc` / `Unesc`（跳脫 `&`、`<`、`>`）與 `Tag()` 標籤擷取。
- `LoadSettings()`（L168–L202）載入設定、夾擠數值範圍（`keepCount` 1–999、`authDays` 1–365 等）並套用至 UI 與 `ApplyAutoStart()`。
- `SaveSettings()`（L129–L167）先以 `SyncChecked()` 把清單上的勾選併回 `g_checked`（清單上看得到的列以畫面為準，看不到的保留；一律使用原名 `g_nameOrig`）、規範數值範圍後輸出為 UTF-8 XML。只有「該帳號清單抓取成功但沒有該專案」時，`WM_REPOS` 才移除該勾選。

### 4.4 外部程式執行與 GitHub 驗證（L205–L252、L370–L435）
- `Run(cmd, out, timeoutMs, abortOnStop)`：以匿名管線導向 stdout/stderr，stdin 接 `NUL`，用 `CREATE_NO_WINDOW` 隱藏視窗執行子程序；以 `PeekNamedPipe` 加 50 ms 輪詢讀取輸出。逾時（預設 120 秒；備份用 60 分鐘）回傳 `-2`，`abortOnStop` 且 `g_stop` 時回傳 `-3`。子程序以 `CREATE_SUSPENDED` 建立、納入 Job Object 後才恢復執行，停止或逾時以 `TerminateJobObject` 終止整棵子程序樹（`gh` → `git` → `git-remote-https`），並最多等 5 秒讓其全部結束；正常結束時先解除 `KILL_ON_JOB_CLOSE` 再關閉 handle，不影響仍需存活的背景程序。本程式結束或當掉時，執行中的子程序樹會一併終止。`Login()` 不納入 Job。
- `CheckAuth(gh)`（L229–L252）：執行 `gh auth status -h github.com`。若已登入且 `now - g_authTime > Ttl()`（預設 7 天），自動執行 `gh auth logout -h github.com` 清除憑證並要求重新授權。
- `Login(gh)`（L391–L425）：以非阻塞方式讀取 `gh auth login -h github.com -p https -w` 的輸出串流並即時寫入記錄；解析到 `code (...)` 後發送 `WM_CODE` 複製到剪貼簿並開啟 `https://github.com/login/device`；登入成功後更新 `g_authTime` 並自動呼叫 `ListRepos(gh)`。
- `Logout(gh, acct)`：執行 `gh auth logout -h github.com -u <帳號>`，重設 `g_authTime`。
- `ListRepos(gh)`（L370–L389）：執行 `gh repo list --limit 1000 --json nameWithOwner,visibility --jq ".[]|[.nameWithOwner,.visibility]|@tsv"`，將 `public` / `private` / `internal` 對應為「公開」「私人」「內部」。

### 4.5 環境檢查與版本驗證（L255–L368）
- `FindTool()`（L255–L264）：若輸入含路徑分隔符則以 `fs::exists` 檢查，否則透過 `SearchPathW` 搜尋；若找不到則依序嘗試備選路徑（7-Zip 支援 `Program Files`、`Program Files (x86)` 及獨立版 `7za`、`7zr`）。
- `CheckEnv()`（L265–L301）：驗證 `git`、`gh`、`7z` 是否存在，將 `git` 所在目錄附加到當前行程的 `PATH`（供 `gh` 呼叫），並於備份資料夾試寫 `.write_test` 暫存檔及檢查剩餘空間（低於 1 GB 提示警告）。
- `EnvScan()`（L321–L367）：於背景執行緒檢測 `gh --version`、`git --version` 及無參數執行 `7z` 取得版本文字，透過 `ParseVer()` 與 `VerLess()` 比對已驗證版本（`VER_GH{2,106,1}`、`VER_GIT{2,56,1}`、`VER_7Z{26,6}`），低於該版本顯示 `⚠ 版本偏舊` 而不阻擋使用；同時整理登入剩餘天數、資料夾可寫性與磁碟可用空間。

### 4.6 備份與舊檔清理（L438–L484、L579–L598）
- `StartBackup(sched)`（L579–L598）：確認未在執行中（`!g_run`）、已有勾選專案、`CheckEnv` 通過且未逾期登入後，儲存設定、鎖定按鈕（`SetBusy(true)`）並啟動 `Backup` 背景執行緒。
- `Backup()`（L455–L484）：逐一處理勾選的 `<owner>/<name>`：
  1. 建立暫存路徑 `<outDir>\_tmp_<owner>\<name>`，執行 `gh repo clone`。
  2. 先壓縮到 `_tmp_<owner>\~.7z`（`7z a -t7z -mx=5`），完成後才改名為 `<outDir>\<YYYYMMDD_HHMMSS>_<owner>@<name>.7z`，中途結束程式也不會留下半成品。
  3. 清除暫存目錄 `_tmp_<owner>`。
  4. 呼叫 `Prune(outDir, FileTag(full), g_keep)`：只處理檔名嚴格符合 `YYYYMMDD_HHMMSS_<owner>@<name>.7z` 的檔案，依時間由新到舊排序並刪除超出 `g_keep` 份數的舊檔。舊檔名（不含 owner）一律不刪。
  5. 每處理完一個專案即輸出 `進度：成功 X / N`；若使用者按下停止（`g_stop`），立即終止目前的 `gh` / `7z` 子程序並中止迴圈；壓縮失敗、逾時或被停止時，半成品隨暫存目錄一併刪除。

### 4.7 排程、系統匣與開機啟動（L62–L71、L599–L654）
- `SchedTick()`（L619–L629）：由 `WM_TIMER`（每 20,000 ms）觸發，更新「下次執行」顯示文字（`UpdateNext`），並在排程啟用且非執行／登入狀態時檢查：
  - 頻率條件：每日，或每週且 `wDayOfWeek == (g_schDay + 1) % 7`（將 `0=週一..6=週日` 對應到 Windows `SYSTEMTIME` 的 `0=週日..6=週六`）。
  - 防重複條件：當天尚未成功啟動（`g_lastRun`）且當天尚未嘗試過（`g_lastTry`，避免失敗後同日無限重試）。
  - 時間條件：目前時分已達或超過設定時間（含開機補跑邏輯）。
- `ApplyAutoStart()`（L62–L71）：讀寫登錄檔 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 鍵值 `github_repo_backup_x64`（內容為 `"<exe路徑>" /tray`），並一律先刪除舊名稱 `github_Backup`。
- 關閉行為（`WM_CLOSE`，L879–L882）：若已啟用排程且非從系統匣選單點選「結束」（`!g_quit`），則儲存設定、隱藏主視窗並加入系統匣（`TrayAdd`），顯示氣球提示繼續待命。

---

## 5. 實作特點與觀察細節

- **輕量化單檔設計**：無外部程式庫依賴，所有 Win32 控制項佈局、自繪、XML 讀寫與背景工作均集中於 `main.cpp`，便於快速編譯與單檔發佈。
- **執行緒與狀態同步**：跨執行緒共用的狀態旗標（`g_authOk`、`g_logging`、`g_authTime`、`g_schEn`、`g_keep`、`g_run`、`g_stop` 等）皆使用 `std::atomic`；呼叫背景執行緒時由主執行緒先行複製控制項文字（如 `GetText(hGh)`），避免背景直接存取 Win32 視窗控制項。
- **可留意的邊界情況**：
  1. **重複切頁觸發掃描**：`ShowPage(4)`（L493）與 `IDC_ENV_REFRESH` 每次都會直接建立新的 `EnvScan` 背景執行緒；若短時間內反覆切換到「環境需求」分頁，可能會有數個掃描執行緒同時進行並先後送出 `WM_ENVROWS` 覆寫清單。
  2. **備份檔名含 owner（已處理）**：檔名為 `..._<owner>@<name>.7z`、暫存目錄為 `_tmp_<owner>`，不同帳號的同名專案不再互相覆蓋或清理。升級前的舊檔名不含 owner，不會被 `Prune()` 清理，備份記錄頁中自成一組。
  3. **7-Zip 版本取得方式**：`EnvScan()`（L344）執行 7-Zip 時傳入空參數 `L""`，依賴 `7z.exe` / `7za.exe` / `7zr.exe` 無參數執行時於首行輸出版本資訊的慣例；若使用輸出格式不同的相容替代工具，可能影響 `ParseVer()` 的版本判定。

## 5. 後續新增模組（本節行號不固定，請以原始碼為準）

- **多帳號**：`CheckAuth` 解析 `gh auth status` 取得所有已登入帳號（`Accts()`）；`ListRepos` 對每個帳號各跑一次 `gh repo list` 後合併；操作某專案前以 `TokForRepo(gh, owner/repo)` 取得該 owner 的 token（`gh auth token -u`），經 `TokGuard` 以環境變數 `GH_TOKEN` 只傳給該次子行程，不更動 gh 全域作用中帳號。清單列依帳號著色（≥2 個帳號時）。
- **記錄檔**：`Log()` 同時呼叫 `LogToFile()`，追加到 `<exe 資料夾>\logs\YYYYMMDD.log`（UTF-8，行首 `[HH:MM:SS]`，mutex 保護）。
- **停止備份**：「執行記錄」頁的 `IDC_STOP2` 與專案頁的 `IDC_STOP` 同設 `g_stop`；`SetBusy()` 統一啟用／停用。
- **開啟網頁欄**：清單第 3 欄，`NM_CLICK` 子項 2 以 `ShellExecuteW` 開 `https://github.com/<owner/repo>`。
- **Release 執行檔**：`ListRepos` 取得 `latestRelease`，`RelScan` 背景查詢 assets（`.exe`/`.msi`），結果 `WM_APP + 22` → `g_rel` → 清單第 5 欄；`IDC_REL` 確認後由 `RelDownload` 以 `gh release download -p` 下載。
- **上次更新欄**：清單第 6 欄（子項 5）。`ListRepos` 在同一次 `gh repo list` 取得 `pushedAt`，由 `LocalDate()` 轉成本地時間 `YYYY-MM-DD HH:mm`，經 `WM_REPOS` 清單列第三段傳給 UI，存於 `g_pushed`（與 `g_nameOrig` 同索引，`SortRepos()` 一併重排）。沒有日期者顯示「—」，排序時固定排最後；時間相同依名稱。
- **Ctrl／Shift 勾選**：清單的 `NM_CLICK` 依 `uKeyFlags` 處理；Ctrl 切換該列勾選，Shift 從起點列勾選到該列。起點以專案名稱記錄，排序後仍有效。
- **Clone URL 欄**：清單第 7 欄（子項 6，不可排序）。`CloneUrl()` 由 `nameWithOwner`（`g_nameOrig`）組出 `https://github.com/<owner>/<repo>.git`，不另呼叫 `gh`；`WM_REPOS`、`SortRepos()`、改名成功（`WM_APP + 23`）時填入。其後第 8 欄（子項 7）為複製圖示（Segoe MDL2 Assets `U+E8C8`，寬 44，置中 `LVCFMT_CENTER`）。畫面上以 `ListView_SetColumnOrderArray` 將子項 7 排在子項 6 前面，子項編號不變。`NM_CLICK` 子項 6、7 以 `CopyText()`（與登入驗證碼共用）複製到剪貼簿並 `Log()`，再由 `ShowTip()` 在游標旁顯示追蹤式 tooltip（成功／失敗訊息），計時器 ID 2 於 1.5 秒後由 `HideTip()` 關閉。欄寬固定 360（96 DPI）；名稱欄寬為 `max(min(可用寬, 360), 可用寬 − 360)`，不足時橫向捲動。
- **刪除專案**：`IDC_DEL` → 兩次確認 → `SetBusy(true)`、切到「執行記錄」→ 背景 `DeleteJobs` 逐一執行 `gh repo delete <owner/repo> --yes` → 結束後 `ListRepos`、`WM_DONE`，並以 `WM_APP + 21` 回報摘要；缺 `delete_repo` 時可選擇以 `Login`（`g_loginDel`，加 `-s delete_repo`）授權。
- **單一執行個體**：`wWinMain` 以 `Local\github_repo_backup_x64_SingleInstance` mutex 判斷，重複開啟時提示並喚回既有視窗。
- **建置**：只用 `build.bat`（cmd），不使用 PowerShell。
- **通知**：`Notify(msg)` 沒有系統匣圖示時先補上再顯示氣球（僅 UI 執行緒呼叫）；用於排程略過、略過未登入帳號的專案、授權到期前提醒（每天最多一次）。點通知或雙擊圖示會還原視窗。
- **排程補跑**：排程因未登入、授權逾期或沒有可備份的專案而略過時設 `g_authSkip`；`WM_AUTH` 確認已登入後清除 `g_lastTry`，當天補跑。
- **改名後的勾選**：`ApplyJobs` 改名成功才送 `WM_APP + 23`（`舊全名\t新全名`），由 UI 執行緒替換 `g_checked` 與 `g_nameOrig`。
- **`WM_REPOS` 參數**：`LPARAM` 為清單列；`WPARAM` 為清單抓取成功的帳號（`new std::vector<wstring>*`，可為 0），由 `Proc` 釋放。
