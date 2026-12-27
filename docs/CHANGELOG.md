# 異動紀錄

本文件記錄 `github_backup_x64` 專案的程式修改、建置調整、文件新增與編譯驗證動作。依專案規範，Markdown 文件統一置於 `docs\` 目錄。

---

## 2026-12-18

### 1. `Run()` 加入逾時與中止，修正備份半成品

- **異動檔案**：`main.cpp`
- **異動內容**：
  1. `Run(cmd, out, timeoutMs = 120000, abortOnStop = false)`：改以 `PeekNamedPipe` 加 50 ms 輪詢，不再 `INFINITE` 等待；逾時回傳 `-2`、因停止中止回傳 `-3`，兩者皆 `TerminateProcess`。子程序 stdin 改接 `NUL`，不再繼承 `GetStdHandle`。
  2. `Backup()`：clone 與壓縮逾時設為 60 分鐘並啟用 `abortOnStop`。按「停止」立即終止目前子程序（原為當前專案完成後才停）。壓縮失敗、逾時或被停止時刪除半成品 `.7z`；clone 被停止時刪除暫存目錄。

### 2. 建置輸出改到 `build\`

- `build.ps1` 先建立 `build\`，以 `/Fe:build\github_backup_x64.exe` 輸出；設定檔 `.xml` 與 `.manifest` 隨 exe 在 `build\`。

### 3. 程式與遠端倉庫改名 `github_backup_x64`

- 執行檔、設定檔、視窗類別、單一執行個體 mutex、開機自啟登錄值名稱皆改為 `github_backup_x64`。
- `ApplyAutoStart()` 會刪除舊名稱 `github_Backup` 的自啟值。
- 遠端倉庫由 `github_Backup` 改名為 `github_backup_x64`（私人），本機 `origin` 已更新。
- 本機資料夾 `Bak_Github_Repo` 尚未改名（工作階段占用中），待手動改為 `github_backup_x64`。

### 4. 專案清單加格線與狀態著色

- ListView 加上 `LVS_EX_GRIDLINES`。
- 以 `NM_CUSTOMDRAW` 依公開狀態著色「公開狀態」欄：公開＝紅、私人＝綠、內部＝藍。

### 5. 新增「備份記錄」頁籤

- 第 6 個頁籤（紅色），欄位：備份時間、專案、大小、檔名。
- `RefreshHistory()` 掃描備份資料夾內符合 `YYYYMMDD_HHMMSS_<name>.7z`（或舊格式 `YYYYMMDD_<name>.7z`）的檔案，由新到舊排序。
- 切到該頁、按「重新整理」、備份結束（`WM_DONE`）時更新；「開啟備份資料夾」按鈕以檔案總管開啟。
- 頁籤寬度 80 → 72，登入狀態文字右移，容納 6 個頁籤。
- 資料來源為資料夾掃描，不含失敗紀錄；舊格式檔案時間顯示 `00:00:00`。

### 6. 專案清單新增序號欄

- ListView 改為三欄：序號（含勾選框）、專案名稱、公開狀態。序號於 `WM_REPOS` 填入，由 1 起算。
- 名稱欄移到 subitem 1，公開狀態移到 subitem 2；`CheckedNames()` 與 `NM_CUSTOMDRAW` 著色同步調整。名稱欄不含序號，勾選記憶與備份不受影響。

### 7. 設定頁瀏覽按鈕與頁籤版面

- `git`、`gh`、`7z` 路徑各加「瀏覽…」按鈕（`IDC_BROWSE_GIT` / `_GH` / `_7Z`），以 `GetOpenFileNameW` 選 `.exe`；`build.ps1` 加連結 `comdlg32.lib`。
- 登入狀態文字改依最後一個頁籤右緣定位（`TabCtrl_GetItemRect`），避免與 6 個頁籤重疊；視窗預設與最小寬度 840 → 900。

### 8. 程式與遠端倉庫再次改名 `github_repo_backup_x64`

- 執行檔、設定檔、視窗類別、mutex、自啟登錄值名稱改為 `github_repo_backup_x64`；`ApplyAutoStart()` 一併清除舊名稱 `github_Backup`、`github_backup_x64` 的自啟值。
- 遠端倉庫改名為 `github_repo_backup_x64`，本機 `origin` 已更新。本機資料夾名稱未動。
- 以上各節出現的舊名稱為當時紀錄，不回改。

### 9. 排程頁儲存按鈕、變更公開狀態

- 排程頁新增「儲存設定」按鈕（`IDC_SCH_SAVE`），行為同設定頁，呼叫 `SaveSettings()`。
- 專案清單點「公開狀態」格可變更公開狀態：`NM_CLICK` → 選單 → 確認視窗（預設「否」，改公開另有警告）→ `ChangeVis()` 執行 `gh repo edit … --visibility … --accept-visibility-change-consequences` → 重新載入清單並保留勾選。備份進行中會被擋下。「內部」選項只在目前即為內部時出現。
- 欄位標題改為「公開狀態（點擊變更）」，欄寬 110 → 190。
- 此功能僅確認畫面與編譯，尚未對真實倉庫實測。

### 10. exe 內嵌版本資源

- `app.rc` 新增 `VERSIONINFO`（`#pragma code_page(65001)`），檔案版本與產品版本字串為建置時間 `YYYYMMDD_HHMMSS`，數字版本為 `年,月日,時分,秒`（每段不超過 65535）。
- `build.ps1` 建置前產生 `version.h`、建置後刪除；`.gitignore` 加入 `version.h`。
- 以檔案屬性驗證：`FileVersion` / `ProductVersion` 皆為建置時間，輸出檔名不變。

### 11. manifest 內嵌

- 原本 manifest 輸出為 exe 旁的 `.manifest` 檔，單獨散佈 exe 會失去 Common Controls v6 樣式。`build.ps1` 連結參數加 `/MANIFEST:EMBED`，exe 內含 manifest，`build\` 不再產生 `.manifest`。

### 12. 新增「版權」頁籤

- 第 7 個頁籤（灰藍色）：作者「嘸用」；授權說明「凡用於推廣 https://web.ija.one 者，形式不限，所有檔案皆可自由使用、修改與散佈。」網址以 `SysLink` 呈現，可點擊。
- 標籤欄寬依文字量測、全形空白補齊對齊；頁籤寬度 72 → 64。

### 13. 版權頁新增 GitHub 連結與標籤對齊

- 版權頁版面改為：作者、授權說明（兩行）、專案網址（`https://github.com/mybobtw`）；標籤與內容間距 14px。移除 `CrLabelGithub()`（細空白對齊）。

### 14. 其他

- 新增 `.gitignore` 後移除暫時腳本（`pw.ps1`、`shot*.ps1`）與對應規則。

---

## 2026-12-15

### 1. 明確鎖定 x64 目標與清除 `/W4` 編譯警告

- **異動檔案**：
  - `main.cpp`
  - `build.ps1`
- **異動內容**：
  1. **編譯期 x64 防呆檢查（`main.cpp` 第 2–4 行）**：
     - 加入 `#ifndef _WIN64` 與 `#error "This program requires an x64 (64-bit Windows) target."`，防止誤用 32 位元（x86）工具鏈編譯。
     - 更新頂部註解標示為 `Win32 + MSVC (x64)`。
  2. **修正型別縮窄警告（`main.cpp` `LoadSettings()` 與 `UpdateNext()`）**：
     - 在 `SYSTEMTIME.wHour` 與 `SYSTEMTIME.wMinute` 賦值處加入明確 `(WORD)` 轉型（`(WORD)g_schHour`、`(WORD)g_schMin`），消除 MSVC `/W4` 的 4 筆 `C4244`（`int` 轉 `WORD`）警告。
  3. **建置腳本調整（`build.ps1` 第 2 行）**：
     - 連結參數明確加上 `/MACHINE:X64`，鎖定 x64 映像檔輸出。
     - 編譯器警告層級由 `/W3` 提升至 `/W4`。

### 2. 重新編譯與 PE 標頭驗證

- **執行指令**：`build.bat`
- **產出檔案**：`build\github_backup_x64.exe`、`build\github_backup_x64.exe.manifest`（列於 `.gitignore`，不納入版控）
- **驗證結果**：
  - 編譯退出碼 `0`，`/W4` 層級下為 0 警告、0 錯誤。
  - 透過 `dumpbin /headers build\github_backup_x64.exe` 檢查輸出：
    - `8664 machine (x64)`
    - `20B magic # (PE32+)`
    - `6.00 subsystem version`
    - `2 subsystem (Windows GUI)`

### 3. 架構分析與異動文件

- **新增檔案**：
  - `docs/ARCHITECTURE.md`：記錄專案結構、建置相依、Win32 主執行緒／背景執行緒架構圖、自訂視窗訊息（`WM_LOG`～`WM_ENVROWS`）、各模組職責與實作觀察細節；並同步更新至最新行號與 `/W4`、`/MACHINE:X64` 建置設定。
  - `docs/CHANGELOG.md`：本異動紀錄文件。

## 15. 字級 16px
- 全域字型 14px → 16px（`CreateFontW(-16, …)`）。頁籤 64 → 80 寬、32 → 34 高；視窗預設 1020x600、最小寬 1020，避免頁籤文字與狀態文字被截斷。

## 16. 公開狀態改為勾選＋「設定」鈕
- 「公開狀態」欄改為勾選框樣式：☑ 公開／☐ 私人（「內部」不可切換）。點格子只切換待套用值，變更列以黃底標示，尚未送出。
- 新增橘色「設定」鈕：列出所有變更並確認（預設「否」，改公開另有警告）後，才逐一執行 `gh repo edit --visibility`（`ApplyVis`），完成後重新載入清單。移除原本點擊即變更的選單與 `ChangeVis()`。
- 欄位標題改為「公開狀態（勾選＝公開）」。

## 17. 專案改名
- 雙擊「專案名稱」格就地編輯（`BeginEdit` / `EditDone`，Enter 或失焦＝暫存、Esc＝取消），只能改 `owner/` 之後的名稱，限英文字母、數字、`- _ .`。變更列以黃底標示，尚未送出。
- 按「設定」鈕後一併確認公開狀態與改名；`ApplyJobs` 先改公開狀態，再執行 `gh repo rename <新名> -R <舊全名> --yes`，完成後重新載入清單，勾選狀態沿用新名稱。
- 注意：本機既有備份檔名仍是舊專案名，改名後新舊備份不會被 `Prune()` 視為同一專案。

## 18. 備份記錄可排序
- 備份記錄頁點欄位標題（備份時間／專案／大小／檔名）即可排序，再點一次反向；標題顯示排序箭頭（`LVN_COLUMNCLICK`、`HDF_SORTUP/DOWN`）。預設為備份時間，新到舊；大小依實際位元組比較，文字欄不分大小寫。重新整理後保留目前排序。

## 19. 備份記錄可勾選並刪除
- 備份記錄清單加上勾選框（`LVS_EX_CHECKBOXES`），新增「全選」「全不選」「刪除所選」鈕；清單 Delete 鍵同樣刪除已勾選項目。
- 刪除前列出檔名（最多 10 筆）並確認（預設「否」），以 `SHFileOperationW` + `FOF_ALLOWUNDO` 移到資源回收筒，可還原；備份進行中不可刪除。排序或重新整理時保留勾選。
- 「備份時間」欄寬 170 → 200，避免被勾選框擠截。

## 20. 備份記錄預設排序
- 預設排序改為：第一排序「專案名稱」（A→Z，不分大小寫），第二排序「備份時間」（舊到新）。點其他欄位標題時為主排序，同值時仍依專案名稱、備份時間（舊到新）。

## 21. 備份記錄依專案著色
- 欄位標題「專案」改為「專案名稱」。
- 不同專案名稱以不同底色顯示（7 色循環，依名稱 A→Z 編號，`NM_CUSTOMDRAW`），同專案的多份備份同色，相鄰專案不同色。

## 22. 版權頁 logo
- 版權頁右下角加入 bob.tw logo（來源 `Bob.tw-logo.webp`，縮成 220x220 的 `bob-logo.bmp`，由 `app.rc` 以 `BITMAP` 資源內嵌，`STATIC`＋`SS_BITMAP` 顯示，`IDC_CR_PIC`）。不需外部圖檔或額外解碼元件（Win32 不內建 WebP，故預先轉 BMP）。
- logo 底色轉為視窗底色（RGB 240,240,240），與版權頁背景融為一體；轉檔時依背景色校正通道、近白像素直接設為底色，深色與藍色筆畫維持原色。

## 23. 專案清單可排序
- 專案備份頁點「專案名稱」「公開狀態」標題即可排序，再點一次反向，標題顯示排序箭頭（`LVN_COLUMNCLICK`、`SortRepos()`）。公開狀態依 公開 → 私人 → 內部 排，同狀態依名稱 A→Z。
- 排序時勾選狀態、待套用的改名與公開狀態變更一起跟著該列移動，序號重新編號；重新整理後沿用目前排序。

## 24. 專案清單「開啟網頁」欄
- 專案名稱與公開狀態之間新增「開啟網頁」欄（藍色文字），點該格以預設瀏覽器開啟 `https://github.com/<owner>/<repo>`（用原名稱，待套用的改名不影響）。該欄不可排序。

## 25. 多 GitHub 帳號
- 可同時登入多個帳號：右上角按鈕登入後變「帳號管理」，選單可「新增帳號…」（`gh auth login`，在瀏覽器授權）或「登出 <帳號>」（`gh auth logout -u`）。狀態列列出全部帳號。
- 帳號由 `gh auth status` 解析；專案清單逐帳號以 `gh repo list` 取得後合併（專案全名 `owner/repo` 的 owner 即所屬帳號）。
- 每次 `gh` 呼叫以 `gh auth token -u <帳號>` 取得 token，經 `GH_TOKEN` 環境變數只傳給該子程序（`Run()` 的 `t_tok`／`TokGuard`），不更動 `gh` 全域 active account。備份（`gh repo clone`）、改名、公開狀態變更都依專案 owner 選帳號。
- 授權有效天數仍是單一時間戳：逾期時全部帳號一併登出；新增帳號會重算起點。
- 限制：兩個帳號若有同名專案，備份檔名（`YYYYMMDD_HHMMSS_專案名.7z`）會相同，保留份數也會混算。

## 26. 多帳號顯示
- 右上角狀態列：多帳號時改為「● 帳號1、帳號2」（省略「已登入」以完整顯示），並加寬文字區。
- 專案清單：登入兩個以上帳號時，依所屬帳號（owner）給序號／名稱／開啟網頁欄不同底色（藍、橘、紫、綠循環）；公開狀態欄仍依公開／私人著色，待套用變更仍為黃底。單一帳號不著色。

## 27. 驗證碼顯示
- 登入時右上角文字由「● 輸入代碼：XXXX-XXXX（已複製）」改為「● 驗證碼 XXXX-XXXX」，避免被截斷；代碼仍會自動複製到剪貼簿。

## 28. 未登入提示簡化
- 右上角未登入時只顯示「● 未登入」，移除會被截斷的「（請按「登入 GitHub」）」。

## 29. 記錄寫入檔案、備份開始立即顯示
- 所有 `Log()` 訊息同時追加寫入 `<程式資料夾>\logs\YYYYMMDD.log`（UTF-8，每行加 `[HH:MM:SS]`），`logs/` 已加入 `.gitignore`。
- 按「開始備份」後立即寫入並顯示「開始備份：共 N 個專案 → 資料夾」，再切到「執行記錄」頁。
- 「執行記錄」頁首次顯示常是空白（記錄框未繪製；切到別頁再切回就正常）。已在 `ShowPage(2)` 加上 `Layout()`、`UpdateWindow(hTab)`、並於稍後以隱藏再顯示重繪一次；此修正尚未能以截圖確認。

## 30. 執行記錄頁的「停止備份」
- 「執行記錄」頁左下新增紅色「停止備份」鈕（`IDC_STOP2`），與專案備份頁的「停止」同功能（`g_stop`），僅備份進行中可按，開始備份切到記錄頁後可直接停止。記錄框高度相應縮短。

## 31. 刪除專案、單一執行個體防呆、改用 build.bat
- 專案備份頁新增深紅「刪除專案」鈕（`IDC_DEL`）：刪除已勾選專案（`gh repo delete <owner/repo> --yes`，以該專案所屬帳號的 token 執行），兩次確認（預設「否」），執行期間 `SetBusy` 鎖住其他操作，完成後重新載入清單。缺 `delete_repo` 權限時於記錄提示補授權指令。尚未對真實專案實測刪除。
- 單一執行個體：mutex 改為 `Local\github_repo_backup_x64_SingleInstance`，重複開啟時跳出提示、並喚回既有視窗（含系統匣）；已以兩次啟動驗證第二個不會建立主視窗。
- 建置腳本由 `build.ps1` 改為 `build.bat`（cmd，不使用 PowerShell）；版本號取自系統日期，日期格式須為 年/月/日。

## 32. 刪除專案：結果提示與 delete_repo 授權
- 問題：未授權 `delete_repo` 時刪除失敗（HTTP 403），但結果只寫在「執行記錄」頁，專案備份頁看不到，且清單看起來沒變。
- 按「刪除專案」後自動切到「執行記錄」頁，依序記錄「開始刪除」、每個專案的刪除結果、「刪除結束」，同時寫入 logs 檔。
- 修正：刪除結束後跳出摘要視窗（成功／失敗數）；若缺 `delete_repo`，詢問是否現在授權，同意則以 `gh auth login -s delete_repo`（瀏覽器驗證碼流程，與「登入 GitHub」相同）取得權限。授權後需重新按「刪除專案」。尚未實測授權後的真實刪除。

## 33. Release 執行檔提示與手動下載
- 備份本身不下載 Release（`gh repo clone` 只含倉庫內容）。改為：專案清單新增第 5 欄「Release 執行檔」，載入清單後於背景以 `gh release view --json assets` 查詢各專案最新 Release 的 `.exe` / `.msi`，顯示「有：檔名」（綠字）、「無執行檔」或「無 Release」。
- 新增「下載 Release」鈕（`IDC_REL`）：只處理已勾選且顯示「有」的專案，確認後才下載到 `<備份資料夾>\Release執行檔\<專案>\`，過程寫入「執行記錄」；是否下載由使用者決定，備份不會自動下載。
- 「Release 執行檔」欄標題可點選排序（有 → 無執行檔 → 無 Release，同組依名稱，再點反向）；依此欄排序時，查詢結果陸續到達會即時重排。
- `ListRepos` 的 `--json` 加 `latestRelease`，只對有 Release 的專案查詢；結果以 `WM_APP + 22` 回報、存於 `g_rel`，排序時隨列顯示。已實測查詢（17 個專案中 6 個有執行檔）；下載按鈕尚未實測。

## 34. 多帳號同名備份、排程通知、勾選保留、停止整棵子程序
- 備份檔名改為 `YYYYMMDD_HHMMSS_帳號@專案名稱.7z`，暫存資料夾改為 `_tmp_帳號`，「下載 Release」的資料夾改為 `帳號@專案名稱`。兩個帳號的同名專案不再互刪備份。備份記錄頁以 `帳號/專案名稱` 顯示新檔。
- 相容性：舊版檔名不含帳號，不再自動清理（需要時請在「備份記錄」頁手動刪除），舊檔自成一組；舊的 `Release執行檔\<專案>` 資料夾不動。
- 壓縮先寫到暫存資料夾，完成才移到備份資料夾。
- 排程略過時、有勾選專案因帳號未登入而略過時、授權到期前 1 天內，跳出系統匣通知；因未登入或授權逾期而略過者，重新登入後當天補跑。剛啟動、登入狀態尚在確認時不誤判為略過。
- 勾選清單：所屬帳號未登入或清單抓取失敗的勾選會保留；重新整理不再蓋掉尚未儲存的勾選；改名成功才換成新名稱；按「刪除專案」後清單還原為備份用的勾選。
- 停止、逾時或結束程式時，終止整棵子程序（`gh`、`git`、`7z`），不再殘留 `git`。

## 35. build.bat 日期解析
- 系統短日期以星期開頭（如 `週二 2026/12/22`）時，版本號解析錯誤，`app.rc` 報 `RC2104`。現在會先略過開頭非數字的字詞。

## 36. 介面美化與佈景主題
- 右上角新增「佈景主題」下拉選單：清爽辦公（淺，預設）、護眼紙張、極簡冷灰、晨霧鼠尾草、溫潤砂岩、霧面薰衣（以上淺色），沉穩石墨、柔和深綠、午夜深藍、暖炭琥珀（以上深色）。切換立即生效，主題名稱存於設定檔 `<theme>`；舊設定檔沒有此欄位時使用預設。
- 色票集中於 `main.cpp` 的 `THEMES` 表；新增主題只要加一列。狀態色依 `isDark` 對應淺色／深色。
- 版面改為標題列、圓角頁籤、圓角卡片；按鈕、頁籤、核取方塊、下拉選單、標題列與自繪選單有懸停／按下／停用狀態；GDI+ 反鋸齒與雙緩衝。
- 字型 14px（依 DPI 縮放），數字與時間欄位用 Consolas；支援 per-monitor v2 高 DPI。視窗最小尺寸改為 1020×520（96 DPI）。
- 深色主題一併處理標題列、捲軸、清單格線與核取方塊、改名框、時間選擇器、RichEdit、連結與 logo 底色；訊息方塊與檔案對話框維持系統外觀。
- `build.bat` 加連結 `gdiplus.lib`、`uxtheme.lib`、`dwmapi.lib`。

## 37. 專案清單「上次更新」欄
- 清單最後新增「上次更新」欄，顯示最後一次推送（`pushedAt`）的本地日期 `YYYY-MM-DD`，沿用同一次 `gh repo list` 查詢，不增加呼叫次數。
- 點標題可排序，再點反向；沒有任何提交的空專案顯示「—」並固定排最後，同一天依名稱。
- 「專案名稱」欄寬相應縮減。

## 38. 原始碼移至 `src\`
- `main.cpp`、`app.rc`、`bob-logo.bmp`、`github-one.ico`、`github-one_github-one.svg` 以 `git mv` 移入 `src\`。
- `build.bat` 改由 `src\` 編譯；`version.h`、`app.res`、`main.obj` 產生於 `build\`，建置後刪除。用法不變，輸出仍為 `build\github_repo_backup_x64.exe`。

## 39. 專案清單「Clone URL」欄
- 清單最後新增「Clone URL」欄（藍色文字），顯示 `https://github.com/<owner>/<repo>.git`（與 GitHub「Code > Local > HTTPS」相同），由既有的專案全名組出，不增加 `gh` 呼叫。待套用的改名不影響，改名成功後更新。
- 點該格複製網址到剪貼簿，並在「執行記錄」寫入一行。該欄不可排序。
- 視窗較窄時清單可橫向捲動，「專案名稱」欄不因新欄縮窄；寬視窗時名稱欄讓出 360 給新欄。
- 剪貼簿寫入抽成 `CopyText()`，登入驗證碼的自動複製共用。
- 網址欄後新增複製圖示欄（Segoe MDL2 Assets `U+E8C8`），點一下即複製。

## 40. 建置自動產生 SHA256
- `build.bat` 建置成功後以 `certutil` 產生 `build\github_repo_backup_x64.exe.sha256`（`sha256sum` 格式）。
- 建置失敗時刪除舊的 `.sha256`，並回傳 exit code 1。

## 41. 「上次更新」加上時間
- 格式改為本地時間 `YYYY-MM-DD HH:mm`（24 小時制），欄寬 110 → 150。排序依到分鐘的時間，相同時依名稱。

## 42. 複製圖示置中
- 複製圖示欄改為置中對齊（`LVCFMT_CENTER`）。

## 2026-12-23

- `src\main.cpp`：複製 Clone URL 後在游標旁顯示提示訊息。
- `src\app.rc`：版本資訊加入 `CompanyName`、`LegalCopyright`、`Comments`。
- `build.bat`：建置後以 `GitHubRepoBackup Self-Signed` 憑證簽章（含時間戳記），再產生 SHA256；找不到憑證時只警告、不簽章。
- `src\main.cpp`：複製圖示欄移到「Clone URL」欄前面。

## 43. 專案清單 Ctrl／Shift 選取
- Ctrl＋點列：切換該列勾選。Shift＋點列：從上次點的列到這一列全部勾選（排序後仍以同一專案為起點）。
- 按著 Ctrl／Shift 點擊時，不會開網頁、切換公開狀態或複製網址。

## 44. 修正無簽章憑證時建置失敗
- `certutil` 找不到憑證時回傳負值，`if errorlevel 1` 判斷不到。改為 `if !errorlevel! neq 0`，找不到憑證時只警告、不簽章，並照常產生 SHA256。

---

## 2026-12-27

### 45. 模組化重構與 P0／P1 穩定性、安全性、效能全面修正
- **模組化拆分（P2）**：
  - 將原本單檔 2,055 行的 `src\main.cpp` 拆分為 `src\app.h`、`src\theme.h`、`src\theme.cpp`、`src\settings.cpp`、`src\runner.cpp`、`src\main.cpp`。
  - 將 `WM_APP + 20..23` 與 ListView 分頁／欄位索引及固定欄寬抽離為具名常數（`PageIdx`、`RepoCol`、`HistCol`、`W_COL_*`），消除 magic numbers。
  - 更新 `build.bat` 編譯所有 `.cpp` 模組並自動清除 `build\*.obj`，`/W4` 層級 0 警告通過。
- **高優先缺陷修正（P0）**：
  - `IDC_VIS_SET` / `ApplyJobs()` 補上 `g_run` 防呆、`SetBusy(true)`、切換至「執行記錄」頁與結束時 `WM_DONE`，並在 `repo edit` 與 `repo rename` 之間呼叫 `o.clear()` 避免輸出混雜。
  - 重寫 `Q()` 命令列跳脫函式以符合 Windows `CommandLineToArgvW` 規則，正確處理尾端反斜線（如 `D:\`、`D:\GitHubBackup\`）與內含雙引號；備份與下載子路徑改以 `fs::path` 組合。
  - 修正多帳號新增登入時 `WM_CODE` 誤將 `g_authOk` 設為 `false` 的問題；`Logout()` 登出單一帳號時不再誤重設其餘帳號的授權有效起點。
  - `Login()` 納入 Job Object，新增 15 分鐘逾時與手動取消機制（登入期間點擊右上角按鈕可詢問取消），避免瀏覽器未完成驗證時永久鎖死。
- **效能、資源與安全強化（P1）**：
  - 移除 `WM_REPOS` 迴圈內的 $O(N^2)$ `vector` 整份複製；`WM_RENAMED` 改為不分大小寫比對替換。
  - 專案清單 `NM_CUSTOMDRAW` 改於 `CDDS_PREPAINT` 快取單次 `Accts()`，避免每個子格重繪重複鎖 mutex。
  - 為 `EnvScan` 與 `RelScan` 加入原子世代編號（`g_envGen`、`g_relGen`），防止重複切換分頁或連按重新整理時舊任務互相覆寫或濫用 API。
  - 新增 `BgGuard`、`g_closing`、`PostSafe` / `PostOwned` 與 `CleanupThemeResources()`，補齊 `TrayAdd()` 的 `DestroyIcon`、`LVSIL_STATE` / `g_rowsIl` / `Gdiplus::Bitmap` 釋放與 `GdiplusShutdown`，確保退出時無資源洩漏與孤兒執行緒。
  - `FindTool()` 對不帶路徑的工具名改為僅搜尋環境變數 `PATH`，緩解 exe 同目錄劫持風險。
- **文件同步**：更新 `docs\ARCHITECTURE.md`、`docs\SECURITY.md` 與 `docs\CHANGELOG.md`。

### 46. 全面改寫為 Rust（x64 原生 Win32）
- **架構與工具鏈遷移**：
  - 移除舊 C++ 原始檔，改以 Rust（`x86_64-pc-windows-msvc`）搭配 `windows-sys 0.61.2`（Win32 API + GDI+ Flat API）完整 1:1 改寫為 6 個模組：`src\winapi_ext.rs`、`src\state.rs`、`src\theme.rs`、`src\settings.rs`、`src\runner.rs`、`src\main.rs`。
  - 新增 `Cargo.toml`、`.cargo\config.toml`（`+crt-static` 靜態 CRT）、`build.rs`（自動尋找 Windows SDK `rc.exe` 產生時間戳 `VERSIONINFO` 並內嵌資源）、`src\app.manifest`（Common Controls v6 + `asInvoker` + `PerMonitorV2`）與根目錄 `LICENSE`（MIT License）。
  - 更新 `build.bat` 改由 `cargo build --release --target x86_64-pc-windows-msvc --offline` 產出 `build\github_repo_backup_x64.exe` 與 `.sha256`（LTO + strip，執行檔約 765 KB，零外部執行階段 DLL 依賴）。
- **功能與加固完整保留**：
  - 完整保留 7 個分頁、10 組深／淺佈景主題、Per-Monitor DPI v2、多帳號管理、Ctrl/Shift 勾選、雙擊就地改名、公開狀態暫存與套用、Release 掃描／下載、刪除專案、Clone URL 複製＋氣泡提示、備份記錄 7 色分組與資源回收筒刪除、排程與系統匣常駐、單一執行個體防呆，以及所有 P0/P1 加固項目。
  - 新增 6 項 Rust 單元測試（`cargo test` 全數通過），驗證 `quote_arg()` Windows `CommandLineToArgvW` 往復跳脫、XML 跳脫／解析／`patch_theme`、版本比對、備份清理過濾與本地時間轉換。

### 47. 「備份記錄」頁新增複製至指定路徑功能
- 下方按鈕列新增紫色「複製到…」按鈕（`IDC_HIST_COPY`），並於清單列支援右鍵選單「複製到指定路徑…」。
- 支援點選（反白）單筆／多筆或勾選多筆備份檔，選擇目標資料夾後於背景複製並寫入「執行記錄」，內建同資料夾防呆與同名檔案覆蓋確認。

### 48. 防毒啟發式誤判降噪與修復 `RefCell` 重入閃退
- `apply_auto_start()` 改為先以 `KEY_QUERY_VALUE` 唯讀檢查 `HKCU\...\Run`，狀態已吻合時不再開啟 `KEY_SET_VALUE` 或呼叫 `RegDeleteValueW`。
- `run_cmd()` 與 `login()` 移除 `CREATE_SUSPENDED` / `ResumeThread`，改為正常建立子程序後立即納入 Job Object。
- `Cargo.toml` Release 改為 `strip = "debuginfo"`。
- 全面重構所有 `UI.with(...)` 借用範圍（`show_page`、`load_settings`、`save_settings`、`WM_REPOS`、`sort_repos`、`fill_history` 等），確保釋放 `RefCell` 借用後才呼叫 Win32 視窗訊息 API，並將 `DRAW_ACCTS` 獨立隔離、新增 `std::panic::set_hook` 記錄與提示，徹底修復真實桌面啟動時因 `NM_CUSTOMDRAW` 同步重入導致 `0xc0000409` 閃退的問題。

### 49. 修復 exFAT 磁碟上備份暫存目錄含唯讀 `.git` 檔無法刪除導致後續備份失敗
- `src\runner.rs` 新增 `remove_dir_all_force()`：遞迴清除檔案唯讀屬性（如 `git clone` 產生的 `.git\objects\pack\*.pack/*.idx/*.rev`）後再刪除，並含 3 次 100 ms 短暫鎖檔重試，解決 Rust `std::fs::remove_dir_all()` 在 exFAT 磁碟無法刪除唯讀檔導致殘留 `_tmp_<owner>` 進而讓下次 `gh repo clone` 失敗的問題。
- 新增單元測試 `remove_dir_all_force_deletes_readonly_tree` 實測驗證唯讀 `.git\objects\pack` 樹狀目錄清除。

### 50. 清理不必要檔案
- 移除未參與建置的 `src\github-one_github-one.svg`、過渡性差異檔 `docs\DIFF_*.md`、空目錄 `.claude\` 與本機測試日誌 `build\logs\`，保持倉庫精簡。
