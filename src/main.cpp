// GitHub 專案備份工具 — Win32 + MSVC (x64)。依賴外部 gh / git / 7z。設定存與程式同名的 .xml。
#ifndef _WIN64
#error "This program requires an x64 (64-bit Windows) target."
#endif
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <commctrl.h>
#include <richedit.h>
#include <shellapi.h>
#include <shlobj.h>
#include <commdlg.h>
#include <objidl.h>
#include <gdiplus.h>
#include <uxtheme.h>
#include <dwmapi.h>
#include <filesystem>
#include <fstream>
#include <sstream>
#include <string>
#include <vector>
#include <map>
#include <algorithm>
#include <cmath>
#include <functional>
#include <array>
#include <atomic>
#include <ctime>
#include <thread>
#include <mutex>

#pragma comment(linker, "/manifestdependency:\"type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'\"")

using std::wstring;
namespace fs = std::filesystem;

enum {
    IDC_TAB = 100, IDC_LIST, IDC_REFRESH, IDC_ALL, IDC_NONE, IDC_START, IDC_STOP,
    IDC_OUT, IDC_GIT, IDC_GH, IDC_7Z, IDC_BROWSE, IDC_SAVE, IDC_LOG,
    IDC_LBL1, IDC_LBL2, IDC_LBL3, IDC_LBL4, IDC_LOGO, IDC_LOGIN, IDC_AUTH, IDC_CHECK, IDC_LBL5, IDC_DAYS,
    IDC_SCH_EN, IDC_SCH_FREQ, IDC_SCH_DAY, IDC_SCH_TIME, IDC_SCH_L1, IDC_SCH_L2, IDC_SCH_L3, IDC_SCH_NEXT, IDC_SCH_NOTE, IDC_SCH_NOW, IDC_AUTOSTART, IDC_LBL6, IDC_KEEP, IDC_ENV_LIST, IDC_ENV_REFRESH, IDC_HIST_LIST, IDC_HIST_REFRESH, IDC_HIST_OPEN, IDC_BROWSE_GIT, IDC_BROWSE_GH, IDC_BROWSE_7Z, IDC_SCH_SAVE, IDC_CR_L1, IDC_CR_V1, IDC_CR_L2, IDC_CR_V2, IDC_CR_L3, IDC_CR_V3, IDC_CR_PIC, IDC_VIS_SET, IDC_HIST_DEL, IDC_HIST_ALL, IDC_HIST_NONE, IDC_STOP2, IDC_DEL, IDC_REL, IDC_THEME_L, IDC_THEME
};
std::atomic<bool> g_authOk{ false }, g_logging{ false };
std::atomic<long long> g_authTime{ 0 };            // 授權時間（Unix 秒），存於 XML
std::atomic<bool> g_schEn{ false };
std::atomic<int> g_schFreq{ 0 }, g_schDay{ 0 }, g_schHour{ 2 }, g_schMin{ 0 }, g_lastRun{ 0 };   // 排程設定，存於 XML
int g_lastTry = 0;
bool g_authSkip = false;   // 排程因未登入或授權逾期而略過：重新登入後清除 g_lastTry，當天補跑（僅 UI 執行緒使用）
std::atomic<bool> g_autoStart{ false };
bool g_tray = false, g_quit = false;   // 系統匣狀態；g_quit：使用者從選單要求結束
std::atomic<int> g_keep{ 7 };                     // 每個專案保留幾份備份，存於 XML
std::atomic<int> g_authDays{ 7 };                 // 授權有效天數，存於 XML
static long long Ttl() { return g_authDays * 86400LL; }
const UINT WM_AUTH = WM_APP + 4, WM_ENV = WM_APP + 5, WM_CODE = WM_APP + 6, WM_SAVE = WM_APP + 7, WM_TRAY = WM_APP + 8, WM_ENVROWS = WM_APP + 9, WM_LOG = WM_APP + 1, WM_DONE = WM_APP + 2, WM_REPOS = WM_APP + 3;

// ---------- 佈景主題：全部色票集中於此表，新增主題只要加一列 ----------
struct Theme {
    const wchar_t* name; bool isDark;
    COLORREF bg, card, border, text, sub, accent;   // 深色主題的邊框 = 白色 10% 疊在卡片色上
    COLORREF tab[7];                                // 各頁籤顏色（彼此不同）
    COLORREF primary, teal, purple, pink, slate;    // 按鈕色（primary＝重新整理等主要按鈕；需與狀態色有所區別）
};
static const Theme THEMES[] = {
    { L"清爽辦公（淺）", false, RGB(0xF4, 0xF6, 0xF9), RGB(0xFF, 0xFF, 0xFF), RGB(0xCB, 0xD5, 0xE1), RGB(0x1E, 0x29, 0x3B), RGB(0x47, 0x55, 0x69), RGB(0x25, 0x63, 0xEB),
      { RGB(0x25, 0x63, 0xEB), RGB(0x0D, 0x7A, 0x5F), RGB(0xB4, 0x53, 0x09), RGB(0x7E, 0x3A, 0xA0), RGB(0x0E, 0x74, 0x90), RGB(0xB2, 0x3A, 0x48), RGB(0x57, 0x63, 0x78) },
      RGB(0x25, 0x63, 0xEB), RGB(0x08, 0x7E, 0x8B), RGB(0x7C, 0x3A, 0xED), RGB(0xBE, 0x18, 0x5D), RGB(0x64, 0x74, 0x8B) },
    { L"護眼紙張（淺）", false, RGB(0xF5, 0xF3, 0xEF), RGB(0xFF, 0xFF, 0xFF), RGB(0xCB, 0xD5, 0xE1), RGB(0x29, 0x25, 0x24), RGB(0x57, 0x53, 0x4E), RGB(0x0F, 0x76, 0x6E),
      { RGB(0x0F, 0x76, 0x6E), RGB(0x4D, 0x7C, 0x0F), RGB(0xB4, 0x53, 0x09), RGB(0x86, 0x46, 0x9C), RGB(0x03, 0x69, 0xA1), RGB(0xAA, 0x3E, 0x3E), RGB(0x78, 0x64, 0x54) },
      RGB(0x0F, 0x76, 0x6E), RGB(0x03, 0x69, 0xA1), RGB(0x6D, 0x4C, 0x96), RGB(0x9D, 0x3E, 0x62), RGB(0x78, 0x71, 0x6C) },
    { L"極簡冷灰（淺）", false, RGB(0xEE, 0xF2, 0xF6), RGB(0xFF, 0xFF, 0xFF), RGB(0xCB, 0xD5, 0xE1), RGB(0x0F, 0x17, 0x2A), RGB(0x47, 0x55, 0x69), RGB(0x02, 0x84, 0xC7),
      { RGB(0x02, 0x84, 0xC7), RGB(0x33, 0x78, 0x64), RGB(0xA1, 0x62, 0x07), RGB(0x63, 0x66, 0xF1), RGB(0x15, 0x5E, 0x75), RGB(0x9F, 0x46, 0x5A), RGB(0x47, 0x55, 0x69) },
      RGB(0x02, 0x84, 0xC7), RGB(0x0D, 0x7A, 0x5F), RGB(0x5B, 0x5C, 0xBE), RGB(0xA2, 0x3E, 0x76), RGB(0x64, 0x74, 0x8B) },
    { L"晨霧鼠尾草（淺）", false, RGB(0xF2, 0xF6, 0xF4), RGB(0xFF, 0xFF, 0xFF), RGB(0xCB, 0xD5, 0xE1), RGB(0x1B, 0x2B, 0x25), RGB(0x4A, 0x61, 0x58), RGB(0x05, 0x96, 0x69),
      { RGB(0x05, 0x96, 0x69), RGB(0x2F, 0x66, 0x90), RGB(0xA1, 0x62, 0x07), RGB(0x7E, 0x3A, 0xA0), RGB(0x0E, 0x74, 0x90), RGB(0xA8, 0x47, 0x5A), RGB(0x5B, 0x6B, 0x63) },
      RGB(0x2F, 0x66, 0x90), RGB(0x0E, 0x74, 0x90), RGB(0x6D, 0x5B, 0xA8), RGB(0xA8, 0x45, 0x6F), RGB(0x64, 0x74, 0x8B) },
    { L"溫潤砂岩（淺）", false, RGB(0xF8, 0xF4, 0xF0), RGB(0xFF, 0xFF, 0xFF), RGB(0xD6, 0xD3, 0xD1), RGB(0x2E, 0x23, 0x1C), RGB(0x61, 0x52, 0x47), RGB(0xC2, 0x41, 0x0C),
      { RGB(0xC2, 0x41, 0x0C), RGB(0x4D, 0x7C, 0x0F), RGB(0x0F, 0x76, 0x6E), RGB(0x7E, 0x3A, 0xA0), RGB(0x03, 0x69, 0xA1), RGB(0x9F, 0x1D, 0x5A), RGB(0x6B, 0x5E, 0x54) },
      RGB(0x2F, 0x66, 0x90), RGB(0x0F, 0x76, 0x6E), RGB(0x7C, 0x4D, 0xA0), RGB(0x9F, 0x1D, 0x5A), RGB(0x78, 0x71, 0x6C) },
    { L"霧面薰衣（淺）", false, RGB(0xF5, 0xF3, 0xF8), RGB(0xFF, 0xFF, 0xFF), RGB(0xCB, 0xD5, 0xE1), RGB(0x24, 0x1E, 0x30), RGB(0x57, 0x4D, 0x68), RGB(0x6D, 0x28, 0xD9),
      { RGB(0x6D, 0x28, 0xD9), RGB(0x0D, 0x7A, 0x5F), RGB(0xB4, 0x53, 0x09), RGB(0x2F, 0x66, 0x90), RGB(0x0E, 0x74, 0x90), RGB(0xB2, 0x3A, 0x48), RGB(0x63, 0x5B, 0x78) },
      RGB(0x6D, 0x28, 0xD9), RGB(0x08, 0x7E, 0x8B), RGB(0x2F, 0x5F, 0xB3), RGB(0xBE, 0x18, 0x5D), RGB(0x6B, 0x64, 0x80) },
    { L"沉穩石墨（深）", true, RGB(0x1E, 0x22, 0x2A), RGB(0x28, 0x2C, 0x34), RGB(0x3E, 0x41, 0x48), RGB(0xE2, 0xE8, 0xF0), RGB(0x94, 0xA3, 0xB8), RGB(0x38, 0xBD, 0xF8),
      { RGB(0x38, 0xBD, 0xF8), RGB(0x5E, 0xC8, 0xA8), RGB(0xE8, 0xA2, 0x5C), RGB(0xC4, 0xA1, 0xF0), RGB(0x5F, 0xC4, 0xD8), RGB(0xF0, 0x92, 0xA0), RGB(0xA3, 0xB1, 0xC6) },
      RGB(0x38, 0xBD, 0xF8), RGB(0x5F, 0xC4, 0xD8), RGB(0xC4, 0xA1, 0xF0), RGB(0xF0, 0x92, 0xC0), RGB(0xA3, 0xB1, 0xC6) },
    { L"柔和深綠（深）", true, RGB(0x1A, 0x20, 0x1E), RGB(0x23, 0x2B, 0x28), RGB(0x39, 0x40, 0x3E), RGB(0xE2, 0xEC, 0xE9), RGB(0x9B, 0xB0, 0xA8), RGB(0x34, 0xD3, 0x99),
      { RGB(0x34, 0xD3, 0x99), RGB(0xB8, 0xCC, 0x6A), RGB(0xE8, 0xA2, 0x5C), RGB(0xC4, 0xA1, 0xF0), RGB(0x5F, 0xC4, 0xD8), RGB(0xF0, 0x92, 0xA0), RGB(0xA3, 0xB1, 0xC6) },
      RGB(0x7C, 0xB7, 0xF5), RGB(0x5F, 0xC4, 0xD8), RGB(0xC4, 0xA1, 0xF0), RGB(0xF0, 0x92, 0xC0), RGB(0xA3, 0xB1, 0xC6) },
    { L"午夜深藍（深）", true, RGB(0x14, 0x1B, 0x29), RGB(0x1D, 0x27, 0x3B), RGB(0x34, 0x3D, 0x4F), RGB(0xE2, 0xE8, 0xF0), RGB(0x94, 0xA3, 0xB8), RGB(0x60, 0xA5, 0xFA),
      { RGB(0x60, 0xA5, 0xFA), RGB(0x5E, 0xC8, 0xA8), RGB(0xE8, 0xA2, 0x5C), RGB(0xC4, 0xA1, 0xF0), RGB(0x5F, 0xC4, 0xD8), RGB(0xF0, 0x92, 0xA0), RGB(0xA3, 0xB1, 0xC6) },
      RGB(0x60, 0xA5, 0xFA), RGB(0x5F, 0xC4, 0xD8), RGB(0xC4, 0xA1, 0xF0), RGB(0xF0, 0x92, 0xC0), RGB(0xA3, 0xB1, 0xC6) },
    { L"暖炭琥珀（深）", true, RGB(0x1F, 0x1D, 0x1B), RGB(0x2A, 0x27, 0x24), RGB(0x3F, 0x3D, 0x3A), RGB(0xEF, 0xEC, 0xE6), RGB(0xA8, 0xA2, 0x9E), RGB(0xF5, 0x9E, 0x0B),
      { RGB(0xF5, 0x9E, 0x0B), RGB(0x5E, 0xC8, 0xA8), RGB(0xB8, 0xCC, 0x6A), RGB(0xC4, 0xA1, 0xF0), RGB(0x5F, 0xC4, 0xD8), RGB(0xF0, 0x92, 0xA0), RGB(0xBE, 0xB4, 0xA8) },
      RGB(0x7C, 0xB7, 0xF5), RGB(0x5F, 0xC4, 0xD8), RGB(0xC4, 0xA1, 0xF0), RGB(0xF0, 0x92, 0xC0), RGB(0xA3, 0xB1, 0xC6) },
};
const int THEME_N = (int)(sizeof THEMES / sizeof THEMES[0]);
static int g_theme = 0;
static const Theme& T() { return THEMES[g_theme]; }
// 狀態色依淺色／深色主題自動對應
static COLORREF CRun()  { return T().isDark ? RGB(0x4A, 0xDE, 0x80) : RGB(0x16, 0xA3, 0x4A); }
static COLORREF CWarn() { return T().isDark ? RGB(0xFB, 0xBF, 0x24) : RGB(0xD9, 0x77, 0x06); }
static COLORREF CStop() { return T().isDark ? RGB(0xF8, 0x71, 0x71) : RGB(0xDC, 0x26, 0x26); }
// 實色底（按鈕、頁籤、選取項目）上的文字：依亮度選黑或白以保對比
static COLORREF OnColor(COLORREF c) {
    auto lin = [](int v) { double x = v / 255.0; return x <= 0.04045 ? x / 12.92 : pow((x + 0.055) / 1.055, 2.4); };
    double y = 0.2126 * lin(GetRValue(c)) + 0.7152 * lin(GetGValue(c)) + 0.0722 * lin(GetBValue(c));
    return y > 0.30 ? RGB(17, 17, 17) : RGB(255, 255, 255);
}
static const COLORREF LOGO_PLATE = RGB(240, 240, 240);   // 深色主題下 logo 的淺色襯底（bob-logo.bmp 底色）
// 混色：pct% 的 a 加上其餘的 b
static COLORREF Mix(COLORREF a, COLORREF b, int pct) {
    return RGB((GetRValue(a) * pct + GetRValue(b) * (100 - pct)) / 100, (GetGValue(a) * pct + GetGValue(b) * (100 - pct)) / 100, (GetBValue(a) * pct + GetBValue(b) * (100 - pct)) / 100);
}
static COLORREF BtnColor(int id) {
    switch (id) {
    case IDC_START: case IDC_SCH_NOW: return CRun();
    case IDC_STOP: case IDC_STOP2: case IDC_DEL: case IDC_HIST_DEL: return CStop();
    case IDC_VIS_SET: case IDC_SAVE: case IDC_SCH_SAVE: return CWarn();
    case IDC_ALL: case IDC_HIST_ALL: case IDC_CHECK: case IDC_ENV_REFRESH: return T().teal;
    case IDC_BROWSE: case IDC_BROWSE_GIT: case IDC_BROWSE_GH: case IDC_BROWSE_7Z: case IDC_REL: return T().purple;
    case IDC_LOGIN: return T().pink;
    case IDC_NONE: case IDC_HIST_NONE: case IDC_HIST_OPEN: return T().slate;
    default: return T().primary;
    }
}

HWND hMain, hTab, hList, hLog, hOut, hGit, hGh, h7z, hDays, hSchEn, hSchFreq, hSchDay, hSchTime, hSchNext, hAuto, hKeep, hEnv, hHist;
HFONT hFont, hBold, hTitle, hMono, hMonoB, hIcon;
HWND hTheme;
static UINT g_dpi = 96;
static int S(int v) { return MulDiv(v, (int)g_dpi, 96); }   // 依 DPI 縮放
std::vector<wstring> g_checked;           // 上次勾選的專案（來自 XML）
static std::vector<wstring> g_nameOrig, g_nameNew;   // 專案全名（owner/repo）：原值 / 待套用值
std::atomic<bool> g_run{ false }, g_stop{ false };
wstring g_ini;

// ---------- 開機自動啟動（HKCU\\...\\Run） ----------
static void ApplyAutoStart() {
    HKEY k;
    if (RegOpenKeyExW(HKEY_CURRENT_USER, L"Software\\Microsoft\\Windows\\CurrentVersion\\Run", 0, KEY_SET_VALUE, &k) != ERROR_SUCCESS) return;
    RegDeleteValueW(k, L"github_Backup"); RegDeleteValueW(k, L"github_backup_x64");   // 清除舊名稱的自啟項
    if (g_autoStart) {
        wchar_t p[MAX_PATH]; GetModuleFileNameW(0, p, MAX_PATH);
        wstring v = L"\"" + wstring(p) + L"\" /tray";
        RegSetValueExW(k, L"github_repo_backup_x64", 0, REG_SZ, (const BYTE*)v.c_str(), (DWORD)((v.size() + 1) * 2));
    } else RegDeleteValueW(k, L"github_repo_backup_x64");
    RegCloseKey(k);
}

// ---------- XML 設定 ----------
static std::string ToU8(const wstring& w) {
    if (w.empty()) return {};
    int n = WideCharToMultiByte(CP_UTF8, 0, w.c_str(), (int)w.size(), 0, 0, 0, 0);
    std::string s(n, 0);
    WideCharToMultiByte(CP_UTF8, 0, w.c_str(), (int)w.size(), s.data(), n, 0, 0);
    return s;
}
static wstring FromU8(const std::string& s) {
    if (s.empty()) return {};
    int n = MultiByteToWideChar(CP_UTF8, 0, s.c_str(), (int)s.size(), 0, 0);
    wstring w(n, 0);
    MultiByteToWideChar(CP_UTF8, 0, s.c_str(), (int)s.size(), w.data(), n);
    return w;
}
static wstring Esc(wstring s) {
    wstring r;
    for (wchar_t c : s) {
        if (c == L'&') r += L"&amp;"; else if (c == L'<') r += L"&lt;"; else if (c == L'>') r += L"&gt;"; else r += c;
    }
    return r;
}
static wstring Unesc(wstring s) {
    auto rep = [&](const wchar_t* a, const wchar_t* b) {
        for (size_t p = 0; (p = s.find(a, p)) != wstring::npos; p += wcslen(b)) s.replace(p, wcslen(a), b);
    };
    rep(L"&lt;", L"<"); rep(L"&gt;", L">"); rep(L"&amp;", L"&");
    return s;
}
static wstring Tag(const wstring& x, const wstring& t, size_t from = 0, size_t* end = nullptr) {
    size_t a = x.find(L"<" + t + L">", from);
    if (a == wstring::npos) return L"";
    a += t.size() + 2;
    size_t b = x.find(L"</" + t + L">", a);
    if (b == wstring::npos) return L"";
    if (end) *end = b + t.size() + 3;
    return Unesc(x.substr(a, b - a));
}
static wstring GetText(HWND h) {
    int n = GetWindowTextLengthW(h);
    wstring s(n + 1, 0);
    GetWindowTextW(h, s.data(), n + 1);
    s.resize(n);
    return s;
}
// 不分大小寫比對（GitHub 帳號與專案名稱不分大小寫）
static bool HasI(const std::vector<wstring>& v, const wstring& s) {
    return std::any_of(v.begin(), v.end(), [&](const wstring& x) { return _wcsicmp(x.c_str(), s.c_str()) == 0; });
}
// 把清單上的勾選併回 g_checked；不在清單上的（帳號未登入、清單抓取失敗）保留原勾選。一律用原名：待套用的改名尚未生效
static void SyncChecked() {
    std::vector<wstring> v;
    int n = ListView_GetItemCount(hList);
    for (int i = 0; i < n && (size_t)i < g_nameOrig.size(); i++) if (ListView_GetCheckState(hList, i)) v.push_back(g_nameOrig[i]);
    for (auto& c : g_checked) if (!HasI(g_nameOrig, c)) v.push_back(c);
    g_checked = v;
}
static void SaveSettings() {
    SyncChecked();
    {   // 授權天數：限制 1–365
        int d = _wtoi(GetText(hDays).c_str());
        g_authDays = d < 1 ? 1 : d > 365 ? 365 : d;
        SetWindowTextW(hDays, std::to_wstring(g_authDays.load()).c_str());
    }
    if (hAuto) { g_autoStart = SendMessageW(hAuto, BM_GETCHECK, 0, 0) == BST_CHECKED; ApplyAutoStart(); }
    if (hSchEn) {
        g_schEn = SendMessageW(hSchEn, BM_GETCHECK, 0, 0) == BST_CHECKED;
        g_schFreq = (int)SendMessageW(hSchFreq, CB_GETCURSEL, 0, 0);
        g_schDay = (int)SendMessageW(hSchDay, CB_GETCURSEL, 0, 0);
        SYSTEMTIME st; if (DateTime_GetSystemtime(hSchTime, &st) == GDT_VALID) { g_schHour = st.wHour; g_schMin = st.wMinute; }
    }
    if (hKeep) {
        int k = _wtoi(GetText(hKeep).c_str());
        g_keep = k < 1 ? 1 : k > 999 ? 999 : k;
        SetWindowTextW(hKeep, std::to_wstring(g_keep.load()).c_str());
    }
    std::wostringstream o;
    o << L"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<settings>\n"
      << L"  <outputDir>" << Esc(GetText(hOut)) << L"</outputDir>\n"
      << L"  <gitPath>" << Esc(GetText(hGit)) << L"</gitPath>\n"
      << L"  <ghPath>" << Esc(GetText(hGh)) << L"</ghPath>\n"
      << L"  <sevenZipPath>" << Esc(GetText(h7z)) << L"</sevenZipPath>\n"
      << L"  <authDays>" << g_authDays.load() << L"</authDays>\n"
      << L"  <keepCount>" << g_keep.load() << L"</keepCount>\n"
      << L"  <autoStart>" << (g_autoStart ? 1 : 0) << L"</autoStart>\n"
      << L"  <schedEnabled>" << (g_schEn ? 1 : 0) << L"</schedEnabled>\n"
      << L"  <schedFreq>" << g_schFreq.load() << L"</schedFreq>\n"
      << L"  <schedDay>" << g_schDay.load() << L"</schedDay>\n"
      << L"  <schedTime>" << (g_schHour < 10 ? L"0" : L"") << g_schHour.load() << L":" << (g_schMin < 10 ? L"0" : L"") << g_schMin.load() << L"</schedTime>\n"
      << L"  <lastRun>" << g_lastRun.load() << L"</lastRun>\n"
      << L"  <authTime>" << g_authTime.load() << L"</authTime>\n"
      << L"  <theme>" << Esc(T().name) << L"</theme>\n  <repos>\n";
    for (auto& r : g_checked) o << L"    <repo>" << Esc(r) << L"</repo>\n";
    o << L"  </repos>\n</settings>\n";
    std::ofstream f(g_ini, std::ios::binary);
    f << ToU8(o.str());
}
// 只改寫 XML 中的 <theme> 內容（v 須已跳脫、UTF-8）；其他位元組原樣保留。
// 內容空白（含尚無設定檔）時產生最小設定檔：LoadSettings 對缺少的欄位採用與無檔案時相同的預設值
static std::string PatchTheme(std::string x, const std::string& v) {
    size_t a = x.find("<theme>"), b = a == std::string::npos ? a : x.find("</theme>", a + 7);
    if (b != std::string::npos) return x.replace(a + 7, b - a - 7, v);
    if (x.find_first_not_of(" \t\r\n") == std::string::npos)
        return "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<settings>\n  <theme>" + v + "</theme>\n</settings>\n";
    std::string nl = x.find("\r\n") != std::string::npos ? "\r\n" : "\n", line = "  <theme>" + v + "</theme>" + nl;
    size_t e = x.rfind("</settings>");
    if (e != std::string::npos) return x.insert(e, line);
    if (x.back() != '\n') x += nl;
    return x + line;
}
// 切換佈景主題時只儲存主題名稱，不把設定頁尚未儲存的欄位一併寫入
static void SaveTheme() {
    std::string x;
    std::error_code ec;
    if (fs::exists(g_ini, ec)) {
        std::ifstream f(g_ini, std::ios::binary);
        if (!f) return;   // 讀不到現有設定檔：不可覆寫
        std::stringstream ss; ss << f.rdbuf(); x = ss.str();
    }
    std::string n = PatchTheme(x, ToU8(Esc(T().name)));
    std::ofstream f(g_ini, std::ios::binary);
    f << n;
}
static void LoadSettings() {
    wstring out = L"D:\\GitHubBackup", git = L"git", gh = L"gh", z = L"C:\\Program Files\\7-Zip\\7z.exe";
    std::ifstream f(g_ini, std::ios::binary);
    if (f) {
        std::stringstream ss; ss << f.rdbuf();
        wstring x = FromU8(ss.str());
        auto g = [&](const wchar_t* t, wstring& d) { wstring v = Tag(x, t); if (!v.empty()) d = v; };
        g(L"outputDir", out); g(L"gitPath", git); g(L"ghPath", gh); g(L"sevenZipPath", z);
        { wstring k = Tag(x, L"keepCount"); int n = _wtoi(k.c_str()); g_keep = n < 1 ? 7 : n > 999 ? 999 : n; }
        { wstring d = Tag(x, L"authDays"); int n = _wtoi(d.c_str()); g_authDays = n < 1 ? 7 : n > 365 ? 365 : n; }
        {
            auto num = [&](const wchar_t* t, int d, int lo, int hi) { wstring v = Tag(x, t); if (v.empty()) return d; int n = _wtoi(v.c_str()); return n < lo || n > hi ? d : n; };
            g_schEn = num(L"schedEnabled", 0, 0, 1) == 1; g_schFreq = num(L"schedFreq", 0, 0, 1); g_schDay = num(L"schedDay", 0, 0, 6);
            g_lastRun = num(L"lastRun", 0, 0, 99999999);
            g_autoStart = num(L"autoStart", 0, 0, 1) == 1;
            wstring tm = Tag(x, L"schedTime");
            if (tm.size() == 5 && tm[2] == L':') { int hh = _wtoi(tm.c_str()), mm = _wtoi(tm.c_str() + 3); if (hh >= 0 && hh < 24 && mm >= 0 && mm < 60) { g_schHour = hh; g_schMin = mm; } }
        }
        { wstring t = Tag(x, L"theme"); for (int i = 0; i < THEME_N; i++) if (t == THEMES[i].name) g_theme = i; }   // 無此欄位或名稱不符：用預設
        { wstring t = Tag(x, L"authTime"); g_authTime = t.empty() ? 0 : _wtoi64(t.c_str()); }
        for (size_t p = 0, e = 0;;) {
            wstring r = Tag(x, L"repo", p, &e);
            if (e == 0) break;
            g_checked.push_back(r); p = e; e = 0;
        }
    }
    SendMessageW(hAuto, BM_SETCHECK, g_autoStart ? BST_CHECKED : BST_UNCHECKED, 0); ApplyAutoStart();
    SendMessageW(hSchEn, BM_SETCHECK, g_schEn ? BST_CHECKED : BST_UNCHECKED, 0);
    SendMessageW(hSchFreq, CB_SETCURSEL, g_schFreq, 0); SendMessageW(hSchDay, CB_SETCURSEL, g_schDay, 0);
    { SYSTEMTIME st; GetLocalTime(&st); st.wHour = (WORD)g_schHour; st.wMinute = (WORD)g_schMin; DateTime_SetSystemtime(hSchTime, GDT_VALID, &st); }
    EnableWindow(hSchDay, g_schFreq == 1);
    SetWindowTextW(hOut, out.c_str()); SetWindowTextW(hGit, git.c_str());
    SetWindowTextW(hDays, std::to_wstring(g_authDays.load()).c_str());
    SetWindowTextW(hKeep, std::to_wstring(g_keep.load()).c_str());
    SetWindowTextW(hGh, gh.c_str());   SetWindowTextW(h7z, z.c_str());
}

// ---------- 外部程式 ----------
// timeoutMs>0：逾時終止（含整棵子程序樹）；abortOnStop：g_stop 時終止。回傳 -2 = 逾時、-3 = 已停止。
// 多帳號：t_tok 非空時，該執行緒啟動的 gh/git 子程序以 GH_TOKEN 環境變數指定帳號（不動全域 active account）
static thread_local wstring t_tok;
struct TokGuard { TokGuard(const wstring& t) { t_tok = t; } ~TokGuard() { t_tok.clear(); } };
static int Run(const wstring& cmd, std::string* out, DWORD timeoutMs = 120000, bool abortOnStop = false) {
    SECURITY_ATTRIBUTES sa{ sizeof sa, 0, TRUE };
    HANDLE r, w;
    if (!CreatePipe(&r, &w, &sa, 0)) return -1;
    SetHandleInformation(r, HANDLE_FLAG_INHERIT, 0);
    HANDLE nul = CreateFileW(L"NUL", GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE, &sa, OPEN_EXISTING, 0, 0);   // stdin 不繼承
    STARTUPINFOW si{ sizeof si };
    si.dwFlags = STARTF_USESTDHANDLES | STARTF_USESHOWWINDOW;
    si.wShowWindow = SW_HIDE; si.hStdOutput = w; si.hStdError = w; si.hStdInput = nul;
    PROCESS_INFORMATION pi{};
    wstring c = cmd;
    std::vector<wchar_t> env; DWORD flags = CREATE_NO_WINDOW | CREATE_SUSPENDED;
    if (!t_tok.empty()) {
        flags |= CREATE_UNICODE_ENVIRONMENT;
        if (wchar_t* e = GetEnvironmentStringsW()) {
            for (wchar_t* q = e; *q; q += wcslen(q) + 1) {
                if (_wcsnicmp(q, L"GH_TOKEN=", 9) == 0 || _wcsnicmp(q, L"GITHUB_TOKEN=", 13) == 0) continue;
                env.insert(env.end(), q, q + wcslen(q) + 1);
            }
            FreeEnvironmentStringsW(e);
        }
        wstring tk = L"GH_TOKEN=" + t_tok; env.insert(env.end(), tk.begin(), tk.end()); env.push_back(0); env.push_back(0);
    }
    // 整棵子程序樹（gh → git → git-remote-https）納入 Job：停止／逾時可一次終止；本程式結束或當掉時系統關閉 Job，也會一併終止
    HANDLE job = CreateJobObjectW(0, 0);
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION li{}; li.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    if (job) SetInformationJobObject(job, JobObjectExtendedLimitInformation, &li, sizeof li);
    BOOL ok = CreateProcessW(0, c.data(), 0, 0, TRUE, flags, env.empty() ? 0 : env.data(), 0, &si, &pi);
    CloseHandle(w); if (nul != INVALID_HANDLE_VALUE) CloseHandle(nul);
    if (!ok) { CloseHandle(r); if (job) CloseHandle(job); if (out) *out = "無法啟動程式（路徑錯誤？）"; return -1; }
    if (job && !AssignProcessToJobObject(job, pi.hProcess)) { CloseHandle(job); job = 0; }   // 納入失敗：退回只終止直接子程序
    ResumeThread(pi.hThread);
    char buf[4096]; DWORD n, avail;
    ULONGLONG t0 = GetTickCount64();
    int abortRc = 0;
    for (;;) {
        bool alive = WaitForSingleObject(pi.hProcess, 50) == WAIT_TIMEOUT;
        while (PeekNamedPipe(r, 0, 0, 0, &avail, 0) && avail && ReadFile(r, buf, sizeof buf, &n, 0) && n)
            if (out) out->append(buf, n);
        if (!alive) break;
        if (abortOnStop && g_stop) abortRc = -3;
        else if (timeoutMs && GetTickCount64() - t0 > timeoutMs) abortRc = -2;
        if (abortRc) {
            if (job) TerminateJobObject(job, 1); else TerminateProcess(pi.hProcess, 1);
            WaitForSingleObject(pi.hProcess, 5000);
            JOBOBJECT_BASIC_ACCOUNTING_INFORMATION ai{};   // 等孫程序也結束並釋放檔案，之後才刪得掉暫存資料夾（最多 5 秒）
            for (int i = 0; i < 100 && job && QueryInformationJobObject(job, JobObjectBasicAccountingInformation, &ai, sizeof ai, 0) && ai.ActiveProcesses; i++) Sleep(50);
            break;
        }
    }
    DWORD code = 1; GetExitCodeProcess(pi.hProcess, &code);
    if (job) {   // 正常結束：先解除 KILL_ON_JOB_CLOSE 再關閉，不誤殺仍需存活的背景程序（如 git credential helper）
        li.BasicLimitInformation.LimitFlags = 0; SetInformationJobObject(job, JobObjectExtendedLimitInformation, &li, sizeof li);
        CloseHandle(job);
    }
    CloseHandle(pi.hProcess); CloseHandle(pi.hThread); CloseHandle(r);
    return abortRc ? abortRc : (int)code;
}
// 記錄：顯示於「執行記錄」頁，同時追加寫入 <程式資料夾>\logs\YYYYMMDD.log（UTF-8，每行加時間）
static void LogToFile(const wstring& s) {
    static std::mutex m; std::lock_guard<std::mutex> lk(m);
    wchar_t exe[MAX_PATH]; GetModuleFileNameW(0, exe, MAX_PATH);
    fs::path dir = fs::path(exe).parent_path() / L"logs"; std::error_code ec; fs::create_directories(dir, ec);
    SYSTEMTIME t; GetLocalTime(&t); wchar_t fn[32], ts[32];
    swprintf_s(fn, L"%04d%02d%02d.log", t.wYear, t.wMonth, t.wDay); swprintf_s(ts, L"[%02d:%02d:%02d] ", t.wHour, t.wMinute, t.wSecond);
    std::ofstream f(dir / fn, std::ios::app | std::ios::binary); if (!f) return;
    wstring body = s; while (!body.empty() && (body.back() == L'\n' || body.back() == L'\r')) body.pop_back();
    wstring all = ts + body + L"\r\n";
    int n = WideCharToMultiByte(CP_UTF8, 0, all.c_str(), (int)all.size(), 0, 0, 0, 0); std::string u(n, 0);
    WideCharToMultiByte(CP_UTF8, 0, all.c_str(), (int)all.size(), u.data(), n, 0, 0); f.write(u.data(), u.size());
}
static void Log(const wstring& s) { LogToFile(s); PostMessageW(hMain, WM_LOG, 0, (LPARAM)new wstring(s)); }
static bool CopyText(HWND owner, const wstring& s) {
    if (!OpenClipboard(owner)) return false;
    EmptyClipboard();
    size_t bytes = (s.size() + 1) * sizeof(wchar_t);
    HGLOBAL g = GlobalAlloc(GMEM_MOVEABLE, bytes);
    bool ok = false;
    if (g) {
        memcpy(GlobalLock(g), s.c_str(), bytes); GlobalUnlock(g);
        ok = SetClipboardData(CF_UNICODETEXT, g) != 0;
        if (!ok) GlobalFree(g);   // 成功時所有權歸系統
    }
    CloseClipboard();
    return ok;
}
// 游標旁的氣泡提示，1.5 秒後自動消失（計時器 ID 2）
static HWND hTip;
static TTTOOLINFOW TipInfo(const wchar_t* text) {
    TTTOOLINFOW t{}; t.cbSize = TTTOOLINFOW_V2_SIZE; t.uFlags = TTF_TRACK | TTF_ABSOLUTE; t.hwnd = hMain; t.uId = 1; t.lpszText = (LPWSTR)text;
    return t;
}
static void HideTip() {
    KillTimer(hMain, 2);
    TTTOOLINFOW t = TipInfo(L""); SendMessageW(hTip, TTM_TRACKACTIVATE, FALSE, (LPARAM)&t);
}
static void ShowTip(const wchar_t* text) {
    TTTOOLINFOW t = TipInfo(text);
    if (!hTip) {
        hTip = CreateWindowExW(WS_EX_TOPMOST, TOOLTIPS_CLASSW, 0, WS_POPUP | TTS_NOPREFIX | TTS_ALWAYSTIP, 0, 0, 0, 0, hMain, 0, 0, 0);
        SendMessageW(hTip, TTM_ADDTOOLW, 0, (LPARAM)&t);
    }
    POINT p; GetCursorPos(&p);
    SendMessageW(hTip, TTM_UPDATETIPTEXTW, 0, (LPARAM)&t);
    SendMessageW(hTip, TTM_TRACKPOSITION, 0, MAKELPARAM(p.x + 12, p.y + 16));
    SendMessageW(hTip, TTM_TRACKACTIVATE, TRUE, (LPARAM)&t);
    SetTimer(hMain, 2, 1500, 0);
}
static wstring Q(const wstring& s) { return L"\"" + s + L"\""; }

// 已登入帳號清單（多帳號）
static std::mutex g_acM; static std::vector<wstring> g_accts;
static std::vector<wstring> Accts() { std::lock_guard<std::mutex> l(g_acM); return g_accts; }
static wstring OwnerOf(const wstring& full) { return full.substr(0, full.find(L'/')); }
// 取得某帳號的 token（空字串＝失敗）
static wstring AcctToken(const wstring& gh, const wstring& a) {
    std::string o; if (Run(Q(gh) + L" auth token -h github.com -u " + Q(a), &o, 30000)) return L"";
    wstring t = FromU8(o); while (!t.empty() && iswspace(t.back())) t.pop_back(); while (!t.empty() && iswspace(t.front())) t.erase(0, 1);
    return t;
}
// 專案的擁有者（owner）即所屬帳號；找不到對應帳號則回傳空（沿用目前 active 帳號）
static wstring TokForRepo(const wstring& gh, const wstring& full) {
    wstring o = OwnerOf(full);
    for (auto& a : Accts()) if (_wcsicmp(a.c_str(), o.c_str()) == 0) return AcctToken(gh, a);
    return L"";
}

static void CheckAuth(wstring gh) {
    std::string o;
    Run(Q(gh) + L" auth status -h github.com", &o);
    wstring w = FromU8(o), msg;
    std::vector<wstring> accts;   // 解析 "Logged in to github.com account NAME (...)"
    { std::wistringstream is(w); wstring ln;
      while (std::getline(is, ln)) {
          if (ln.find(L"Logged in to") == wstring::npos) continue;
          size_t a = ln.find(L"account "); if (a == wstring::npos) continue;
          wstring u = ln.substr(a + 8, ln.find_first_of(L" \r\n", a + 8) - a - 8);
          if (!u.empty()) accts.push_back(u);
      } }
    { std::lock_guard<std::mutex> l(g_acM); g_accts = accts; }
    bool any = !accts.empty();
    g_authOk = any;
    long long now = (long long)time(0);
    if (any && g_authTime != 0 && now - g_authTime > Ttl()) {   // 授權超過設定天數：強制登出全部帳號
        for (auto& a : accts) { std::string lo; Run(Q(gh) + L" auth logout -h github.com -u " + Q(a), &lo); }
        { std::lock_guard<std::mutex> l(g_acM); g_accts.clear(); }
        g_authOk = false; g_authTime = 0;
        PostMessageW(hMain, WM_SAVE, 0, 0);
        Log(L"授權已逾期（超過設定天數），已自動登出，請重新登入");
        PostMessageW(hMain, WM_AUTH, 0, (LPARAM)new wstring(L"● 授權已逾期，請重新登入"));
        return;
    }
    if (any && g_authTime == 0) { g_authTime = now; PostMessageW(hMain, WM_SAVE, 0, 0); }   // 既有登入：從現在起算
    if (!any && g_authTime != 0) { g_authTime = 0; PostMessageW(hMain, WM_SAVE, 0, 0); }
    if (any) {
        wstring u; for (size_t k = 0; k < accts.size(); k++) u += (k ? L"、" : L"") + accts[k];
        msg = (accts.size() > 1 ? L"● " : L"● 已登入 GitHub：") + u;
    } else msg = L"● 未登入";
    PostMessageW(hMain, WM_AUTH, 0, (LPARAM)new wstring(msg));
}

// ---------- 環境檢查 ----------
static wstring FindTool(const wstring& spec, std::initializer_list<const wchar_t*> fallbacks) {
    wchar_t buf[MAX_PATH];
    auto find = [&](const wstring& n) -> wstring {
        if (n.find_first_of(L"\\/") != wstring::npos) return fs::exists(n) ? n : L"";
        return SearchPathW(0, n.c_str(), L".exe", MAX_PATH, buf, 0) ? wstring(buf) : L"";
    };
    wstring f = find(spec);
    for (auto* fb : fallbacks) { if (!f.empty()) break; f = find(fb); }
    return f;
}
static bool CheckEnv(bool popup, bool silent = false) {
    std::vector<wstring> bad;
    auto fix = [&](HWND ed, const wchar_t* name, std::initializer_list<const wchar_t*> fb, const wchar_t* hint) {
        wstring cur = GetText(ed), p = FindTool(cur, fb);
        if (p.empty()) { bad.push_back(wstring(L"找不到 ") + name + L"\n    安裝：" + hint); return wstring(); }
        if (p != cur) SetWindowTextW(ed, p.c_str());
        return p;
    };
    wstring git = fix(hGit, L"git", { L"C:\\Program Files\\Git\\cmd\\git.exe" }, L"winget install --id Git.Git");
    fix(hGh, L"gh（GitHub CLI）", { L"C:\\Program Files\\GitHub CLI\\gh.exe" }, L"winget install --id GitHub.cli");
    fix(h7z, L"7z.exe（7-Zip）", { L"C:\\Program Files\\7-Zip\\7z.exe", L"C:\\Program Files (x86)\\7-Zip\\7z.exe", L"7za", L"7zr" },
        L"winget install --id 7zip.7zip（或改用獨立版 7za.exe / 7zr.exe）");
    if (!git.empty()) {   // 讓 gh 找得到 git
        wstring dir = fs::path(git).parent_path().wstring();
        wchar_t cur[32767]; GetEnvironmentVariableW(L"PATH", cur, 32767);
        if (!wcsstr(cur, dir.c_str())) SetEnvironmentVariableW(L"PATH", (dir + L";" + cur).c_str());
    }
    wstring out = GetText(hOut);
    std::error_code ec;
    fs::create_directories(out, ec);
    wstring probe = out + L"\\.write_test";
    HANDLE hf = out.empty() ? INVALID_HANDLE_VALUE : CreateFileW(probe.c_str(), GENERIC_WRITE, 0, 0, CREATE_ALWAYS, FILE_ATTRIBUTE_TEMPORARY | FILE_FLAG_DELETE_ON_CLOSE, 0);
    if (hf == INVALID_HANDLE_VALUE) bad.push_back(L"備份資料夾無法建立或寫入：" + out + L"\n    請在設定頁改選其他資料夾");
    else {
        CloseHandle(hf);
        ULARGE_INTEGER fr;
        if (GetDiskFreeSpaceExW(out.c_str(), &fr, 0, 0) && fr.QuadPart < (1ULL << 30))
            bad.push_back(L"備份資料夾所在磁碟剩餘空間不足 1 GB");
    }
    if (bad.empty()) { if (popup) MessageBoxW(hMain, L"環境檢查通過：git、gh、7z、備份資料夾皆正常。", L"環境檢查", MB_ICONINFORMATION); return true; }
    wstring m = L"環境檢查發現問題：\n\n";
    for (auto& b : bad) m += L"• " + b + L"\n";
    m += L"\n處理後請到「設定」頁按「檢查環境」重新確認。";
    PostMessageW(hMain, WM_LOG, 0, (LPARAM)new wstring(m));
    if (!silent) MessageBoxW(hMain, m.c_str(), L"環境檢查", MB_ICONWARNING);
    return false;
}

// ---------- 環境需求頁 ----------
// 已驗證版本：實測過的版本。低於此版本只顯示警告，不阻擋使用
static const std::vector<int> VER_GH{ 2, 106, 1 }, VER_GIT{ 2, 56, 1 }, VER_7Z{ 26, 6 };
static std::vector<int> ParseVer(const wstring& s) {
    std::vector<int> v; size_t i = 0;
    while (i < s.size() && !(iswdigit(s[i]) && i + 1 < s.size() && (iswdigit(s[i + 1]) || s[i + 1] == L'.'))) i++;
    while (i < s.size() && iswdigit(s[i])) {
        v.push_back(_wtoi(s.c_str() + i));
        while (i < s.size() && iswdigit(s[i])) i++;
        if (i + 1 < s.size() && s[i] == L'.' && iswdigit(s[i + 1])) i++; else break;
    }
    return v;
}
static bool VerLess(std::vector<int> a, std::vector<int> b) {
    size_t n = (std::max)(a.size(), b.size()); a.resize(n); b.resize(n);
    return a < b;
}
static wstring VerStr(const std::vector<int>& v) { wstring r; for (size_t i = 0; i < v.size(); i++) r += (i ? L"." : L"") + std::to_wstring(v[i]); return r; }
static void EnvScan(wstring gh, wstring git, wstring z, wstring out) {
    auto* rows = new std::vector<std::array<wstring, 4>>;
    auto ver = [](const wstring& exe, const wchar_t* arg) -> wstring {
        std::string o; Run(Q(exe) + L" " + arg, &o);
        wstring w = FromU8(o);
        size_t a = w.find_first_not_of(L"\r\n "); if (a == wstring::npos) return L"";
        size_t b = w.find_first_of(L"\r\n", a);
        wstring l = w.substr(a, b == wstring::npos ? wstring::npos : b - a);
        return l.size() > 60 ? l.substr(0, 60) : l;
    };
    auto tool = [&](const wchar_t* item, const wchar_t* use, const wstring& spec, std::initializer_list<const wchar_t*> fb, const wchar_t* arg, const wchar_t* hint, const std::vector<int>& minv) {
        wstring p = FindTool(spec, fb);
        if (p.empty()) rows->push_back({ item, use, L"✘ 未安裝", wstring(L"安裝：") + hint });
        else {
            wstring v = arg ? ver(p, arg) : L"";
            bool old = !v.empty() && !ParseVer(v).empty() && VerLess(ParseVer(v), minv);
            rows->push_back({ item, use, old ? L"⚠ 版本偏舊" : L"✔ 已安裝",
                              (old ? L"低於已驗證版本 " + VerStr(minv) + L"　" : L"") + v + (v.empty() ? L"" : L"　") + p });
        }
        return p;
    };
    wstring ghp = tool(L"GitHub CLI（gh）", L"登入、列出與複製專案", gh, { L"C:\\Program Files\\GitHub CLI\\gh.exe" }, L"--version", L"winget install --id GitHub.cli", VER_GH);
    tool(L"Git", L"gh 複製專案時使用", git, { L"C:\\Program Files\\Git\\cmd\\git.exe" }, L"--version", L"winget install --id Git.Git", VER_GIT);
    tool(L"7-Zip（7z.exe）", L"壓縮成 .7z", z, { L"C:\\Program Files\\7-Zip\\7z.exe", L"C:\\Program Files (x86)\\7-Zip\\7z.exe", L"7za", L"7zr" }, L"", L"winget install --id 7zip.7zip（或獨立版 7za.exe / 7zr.exe）", VER_7Z);
    if (!ghp.empty()) CheckAuth(ghp);
    if (ghp.empty()) rows->push_back({ L"GitHub 登入", L"存取你的專案", L"✘ 未登入", L"請先安裝 gh" });
    else if (g_authOk) {
        long long left = g_authTime ? (Ttl() - ((long long)time(0) - g_authTime)) / 86400 : -1;
        rows->push_back({ L"GitHub 登入", L"存取你的專案", L"✔ 已登入", left >= 0 ? L"授權剩餘約 " + std::to_wstring(left) + L" 天" : L"" });
    } else rows->push_back({ L"GitHub 登入", L"存取你的專案", L"✘ 未登入", L"請按右上角「登入 GitHub」" });
    std::error_code ec;
    if (out.empty()) rows->push_back({ L"備份資料夾", L"存放 .7z 備份檔", L"✘ 未設定", L"請到「設定」頁指定" });
    else if (!fs::exists(out, ec)) rows->push_back({ L"備份資料夾", L"存放 .7z 備份檔", L"✔ 將自動建立", out });
    else {
        wstring probe = out + L"\\.write_test";
        HANDLE hf = CreateFileW(probe.c_str(), GENERIC_WRITE, 0, 0, CREATE_ALWAYS, FILE_ATTRIBUTE_TEMPORARY | FILE_FLAG_DELETE_ON_CLOSE, 0);
        if (hf == INVALID_HANDLE_VALUE) rows->push_back({ L"備份資料夾", L"存放 .7z 備份檔", L"✘ 無法寫入", out });
        else { CloseHandle(hf); rows->push_back({ L"備份資料夾", L"存放 .7z 備份檔", L"✔ 可寫入", out }); }
    }
    ULARGE_INTEGER fr{};
    wstring root = out.empty() ? L"C:\\" : fs::path(out).root_path().wstring();
    if (GetDiskFreeSpaceExW(root.c_str(), &fr, 0, 0)) {
        wchar_t b[64]; swprintf_s(b, L"%.1f GB 可用（%s）", fr.QuadPart / 1073741824.0, root.c_str());
        rows->push_back({ L"磁碟空間", L"建議至少 1 GB", fr.QuadPart >= (1ULL << 30) ? L"✔ 足夠" : L"✘ 不足", b });
    }
    PostMessageW(hMain, WM_ENVROWS, 0, (LPARAM)rows);
}
static void StartEnvScan() { std::thread(EnvScan, GetText(hGh), GetText(hGit), GetText(h7z), GetText(hOut)).detach(); }

// 查詢各專案最新 Release 的執行檔（.exe/.msi），逐一回報到主畫面「Release 執行檔」欄
static void RelScan(wstring gh, std::vector<wstring> all, std::vector<wstring> rels) {
    int nExe = 0;
    for (auto& row : all) {
        wstring full = row.substr(0, row.find(L'\t')), res = L"無 Release";
        if (std::find(rels.begin(), rels.end(), full) != rels.end()) {
            std::string o; TokGuard g(TokForRepo(gh, full));
            int rc = Run(Q(gh) + L" release view -R " + Q(full) + L" --json assets --jq \".assets[].name\"", &o);
            if (rc) res = L"（查詢失敗）";
            else {
                std::vector<wstring> ex; std::istringstream is(o); std::string ln;
                while (std::getline(is, ln)) {
                    while (!ln.empty() && (ln.back() == '\r' || ln.back() == ' ')) ln.pop_back();
                    wstring n = FromU8(ln), lo = n; for (auto& ch : lo) ch = (wchar_t)towlower(ch);
                    auto ends = [&](const wchar_t* e) { size_t k = wcslen(e); return lo.size() >= k && lo.compare(lo.size() - k, k, e) == 0; };
                    if (ends(L".exe") || ends(L".msi")) ex.push_back(n);
                }
                res = ex.empty() ? L"無執行檔" : L"有：" + ex[0] + (ex.size() > 1 ? L" 等 " + std::to_wstring(ex.size()) + L" 個" : L"");
            }
        }
        if (res.compare(0, 2, L"有：") == 0) nExe++;
        PostMessageW(hMain, WM_APP + 22, 0, (LPARAM)new wstring(full + L"\t" + res));
    }
    Log(L"Release 執行檔查詢完成：" + std::to_wstring(nExe) + L" 個專案有執行檔");
}

// gh 的 UTC 時間（2026-01-31T08:00:00Z）→ 本地日期 YYYY-MM-DD；無法解析或無推送紀錄回傳空字串
static wstring LocalDate(const wstring& iso) {
    SYSTEMTIME u{}, t{}; wchar_t b[24];
    if (swscanf_s(iso.c_str(), L"%hu-%hu-%huT%hu:%hu:%hu", &u.wYear, &u.wMonth, &u.wDay, &u.wHour, &u.wMinute, &u.wSecond) != 6 || u.wYear < 1970 || !SystemTimeToTzSpecificLocalTime(0, &u, &t)) return L"";
    swprintf_s(b, L"%04d-%02d-%02d %02d:%02d", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute);
    return b;
}
static void ListRepos(wstring gh) {
    auto accts = Accts();
    if (accts.empty()) accts.push_back(L"");   // 無帳號資訊：沿用 gh 目前帳號（會得到未登入錯誤）
    auto* v = new std::vector<wstring>; int okAcc = 0; std::vector<wstring> rels, okv;   // okv：清單抓取成功的帳號
    for (auto& a : accts) {
        wstring tok = a.empty() ? L"" : AcctToken(gh, a);
        if (!a.empty() && tok.empty()) { Log(L"取得帳號 " + a + L" 的授權失敗，略過"); continue; }
        std::string out; int rc;
        { TokGuard g(tok); rc = Run(Q(gh) + L" repo list --limit 1000 --json nameWithOwner,visibility,latestRelease,pushedAt --jq \".[]|[.nameWithOwner,.visibility,(.latestRelease.tagName // \\\"\\\"),(.pushedAt // \\\"\\\")]|@tsv\"", &out); }
        if (rc != 0) { Log(L"取得專案失敗" + (a.empty() ? L"（請先執行 gh auth login）" : L"（帳號 " + a + L"）") + L"：" + FromU8(out)); continue; }
        okAcc++; if (!a.empty()) okv.push_back(a);
        std::istringstream is(out); std::string line;
        while (std::getline(is, line)) {
            while (!line.empty() && (line.back() == '\r' || line.back() == ' ')) line.pop_back();
            if (line.empty()) continue;
            wstring w = FromU8(line);
            size_t t = w.find(L'\t');
            wstring vis = t == wstring::npos ? L"" : w.substr(t + 1);
            wstring name = w.substr(0, t);
            wstring pushed;
            size_t t2 = vis.find(L'\t');
            if (t2 != wstring::npos) {   // 第三欄有值＝有 Release；第四欄＝最後推送時間（UTC），空專案為空
                size_t t3 = vis.find(L'\t', t2 + 1);
                if (t3 != wstring::npos) pushed = LocalDate(vis.substr(t3 + 1));
                if (vis.size() > t2 + 1 && vis[t2 + 1] != L'\t') rels.push_back(name);
                vis.resize(t2);
            }
            for (auto& ch : vis) ch = (wchar_t)towlower(ch);
            vis = vis == L"public" ? L"公開" : vis == L"private" ? L"私人" : vis == L"internal" ? L"內部" : vis;
            v->push_back(name + L"\t" + vis + L"\t" + pushed);
        }
    }
    if (!okAcc) { delete v; PostMessageW(hMain, WM_REPOS, 0, 0); return; }
    Log(L"已取得 " + std::to_wstring(v->size()) + L" 個專案（" + std::to_wstring(okAcc) + L" 個帳號）");
    auto copy = *v;
    PostMessageW(hMain, WM_REPOS, (WPARAM)new std::vector<wstring>(okv), (LPARAM)v);
    std::thread(RelScan, gh, copy, rels).detach();   // 背景查詢各專案最新 Release 是否有執行檔
}

static bool g_loginDel = false;   // true：登入時一併申請 delete_repo 權限
static void Login(wstring gh) {
    g_logging = true;
    Log(L"啟動 GitHub 登入…");
    SECURITY_ATTRIBUTES sa{ sizeof sa, 0, TRUE };
    HANDLE outR, outW, inR, inW;
    CreatePipe(&outR, &outW, &sa, 0); CreatePipe(&inR, &inW, &sa, 0);
    SetHandleInformation(outR, HANDLE_FLAG_INHERIT, 0); SetHandleInformation(inW, HANDLE_FLAG_INHERIT, 0);
    STARTUPINFOW si{ sizeof si };
    si.dwFlags = STARTF_USESTDHANDLES | STARTF_USESHOWWINDOW; si.wShowWindow = SW_HIDE;
    si.hStdOutput = outW; si.hStdError = outW; si.hStdInput = inR;
    PROCESS_INFORMATION pi{};
    wstring c = Q(gh) + L" auth login -h github.com -p https -w" + (g_loginDel ? L" -s delete_repo" : L"");
    BOOL ok = CreateProcessW(0, c.data(), 0, 0, TRUE, CREATE_NO_WINDOW, 0, 0, &si, &pi);
    CloseHandle(outW); CloseHandle(inR);
    if (!ok) { CloseHandle(outR); CloseHandle(inW); Log(L"無法啟動 gh，請檢查設定頁的 gh 路徑"); g_logging = false; return; }
    std::string all, buf(4096, 0); DWORD n; bool sent = false;
    while (ReadFile(outR, buf.data(), (DWORD)buf.size(), &n, 0) && n) {
        std::string chunk(buf.data(), n);
        all += chunk;
        Log(FromU8(chunk));
        size_t k = all.find("code (");
        size_t e = k == std::string::npos ? k : all.find(')', k);
        if (!sent && e != std::string::npos) {
            PostMessageW(hMain, WM_CODE, 0, (LPARAM)new wstring(FromU8(all.substr(k + 6, e - k - 6))));
            ShellExecuteW(0, L"open", L"https://github.com/login/device", 0, 0, SW_SHOWNORMAL);   // 開啟預設瀏覽器
            sent = true;
        }
    }
    WaitForSingleObject(pi.hProcess, INFINITE);
    DWORD code = 1; GetExitCodeProcess(pi.hProcess, &code);
    CloseHandle(pi.hProcess); CloseHandle(pi.hThread); CloseHandle(outR); CloseHandle(inW);
    g_logging = false;
    if (code) { Log(L"登入未完成"); CheckAuth(gh); return; }
    Log(L"登入成功"); g_authTime = (long long)time(0); PostMessageW(hMain, WM_SAVE, 0, 0); CheckAuth(gh); ListRepos(gh);
}

static void Logout(wstring gh, wstring acct) {
    std::string o;
    int rc = Run(Q(gh) + L" auth logout -h github.com -u " + Q(acct), &o);
    if (rc) { Log(L"登出失敗：" + FromU8(o)); return; }
    g_authTime = 0; PostMessageW(hMain, WM_SAVE, 0, 0);
    Log(L"已登出 GitHub 帳號：" + acct);
    CheckAuth(gh);
    if (g_authOk) { g_authTime = (long long)time(0); ListRepos(gh); }   // 還有其他帳號：重新載入清單
    else PostMessageW(hMain, WM_REPOS, 0, (LPARAM) new std::vector<wstring>);   // 清空專案清單
}

// 備份檔名用：owner/repo → owner@repo（'@' 不會出現在 GitHub 帳號與專案名稱，分隔無歧義）
static wstring FileTag(wstring full) { std::replace(full.begin(), full.end(), L'/', L'@'); return full; }

// 只保留最新 keep 份「YYYYMMDD_HHMMSS_owner@repo.7z」；檔名需完全吻合，不會動到其他檔案。
// 舊檔名（YYYYMMDD_HHMMSS_repo.7z、YYYYMMDD_repo.7z）不含帳號，無法確認屬於誰，一律不自動刪除
static void Prune(const wstring& dir, const wstring& tag, int keep) {
    std::vector<wstring> files;
    std::error_code ec;
    auto digits = [](const wstring& f, size_t from, size_t n) { for (size_t i = from; i < from + n; i++) if (!iswdigit(f[i])) return false; return true; };
    for (auto& e : fs::directory_iterator(dir, ec)) {
        wstring f = e.path().filename().wstring();
        if (f.size() == 16 + tag.size() + 3 && f[8] == L'_' && f[15] == L'_' && digits(f, 0, 8) && digits(f, 9, 6) && f.substr(16) == tag + L".7z") files.push_back(f);
    }
    std::sort(files.begin(), files.end(), std::greater<>());   // 檔名以時間開頭：新 → 舊
    for (size_t i = keep; i < files.size(); i++)
        if (fs::remove(fs::path(dir) / files[i], ec)) Log(L"  已刪除舊備份：" + files[i]);
}

static void Backup(std::vector<wstring> repos, wstring outDir, wstring gh, wstring z) {
    std::error_code ec;
    fs::create_directories(outDir, ec);
    int ok = 0, fail = 0;
    auto tally = [&] {   // 每個專案處理完，顯示目前累計
        Log(L"進度：成功 " + std::to_wstring(ok) + L" / " + std::to_wstring(repos.size()) + (fail ? L"，失敗 " + std::to_wstring(fail) : L""));
    };
    for (auto& full : repos) {
        if (g_stop) { Log(L"已停止"); break; }
        wstring name = full.substr(full.find(L'/') + 1), tag = FileTag(full);
        SYSTEMTIME t; GetLocalTime(&t);   // 檔名：YYYYMMDD_HHMMSS_帳號@專案名稱.7z
        wchar_t d[32]; swprintf_s(d, L"%04d%02d%02d_%02d%02d%02d", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
        wstring tmp = outDir + L"\\_tmp_" + OwnerOf(full), part = tmp + L"\\~.7z", arc = outDir + L"\\" + d + L"_" + tag + L".7z";
        Log(L"▶ " + full + L"：複製中…");
        fs::remove_all(tmp, ec); fs::remove(arc, ec);
        std::string o;
        int rc; { TokGuard g(TokForRepo(gh, full)); rc = Run(Q(gh) + L" repo clone " + Q(full) + L" " + Q(tmp + L"\\" + name), &o, 3600000, true); }
        if (rc == -3) { Log(L"已停止"); fs::remove_all(tmp, ec); break; }
        if (rc == -2) o = "逾時（60 分鐘）";
        if (rc) { Log(L"✘ 複製失敗：" + FromU8(o)); fs::remove_all(tmp, ec); fail++; tally(); continue; }
        Log(L"  壓縮中…");
        o.clear();
        rc = Run(Q(z) + L" a -t7z -mx=5 " + Q(part) + L" " + Q(tmp + L"\\" + name), &o, 3600000, true);   // 先寫到暫存資料夾，完成才移出：中途結束程式也不留半成品
        if (rc == 0) { fs::rename(part, arc, ec); if (ec) { rc = 1; o = "無法將壓縮檔移到備份資料夾"; } }
        fs::remove_all(tmp, ec);
        if (rc) {
            if (rc == -3) { Log(L"已停止"); break; }
            if (rc == -2) o = "逾時（60 分鐘）";
            Log(L"✘ 壓縮失敗：" + FromU8(o)); fail++; tally(); continue; }
        Log(L"✔ 完成：" + arc); ok++;
        Prune(outDir, tag, g_keep);
        tally();
    }
    Log(L"結束：成功 " + std::to_wstring(ok) + L" / " + std::to_wstring(repos.size()) + (fail ? L"，失敗 " + std::to_wstring(fail) : L""));
    PostMessageW(hMain, WM_DONE, 0, 0);
}

static std::vector<wstring> g_visOrig, g_visNew;   // 公開狀態：原值 / 待套用值（公開、私人、內部）
static wstring VisCell(size_t i) {
    const wstring& v = g_visNew[i];
    if (v == L"公開") return L"☑ 公開"; if (v == L"私人") return L"☐ 私人"; return v;
}
static std::map<wstring, wstring> g_rel;   // 專案全名 → Release 執行檔摘要（空＝尚未查詢）
static std::vector<wstring> g_pushed;   // 上次更新日期（本地 YYYY-MM-DD，空＝無推送紀錄）
static const wchar_t* PushedCell(size_t i) { return g_pushed[i].empty() ? L"—" : g_pushed[i].c_str(); }
static wstring CloneUrl(const wstring& full) { return L"https://github.com/" + full + L".git"; }   // 同 GitHub「Code > HTTPS」
struct RepoJob { wstring name, newName, vis; };   // vis 為空＝不變更公開狀態；newName 與 name 相同＝不改名
// 逐一套用公開狀態與改名（先改公開狀態，再改名）；完成後重新載入清單
static void ApplyJobs(wstring gh, std::vector<RepoJob> todo) {
    for (auto& t : todo) {
        std::string o; wstring cur = t.name;
        TokGuard g(TokForRepo(gh, cur));
        if (!t.vis.empty()) {
            Log(L"▶ " + cur + L"：變更為「" + t.vis + L"」…");
            int rc = Run(Q(gh) + L" repo edit " + Q(cur) + L" --visibility " + (t.vis == L"公開" ? L"public" : L"private") + L" --accept-visibility-change-consequences", &o);
            if (rc) Log(L"✘ 變更失敗：" + FromU8(o)); else Log(L"✔ 已變更：" + cur + L" → " + t.vis);
        }
        if (t.newName != t.name) {
            Log(L"▶ " + cur + L"：改名為 " + t.newName + L"…");
            wstring np = t.newName.substr(t.newName.find(L'/') + 1);
            int rc = Run(Q(gh) + L" repo rename " + Q(np) + L" -R " + Q(cur) + L" --yes", &o);
            if (rc) Log(L"✘ 改名失敗：" + FromU8(o));
            else { Log(L"✔ 已改名：" + cur + L" → " + t.newName); PostMessageW(hMain, WM_APP + 23, 0, (LPARAM)new wstring(cur + L"\t" + t.newName)); }
        }
    }
    ListRepos(gh);
}

// 刪除 GitHub 專案（不可復原）；需 gh 的 delete_repo 權限。結束後重新載入清單並解除忙碌
static void DeleteJobs(wstring gh, std::vector<wstring> names) {
    int fail = 0; bool scope = false;
    for (auto& cur : names) {
        std::string o; TokGuard g(TokForRepo(gh, cur));
        Log(L"▶ 刪除專案：" + cur + L"…");
        int rc = Run(Q(gh) + L" repo delete " + Q(cur) + L" --yes", &o);
        if (rc) {
            wstring e = FromU8(o); Log(L"✘ 刪除失敗：" + e); fail++;
            if (e.find(L"delete_repo") != wstring::npos) { scope = true; Log(L"  缺少 delete_repo 權限，可在提示視窗選擇現在授權"); }
        } else Log(L"✔ 已刪除：" + cur);
    }
    Log(L"刪除結束：成功 " + std::to_wstring(names.size() - fail) + L"、失敗 " + std::to_wstring(fail));
    ListRepos(gh);
    PostMessageW(hMain, WM_DONE, 0, 0);
    PostMessageW(hMain, WM_APP + 21, (WPARAM)(names.size() - fail) | ((WPARAM)fail << 16), scope);   // 結果摘要
}

// 下載各專案最新 Release 的 .exe/.msi 到 <dir>\<owner>@<repo>\；結束後解除忙碌
static void RelDownload(wstring gh, std::vector<wstring> names, wstring dir) {
    int ok = 0, fail = 0;
    for (auto& full : names) {
        if (g_stop) { Log(L"已停止"); break; }
        std::error_code ec; wstring to = dir + L"\\" + FileTag(full); fs::create_directories(to, ec);
        std::string o; TokGuard g(TokForRepo(gh, full));
        Log(L"▶ " + full + L"：下載中…");
        int rc = Run(Q(gh) + L" release download -R " + Q(full) + L" -D " + Q(to) + L" -p \"*.exe\" -p \"*.msi\" --clobber", &o, 3600000, true);
        if (rc == -3) { Log(L"已停止"); break; }
        if (rc) { Log(L"✘ 下載失敗：" + FromU8(o)); fail++; } else { Log(L"✔ 已下載：" + to); ok++; }
    }
    Log(L"下載結束：成功 " + std::to_wstring(ok) + L"、失敗 " + std::to_wstring(fail));
    PostMessageW(hMain, WM_DONE, 0, 0);
}

// 專案名稱就地編輯（雙擊名稱格）：Enter/失焦＝暫存，Esc＝取消；按「設定」才實際改名
static HWND g_ed; static int g_edItem = -1;
static void EditDone(bool ok) {
    HWND e = g_ed; if (!e) return; g_ed = 0;
    wchar_t b[256] = {}; GetWindowTextW(e, b, 256); DestroyWindow(e);
    int i = g_edItem; if (!ok || i < 0 || (size_t)i >= g_nameNew.size()) return;
    wstring nm = b; while (!nm.empty() && iswspace(nm.back())) nm.pop_back(); while (!nm.empty() && iswspace(nm.front())) nm.erase(0, 1);
    if (nm.empty()) return;
    for (wchar_t c : nm) if (!(iswalnum(c) && c < 128) && c != L'-' && c != L'_' && c != L'.') { MessageBoxW(hMain, L"專案名稱只能使用英文字母、數字、- _ .", L"提示", MB_ICONWARNING); return; }
    wstring owner = g_nameOrig[i].substr(0, g_nameOrig[i].find(L'/') + 1);
    g_nameNew[i] = owner + nm; ListView_SetItemText(hList, i, 1, (LPWSTR)g_nameNew[i].c_str());
}
static LRESULT CALLBACK EdProc(HWND h, UINT m, WPARAM w, LPARAM l, UINT_PTR, DWORD_PTR) {
    if (m == WM_GETDLGCODE) return DLGC_WANTALLKEYS;
    if (m == WM_NCPAINT) {   // 系統的黑色外框改用主題強調色
        HDC dc = GetWindowDC(h); RECT r; GetWindowRect(h, &r); OffsetRect(&r, -r.left, -r.top);
        HBRUSH b = CreateSolidBrush(T().accent); FrameRect(dc, &r, b); DeleteObject(b); ReleaseDC(h, dc); return 0;
    }
    if (m == WM_KEYDOWN && w == VK_RETURN) { EditDone(true); return 0; }
    if (m == WM_KEYDOWN && w == VK_ESCAPE) { EditDone(false); return 0; }
    if (m == WM_KILLFOCUS) { EditDone(true); return 0; }
    return DefSubclassProc(h, m, w, l);
}
static void BeginEdit(int i) {
    if (g_ed) EditDone(true);
    RECT rc{}; ListView_GetSubItemRect(hList, i, 1, LVIR_BOUNDS, &rc);
    wstring cur = g_nameNew[i]; cur = cur.substr(cur.find(L'/') + 1);
    g_edItem = i;
    g_ed = CreateWindowExW(0, L"EDIT", cur.c_str(), WS_CHILD | WS_VISIBLE | WS_BORDER | ES_AUTOHSCROLL, rc.left, rc.top, rc.right - rc.left, rc.bottom - rc.top, hList, 0, 0, 0);   // 配色由 ListProc 的 WM_CTLCOLOREDIT 處理
    SendMessageW(g_ed, WM_SETFONT, (WPARAM)hFont, TRUE);
    SetWindowSubclass(g_ed, EdProc, 1, 0);
    SetFocus(g_ed); SendMessageW(g_ed, EM_SETSEL, 0, -1);
}

// 專案清單排序（專案名稱／公開狀態／Release 執行檔／上次更新）；連同待套用值與勾選狀態一起重排，序號重新編號
static int g_rCol = -1; static bool g_rAsc = true;
static void SortRepos() {
    if (g_ed) EditDone(true);
    size_t n = g_nameNew.size(); if (g_rCol < 1 || n < 2 || (size_t)ListView_GetItemCount(hList) != n) return;
    std::vector<size_t> ix(n); for (size_t i = 0; i < n; i++) ix[i] = i;
    std::vector<bool> ck(n); for (size_t i = 0; i < n; i++) ck[i] = ListView_GetCheckState(hList, (int)i) != 0;
    auto rank = [&](size_t i) { const wstring& v = g_visNew[i]; return v == L"公開" ? 0 : v == L"私人" ? 1 : 2; };
    std::stable_sort(ix.begin(), ix.end(), [&](size_t a, size_t b) {
        if (g_rCol == 4) {   // Release 執行檔：有 → 無執行檔 → 無 Release → 未查詢；同組依名稱
            auto rr = [&](size_t i) { const wstring& r = g_rel[g_nameOrig[i]]; return r.compare(0, 2, L"有：") == 0 ? 0 : r == L"無執行檔" ? 1 : r == L"無 Release" ? 2 : 3; };
            int d = rr(a) - rr(b); if (d) return g_rAsc ? d < 0 : d > 0; return _wcsicmp(g_nameNew[a].c_str(), g_nameNew[b].c_str()) < 0; }
        if (g_rCol == 5) {   // 上次更新：無日期者不論升降都排最後；同日依名稱
            const wstring& x = g_pushed[a]; const wstring& y = g_pushed[b];
            if (x.empty() != y.empty()) return y.empty();
            int d = x.compare(y); if (d) return g_rAsc ? d < 0 : d > 0; return _wcsicmp(g_nameNew[a].c_str(), g_nameNew[b].c_str()) < 0; }
        if (g_rCol == 3) { int d = rank(a) - rank(b); if (d) return g_rAsc ? d < 0 : d > 0; return _wcsicmp(g_nameNew[a].c_str(), g_nameNew[b].c_str()) < 0; }
        int d = _wcsicmp(g_nameNew[a].c_str(), g_nameNew[b].c_str()); return g_rAsc ? d < 0 : d > 0; });
    std::vector<wstring> no = g_nameOrig, nn = g_nameNew, vo = g_visOrig, vn = g_visNew, pu = g_pushed; std::vector<bool> c2 = ck;
    for (size_t i = 0; i < n; i++) { g_nameOrig[i] = no[ix[i]]; g_nameNew[i] = nn[ix[i]]; g_visOrig[i] = vo[ix[i]]; g_visNew[i] = vn[ix[i]]; g_pushed[i] = pu[ix[i]]; ck[i] = c2[ix[i]]; }
    SendMessageW(hList, WM_SETREDRAW, FALSE, 0);
    for (size_t i = 0; i < n; i++) {
        wstring no2 = std::to_wstring(i + 1), cell = VisCell(i);
        ListView_SetItemText(hList, (int)i, 0, (LPWSTR)no2.c_str());
        ListView_SetItemText(hList, (int)i, 1, (LPWSTR)g_nameNew[i].c_str());
        ListView_SetItemText(hList, (int)i, 2, (LPWSTR)L"開啟網頁");
        ListView_SetItemText(hList, (int)i, 3, (LPWSTR)cell.c_str());
        ListView_SetItemText(hList, (int)i, 4, (LPWSTR)g_rel[g_nameOrig[i]].c_str());
        ListView_SetItemText(hList, (int)i, 5, (LPWSTR)PushedCell(i));
        wstring url = CloneUrl(g_nameOrig[i]); ListView_SetItemText(hList, (int)i, 6, (LPWSTR)url.c_str());
        ListView_SetCheckState(hList, (int)i, ck[i]);
    }
    HWND hd = ListView_GetHeader(hList);
    for (int c = 0; c < 6; c++) {
        HDITEMW hi{ HDI_FORMAT }; Header_GetItem(hd, c, &hi);
        hi.fmt &= ~(HDF_SORTUP | HDF_SORTDOWN); if (c == g_rCol) hi.fmt |= g_rAsc ? HDF_SORTUP : HDF_SORTDOWN;
        Header_SetItem(hd, c, &hi);
    }
    SendMessageW(hList, WM_SETREDRAW, TRUE, 0); InvalidateRect(hList, 0, TRUE);
}

// ---------- UI ----------
static HWND Mk(const wchar_t* cls, const wchar_t* txt, DWORD st, int id, DWORD ex = 0) {
    return CreateWindowExW(ex, cls, txt, WS_CHILD | st, 0, 0, 0, 0, hMain, (HMENU)(INT_PTR)id, 0, 0);
}
static std::vector<HWND> g_pg[7];
// 備份記錄頁：掃描備份資料夾內的 .7z，由新到舊列出（格式 YYYYMMDD_HHMMSS_帳號@名稱.7z；舊格式 YYYYMMDD_HHMMSS_名稱.7z、YYYYMMDD_名稱.7z）
struct HistRow { wstring key, when, name, size, file; double mb; int grp = 0; };
static std::vector<HistRow> g_hist; static int g_hCol = 1; static bool g_hAsc = true;   // 預設：專案名稱 → 備份時間（舊到新）
static std::vector<wstring> HistChecked() {
    std::vector<wstring> v;
    for (int i = 0, n = ListView_GetItemCount(hHist); i < n; i++) if (ListView_GetCheckState(hHist, i)) { wchar_t f[512] = {}; ListView_GetItemText(hHist, i, 3, f, 512); v.push_back(f); }
    return v;
}
static void FillHistory() {
    auto keep = HistChecked();
    // 主排序依所點欄位（可升降），同值時固定依「專案名稱 → 備份時間（舊到新）」
    auto c3 = [](int x) { return x < 0 ? -1 : x > 0 ? 1 : 0; };
    std::stable_sort(g_hist.begin(), g_hist.end(), [&](const HistRow& a, const HistRow& b) {
        int d = 0;
        switch (g_hCol) {
        case 1: d = c3(_wcsicmp(a.name.c_str(), b.name.c_str())); break;
        case 2: d = a.mb < b.mb ? -1 : a.mb > b.mb ? 1 : 0; break;
        case 3: d = c3(_wcsicmp(a.file.c_str(), b.file.c_str())); break;
        default: d = c3(a.key.compare(b.key)); }
        if (d) return g_hAsc ? d < 0 : d > 0;
        d = c3(_wcsicmp(a.name.c_str(), b.name.c_str())); if (d) return d < 0;
        return a.key < b.key;
    });
    SendMessageW(hHist, WM_SETREDRAW, FALSE, 0);
    ListView_DeleteAllItems(hHist);
    int i = 0;
    for (auto& r : g_hist) {
        LVITEMW it{ LVIF_TEXT, i }; it.pszText = (LPWSTR)r.when.c_str(); ListView_InsertItem(hHist, &it);
        ListView_SetItemText(hHist, i, 1, (LPWSTR)r.name.c_str());
        ListView_SetItemText(hHist, i, 2, (LPWSTR)r.size.c_str());
        ListView_SetItemText(hHist, i, 3, (LPWSTR)r.file.c_str());
        for (auto& k : keep) if (k == r.file) { ListView_SetCheckState(hHist, i, TRUE); break; }
        i++;
    }
    HWND hd = ListView_GetHeader(hHist);
    for (int c = 0; c < 4; c++) {   // 標題顯示排序箭頭
        HDITEMW hi{ HDI_FORMAT }; Header_GetItem(hd, c, &hi);
        hi.fmt &= ~(HDF_SORTUP | HDF_SORTDOWN); if (c == g_hCol) hi.fmt |= g_hAsc ? HDF_SORTUP : HDF_SORTDOWN;
        Header_SetItem(hd, c, &hi);
    }
    SendMessageW(hHist, WM_SETREDRAW, TRUE, 0);
}
// 刪除備份記錄中選取的檔案（移到資源回收筒，可還原）
static void DeleteHistory() {
    if (g_run) { MessageBoxW(hMain, L"備份進行中，請稍後再刪除。", L"提示", MB_ICONINFORMATION); return; }
    wstring dir = GetText(hOut), paths; std::vector<wstring> files;
    for (int i = 0, n = ListView_GetItemCount(hHist); i < n; i++) {
        if (!ListView_GetCheckState(hHist, i)) continue;
        wchar_t f[512] = {}; ListView_GetItemText(hHist, i, 3, f, 512);
        files.push_back(f); paths += (fs::path(dir) / f).wstring(); paths.push_back(L'\0');
    }
    if (files.empty()) { MessageBoxW(hMain, L"請先勾選要刪除的備份檔。", L"提示", MB_ICONINFORMATION); return; }
    wstring msg = L"要刪除以下 " + std::to_wstring(files.size()) + L" 個備份檔嗎？（會移到資源回收筒）\n";
    for (size_t i = 0; i < files.size() && i < 10; i++) msg += L"\n    " + files[i];
    if (files.size() > 10) msg += L"\n    …";
    if (MessageBoxW(hMain, msg.c_str(), L"刪除備份", MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2) != IDYES) return;
    paths.push_back(L'\0');
    SHFILEOPSTRUCTW op{}; op.hwnd = hMain; op.wFunc = FO_DELETE; op.pFrom = paths.c_str(); op.fFlags = FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT;
    int rc = SHFileOperationW(&op);
    Log(rc || op.fAnyOperationsAborted ? L"✘ 刪除備份未完成" : L"✔ 已刪除 " + std::to_wstring(files.size()) + L" 個備份檔（資源回收筒）");
}
static void RefreshHistory() {
    g_hist.clear();
    std::error_code ec;
    auto dg = [](const wstring& f, size_t from, size_t n) { for (size_t i = from; i < from + n; i++) if (!iswdigit(f[i])) return false; return true; };
    for (auto& e : fs::directory_iterator(GetText(hOut), ec)) {
        wstring f = e.path().filename().wstring();
        if (!e.is_regular_file(ec) || f.size() < 13 || f.substr(f.size() - 3) != L".7z" || f[8] != L'_' || !dg(f, 0, 8)) continue;
        wstring d = f.substr(0, 4) + L"-" + f.substr(4, 2) + L"-" + f.substr(6, 2), tm = L"00:00:00", name;
        wstring key = f.substr(0, 8) + L"000000";
        if (f.size() > 16 && f[15] == L'_' && dg(f, 9, 6)) {
            tm = f.substr(9, 2) + L":" + f.substr(11, 2) + L":" + f.substr(13, 2); key = f.substr(0, 8) + f.substr(9, 6);
            name = f.substr(16, f.size() - 19);
        } else name = f.substr(9, f.size() - 12);
        size_t at = name.find(L'@'); if (at != wstring::npos) name[at] = L'/';   // 新檔名含帳號 → 顯示 owner/repo；舊檔名不含帳號，自成一組
        double mb = (double)e.file_size(ec) / 1048576.0;
        wchar_t sz[32]; swprintf_s(sz, mb >= 1024 ? L"%.2f GB" : L"%.1f MB", mb >= 1024 ? mb / 1024 : mb);
        g_hist.push_back({ key, d + L" " + tm, name, sz, f, mb });
    }
    {   // 依專案名稱（A→Z）編號，相鄰專案顏色不同
        std::vector<wstring> nm; for (auto& r : g_hist) nm.push_back(r.name);
        std::sort(nm.begin(), nm.end(), [](const wstring& a, const wstring& b) { return _wcsicmp(a.c_str(), b.c_str()) < 0; });
        nm.erase(std::unique(nm.begin(), nm.end(), [](const wstring& a, const wstring& b) { return _wcsicmp(a.c_str(), b.c_str()) == 0; }), nm.end());
        for (auto& r : g_hist) for (size_t i = 0; i < nm.size(); i++) if (_wcsicmp(nm[i].c_str(), r.name.c_str()) == 0) { r.grp = (int)i; break; }
    }
    FillHistory();
}
static void Layout();
static void ShowPage(int p) {
    for (int i = 0; i < 7; i++) for (HWND h : g_pg[i]) ShowWindow(h, i == p ? SW_SHOW : SW_HIDE);
    InvalidateRect(hMain, 0, FALSE);   // 卡片上的外框與圖片隨分頁改變
    if (p == 4) StartEnvScan();
    if (p == 5) RefreshHistory();
    if (p == 2) {   // 記錄頁：隱藏期間寫入的文字，顯示時強制重繪並捲到底
        Layout();   // 隱藏期間的尺寸變更：顯示後再套用一次
        UpdateWindow(hTab);   // 先讓分頁控制項完成待處理的重繪，避免之後蓋掉記錄框
        SendMessageW(hLog, EM_SCROLLCARET, 0, 0);
        RedrawWindow(hLog, 0, 0, RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_UPDATENOW);
        PostMessageW(hMain, WM_APP + 20, 0, 0);   // 稍後再補一次重繪
    }
}
// 版面（以 96 DPI 為基準，經 S() 縮放）：標題列 → 頁籤列 → 圓角卡片
static const int CARD_TOP = 92, TOP = 104;   // TOP：卡片內容起點
static RECT g_picRect{};                     // 版權頁 logo 位置
static void Move(HWND h, int x, int y, int w, int ht) { MoveWindow(h, x, y, w, ht, TRUE); }
static void MoveId(int id, int x, int y, int w, int ht) { Move(GetDlgItem(hMain, id), x, y, w, ht); }
static int LineH(HFONT f) {
    HDC dc = GetDC(hMain); HGDIOBJ of = SelectObject(dc, f); TEXTMETRICW tm; GetTextMetricsW(dc, &tm); SelectObject(dc, of); ReleaseDC(hMain, dc);
    return tm.tmHeight;
}
static void Layout() {
    RECT rc; GetClientRect(hMain, &rc);
    int W = rc.right, H = rc.bottom;
    Move(hTab, S(12), S(50), W - S(24), S(36));
    // 標題列右側：登入狀態、佈景主題、登入鈕、logo
    int lh = LineH(hFont), rx = W - S(16) - S(24);
    MoveId(IDC_LOGO, rx, S(13), S(24), S(24));
    rx -= S(10) + S(108); MoveId(IDC_LOGIN, rx, S(9), S(108), S(32));
    rx -= S(14) + S(156); Move(hTheme, rx, S(10), S(156), S(240));
    rx -= S(8) + S(64); MoveId(IDC_THEME_L, rx, S(25) - lh / 2, S(64), lh);
    MoveId(IDC_AUTH, S(240), S(25) - lh / 2, max(S(60), rx - S(14) - S(240)), lh);
    int x = S(24), y = S(TOP), w = W - S(48), by = H - S(56), bh = S(32), lb = by - S(12) - y;
    Move(hList, x, y, w, lb);
    ListView_SetColumnWidth(hList, 0, S(80)); ListView_SetColumnWidth(hList, 2, S(100)); ListView_SetColumnWidth(hList, 3, S(180)); ListView_SetColumnWidth(hList, 4, S(220)); ListView_SetColumnWidth(hList, 5, S(150));
    // Clone URL 至少 360；名稱欄不因它再縮窄（超出時橫向捲動），寬視窗才由名稱欄讓出位置
    int avail = w - S(774) - GetSystemMetricsForDpi(SM_CXVSCROLL, g_dpi) - S(4);
    ListView_SetColumnWidth(hList, 1, max(S(100), max(min(avail, S(360)), avail - S(360))));
    ListView_SetColumnWidth(hList, 6, S(360)); ListView_SetColumnWidth(hList, 7, S(44));
    int ids[] = { IDC_REFRESH, IDC_ALL, IDC_NONE, IDC_START, IDC_STOP, IDC_VIS_SET, IDC_DEL, IDC_REL };
    for (int i = 0; i < 8; i++) MoveId(ids[i], x + i * S(104), by, S(i == 7 ? 130 : 96), bh);
    // 設定頁
    struct { int lbl; HWND ed; } rows[] = { { IDC_LBL1, hOut }, { IDC_LBL2, hGit }, { IDC_LBL3, hGh }, { IDC_LBL4, h7z }, { IDC_LBL5, hDays }, { IDC_LBL6, hKeep } };
    for (int i = 0; i < 6; i++) {
        int ry = y + S(i * 40), mid = ry + S(16);
        MoveId(rows[i].lbl, x, mid - lh / 2, S(135), lh);
        Move(rows[i].ed, x + S(150), mid - lh / 2, i >= 4 ? S(70) : w - S(150) - S(122), lh);   // 外框由 PaintMain 繪製
    }
    Move(hAuto, x, y + S(244), w, S(26));
    { int bid[] = { IDC_BROWSE, IDC_BROWSE_GIT, IDC_BROWSE_GH, IDC_BROWSE_7Z };
      for (int i = 0; i < 4; i++) MoveId(bid[i], x + w - S(100), y + S(i * 40), S(100), bh); }
    MoveId(IDC_SAVE, x, y + S(280), S(120), bh);
    MoveId(IDC_CHECK, x + S(130), y + S(280), S(120), bh);
    Move(hLog, x + S(4), y + S(4), w - S(8), lb - S(8));
    MoveId(IDC_STOP2, x, by, S(120), bh);   // 執行記錄頁的「停止備份」
    // 環境需求頁
    Move(hEnv, x, y, w, lb);
    ListView_SetColumnWidth(hEnv, 3, max(S(100), w - S(440) - S(24)));
    MoveId(IDC_ENV_REFRESH, x, by, S(110), bh);
    // 版權頁：標籤欄寬依標籤文字量測，內容緊接其後
    {
        HDC dc = GetDC(hMain); HGDIOBJ of = SelectObject(dc, hFont);
        SIZE s1, s2; GetTextExtentPoint32W(dc, L"作　　者：", 5, &s1); GetTextExtentPoint32W(dc, L"授權說明：", 5, &s2);
        SelectObject(dc, of); ReleaseDC(hMain, dc);
        int lw = max(s1.cx, s2.cx) + 2, vx = x + lw + S(14), rh = S(26);
        MoveId(IDC_CR_L1, x, y + S(8), lw, rh);       MoveId(IDC_CR_V1, vx, y + S(8), w - lw - S(14), rh);
        MoveId(IDC_CR_L2, x, y + S(44), lw, rh);      MoveId(IDC_CR_V2, vx, y + S(44), w - lw - S(14), S(56));
        MoveId(IDC_CR_L3, x, y + S(108), lw, rh);     MoveId(IDC_CR_V3, vx, y + S(108), w - lw - S(14), rh);
        int px = x + w - S(220), py = max(y + S(140), H - S(24) - S(220));
        g_picRect = { px, py, px + S(220), py + S(220) };   // logo 置於右下
    }
    // 備份記錄頁
    Move(hHist, x, y, w, lb);
    ListView_SetColumnWidth(hHist, 3, max(S(100), w - S(550) - GetSystemMetricsForDpi(SM_CXVSCROLL, g_dpi) - S(4)));
    MoveId(IDC_HIST_REFRESH, x, by, S(110), bh);
    MoveId(IDC_HIST_ALL, x + S(118), by, S(80), bh);
    MoveId(IDC_HIST_NONE, x + S(206), by, S(96), bh);
    MoveId(IDC_HIST_OPEN, x + S(310), by, S(140), bh);
    MoveId(IDC_HIST_DEL, x + S(458), by, S(110), bh);
    // 排程頁
    Move(hSchEn, x, y, w, S(26));
    MoveId(IDC_SCH_L1, x, y + S(56) - lh / 2, S(100), lh);   Move(hSchFreq, x + S(110), y + S(40), S(140), S(240));
    MoveId(IDC_SCH_L2, x, y + S(100) - lh / 2, S(100), lh);  Move(hSchDay, x + S(110), y + S(84), S(140), S(260));
    MoveId(IDC_SCH_L3, x, y + S(144) - lh / 2, S(100), lh);  Move(hSchTime, x + S(110), y + S(130), S(110), S(28));
    Move(hSchNext, x, y + S(174), w, S(28));
    MoveId(IDC_SCH_NOTE, x, y + S(210), w, S(42));
    MoveId(IDC_SCH_NOW, x, y + S(262), S(140), bh);
    MoveId(IDC_SCH_SAVE, x + S(150), y + S(262), S(120), bh);
    InvalidateRect(hMain, 0, FALSE);
}
static void SetBusy(bool b) {
    g_run = b;
    EnableWindow(GetDlgItem(hMain, IDC_START), !b);
    EnableWindow(GetDlgItem(hMain, IDC_REFRESH), !b);
    EnableWindow(GetDlgItem(hMain, IDC_VIS_SET), !b);
    EnableWindow(GetDlgItem(hMain, IDC_DEL), !b);
    EnableWindow(GetDlgItem(hMain, IDC_REL), !b);
    EnableWindow(GetDlgItem(hMain, IDC_STOP), b);
    EnableWindow(GetDlgItem(hMain, IDC_STOP2), b);
}
static void Fill(HDC dc, RECT r, COLORREF c) { HBRUSH b = CreateSolidBrush(c); FillRect(dc, &r, b); DeleteObject(b); }
static Gdiplus::Color GC(COLORREF c) { return Gdiplus::Color(255, GetRValue(c), GetGValue(c), GetBValue(c)); }
// 反鋸齒圓角矩形；edge 為 CLR_NONE 表示不畫框線
static void Round(Gdiplus::Graphics& g, RECT r, int rad, COLORREF fill, COLORREF edge = CLR_NONE) {
    g.SetSmoothingMode(Gdiplus::SmoothingModeAntiAlias);
    Gdiplus::REAL x = r.left + 0.5f, y = r.top + 0.5f, w = (Gdiplus::REAL)(r.right - r.left - 1), h = (Gdiplus::REAL)(r.bottom - r.top - 1), d = (Gdiplus::REAL)(rad * 2);
    Gdiplus::GraphicsPath p;
    p.AddArc(x, y, d, d, 180, 90); p.AddArc(x + w - d, y, d, d, 270, 90); p.AddArc(x + w - d, y + h - d, d, d, 0, 90); p.AddArc(x, y + h - d, d, d, 90, 90); p.CloseFigure();
    Gdiplus::SolidBrush br(GC(fill)); g.FillPath(&br, &p);
    if (edge != CLR_NONE) { Gdiplus::Pen pen(GC(edge)); g.DrawPath(&pen, &p); }
}
static void Round(HDC dc, RECT r, int rad, COLORREF fill, COLORREF edge = CLR_NONE) { Gdiplus::Graphics g(dc); Round(g, r, rad, fill, edge); }
static void Text(HDC dc, const wchar_t* s, RECT r, HFONT f, COLORREF c, UINT fmt) {
    HGDIOBJ of = SelectObject(dc, f); SetBkMode(dc, TRANSPARENT); SetTextColor(dc, c);
    DrawTextW(dc, s, -1, &r, fmt | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX); SelectObject(dc, of);
}
// 雙緩衝：先畫到記憶體點陣圖，再一次貼上
static void Buffered(HDC dc, const RECT& r, const std::function<void(HDC)>& draw) {
    HDC m = CreateCompatibleDC(dc); HBITMAP b = CreateCompatibleBitmap(dc, max(1, r.right - r.left), max(1, r.bottom - r.top));
    HGDIOBJ ob = SelectObject(m, b); SetViewportOrgEx(m, -r.left, -r.top, 0);
    draw(m);
    BitBlt(dc, r.left, r.top, r.right - r.left, r.bottom - r.top, m, r.left, r.top, SRCCOPY);
    SelectObject(m, ob); DeleteObject(b); DeleteDC(m);
}
// 按鈕與選單的四種狀態色：一般、懸停、按下、停用
static COLORREF StateColor(COLORREF c, bool hot, bool down, bool disabled) {
    if (disabled) return Mix(c, T().card, 30);
    if (down) return Mix(c, RGB(0, 0, 0), 72);
    if (hot) return Mix(c, T().isDark ? RGB(255, 255, 255) : RGB(0, 0, 0), 87);
    return c;
}
static bool IsHot(HWND h) { return GetPropW(h, L"hot") != 0; }
static void DrawItem(DRAWITEMSTRUCT* d) {
    RECT r = d->rcItem;
    if (d->CtlType == ODT_MENU) {   // 系統匣與帳號選單
        bool off = (d->itemState & (ODS_GRAYED | ODS_DISABLED)) != 0, hot = !off && (d->itemState & ODS_SELECTED);
        Fill(d->hDC, r, T().card);
        if (hot) { RECT in = r; InflateRect(&in, -S(3), -S(1)); Round(d->hDC, in, S(6), T().accent); }
        RECT t = r; t.left += S(14);
        Text(d->hDC, (const wchar_t*)d->itemData, t, hFont, off ? Mix(T().sub, T().card, 50) : hot ? OnColor(T().accent) : T().text, DT_LEFT);
        return;
    }
    if (d->CtlType == ODT_STATIC) {   // 下次執行時間：數字與時間用等寬字型，中文用介面字型（Consolas 沒有中文字形）
        Fill(d->hDC, r, T().card);
        wchar_t s[64] = {}; GetWindowTextW(d->hwndItem, s, 64);
        auto ascii = [&](size_t i) { return s[i] < 128; };
        for (size_t i = 0, n = wcslen(s), j; i < n; i = j) {
            for (j = i + 1; j < n && ascii(j) == ascii(i); j++) {}
            wstring run(s + i, j - i); HFONT f = ascii(i) ? hMonoB : hTitle;
            HGDIOBJ of = SelectObject(d->hDC, f); SIZE sz; GetTextExtentPoint32W(d->hDC, run.c_str(), (int)run.size(), &sz); SelectObject(d->hDC, of);
            Text(d->hDC, run.c_str(), r, f, T().text, DT_LEFT); r.left += sz.cx;
        }
        return;
    }
    if (d->CtlType == ODT_COMBOBOX) {
        if (d->itemState & ODS_COMBOBOXEDIT) { InvalidateRect(d->hwndItem, 0, FALSE); return; }   // 收合狀態由 CtlProc 繪製
        bool sel = (d->itemState & ODS_SELECTED) != 0;
        Fill(d->hDC, r, sel ? T().accent : T().card);
        wchar_t s[64] = {}; if ((int)d->itemID >= 0 && SendMessageW(d->hwndItem, CB_GETLBTEXTLEN, d->itemID, 0) < 64) SendMessageW(d->hwndItem, CB_GETLBTEXT, d->itemID, (LPARAM)s);
        RECT t = r; t.left += S(10);
        Text(d->hDC, s, t, hFont, sel ? OnColor(T().accent) : T().text, DT_LEFT);
        return;
    }
    Buffered(d->hDC, r, [&](HDC dc) {   // 圓角按鈕
        wchar_t txt[64]; GetWindowTextW(d->hwndItem, txt, 64);
        bool off = (d->itemState & ODS_DISABLED) != 0, down = (d->itemState & ODS_SELECTED) != 0;
        COLORREF bg = StateColor(BtnColor((int)d->CtlID), IsHot(d->hwndItem), down, off);
        Fill(dc, r, d->CtlID == IDC_LOGIN ? T().bg : T().card);
        Round(dc, r, S(8), bg);
        if ((d->itemState & ODS_FOCUS) && !(d->itemState & ODS_NOFOCUSRECT)) { RECT in = r; InflateRect(&in, -S(3), -S(3)); Round(dc, in, S(6), bg, OnColor(BtnColor((int)d->CtlID))); }
        Text(dc, txt, r, hBold, off ? Mix(T().sub, bg, 70) : OnColor(BtnColor((int)d->CtlID)), DT_CENTER);
    });
}
// 按鈕、核取方塊、下拉選單共用：追蹤懸停；核取方塊與下拉選單另行自繪
static LRESULT CALLBACK CtlProc(HWND h, UINT m, WPARAM w, LPARAM l, UINT_PTR kind, DWORD_PTR) {   // kind：1 按鈕、2 核取方塊、3 下拉選單
    if (m == WM_MOUSEMOVE && !IsHot(h)) {
        SetPropW(h, L"hot", (HANDLE)1);
        TRACKMOUSEEVENT t{ sizeof t, TME_LEAVE, h, 0 }; TrackMouseEvent(&t);
        InvalidateRect(h, 0, FALSE);
    }
    if (m == WM_MOUSELEAVE) { RemovePropW(h, L"hot"); InvalidateRect(h, 0, FALSE); }
    if (m == WM_NCDESTROY) { RemovePropW(h, L"hot"); RemoveWindowSubclass(h, CtlProc, kind); }
    if (kind == 1) return DefSubclassProc(h, m, w, l);
    if (m == WM_ERASEBKGND) return 1;
    if (m == WM_PAINT) {
        PAINTSTRUCT ps; HDC pdc = BeginPaint(h, &ps);
        RECT r; GetClientRect(h, &r);
        Buffered(pdc, r, [&](HDC dc) {
            bool off = !IsWindowEnabled(h), hot = IsHot(h), focus = GetFocus() == h;
            Fill(dc, r, GetDlgCtrlID(h) == IDC_THEME ? T().bg : T().card);
            COLORREF fg = off ? Mix(T().sub, T().card, 50) : T().text;
            if (kind == 2) {
                bool on = SendMessageW(h, BM_GETCHECK, 0, 0) == BST_CHECKED, down = (SendMessageW(h, BM_GETSTATE, 0, 0) & BST_PUSHED) != 0;
                int k = S(18), top = (r.bottom - k) / 2;
                RECT box{ 0, top, k, top + k };
                COLORREF face = on ? StateColor(T().accent, hot, down, off) : off ? T().bg : down ? Mix(T().accent, T().card, 28) : hot ? Mix(T().accent, T().card, 12) : T().card;
                Round(dc, box, S(4), face, on ? face : (hot || focus) && !off ? T().accent : Mix(T().sub, T().card, 55));
                if (on) Text(dc, L"✓", box, hBold, OnColor(T().accent), DT_CENTER);
                wchar_t s[128]; GetWindowTextW(h, s, 128);
                RECT t = r; t.left = k + S(8);
                Text(dc, s, t, hFont, fg, DT_LEFT);
            } else {
                bool open = SendMessageW(h, CB_GETDROPPEDSTATE, 0, 0) != 0;
                COLORREF face = off ? T().bg : open ? Mix(T().accent, T().card, 20) : hot ? Mix(T().accent, T().card, 8) : T().card;
                Round(dc, r, S(8), face, (hot || open || focus) && !off ? T().accent : T().border);
                wchar_t s[64] = {}; int i = (int)SendMessageW(h, CB_GETCURSEL, 0, 0);
                if (i >= 0 && SendMessageW(h, CB_GETLBTEXTLEN, i, 0) < 64) SendMessageW(h, CB_GETLBTEXT, i, (LPARAM)s);
                RECT t = r; t.left += S(10); t.right -= S(24);
                Text(dc, s, t, hFont, fg, DT_LEFT | DT_END_ELLIPSIS);
                RECT a = r; a.left = r.right - S(26);
                Text(dc, L"▾", a, hBold, off ? fg : T().sub, DT_CENTER);
            }
        });
        EndPaint(h, &ps); return 0;
    }
    LRESULT res = DefSubclassProc(h, m, w, l);
    switch (m) {   // 狀態改變時系統可能直接繪製：一律重畫
    case BM_SETCHECK: case BM_SETSTATE: case CB_SETCURSEL: case CB_SHOWDROPDOWN: case WM_LBUTTONDOWN: case WM_LBUTTONUP: case WM_LBUTTONDBLCLK:
    case WM_KEYDOWN: case WM_KEYUP: case WM_SETFOCUS: case WM_KILLFOCUS: case WM_ENABLE: case WM_CAPTURECHANGED: case WM_UPDATEUISTATE: case WM_SETTEXT: case WM_MOUSEWHEEL:
        InvalidateRect(h, 0, FALSE);
    }
    return res;
}
// 清單核取方塊：以目前主題與 DPI 產生狀態圖示清單（順序：未勾選、已勾選），取代系統的淺色方塊
// LVS_SHAREIMAGELISTS 下控制項不代為釋放，每個清單各持一份，換下的舊清單在此銷毀
static void SetCheckImages(HWND h) {
    if (!(ListView_GetExtendedListViewStyle(h) & LVS_EX_CHECKBOXES)) return;
    int k = S(18);
    HIMAGELIST il = ImageList_Create(k, k, ILC_COLOR32, 2, 0);
    if (!il) return;
    for (int on = 0; on < 2; on++) {
        Gdiplus::Bitmap bm(k, k, PixelFormat32bppARGB);
        {
            Gdiplus::Graphics g(&bm);
            RECT box{ S(1), S(1), k - S(1), k - S(1) };
            Round(g, box, S(3), on ? T().accent : T().card, on ? T().accent : Mix(T().sub, T().card, 70));
            if (on) {
                Gdiplus::Pen pen(GC(OnColor(T().accent)), k / 9.0f);
                Gdiplus::PointF pt[] = { { k * 0.27f, k * 0.52f }, { k * 0.43f, k * 0.68f }, { k * 0.74f, k * 0.34f } };
                g.DrawLines(&pen, pt, 3);
            }
        }
        HICON ic = 0;
        if (bm.GetHICON(&ic) != Gdiplus::Ok || ImageList_AddIcon(il, ic) < 0) { if (ic) DestroyIcon(ic); ImageList_Destroy(il); return; }
        DestroyIcon(ic);
    }
    HIMAGELIST old = ListView_SetImageList(h, il, LVSIL_STATE);
    if (old) ImageList_Destroy(old);
}
// ListView：標題列依主題自繪（含懸停、按下），就地編輯框配色
static HBRUSH g_brBg, g_brCard;
static LRESULT CALLBACK ListProc(HWND h, UINT m, WPARAM w, LPARAM l, UINT_PTR, DWORD_PTR) {
    if (m == WM_CTLCOLOREDIT) { SetTextColor((HDC)w, T().text); SetBkColor((HDC)w, T().card); return (LRESULT)g_brCard; }
    if (m == WM_THEMECHANGED || m == WM_SYSCOLORCHANGE || m == WM_DPICHANGED_AFTERPARENT) {   // 系統可能重建預設核取方塊：處理完後換回主題圖示
        LRESULT r = DefSubclassProc(h, m, w, l); SetCheckImages(h); return r;
    }
    if (m == WM_NOTIFY && ((NMHDR*)l)->code == NM_CUSTOMDRAW && ((NMHDR*)l)->hwndFrom == ListView_GetHeader(h)) {
        auto* cd = (NMCUSTOMDRAW*)l; HWND hd = cd->hdr.hwndFrom; COLORREF face = Mix(T().border, T().card, 30);
        if (cd->dwDrawStage == CDDS_PREPAINT) { Fill(cd->hdc, cd->rc, face); return CDRF_NOTIFYITEMDRAW | CDRF_NOTIFYPOSTPAINT; }
        if (cd->dwDrawStage == CDDS_ITEMPREPAINT) {
            int i = (int)cd->dwItemSpec; RECT r = cd->rc;
            HDHITTESTINFO ht{}; GetCursorPos(&ht.pt); ScreenToClient(hd, &ht.pt);
            bool hot = (int)SendMessageW(hd, HDM_HITTEST, 0, (LPARAM)&ht) == i && (ht.flags & HHT_ONHEADER), down = (cd->uItemState & CDIS_SELECTED) != 0;
            Fill(cd->hdc, r, down ? Mix(T().accent, face, 30) : hot ? Mix(T().accent, face, 14) : face);
            RECT ln{ r.right - 1, r.top + S(5), r.right, r.bottom - S(5) }; Fill(cd->hdc, ln, T().border);
            wchar_t s[96] = {}; HDITEMW hi{ HDI_TEXT | HDI_FORMAT }; hi.pszText = s; hi.cchTextMax = 96; Header_GetItem(hd, i, &hi);
            RECT t = r; t.left += S(6); t.right -= S(6);
            if (hi.fmt & (HDF_SORTUP | HDF_SORTDOWN)) { Text(cd->hdc, hi.fmt & HDF_SORTUP ? L"▲" : L"▼", t, hFont, T().accent, DT_RIGHT); t.right -= S(18); }
            Text(cd->hdc, s, t, hBold, T().sub, DT_LEFT | DT_END_ELLIPSIS);
            return CDRF_SKIPDEFAULT;
        }
        if (cd->dwDrawStage == CDDS_POSTPAINT) {   // 最後一欄右側的空白
            RECT last{}; int n = Header_GetItemCount(hd); if (n) Header_GetItemRect(hd, n - 1, &last);
            RECT cr; GetClientRect(hd, &cr); cr.left = last.right; if (cr.left < cr.right) Fill(cd->hdc, cr, face);
        }
        return CDRF_DODEFAULT;
    }
    return DefSubclassProc(h, m, w, l);
}
// 主視窗背景：標題、卡片、輸入框外框、清單外框、版權頁 logo
static void PaintMain(HDC dc, const RECT& rc) {
    Fill(dc, rc, T().bg);
    RECT title{ S(16), S(6), S(236), S(44) };
    Text(dc, L"GitHub 專案備份工具", title, hTitle, T().text, DT_LEFT);
    RECT card{ S(12), S(CARD_TOP), rc.right - S(12), rc.bottom - S(12) };
    Round(dc, card, S(10), T().card, T().border);
    int page = TabCtrl_GetCurSel(hTab);
    auto child = [](HWND h) { RECT r; GetWindowRect(h, &r); MapWindowPoints(0, hMain, (POINT*)&r, 2); return r; };
    if (page == 1) for (HWND e : { hOut, hGit, hGh, h7z, hDays, hKeep }) {
        RECT r = child(e); int mid = (r.top + r.bottom) / 2;
        RECT f{ r.left - S(10), mid - S(16), r.right + S(10), mid + S(16) };
        Round(dc, f, S(8), T().card, GetFocus() == e ? T().accent : T().border);
    }
    if (T().isDark) {   // 右上角 logo 為深色圖形，加淺色襯底
        RECT r = child(GetDlgItem(hMain, IDC_LOGO)); InflateRect(&r, S(3), S(3)); Round(dc, r, S(8), LOGO_PLATE);
    }
    for (HWND h : { hList, hLog, hEnv, hHist }) if (IsWindowVisible(h)) {
        RECT r = child(h); int pad = h == hLog ? S(4) : 1; InflateRect(&r, pad, pad);
        Round(dc, r, S(8), T().card, T().border);
    }
    if (page == 6) {   // logo 底色去背，融入卡片
        if (T().isDark) Round(dc, g_picRect, S(12), LOGO_PLATE);
        static Gdiplus::Bitmap* logo = Gdiplus::Bitmap::FromResource(GetModuleHandleW(0), MAKEINTRESOURCEW(2));
        if (logo && logo->GetLastStatus() == Gdiplus::Ok) {   // 資源載入失敗時略過
            Gdiplus::Graphics g(dc); g.SetInterpolationMode(Gdiplus::InterpolationModeHighQualityBicubic);
            Gdiplus::ImageAttributes ia; ia.SetColorKey(Gdiplus::Color(232, 232, 232), Gdiplus::Color(248, 248, 248));
            g.DrawImage(logo, Gdiplus::Rect(g_picRect.left, g_picRect.top, g_picRect.right - g_picRect.left, g_picRect.bottom - g_picRect.top),
                        0, 0, (INT)logo->GetWidth(), (INT)logo->GetHeight(), Gdiplus::UnitPixel, &ia);
        }
    }
}
// 清單格線依主題自繪（系統格線在深色底上過亮）；畫在雙緩衝的 CDDS_POSTPAINT
static void DrawGrid(HWND h, HDC dc) {
    HWND hd = ListView_GetHeader(h);
    RECT cr, hr; GetClientRect(h, &cr); GetWindowRect(hd, &hr); MapWindowPoints(0, h, (POINT*)&hr, 2);
    int top = hr.bottom, rowH = S(29), y = top;
    RECT ir; if (ListView_GetItemCount(h) && ListView_GetItemRect(h, ListView_GetTopIndex(h), &ir, LVIR_BOUNDS)) { y = ir.top; rowH = max(1, ir.bottom - ir.top); }
    COLORREF c = Mix(T().border, T().card, 70);
    for (y += rowH; y < cr.bottom; y += rowH) if (y > top) { RECT l{ 0, y - 1, cr.right, y }; Fill(dc, l, c); }
    for (int i = 0, n = Header_GetItemCount(hd); i < n; i++) {
        RECT r; Header_GetItemRect(hd, i, &r); MapWindowPoints(hd, h, (POINT*)&r, 2);
        RECT l{ r.right - 1, top, r.right, cr.bottom }; Fill(dc, l, c);
    }
}
// 時間選擇器沒有配色 API：深色主題下先畫到記憶體，再依亮度把「白底黑字」換成卡片色與文字色（上下鈕同樣處理）
static LRESULT CALLBACK DtpProc(HWND h, UINT m, WPARAM w, LPARAM l, UINT_PTR, DWORD_PTR) {
    if (!T().isDark) return DefSubclassProc(h, m, w, l);
    if (m == WM_ERASEBKGND) return 1;
    if (m == WM_PAINT) {
        PAINTSTRUCT ps; HDC dc = BeginPaint(h, &ps); RECT r; GetClientRect(h, &r);
        int cx = max(1, r.right), cy = max(1, r.bottom);
        BITMAPINFO bi{}; bi.bmiHeader = { sizeof(BITMAPINFOHEADER), cx, -cy, 1, 32, BI_RGB };
        void* bits = 0; HDC mem = CreateCompatibleDC(dc);
        HBITMAP bm = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &bits, 0, 0); HGDIOBJ ob = SelectObject(mem, bm);
        FillRect(mem, &r, (HBRUSH)GetStockObject(WHITE_BRUSH));
        DefSubclassProc(h, WM_PAINT, (WPARAM)mem, 0);
        GdiFlush();
        COLORREF bg = T().card, fg = T().text;
        DWORD* px = (DWORD*)bits;
        for (int i = 0; px && i < cx * cy; i++) {
            int dark = 255 - (int)((((px[i] >> 16) & 255) * 30 + ((px[i] >> 8) & 255) * 59 + (px[i] & 255) * 11) / 100);
            auto ch = [&](int a, int b) { return a + (b - a) * dark / 255; };
            px[i] = (ch(GetRValue(bg), GetRValue(fg)) << 16) | (ch(GetGValue(bg), GetGValue(fg)) << 8) | ch(GetBValue(bg), GetBValue(fg));
        }
        BitBlt(dc, 0, 0, cx, cy, mem, 0, 0, SRCCOPY);
        SelectObject(mem, ob); DeleteObject(bm); DeleteDC(mem); EndPaint(h, &ps); return 0;
    }
    if (m == WM_NCPAINT) {
        DefSubclassProc(h, m, w, l);
        RECT wr, cr; GetWindowRect(h, &wr); GetClientRect(h, &cr); MapWindowPoints(h, 0, (POINT*)&cr, 2);
        OffsetRect(&cr, -wr.left, -wr.top); OffsetRect(&wr, -wr.left, -wr.top);
        HDC dc = GetWindowDC(h);
        ExcludeClipRect(dc, cr.left, cr.top, cr.right, cr.bottom);
        Fill(dc, wr, T().card);
        HBRUSH b = CreateSolidBrush(T().border); FrameRect(dc, &wr, b); DeleteObject(b);
        ReleaseDC(h, dc); return 0;
    }
    return DefSubclassProc(h, m, w, l);
}
// 套用目前主題：即時更新所有控制項，不需重啟
static void ApplyTheme() {
    if (g_brBg) DeleteObject(g_brBg);
    if (g_brCard) DeleteObject(g_brCard);
    g_brBg = CreateSolidBrush(T().bg); g_brCard = CreateSolidBrush(T().card);
    const wchar_t* vs = T().isDark ? L"DarkMode_Explorer" : L"Explorer";
    for (HWND h : { hList, hEnv, hHist }) {
        ListView_SetBkColor(h, T().card); ListView_SetTextBkColor(h, T().card); ListView_SetTextColor(h, T().text);
        SetWindowTheme(h, vs, 0);
        SetCheckImages(h);
    }
    SetWindowTheme(hLog, vs, 0);
    for (HWND h : { hSchFreq, hSchDay, hTheme }) { COMBOBOXINFO ci{ sizeof ci }; if (GetComboBoxInfo(h, &ci)) SetWindowTheme(ci.hwndList, vs, 0); }
    BOOL dark = T().isDark;
    DwmSetWindowAttribute(hMain, 20 /* DWMWA_USE_IMMERSIVE_DARK_MODE */, &dark, sizeof dark);
    SetWindowPos(hMain, 0, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
    SendMessageW(hLog, EM_SETBKGNDCOLOR, 0, T().card);
    CHARFORMAT2W cf{}; cf.cbSize = sizeof cf; cf.dwMask = CFM_COLOR; cf.crTextColor = T().text;
    SendMessageW(hLog, EM_SETCHARFORMAT, SCF_ALL, (LPARAM)&cf);       // 既有記錄
    SendMessageW(hLog, EM_SETCHARFORMAT, SCF_DEFAULT, (LPARAM)&cf);   // 之後寫入的記錄
    RedrawWindow(hMain, 0, 0, RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN);
}
// 自繪選單項目：四種狀態由 DrawItem 處理
static void ShowMenuTheme(HMENU mn, std::vector<wstring>& items, const std::vector<UINT>& ids) {
    MENUINFO mi{ sizeof mi }; mi.fMask = MIM_BACKGROUND; mi.hbrBack = g_brCard; SetMenuInfo(mn, &mi);
    for (size_t i = 0; i < items.size(); i++) AppendMenuW(mn, MF_OWNERDRAW, ids[i], (LPCWSTR)items[i].c_str());
}
// 依 DPI 建立字型並套用到所有控制項
static void ApplyDpi() {
    auto mk = [](int px, int wt, const wchar_t* face) { return CreateFontW(-S(px), 0, 0, 0, wt, 0, 0, 0, DEFAULT_CHARSET, 0, 0, CLEARTYPE_QUALITY, 0, face); };
    HFONT old[] = { hFont, hBold, hTitle, hMono, hMonoB, hIcon };
    hFont = mk(14, FW_NORMAL, L"Microsoft JhengHei UI"); hBold = mk(14, FW_BOLD, L"Microsoft JhengHei UI");
    hTitle = mk(19, FW_BOLD, L"Microsoft JhengHei UI"); hMono = mk(14, FW_NORMAL, L"Consolas"); hMonoB = mk(17, FW_BOLD, L"Consolas");
    hIcon = mk(14, FW_NORMAL, L"Segoe MDL2 Assets");
    EnumChildWindows(hMain, [](HWND h, LPARAM) -> BOOL { SendMessageW(h, WM_SETFONT, (WPARAM)hFont, TRUE); return TRUE; }, 0);
    for (HWND h : { hDays, hKeep }) SendMessageW(h, WM_SETFONT, (WPARAM)hMonoB, TRUE);
    SendMessageW(hSchTime, WM_SETFONT, (WPARAM)hMono, TRUE);
    for (HFONT f : old) if (f) DeleteObject(f);
    static HIMAGELIST rows = 0;   // 以 1px 寬的圖示清單撐高清單列距
    HIMAGELIST nil = ImageList_Create(1, S(28), ILC_COLOR, 1, 1);
    for (HWND h : { hList, hEnv, hHist }) ListView_SetImageList(h, nil, LVSIL_SMALL);
    if (rows) ImageList_Destroy(rows);
    rows = nil;
    for (HWND h : { hList, hHist }) SetCheckImages(h);
    // 固定欄寬只在建立與 DPI 改變時設定，保留使用者手動調整的結果
    { const int ew[] = { 150, 180, 110 }, hw[] = { 200, 260, 90 }; for (int i = 0; i < 3; i++) { ListView_SetColumnWidth(hEnv, i, S(ew[i])); ListView_SetColumnWidth(hHist, i, S(hw[i])); } }
    for (HWND h : { hSchFreq, hSchDay, hTheme }) { SendMessageW(h, CB_SETITEMHEIGHT, (WPARAM)-1, S(26)); SendMessageW(h, CB_SETITEMHEIGHT, 0, S(28)); }
    TabCtrl_SetItemSize(hTab, S(84), S(32));
    HICON prev = (HICON)SendMessageW(GetDlgItem(hMain, IDC_LOGO), STM_SETICON, (WPARAM)LoadImageW(GetModuleHandleW(0), MAKEINTRESOURCEW(1), IMAGE_ICON, S(24), S(24), 0), 0);
    if (prev) DestroyIcon(prev);   // 換上新圖示後釋放舊的
}

// ---------- 排程 ----------
static void Notify(const wstring& msg);
static bool StartBackup(bool sched) {
    if (g_run) return false;
    SyncChecked();
    auto skip = [&](const wchar_t* why, const wchar_t* title, UINT icon) {
        if (sched) { Log(wstring(L"⏰ 排程略過：") + why); Notify(wstring(L"排程備份已略過：") + why); }   // 縮在系統匣時看不到記錄頁，另發通知
        else MessageBoxW(hMain, why, title, icon);
        return false;
    };
    if (g_checked.empty()) return skip(L"請先勾選要備份的專案。", L"提示", MB_ICONINFORMATION);
    if (!CheckEnv(false, sched)) return sched ? skip(L"環境檢查未通過，詳見「執行記錄」。", L"環境檢查", MB_ICONWARNING) : false;
    std::vector<wstring> sel; auto ac = Accts();   // 清單抓取失敗的帳號仍備份；未登入帳號的勾選只保留、不備份
    for (auto& c : g_checked) if (HasI(g_nameOrig, c) || HasI(ac, OwnerOf(c))) sel.push_back(c);
    bool expired = g_authTime != 0 && (long long)time(0) - g_authTime > Ttl();
    if (sched) g_authSkip = expired || !g_authOk || sel.empty();   // 重新登入後當天補跑
    if (expired) {
        std::thread([gh = GetText(hGh)] { CheckAuth(gh); }).detach();
        return skip(L"GitHub 授權已逾期，需重新登入。", L"授權過期", MB_ICONWARNING);
    }
    if (!g_authOk) return skip(L"尚未登入 GitHub，請先按「登入 GitHub」。", L"提示", MB_ICONWARNING);
    if (sel.empty()) return skip(L"已勾選專案的所屬帳號尚未登入，請先登入該帳號。", L"提示", MB_ICONWARNING);
    SaveSettings(); g_stop = false; SetBusy(true);
    if (sched) Log(L"⏰ 排程啟動備份");
    else { TabCtrl_SetCurSel(hTab, 2); ShowPage(2); }
    if (size_t miss = g_checked.size() - sel.size()) {
        wstring s = L"略過 " + std::to_wstring(miss) + L" 個已勾選專案：所屬帳號未登入";
        Log(s); if (sched) Notify(s);
    }
    Log(L"開始備份：共 " + std::to_wstring(sel.size()) + L" 個專案 → " + GetText(hOut));   // 立即顯示
    std::thread(Backup, sel, GetText(hOut), GetText(hGh), GetText(h7z)).detach();
    return true;
}
static void UpdateNext() {
    wstring t = L"下次執行：排程未啟用";
    if (g_schEn) {
        const ULONGLONG DAY = 864000000000ULL;
        auto toU = [](const SYSTEMTIME& st) { FILETIME f; SystemTimeToFileTime(&st, &f); return ((ULONGLONG)f.dwHighDateTime << 32) | f.dwLowDateTime; };
        SYSTEMTIME now; GetLocalTime(&now);
        SYSTEMTIME c = now; c.wHour = (WORD)g_schHour; c.wMinute = (WORD)g_schMin; c.wSecond = 0; c.wMilliseconds = 0;
        ULONGLONG u = toU(c), n = toU(now);
        for (int i = 0; i < 9; i++, u += DAY) {
            FILETIME f{ (DWORD)u, (DWORD)(u >> 32) }; SYSTEMTIME cs; FileTimeToSystemTime(&f, &cs);
            if (u > n && (g_schFreq == 0 || cs.wDayOfWeek == (WORD)((g_schDay + 1) % 7))) {
                const wchar_t* wd[] = { L"日", L"一", L"二", L"三", L"四", L"五", L"六" };
                wchar_t b[64]; swprintf_s(b, L"下次執行：%04d-%02d-%02d（週%s） %02d:%02d", cs.wYear, cs.wMonth, cs.wDay, wd[cs.wDayOfWeek], cs.wHour, cs.wMinute);
                t = b; break;
            }
        }
    }
    SetWindowTextW(hSchNext, t.c_str());
}
static void SchChanged() { SaveSettings(); EnableWindow(hSchDay, g_schFreq == 1); UpdateNext(); }
static void SchedTick() {
    UpdateNext();
    if (!g_schEn || g_run || g_logging) return;
    SYSTEMTIME st; GetLocalTime(&st);
    int today = st.wYear * 10000 + st.wMonth * 100 + st.wDay;
    static int warned = 0;   // 授權到期前提醒：每天最多一次
    long long left = Ttl() - ((long long)time(0) - g_authTime);
    if (g_authTime != 0 && warned != today && left > 0 && left <= (std::min)(86400LL, Ttl() / 2)) {
        warned = today;
        wstring s = L"GitHub 授權將在 " + std::to_wstring(left / 3600 + 1) + L" 小時內到期並自動登出，之後排程備份會停止。請按「帳號管理」→「新增帳號…」重新授權。";
        Log(L"⏰ " + s); Notify(s);
    }
    if (g_schFreq == 1 && st.wDayOfWeek != (WORD)((g_schDay + 1) % 7)) return;
    if (today == g_lastRun || today == g_lastTry) return;
    if (st.wHour * 60 + st.wMinute < g_schHour * 60 + g_schMin) return;
    if (!g_authOk && g_authTime != 0) return;   // 剛啟動，登入狀態尚在確認：下一輪再試（確認未登入時 CheckAuth 會把 g_authTime 歸零）
    g_lastTry = today;                       // 當天只嘗試一次；因未登入而略過者，重新登入後補跑（見 WM_AUTH）
    if (StartBackup(true)) { g_lastRun = today; SaveSettings(); }
}

// ---------- 系統匣 ----------
static void TrayAdd() {
    if (g_tray) return;
    NOTIFYICONDATAW n{ sizeof n }; n.hWnd = hMain; n.uID = 1; n.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP; n.uCallbackMessage = WM_TRAY;
    n.hIcon = (HICON)LoadImageW(GetModuleHandleW(0), MAKEINTRESOURCEW(1), IMAGE_ICON, 16, 16, 0);
    wcscpy_s(n.szTip, L"GitHub 專案備份工具（排程待命中）");
    g_tray = Shell_NotifyIconW(NIM_ADD, &n) != FALSE;
}
static void TrayDel() {
    if (!g_tray) return;
    NOTIFYICONDATAW n{ sizeof n }; n.hWnd = hMain; n.uID = 1;
    Shell_NotifyIconW(NIM_DELETE, &n); g_tray = false;
}
static void TrayBalloon(const wchar_t* msg) {
    if (!g_tray) return;
    NOTIFYICONDATAW n{ sizeof n }; n.hWnd = hMain; n.uID = 1; n.uFlags = NIF_INFO;
    wcscpy_s(n.szInfoTitle, L"GitHub 專案備份工具"); wcscpy_s(n.szInfo, msg); n.dwInfoFlags = NIIF_INFO;
    if (!Shell_NotifyIconW(NIM_MODIFY, &n)) { g_tray = false; TrayAdd(); Shell_NotifyIconW(NIM_MODIFY, &n); }   // 檔案總管重啟後圖示會消失：補回再送
}
// 一定要讓使用者看到的通知：視窗開著或最小化時沒有系統匣圖示，先補上再顯示氣球（僅 UI 執行緒呼叫；訊息須少於 256 字）
static void Notify(const wstring& msg) { TrayAdd(); TrayBalloon(msg.c_str()); }
static void Restore() {
    ShowWindow(hMain, IsIconic(hMain) ? SW_RESTORE : SW_SHOW);
    SetForegroundWindow(hMain);
    TrayDel();
}

// 自繪頁籤列：圓角頁籤（一般／懸停／按下／選中），雙緩衝
static LRESULT CALLBACK TabProc(HWND h, UINT m, WPARAM w, LPARAM l, UINT_PTR, DWORD_PTR) {
    static int hot = -1; static bool down = false;
    if (m == WM_MOUSEMOVE || m == WM_LBUTTONDOWN || m == WM_LBUTTONUP || m == WM_MOUSELEAVE) {
        int i = -1;
        if (m != WM_MOUSELEAVE) { TCHITTESTINFO ht{ { (short)LOWORD(l), (short)HIWORD(l) }, 0 }; i = TabCtrl_HitTest(h, &ht); }
        if (m == WM_MOUSEMOVE) { TRACKMOUSEEVENT t{ sizeof t, TME_LEAVE, h, 0 }; TrackMouseEvent(&t); }
        bool d = m == WM_LBUTTONDOWN || (down && m == WM_MOUSEMOVE && (w & MK_LBUTTON));
        if (i != hot || d != down) { hot = i; down = d; InvalidateRect(h, 0, FALSE); }
    }
    if (m == WM_ERASEBKGND) return 1;
    if (m == WM_PAINT) {
        PAINTSTRUCT ps; HDC pdc = BeginPaint(h, &ps);
        RECT cr; GetClientRect(h, &cr);
        Buffered(pdc, cr, [&](HDC dc) {
            Fill(dc, cr, T().bg);
            int sel = TabCtrl_GetCurSel(h), n = TabCtrl_GetItemCount(h);
            for (int i = 0; i < n; i++) {
                RECT r; TabCtrl_GetItemRect(h, i, &r);
                bool s = i == sel, ho = i == hot;
                COLORREF c = T().tab[i], bg = s ? StateColor(c, ho, ho && down, false) : Mix(c, T().card, (ho ? (down ? 36 : 24) : 11) + (T().isDark ? 7 : 0));
                RECT t{ r.left, 0, r.right - S(2), S(32) };
                Round(dc, t, S(8), bg);
                wchar_t txt[64]; TCITEMW ti{ TCIF_TEXT }; ti.pszText = txt; ti.cchTextMax = 64; TabCtrl_GetItem(h, i, &ti);
                Text(dc, txt, t, hBold, s ? OnColor(c) : Mix(c, T().text, 70), DT_CENTER);
            }
        });
        EndPaint(h, &ps); return 0;
    }
    return DefSubclassProc(h, m, w, l);
}

static void Create() {
    INITCOMMONCONTROLSEX ic{ sizeof ic, ICC_WIN95_CLASSES | ICC_DATE_CLASSES | ICC_LINK_CLASS }; InitCommonControlsEx(&ic);
    hTab = CreateWindowExW(0, WC_TABCONTROLW, L"", WS_CHILD | WS_VISIBLE | TCS_BUTTONS | TCS_FIXEDWIDTH | TCS_FOCUSNEVER | WS_CLIPSIBLINGS,
                           0, 0, 0, 0, hMain, (HMENU)IDC_TAB, 0, 0);
    SetWindowSubclass(hTab, TabProc, 1, 0);
    const wchar_t* names[] = { L"專案備份", L"設定", L"執行記錄", L"排程", L"環境需求", L"備份記錄", L"版權" };
    for (int i = 0; i < 7; i++) { TCITEMW ti{ TCIF_TEXT }; ti.pszText = (LPWSTR)names[i]; TabCtrl_InsertItem(hTab, i, &ti); }
    Mk(L"STATIC", L"佈景主題", SS_RIGHT | WS_VISIBLE, IDC_THEME_L);
    hTheme = Mk(L"COMBOBOX", L"", CBS_DROPDOWNLIST | CBS_OWNERDRAWFIXED | CBS_HASSTRINGS | WS_TABSTOP | WS_VSCROLL | WS_VISIBLE, IDC_THEME);
    for (auto& t : THEMES) SendMessageW(hTheme, CB_ADDSTRING, 0, (LPARAM)t.name);
    Mk(L"STATIC", L"● 檢查登入狀態…", SS_RIGHT | WS_VISIBLE, IDC_AUTH);
    Mk(L"BUTTON", L"登入 GitHub", BS_OWNERDRAW | WS_TABSTOP | WS_VISIBLE, IDC_LOGIN);   // 不屬於任何分頁
    Mk(L"STATIC", L"", SS_ICON | SS_REALSIZEIMAGE | WS_VISIBLE, IDC_LOGO);
    hList = Mk(WC_LISTVIEWW, L"", LVS_REPORT | LVS_SINGLESEL | LVS_SHAREIMAGELISTS, IDC_LIST);
    ListView_SetExtendedListViewStyle(hList, LVS_EX_CHECKBOXES | LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER);
    LVCOLUMNW c0{ LVCF_WIDTH | LVCF_TEXT, 0, 80, (LPWSTR)L"序號" }; ListView_InsertColumn(hList, 0, &c0);   // 勾選框在此欄
    LVCOLUMNW c1{ LVCF_WIDTH | LVCF_TEXT, 0, 430, (LPWSTR)L"專案名稱（雙擊改名）" }; ListView_InsertColumn(hList, 1, &c1);
    LVCOLUMNW c2{ LVCF_WIDTH | LVCF_TEXT, 0, 230, (LPWSTR)L"開啟網頁" }; ListView_InsertColumn(hList, 2, &c2);
    LVCOLUMNW c3{ LVCF_WIDTH | LVCF_TEXT, 0, 200, (LPWSTR)L"公開狀態（勾選＝公開）" }; ListView_InsertColumn(hList, 3, &c3);
    LVCOLUMNW c4{ LVCF_WIDTH | LVCF_TEXT, 0, 220, (LPWSTR)L"Release 執行檔" }; ListView_InsertColumn(hList, 4, &c4);
    LVCOLUMNW c5{ LVCF_WIDTH | LVCF_TEXT, 0, 150, (LPWSTR)L"上次更新" }; ListView_InsertColumn(hList, 5, &c5);
    LVCOLUMNW c6{ LVCF_WIDTH | LVCF_TEXT, 0, 360, (LPWSTR)L"Clone URL" }; ListView_InsertColumn(hList, 6, &c6);   // 點一下複製
    LVCOLUMNW c7{ LVCF_WIDTH | LVCF_TEXT | LVCF_FMT, LVCFMT_CENTER, 44, (LPWSTR)L"" }; ListView_InsertColumn(hList, 7, &c7);   // 複製圖示按鈕
    int order[] = { 0, 1, 2, 3, 4, 5, 7, 6 }; ListView_SetColumnOrderArray(hList, 8, order);   // 複製圖示顯示在 Clone URL 前面
    g_pg[0] = { hList };
    const struct { int id; const wchar_t* t; } bt[] = { { IDC_REFRESH, L"重新整理" }, { IDC_ALL, L"全選" }, { IDC_NONE, L"全不選" },
                                                          { IDC_START, L"開始備份" }, { IDC_STOP, L"停止" }, { IDC_VIS_SET, L"設定" }, { IDC_DEL, L"刪除專案" }, { IDC_REL, L"下載 Release" } };
    for (auto& b : bt) g_pg[0].push_back(Mk(L"BUTTON", b.t, BS_OWNERDRAW | WS_TABSTOP, b.id));
    const struct { int id; const wchar_t* t; } lb[] = { { IDC_LBL1, L"備份資料夾" }, { IDC_LBL2, L"git 路徑" }, { IDC_LBL3, L"gh 路徑" }, { IDC_LBL4, L"7z 路徑" }, { IDC_LBL5, L"授權有效天數" }, { IDC_LBL6, L"保留備份份數" } };
    for (auto& l : lb) g_pg[1].push_back(Mk(L"STATIC", l.t, 0, l.id));
    hOut = Mk(L"EDIT", L"", ES_AUTOHSCROLL | WS_TABSTOP, IDC_OUT);
    hGit = Mk(L"EDIT", L"", ES_AUTOHSCROLL | WS_TABSTOP, IDC_GIT);
    hGh = Mk(L"EDIT", L"", ES_AUTOHSCROLL | WS_TABSTOP, IDC_GH);
    h7z = Mk(L"EDIT", L"", ES_AUTOHSCROLL | WS_TABSTOP, IDC_7Z);
    hDays = Mk(L"EDIT", L"", ES_NUMBER | ES_AUTOHSCROLL | WS_TABSTOP, IDC_DAYS);
    SendMessageW(hDays, EM_SETLIMITTEXT, 3, 0);
    hAuto = Mk(L"BUTTON", L"開機時自動啟動（縮在系統匣待命，需啟用排程）", BS_AUTOCHECKBOX | WS_TABSTOP, IDC_AUTOSTART);
    hKeep = Mk(L"EDIT", L"", ES_NUMBER | ES_AUTOHSCROLL | WS_TABSTOP, IDC_KEEP);
    SendMessageW(hKeep, EM_SETLIMITTEXT, 3, 0);
    for (HWND h : { hOut, hGit, hGh, h7z, hDays, hKeep, hAuto }) g_pg[1].push_back(h);
    for (int id : { IDC_BROWSE, IDC_BROWSE_GIT, IDC_BROWSE_GH, IDC_BROWSE_7Z }) g_pg[1].push_back(Mk(L"BUTTON", L"瀏覽…", BS_OWNERDRAW | WS_TABSTOP, id));
    g_pg[1].push_back(Mk(L"BUTTON", L"檢查環境", BS_OWNERDRAW | WS_TABSTOP, IDC_CHECK));
    g_pg[1].push_back(Mk(L"BUTTON", L"儲存設定", BS_OWNERDRAW | WS_TABSTOP, IDC_SAVE));
    LoadLibraryW(L"Msftedit.dll");
    hLog = Mk(L"RICHEDIT50W", L"", ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL | WS_VSCROLL, IDC_LOG);
    SendMessageW(hLog, EM_AUTOURLDETECT, AURL_ENABLEURL, 0);      // 網址自動變連結
    SendMessageW(hLog, EM_SETEVENTMASK, 0, ENM_LINK);
    g_pg[2] = { hLog, Mk(L"BUTTON", L"停止備份", BS_OWNERDRAW | WS_TABSTOP, IDC_STOP2) };
    hEnv = Mk(WC_LISTVIEWW, L"", LVS_REPORT | LVS_SINGLESEL | LVS_SHAREIMAGELISTS, IDC_ENV_LIST);
    ListView_SetExtendedListViewStyle(hEnv, LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER);
    { const wchar_t* hd[] = { L"項目", L"用途", L"狀態", L"版本／位置／說明" }; int wd[] = { 150, 170, 110, 400 };
      for (int i = 0; i < 4; i++) { LVCOLUMNW c{ LVCF_WIDTH | LVCF_TEXT, 0, wd[i], (LPWSTR)hd[i] }; ListView_InsertColumn(hEnv, i, &c); } }
    g_pg[4] = { hEnv, Mk(L"BUTTON", L"重新檢查", BS_OWNERDRAW | WS_TABSTOP, IDC_ENV_REFRESH) };
    hHist = Mk(WC_LISTVIEWW, L"", LVS_REPORT | LVS_SHAREIMAGELISTS, IDC_HIST_LIST);
    ListView_SetExtendedListViewStyle(hHist, LVS_EX_CHECKBOXES | LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER);
    { const wchar_t* hd[] = { L"備份時間", L"專案名稱", L"大小", L"檔名" }; int wd[] = { 200, 260, 90, 400 };
      for (int i = 0; i < 4; i++) { LVCOLUMNW c{ LVCF_WIDTH | LVCF_TEXT, 0, wd[i], (LPWSTR)hd[i] }; ListView_InsertColumn(hHist, i, &c); } }
    g_pg[5] = { hHist, Mk(L"BUTTON", L"重新整理", BS_OWNERDRAW | WS_TABSTOP, IDC_HIST_REFRESH), Mk(L"BUTTON", L"全選", BS_OWNERDRAW | WS_TABSTOP, IDC_HIST_ALL), Mk(L"BUTTON", L"全不選", BS_OWNERDRAW | WS_TABSTOP, IDC_HIST_NONE), Mk(L"BUTTON", L"開啟備份資料夾", BS_OWNERDRAW | WS_TABSTOP, IDC_HIST_OPEN), Mk(L"BUTTON", L"刪除所選", BS_OWNERDRAW | WS_TABSTOP, IDC_HIST_DEL) };
    g_pg[6] = { Mk(L"STATIC", L"作　　者：", 0, IDC_CR_L1), Mk(L"STATIC", L"嘸用", 0, IDC_CR_V1), Mk(L"STATIC", L"授權說明：", 0, IDC_CR_L2),
                Mk(L"STATIC", L"專案網址：", 0, IDC_CR_L3),
                Mk(L"SysLink", L"<a href=\"https://github.com/mybobtw\">https://github.com/mybobtw</a>", 0, IDC_CR_V3),
                Mk(L"SysLink", L"凡用於推廣 <a href=\"https://web.ija.one\">https://web.ija.one</a> 者，形式不限，\n所有檔案皆可自由使用、修改與散佈。", 0, IDC_CR_V2) };
    hSchEn = Mk(L"BUTTON", L"啟用排程備份（備份「專案備份」頁勾選的專案）", BS_AUTOCHECKBOX | WS_TABSTOP, IDC_SCH_EN);
    hSchFreq = Mk(L"COMBOBOX", L"", CBS_DROPDOWNLIST | CBS_OWNERDRAWFIXED | CBS_HASSTRINGS | WS_TABSTOP | WS_VSCROLL, IDC_SCH_FREQ);
    hSchDay = Mk(L"COMBOBOX", L"", CBS_DROPDOWNLIST | CBS_OWNERDRAWFIXED | CBS_HASSTRINGS | WS_TABSTOP | WS_VSCROLL, IDC_SCH_DAY);
    for (auto t : { L"每日", L"每週" }) SendMessageW(hSchFreq, CB_ADDSTRING, 0, (LPARAM)t);
    for (auto t : { L"週一", L"週二", L"週三", L"週四", L"週五", L"週六", L"週日" }) SendMessageW(hSchDay, CB_ADDSTRING, 0, (LPARAM)t);
    hSchTime = Mk(L"SysDateTimePick32", L"", DTS_TIMEFORMAT | DTS_UPDOWN | WS_TABSTOP, IDC_SCH_TIME);
    DateTime_SetFormat(hSchTime, L"HH:mm");
    SetWindowSubclass(hSchTime, DtpProc, 1, 0);
    if (HWND ud = GetWindow(hSchTime, GW_CHILD)) SetWindowSubclass(ud, DtpProc, 1, 0);
    hSchNext = Mk(L"STATIC", L"", SS_OWNERDRAW, IDC_SCH_NEXT);
    g_pg[3] = { hSchEn, hSchFreq, hSchDay, hSchTime, hSchNext,
                Mk(L"STATIC", L"頻率", 0, IDC_SCH_L1), Mk(L"STATIC", L"星期", 0, IDC_SCH_L2), Mk(L"STATIC", L"時間", 0, IDC_SCH_L3),
                Mk(L"STATIC", L"程式需保持開啟才會執行。開啟時若已超過排程時間且當天尚未備份，會立即補跑一次。", 0, IDC_SCH_NOTE),
                Mk(L"BUTTON", L"立即執行備份", BS_OWNERDRAW | WS_TABSTOP, IDC_SCH_NOW),
                Mk(L"BUTTON", L"儲存設定", BS_OWNERDRAW | WS_TABSTOP, IDC_SCH_SAVE) };
    EnumChildWindows(hMain, [](HWND h, LPARAM) -> BOOL {   // 按鈕、核取方塊、下拉選單掛上懸停追蹤／自繪
        wchar_t c[32]; GetClassNameW(h, c, 32); DWORD st = (DWORD)GetWindowLongW(h, GWL_STYLE);
        if (!_wcsicmp(c, L"Button")) SetWindowSubclass(h, CtlProc, (st & BS_TYPEMASK) == BS_OWNERDRAW ? 1 : 2, 0);
        else if (!_wcsicmp(c, L"ComboBox")) SetWindowSubclass(h, CtlProc, 3, 0);
        return TRUE; }, 0);
    for (HWND h : { hList, hEnv, hHist }) SetWindowSubclass(h, ListProc, 1, 0);
    ApplyDpi();
    LoadSettings();
    SendMessageW(hTheme, CB_SETCURSEL, g_theme, 0);
    ApplyTheme();
    SetBusy(false);
    Layout(); ShowPage(0);
    PostMessageW(hMain, WM_ENV, 0, 0);
    UpdateNext(); SetTimer(hMain, 1, 20000, 0);
}

static LRESULT CALLBACK Proc(HWND h, UINT m, WPARAM w, LPARAM l) {
    switch (m) {
    case WM_CREATE: hMain = h; g_dpi = GetDpiForWindow(h); Create(); return 0;
    case WM_SIZE: if (hTab) Layout(); return 0;
    case WM_GETMINMAXINFO: ((MINMAXINFO*)l)->ptMinTrackSize = { S(1020), S(520) }; return 0;
    case WM_ERASEBKGND: return 1;
    case WM_PAINT: {
        PAINTSTRUCT ps; HDC dc = BeginPaint(h, &ps); RECT rc; GetClientRect(h, &rc);
        if (hTab && g_brCard) Buffered(dc, rc, [&](HDC m2) { PaintMain(m2, rc); });
        EndPaint(h, &ps); return 0; }
    case WM_DPICHANGED: {
        if (g_ed) EditDone(true);   // 就地編輯框不會跟著縮放
        g_dpi = HIWORD(w); ApplyDpi();
        RECT* r = (RECT*)l; SetWindowPos(h, 0, r->left, r->top, r->right - r->left, r->bottom - r->top, SWP_NOZORDER | SWP_NOACTIVATE);
        Layout(); RedrawWindow(h, 0, 0, RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN); return 0; }
    case WM_MEASUREITEM: {
        auto* mi = (MEASUREITEMSTRUCT*)l;
        if (mi->CtlType == ODT_MENU) {
            HDC dc = GetDC(h); HGDIOBJ of = SelectObject(dc, hFont); SIZE sz{}; const wchar_t* t = (const wchar_t*)mi->itemData;
            GetTextExtentPoint32W(dc, t, (int)wcslen(t), &sz); SelectObject(dc, of); ReleaseDC(h, dc);
            mi->itemWidth = sz.cx + S(28); mi->itemHeight = S(30);
        } else mi->itemHeight = S(28);
        return TRUE; }
    case WM_DRAWITEM: DrawItem((DRAWITEMSTRUCT*)l); return TRUE;
    case WM_NOTIFY:
        if (((NMHDR*)l)->idFrom == IDC_LOG && ((NMHDR*)l)->code == EN_LINK) {   // 點擊記錄中的網址
            auto* e = (ENLINK*)l;
            if (e->msg == WM_LBUTTONUP) {
                wchar_t u[512] = {}; TEXTRANGEW tr{ e->chrg, u };
                if (e->chrg.cpMax - e->chrg.cpMin < 500) SendMessageW(hLog, EM_GETTEXTRANGE, 0, (LPARAM)&tr);
                if (wcsncmp(u, L"https://", 8) == 0) ShellExecuteW(0, L"open", u, 0, 0, SW_SHOWNORMAL);
            }
            return 0;
        }
        if (((NMHDR*)l)->idFrom == IDC_HIST_LIST && ((NMHDR*)l)->code == NM_CUSTOMDRAW) {   // 不同專案不同底色；時間與大小用等寬字型
            auto* cd = (NMLVCUSTOMDRAW*)l;
            switch (cd->nmcd.dwDrawStage) {
            case CDDS_PREPAINT: return CDRF_NOTIFYITEMDRAW | CDRF_NOTIFYPOSTPAINT;
            case CDDS_POSTPAINT: DrawGrid(hHist, cd->nmcd.hdc); return CDRF_DODEFAULT;
            case CDDS_ITEMPREPAINT: return CDRF_NOTIFYSUBITEMDRAW;
            case CDDS_ITEMPREPAINT | CDDS_SUBITEM: {
                size_t i = cd->nmcd.dwItemSpec;
                if (i < g_hist.size()) { cd->clrTextBk = Mix(T().tab[g_hist[i].grp % 7], T().card, 14); cd->clrText = T().text; }
                SelectObject(cd->nmcd.hdc, cd->iSubItem == 0 || cd->iSubItem == 2 ? hMono : hFont);
                return CDRF_NEWFONT; }
            }
            return CDRF_DODEFAULT;
        }
        if (((NMHDR*)l)->idFrom == IDC_ENV_LIST && ((NMHDR*)l)->code == NM_CUSTOMDRAW) {   // 狀態欄依結果著色
            auto* cd = (NMLVCUSTOMDRAW*)l;
            switch (cd->nmcd.dwDrawStage) {
            case CDDS_PREPAINT: return CDRF_NOTIFYITEMDRAW;
            case CDDS_ITEMPREPAINT: return CDRF_NOTIFYSUBITEMDRAW;
            case CDDS_ITEMPREPAINT | CDDS_SUBITEM: {
                cd->clrTextBk = T().card; cd->clrText = T().text;
                if (cd->iSubItem == 2) {
                    wchar_t v[32] = {}; ListView_GetItemText(hEnv, (int)cd->nmcd.dwItemSpec, 2, v, 32);
                    cd->clrText = v[0] == L'✔' ? CRun() : v[0] == L'⚠' ? CWarn() : v[0] == L'✘' ? CStop() : T().text;
                }
                return CDRF_NEWFONT; }
            }
            return CDRF_DODEFAULT;
        }
        if (((NMHDR*)l)->idFrom == IDC_LIST && ((NMHDR*)l)->code == NM_CUSTOMDRAW) {   // 依公開狀態著色
            auto* cd = (NMLVCUSTOMDRAW*)l;
            auto tint = [&](COLORREF c) { cd->clrTextBk = Mix(c, T().card, 14); cd->clrText = Mix(c, T().text, 65); };
            switch (cd->nmcd.dwDrawStage) {
            case CDDS_PREPAINT: return CDRF_NOTIFYITEMDRAW | CDRF_NOTIFYPOSTPAINT;
            case CDDS_POSTPAINT: DrawGrid(hList, cd->nmcd.hdc); return CDRF_DODEFAULT;
            case CDDS_ITEMPREPAINT: return CDRF_NOTIFYSUBITEMDRAW;
            case CDDS_ITEMPREPAINT | CDDS_SUBITEM:
                cd->clrTextBk = T().card; cd->clrText = T().text;
                SelectObject(cd->nmcd.hdc, cd->iSubItem == 0 ? hMono : cd->iSubItem == 7 ? hIcon : hFont);
                if (cd->iSubItem < 3 && (size_t)cd->nmcd.dwItemSpec < g_nameOrig.size()) {   // 多帳號：依所屬帳號著色
                    auto ac = Accts();
                    if (ac.size() > 1) {
                        const COLORREF hue[4] = { T().primary, CWarn(), T().purple, CRun() };
                        for (size_t k = 0; k < ac.size(); k++) if (_wcsicmp(ac[k].c_str(), OwnerOf(g_nameOrig[cd->nmcd.dwItemSpec]).c_str()) == 0) { tint(hue[k % 4]); break; }
                    }
                }
                if (cd->iSubItem == 1 && (size_t)cd->nmcd.dwItemSpec < g_nameNew.size() && g_nameNew[cd->nmcd.dwItemSpec] != g_nameOrig[cd->nmcd.dwItemSpec]) tint(CWarn());
                if (cd->iSubItem == 2 || cd->iSubItem == 6 || cd->iSubItem == 7) { cd->clrText = T().accent; }   // 開啟網頁、Clone URL 連結色
                if (cd->iSubItem == 4 && (size_t)cd->nmcd.dwItemSpec < g_nameOrig.size() && g_rel[g_nameOrig[cd->nmcd.dwItemSpec]].compare(0, 2, L"有：") == 0) cd->clrText = Mix(CRun(), T().text, 70);
                if (cd->iSubItem == 3 && (size_t)cd->nmcd.dwItemSpec < g_visNew.size()) {
                    size_t i = cd->nmcd.dwItemSpec; const wstring& v = g_visNew[i];
                    if (g_visNew[i] != g_visOrig[i]) tint(CWarn());   // 待套用
                    else if (v == L"公開") tint(CStop());
                    else if (v == L"私人") tint(CRun());
                    else if (v == L"內部") tint(T().accent);
                }
                return CDRF_NEWFONT;
            }
            return CDRF_DODEFAULT;
        }
        if (((NMHDR*)l)->idFrom == IDC_HIST_LIST && ((NMHDR*)l)->code == LVN_KEYDOWN && ((NMLVKEYDOWN*)l)->wVKey == VK_DELETE) {   // Delete 鍵
            DeleteHistory(); RefreshHistory(); return 0;
        }
        if (((NMHDR*)l)->idFrom == IDC_HIST_LIST && ((NMHDR*)l)->code == LVN_COLUMNCLICK) {   // 點欄位標題排序，再點一次反向
            int c = ((NMLISTVIEW*)l)->iSubItem;
            if (c == g_hCol) g_hAsc = !g_hAsc; else { g_hCol = c; g_hAsc = (c != 0); }
            FillHistory(); return 0;
        }
        if (((NMHDR*)l)->idFrom == IDC_LIST && ((NMHDR*)l)->code == LVN_COLUMNCLICK) {   // 點標題排序，再點一次反向
            int c = ((NMLISTVIEW*)l)->iSubItem; if (c < 1 || c == 2 || c >= 6) return 0;
            if (c == g_rCol) g_rAsc = !g_rAsc; else { g_rCol = c; g_rAsc = true; }
            SortRepos(); return 0;
        }
        if (((NMHDR*)l)->idFrom == IDC_LIST && ((NMHDR*)l)->code == NM_DBLCLK) {   // 雙擊專案名稱 → 就地編輯
            auto* ia = (NMITEMACTIVATE*)l;
            LVHITTESTINFO hti{}; hti.pt = ia->ptAction;
            if (ListView_SubItemHitTest(hList, &hti) < 0 || hti.iSubItem != 1 || hti.iItem < 0 || (size_t)hti.iItem >= g_nameNew.size()) return 0;
            if (g_run) { MessageBoxW(h, L"備份進行中，請稍後再變更。", L"提示", MB_ICONINFORMATION); return 0; }
            BeginEdit(hti.iItem); return 0;
        }
        if (((NMHDR*)l)->idFrom == IDC_LIST && ((NMHDR*)l)->code == NM_CLICK) {   // 點「公開狀態」欄 → 切換勾選（按「設定」才生效）
            auto* ia = (NMITEMACTIVATE*)l;
            LVHITTESTINFO hti{}; hti.pt = ia->ptAction;
            if (ListView_SubItemHitTest(hList, &hti) < 0 || hti.iItem < 0 || (size_t)hti.iItem >= g_visNew.size()) return 0;
            // Ctrl：切換該列勾選；Shift：從上次點的列勾選到這一列。按著修飾鍵時不觸發各欄動作。
            static wstring anchor;   // 存專案名稱，排序後仍指向同一專案
            if ((size_t)hti.iItem < g_nameOrig.size()) {
                wstring from = anchor; anchor = g_nameOrig[hti.iItem];
                if (ia->uKeyFlags & LVKF_SHIFT) {
                    int k = hti.iItem;
                    for (int i = 0; i < (int)g_nameOrig.size(); i++) if (g_nameOrig[i] == from) { k = i; break; }
                    for (int i = min(k, hti.iItem); i <= max(k, hti.iItem); i++) ListView_SetCheckState(hList, i, TRUE);
                    anchor = from.empty() ? anchor : from; return 0;
                }
                if (ia->uKeyFlags & LVKF_CONTROL) {
                    if (!(hti.flags & LVHT_ONITEMSTATEICON)) ListView_SetCheckState(hList, hti.iItem, !ListView_GetCheckState(hList, hti.iItem));   // 點在勾選框上時控制項已自行切換
                    return 0;
                }
            }
            if (hti.iSubItem == 2) { wstring u = L"https://github.com/" + g_nameOrig[hti.iItem]; ShellExecuteW(0, L"open", u.c_str(), 0, 0, SW_SHOWNORMAL); return 0; }   // 開啟網頁
            if ((hti.iSubItem == 6 || hti.iSubItem == 7) && (size_t)hti.iItem < g_nameOrig.size()) {   // Clone URL 或複製圖示 → 複製到剪貼簿
                wstring u = CloneUrl(g_nameOrig[hti.iItem]);
                bool ok = CopyText(h, u);
                Log((ok ? L"✔ 已複製 Clone URL：" : L"✘ 無法複製到剪貼簿：") + u);
                ShowTip(ok ? L"✔ 已複製 Clone URL" : L"✘ 無法複製到剪貼簿"); return 0;
            }
            if (hti.iSubItem != 3) return 0;
            if (g_run) { MessageBoxW(h, L"備份進行中，請稍後再變更。", L"提示", MB_ICONINFORMATION); return 0; }
            wstring& v = g_visNew[hti.iItem];
            if (v != L"公開" && v != L"私人") return 0;   // 「內部」不可切換
            v = v == L"公開" ? L"私人" : L"公開";
            wstring t = VisCell(hti.iItem); ListView_SetItemText(hList, hti.iItem, 3, (LPWSTR)t.c_str());
            return 0;
        }
        if ((((NMHDR*)l)->idFrom == IDC_CR_V2 || ((NMHDR*)l)->idFrom == IDC_CR_V3) && (((NMHDR*)l)->code == NM_CLICK || ((NMHDR*)l)->code == NM_RETURN)) {   // 版權頁網址
            ShellExecuteW(0, L"open", ((NMLINK*)l)->item.szUrl, 0, 0, SW_SHOWNORMAL); return 0;
        }
        if ((((NMHDR*)l)->idFrom == IDC_CR_V2 || ((NMHDR*)l)->idFrom == IDC_CR_V3) && ((NMHDR*)l)->code == NM_CUSTOMDRAW) {   // 連結顏色
            auto* cd = (NMCUSTOMDRAW*)l;
            if (cd->dwDrawStage == CDDS_PREPAINT) return CDRF_NOTIFYITEMDRAW;
            if (cd->dwDrawStage == CDDS_ITEMPREPAINT) {   // 一般文字沿用 WM_CTLCOLORSTATIC 的顏色，只改連結
                if (GetTextColor(cd->hdc) != T().text) SetTextColor(cd->hdc, T().accent);
                return CDRF_NEWFONT; }
            return CDRF_DODEFAULT;
        }
        if (((NMHDR*)l)->idFrom == IDC_TAB && ((NMHDR*)l)->code == TCN_SELCHANGE) ShowPage(TabCtrl_GetCurSel(hTab));
        else if (((NMHDR*)l)->idFrom == IDC_SCH_TIME && ((NMHDR*)l)->code == DTN_DATETIMECHANGE) SchChanged();
        return 0;
    case WM_TIMER: if (w == 1) SchedTick(); else if (w == 2) HideTip(); return 0;
    case WM_COMMAND:
        switch (LOWORD(w)) {
        case IDC_THEME:
            if (HIWORD(w) == CBN_SELCHANGE) {
                int i = (int)SendMessageW(hTheme, CB_GETCURSEL, 0, 0);
                if (i >= 0 && i < THEME_N) { g_theme = i; ApplyTheme(); SaveTheme(); }
            }
            break;
        case IDC_OUT: case IDC_GIT: case IDC_GH: case IDC_7Z: case IDC_DAYS: case IDC_KEEP:
            if (HIWORD(w) == EN_SETFOCUS || HIWORD(w) == EN_KILLFOCUS) InvalidateRect(h, 0, FALSE);   // 外框焦點色
            break;
        case IDC_REFRESH: Log(L"取得專案清單…"); std::thread([gh = GetText(hGh)] { CheckAuth(gh); ListRepos(gh); }).detach(); break;
        case IDC_CHECK: CheckEnv(true); break;
        case IDC_LOGIN:
            if (g_run) { MessageBoxW(h, L"備份進行中，無法登出。", L"提示", MB_ICONINFORMATION); break; }
            if (g_logging) break;
            if (g_authOk) {   // 帳號管理：新增帳號／登出指定帳號
                auto ac = Accts();
                HMENU pm = CreatePopupMenu(); std::vector<wstring> items{ L"新增帳號…" }; std::vector<UINT> ids{ 1 };
                for (size_t k = 0; k < ac.size(); k++) { items.push_back(L"登出 " + ac[k]); ids.push_back(100 + (UINT)k); }
                ShowMenuTheme(pm, items, ids);
                RECT br; GetWindowRect(GetDlgItem(h, IDC_LOGIN), &br);
                int c = TrackPopupMenu(pm, TPM_RETURNCMD | TPM_RIGHTBUTTON, br.left, br.bottom, 0, h, 0); DestroyMenu(pm);
                if (c >= 100 && (size_t)(c - 100) < ac.size()) {
                    if (MessageBoxW(h, (L"確定要登出帳號 " + ac[c - 100] + L"？登出後需重新授權才能備份該帳號的專案。").c_str(), L"登出", MB_YESNO | MB_ICONQUESTION) == IDYES)
                        std::thread(Logout, GetText(hGh), ac[c - 100]).detach();
                } else if (c == 1) { if (CheckEnv(false)) std::thread(Login, GetText(hGh)).detach(); }
                break;
            }
            if (!CheckEnv(false)) break; std::thread(Login, GetText(hGh)).detach(); break;
        case IDC_ALL: case IDC_NONE:
            for (int i = 0, n = ListView_GetItemCount(hList); i < n; i++) ListView_SetCheckState(hList, i, LOWORD(w) == IDC_ALL);
            break;
        case IDC_START: case IDC_SCH_NOW: StartBackup(false); break;
        case IDC_ENV_REFRESH: StartEnvScan(); break;
        case IDC_HIST_REFRESH: RefreshHistory(); break;
        case IDC_HIST_ALL: case IDC_HIST_NONE:
            for (int i = 0, n = ListView_GetItemCount(hHist); i < n; i++) ListView_SetCheckState(hHist, i, LOWORD(w) == IDC_HIST_ALL);
            break;
        case IDC_HIST_DEL: DeleteHistory(); RefreshHistory(); break;
        case IDC_HIST_OPEN: { std::error_code ec; fs::create_directories(GetText(hOut), ec); ShellExecuteW(0, L"open", GetText(hOut).c_str(), 0, 0, SW_SHOWNORMAL); break; }
        case IDC_SCH_EN: SchChanged(); break;
        case IDC_AUTOSTART: SaveSettings(); break;
        case IDC_SCH_FREQ: case IDC_SCH_DAY: if (HIWORD(w) == CBN_SELCHANGE) SchChanged(); break;
        case IDC_VIS_SET: {
            if (g_ed) EditDone(true);
            wstring list; std::vector<RepoJob> todo; bool toPub = false;
            for (size_t i = 0; i < g_visNew.size(); i++) {
                bool dv = g_visNew[i] != g_visOrig[i], dn = g_nameNew[i] != g_nameOrig[i];
                if (!dv && !dn) continue;
                todo.push_back({ g_nameOrig[i], g_nameNew[i], dv ? g_visNew[i] : L"" });
                list += L"\n    " + g_nameOrig[i];
                if (dn) list += L" → " + g_nameNew[i];
                if (dv) { list += L"（" + g_visOrig[i] + L" → " + g_visNew[i] + L"）"; if (g_visNew[i] == L"公開") toPub = true; }
            }
            if (todo.empty()) { MessageBoxW(h, L"沒有待套用的變更。", L"提示", MB_ICONINFORMATION); break; }
            wstring msg = L"要套用以下變更嗎？\n" + list; if (toPub) msg += L"\n\n公開後，任何人都能看到原始碼與完整提交歷史。";
            if (MessageBoxW(h, msg.c_str(), L"變更專案", MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2) != IDYES) break;
            std::thread(ApplyJobs, GetText(hGh), todo).detach(); break; }
        case IDC_DEL: {
            if (g_run) { MessageBoxW(h, L"作業進行中，請稍候再操作。", L"提示", MB_ICONINFORMATION); break; }
            if (g_ed) EditDone(true);
            std::vector<wstring> del; wstring list;
            for (int i = 0, n = ListView_GetItemCount(hList); i < n && (size_t)i < g_nameOrig.size(); i++)
                if (ListView_GetCheckState(hList, i)) { del.push_back(g_nameOrig[i]); list += L"\n    " + g_nameOrig[i]; }
            if (del.empty()) { MessageBoxW(h, L"請先勾選要刪除的專案。", L"提示", MB_ICONINFORMATION); break; }
            std::vector<wstring> keep = g_checked;   // 確認視窗開著時 SaveSettings 仍可能併入勾選，先留底
            if (MessageBoxW(h, (L"即將從 GitHub 永久刪除以下專案：\n" + list + L"\n\n刪除後無法復原（含原始碼、議題、發行版）。\n建議先備份。\n\n確定要刪除嗎？").c_str(), L"刪除專案", MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2) != IDYES) break;
            if (MessageBoxW(h, (L"最後確認：永久刪除 " + std::to_wstring(del.size()) + L" 個專案，無法復原。\n\n仍要執行？").c_str(), L"刪除專案", MB_YESNO | MB_ICONSTOP | MB_DEFBUTTON2) != IDYES) break;
            // 這裡的勾選只用來挑選要刪除的專案：還原成上次儲存的備份勾選（已刪除者於重新載入清單時移除）
            g_checked = keep;
            for (int i = 0, n = ListView_GetItemCount(hList); i < n && (size_t)i < g_nameOrig.size(); i++) ListView_SetCheckState(hList, i, HasI(g_checked, g_nameOrig[i]));
            g_stop = false; SetBusy(true);
            TabCtrl_SetCurSel(hTab, 2); ShowPage(2);   // 切到執行記錄頁顯示刪除過程
            Log(L"開始刪除：共 " + std::to_wstring(del.size()) + L" 個專案");
            std::thread(DeleteJobs, GetText(hGh), del).detach(); break; }
        case IDC_REL: {   // 由使用者決定是否下載已勾選專案的 Release 執行檔
            if (g_run) { MessageBoxW(h, L"作業進行中，請稍候再操作。", L"提示", MB_ICONINFORMATION); break; }
            std::vector<wstring> pick; wstring list;
            for (int i = 0, n = ListView_GetItemCount(hList); i < n && (size_t)i < g_nameOrig.size(); i++)
                if (ListView_GetCheckState(hList, i) && g_rel[g_nameOrig[i]].compare(0, 2, L"有：") == 0) { pick.push_back(g_nameOrig[i]); list += L"\n    " + g_nameOrig[i] + L"（" + g_rel[g_nameOrig[i]].substr(2) + L"）"; }
            if (pick.empty()) { MessageBoxW(h, L"請先勾選「Release 執行檔」欄顯示「有」的專案。", L"提示", MB_ICONINFORMATION); break; }
            wstring dir = GetText(hOut) + L"\\Release執行檔";
            if (MessageBoxW(h, (L"要下載以下專案最新 Release 的執行檔嗎？\n" + list + L"\n\n存放位置：" + dir).c_str(), L"下載 Release", MB_YESNO | MB_ICONQUESTION) != IDYES) break;
            g_stop = false; SetBusy(true); TabCtrl_SetCurSel(hTab, 2); ShowPage(2);
            Log(L"開始下載 Release 執行檔：共 " + std::to_wstring(pick.size()) + L" 個專案");
            std::thread(RelDownload, GetText(hGh), pick, dir).detach(); break; }
        case IDC_STOP: case IDC_STOP2: g_stop = true; Log(L"停止中…"); break;
        case IDC_SAVE: case IDC_SCH_SAVE: SaveSettings(); MessageBoxW(h, L"設定已儲存。", L"提示", MB_ICONINFORMATION); break;
        case IDC_BROWSE_GIT: case IDC_BROWSE_GH: case IDC_BROWSE_7Z: {   // 選擇執行檔
            HWND ed = LOWORD(w) == IDC_BROWSE_GIT ? hGit : LOWORD(w) == IDC_BROWSE_GH ? hGh : h7z;
            wchar_t p[MAX_PATH] = {}; wcsncpy_s(p, GetText(ed).c_str(), _TRUNCATE);
            OPENFILENAMEW of{ sizeof of }; of.hwndOwner = h; of.lpstrFile = p; of.nMaxFile = MAX_PATH;
            of.lpstrFilter = L"程式 (*.exe)\0*.exe\0所有檔案 (*.*)\0*.*\0"; of.lpstrTitle = L"選擇執行檔";
            of.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;
            if (GetOpenFileNameW(&of)) SetWindowTextW(ed, p);
            break; }
        case IDC_BROWSE: {
            wchar_t p[MAX_PATH]; BROWSEINFOW bi{}; bi.hwndOwner = h; bi.pszDisplayName = p; bi.lpszTitle = L"選擇備份資料夾";
            bi.ulFlags = BIF_NEWDIALOGSTYLE | BIF_RETURNONLYFSDIRS;
            if (PIDLIST_ABSOLUTE id = SHBrowseForFolderW(&bi)) { SHGetPathFromIDListW(id, p); SetWindowTextW(hOut, p); CoTaskMemFree(id); }
            break; }
        }
        return 0;
    case WM_APP + 22: {   // 某專案的 Release 執行檔查詢結果
        auto* r = (wstring*)l; size_t t = r->find(L'\t'); wstring full = r->substr(0, t), res = r->substr(t + 1); delete r;
        g_rel[full] = res;
        for (size_t i = 0; i < g_nameOrig.size(); i++) if (g_nameOrig[i] == full) { ListView_SetItemText(hList, (int)i, 4, (LPWSTR)res.c_str()); break; }
        if (g_rCol == 4) SortRepos();   // 依此欄排序時，結果陸續到達就即時重排
        return 0; }
    case WM_APP + 23: {   // 改名成功：勾選與清單原值換成新名稱
        auto* r = (wstring*)l; size_t t = r->find(L'\t'); wstring a = r->substr(0, t), b = r->substr(t + 1); delete r;
        SyncChecked();
        std::replace(g_checked.begin(), g_checked.end(), a, b); std::replace(g_nameOrig.begin(), g_nameOrig.end(), a, b);
        for (size_t i = 0; i < g_nameOrig.size(); i++) if (g_nameOrig[i] == b) { wstring url = CloneUrl(b); ListView_SetItemText(hList, (int)i, 6, (LPWSTR)url.c_str()); }
        return 0; }
    case WM_APP + 21: {   // 刪除結果摘要
        int ok = (int)(w & 0xFFFF), fail = (int)(w >> 16);
        if (!fail) { MessageBoxW(h, (L"已刪除 " + std::to_wstring(ok) + L" 個專案。").c_str(), L"刪除專案", MB_ICONINFORMATION); return 0; }
        wstring mt = L"刪除失敗 " + std::to_wstring(fail) + L" 個、成功 " + std::to_wstring(ok) + L" 個。詳見「執行記錄」。";
        if (l) {
            mt += L"\n\n原因：目前登入的 gh 授權缺少 delete_repo 權限。\n要現在授權嗎？（會開啟瀏覽器，請輸入顯示的驗證碼並同意）\n授權後請重新勾選要刪除的專案（清單已還原為備份用的勾選）。";
            if (MessageBoxW(h, mt.c_str(), L"刪除專案", MB_YESNO | MB_ICONWARNING) == IDYES) { g_loginDel = true; std::thread([gh = GetText(hGh)] { Login(gh); g_loginDel = false; }).detach(); }
        } else MessageBoxW(h, mt.c_str(), L"刪除專案", MB_ICONERROR);
        return 0; }
    case WM_APP + 20:   // 記錄框首次顯示常不繪製：重新隱藏再顯示一次即正常
        if (TabCtrl_GetCurSel(hTab) == 2) { ShowWindow(hLog, SW_HIDE); ShowWindow(hLog, SW_SHOW); }
        RedrawWindow(hLog, 0, 0, RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_UPDATENOW); return 0;
    case WM_LOG: {
        auto* s = (wstring*)l;
        int n = GetWindowTextLengthW(hLog);
        SendMessageW(hLog, EM_SETSEL, n, n);
        while (!s->empty() && (s->back() == L'\n' || s->back() == L'\r')) s->pop_back();   // 避免多餘空行
        SendMessageW(hLog, EM_SETREADONLY, FALSE, 0);   // RichEdit 唯讀時 EM_REPLACESEL 無效
        SendMessageW(hLog, EM_REPLACESEL, FALSE, (LPARAM)(*s + L"\r\n").c_str());
        SendMessageW(hLog, EM_SETREADONLY, TRUE, 0);
        SendMessageW(hLog, EM_SCROLLCARET, 0, 0);
        if (IsWindowVisible(hLog)) RedrawWindow(hLog, 0, 0, RDW_INVALIDATE | RDW_UPDATENOW);
        delete s; return 0; }
    case WM_REPOS: {
        auto* v = (std::vector<wstring>*)l; auto* ok = (std::vector<wstring>*)w;   // ok：本次清單抓取成功的帳號
        if (v) {
            SyncChecked();   // 先收下畫面上的勾選，避免重新載入時遺失
            ListView_DeleteAllItems(hList);
            g_visOrig.clear(); g_nameOrig.clear(); if (g_ed) EditDone(false);
            g_pushed.clear();
            g_rel.clear();
            int i = 0;
            for (auto& row : *v) {
                size_t t = row.find(L'\t');
                wstring r = row.substr(0, t), vis = t == wstring::npos ? L"" : row.substr(t + 1);
                size_t t2 = vis.find(L'\t'); g_pushed.push_back(t2 == wstring::npos ? L"" : vis.substr(t2 + 1)); vis = vis.substr(0, t2);
                wstring no = std::to_wstring(i + 1);
                LVITEMW it{ LVIF_TEXT, i }; it.pszText = (LPWSTR)no.c_str();
                ListView_InsertItem(hList, &it);
                ListView_SetItemText(hList, i, 1, (LPWSTR)r.c_str());
                g_visOrig.push_back(vis); g_visNew = g_visOrig; g_nameOrig.push_back(r); g_nameNew = g_nameOrig;
                wstring cell = VisCell(i); ListView_SetItemText(hList, i, 2, (LPWSTR)L"開啟網頁"); ListView_SetItemText(hList, i, 3, (LPWSTR)cell.c_str());
                ListView_SetItemText(hList, i, 5, (LPWSTR)PushedCell(i));
                wstring url = CloneUrl(r); ListView_SetItemText(hList, i, 6, (LPWSTR)url.c_str());
                ListView_SetItemText(hList, i, 7, (LPWSTR)L"\xE8C8");   // MDL2 Copy 圖示
                if (HasI(g_checked, r)) ListView_SetCheckState(hList, i, TRUE);
                i++;
            }
            // 帳號清單已載入卻沒有該專案＝已刪除或在別處改名：移除勾選。帳號未登入或抓取失敗者保留
            if (ok) g_checked.erase(std::remove_if(g_checked.begin(), g_checked.end(), [&](const wstring& c) { return HasI(*ok, OwnerOf(c)) && !HasI(g_nameOrig, c); }), g_checked.end());
            delete v;
            SortRepos();   // 沿用目前排序
        }
        delete ok;
        return 0; }
    case WM_AUTH: {
            if (g_authOk && g_authSkip) { g_authSkip = false; g_lastTry = 0; }   // 排程先前因未登入而略過：登入後補跑
            auto* s = (wstring*)l; SetWindowTextW(GetDlgItem(h, IDC_LOGIN), g_authOk ? L"帳號管理" : L"登入 GitHub");
            if (!g_logging) SetWindowTextW(GetDlgItem(h, IDC_AUTH), s->c_str()); delete s; return 0; }
    case WM_CTLCOLORSTATIC: {   // 標題列上的文字用主背景，卡片上的用卡片色
        int id = GetDlgCtrlID((HWND)l);
        bool header = id == IDC_AUTH || id == IDC_THEME_L || id == IDC_LOGO;
        bool label = (id >= IDC_LBL1 && id <= IDC_LBL4) || id == IDC_LBL5 || id == IDC_LBL6 || (id >= IDC_SCH_L1 && id <= IDC_SCH_L3)
                     || id == IDC_SCH_NOTE || id == IDC_THEME_L || id == IDC_CR_L1 || id == IDC_CR_L2 || id == IDC_CR_L3;
        if (id == IDC_LOGO && T().isDark) { SetDCBrushColor((HDC)w, LOGO_PLATE); SetBkColor((HDC)w, LOGO_PLATE); return (LRESULT)GetStockObject(DC_BRUSH); }
        SetTextColor((HDC)w, id == IDC_AUTH ? Mix(g_authOk ? CRun() : CStop(), T().text, 80) : label ? T().sub : T().text);
        SetBkColor((HDC)w, header ? T().bg : T().card);
        return (LRESULT)(header ? g_brBg : g_brCard); }
    case WM_CTLCOLOREDIT: SetTextColor((HDC)w, T().text); SetBkColor((HDC)w, T().card); return (LRESULT)g_brCard;
    case WM_CTLCOLORLISTBOX: SetTextColor((HDC)w, T().text); SetBkColor((HDC)w, T().card); return (LRESULT)g_brCard;
    case WM_CTLCOLORBTN: return (LRESULT)g_brCard;
    case WM_CODE: {
        auto* c = (wstring*)l;
        CopyText(h, *c);
        g_authOk = false;
        SetWindowTextW(GetDlgItem(h, IDC_AUTH), (L"● 驗證碼 " + *c).c_str());
        TabCtrl_SetCurSel(hTab, 2); ShowPage(2);
        delete c; return 0; }
    case WM_SAVE: SaveSettings(); return 0;
    case WM_ENV: CheckEnv(false); std::thread([gh = GetText(hGh)] { CheckAuth(gh); ListRepos(gh); }).detach(); return 0;
    case WM_ENVROWS: {
        auto* v = (std::vector<std::array<wstring, 4>>*)l;
        ListView_DeleteAllItems(hEnv);
        int i = 0;
        for (auto& row : *v) {
            LVITEMW it{ LVIF_TEXT, i }; it.pszText = (LPWSTR)row[0].c_str(); ListView_InsertItem(hEnv, &it);
            for (int c = 1; c < 4; c++) ListView_SetItemText(hEnv, i, c, (LPWSTR)row[c].c_str());
            i++;
        }
        delete v; return 0; }
    case WM_DONE: SetBusy(false); RefreshHistory(); if (!IsWindowVisible(h)) TrayBalloon(L"備份已結束，詳見「執行記錄」。"); return 0;
    case WM_TRAY:
        if (LOWORD(l) == WM_LBUTTONDBLCLK || LOWORD(l) == NIN_BALLOONUSERCLICK) Restore();   // 雙擊圖示或點通知
        else if (LOWORD(l) == WM_RBUTTONUP) {
            HMENU mn = CreatePopupMenu();
            std::vector<wstring> items{ L"開啟", L"結束" };
            ShowMenuTheme(mn, items, { 1, 2 });
            POINT pt; GetCursorPos(&pt); SetForegroundWindow(h);
            int c = TrackPopupMenu(mn, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, h, 0);
            DestroyMenu(mn);
            if (c == 1) Restore();
            else if (c == 2) { g_quit = true; Restore(); PostMessageW(h, WM_CLOSE, 0, 0); }
        }
        return 0;
    case WM_CLOSE:
        if (g_schEn && !g_quit) { SaveSettings(); ShowWindow(h, SW_HIDE); TrayAdd(); if (g_tray) { TrayBalloon(L"已縮到系統匣，排程持續執行。右鍵圖示可結束。"); return 0; } ShowWindow(h, SW_SHOW); }
        if (g_run && MessageBoxW(h, L"備份進行中，確定要結束？", L"確認", MB_YESNO | MB_ICONQUESTION) != IDYES) return 0;
        SaveSettings(); DestroyWindow(h); return 0;
    case WM_DESTROY: TrayDel(); PostQuitMessage(0); return 0;
    }
    return DefWindowProcW(h, m, w, l);
}

int WINAPI wWinMain(HINSTANCE hi, HINSTANCE, PWSTR cmd, int show) {
    HANDLE hMtx = CreateMutexW(0, TRUE, L"Local\\github_repo_backup_x64_SingleInstance");
    if (!hMtx || GetLastError() == ERROR_ALREADY_EXISTS) {   // 已在執行：不可同時開啟，喚回既有視窗
        if (HWND e = FindWindowW(L"github_repo_backup_x64", 0)) {
            PostMessageW(e, WM_TRAY, 0, WM_LBUTTONDBLCLK);
            if (IsWindowVisible(e)) { if (IsIconic(e)) ShowWindow(e, SW_RESTORE); SetForegroundWindow(e); }
        }
        MessageBoxW(0, L"程式已在執行中，不可同時開啟多個。\n已為你切換到既有視窗（若在系統匣，請從系統匣開啟）。", L"GitHub 專案備份工具", MB_ICONINFORMATION | MB_TOPMOST);
        return 0;
    }
    wchar_t p[MAX_PATH]; GetModuleFileNameW(0, p, MAX_PATH);
    fs::path exe(p), old = exe.parent_path() / L"backup_settings.xml";
    g_ini = exe.replace_extension(L".xml").wstring();       // 設定檔主檔名與程式相同
    std::error_code ec;
    if (fs::exists(old, ec) && !fs::exists(g_ini, ec)) fs::rename(old, g_ini, ec);   // 沿用舊設定
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    g_dpi = GetDpiForSystem();
    Gdiplus::GdiplusStartupInput gsi; ULONG_PTR gdip = 0; Gdiplus::GdiplusStartup(&gdip, &gsi, 0);
    WNDCLASSW wc{}; wc.lpfnWndProc = Proc; wc.hInstance = hi; wc.lpszClassName = L"github_repo_backup_x64";
    wc.hIcon = LoadIconW(hi, MAKEINTRESOURCEW(1)); wc.hCursor = LoadCursor(0, IDC_ARROW); wc.hbrBackground = 0;   // 背景由 WM_PAINT 依主題繪製
    RegisterClassW(&wc);
    HWND w = CreateWindowW(L"github_repo_backup_x64", L"GitHub 專案備份工具", WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, CW_USEDEFAULT, CW_USEDEFAULT, S(1020), S(600), 0, 0, hi, 0);
    if (wcsstr(cmd, L"/tray") && g_schEn) TrayAdd();   // 開機自動啟動：直接縮在系統匣
    else ShowWindow(w, show);
    MSG m;
    while (GetMessageW(&m, 0, 0, 0) > 0) { TranslateMessage(&m); DispatchMessageW(&m); }
    return 0;
}

