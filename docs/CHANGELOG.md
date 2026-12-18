# 異動紀錄

本文件記錄 `github_backup_x64` 專案的程式修改、建置調整、文件新增與編譯驗證動作。依專案規範，Markdown 文件統一置於 `docs\` 目錄。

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

- **執行指令**：`powershell -File build.ps1`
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
