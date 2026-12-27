use std::cell::RefCell;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::atomic::Ordering;
use std::sync::{Mutex, OnceLock};
use std::thread;

use windows_sys::Win32::Foundation::{
    CloseHandle, GlobalFree, SetHandleInformation, HANDLE, HANDLE_FLAG_INHERIT, HWND,
    INVALID_HANDLE_VALUE, LPARAM, POINT, SYSTEMTIME, WAIT_TIMEOUT, WPARAM,
};
use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, GetDiskFreeSpaceExW, ReadFile, SearchPathW, CREATE_ALWAYS,
    FILE_ATTRIBUTE_TEMPORARY, FILE_FLAG_DELETE_ON_CLOSE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING,
};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::Environment::{
    FreeEnvironmentStringsW, GetEnvironmentStringsW, GetEnvironmentVariableW,
    SetEnvironmentVariableW,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectBasicAccountingInformation,
    JobObjectExtendedLimitInformation, QueryInformationJobObject, SetInformationJobObject,
    TerminateJobObject, JOBOBJECT_BASIC_ACCOUNTING_INFORMATION,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::System::Pipes::{CreatePipe, PeekNamedPipe};
use windows_sys::Win32::System::SystemInformation::{GetLocalTime, GetTickCount64};
use windows_sys::Win32::System::Threading::{
    CreateProcessW, GetExitCodeProcess, Sleep, TerminateProcess, WaitForSingleObject,
    CREATE_NO_WINDOW, CREATE_UNICODE_ENVIRONMENT, PROCESS_INFORMATION, STARTF_USESHOWWINDOW,
    STARTF_USESTDHANDLES, STARTUPINFOW,
};
use windows_sys::Win32::System::Time::SystemTimeToTzSpecificLocalTime;
use windows_sys::Win32::UI::Controls::{
    TOOLTIPS_CLASSW, TTF_ABSOLUTE, TTF_TRACK, TTM_ADDTOOLW, TTM_TRACKACTIVATE, TTM_TRACKPOSITION,
    TTM_UPDATETIPTEXTW, TTS_ALWAYSTIP, TTS_NOPREFIX, TTTOOLINFOW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, GetCursorPos, KillTimer, SendMessageW, SetTimer, MB_ICONINFORMATION,
    MB_ICONWARNING, SW_HIDE, WS_EX_TOPMOST, WS_POPUP,
};

use crate::state::*;
use crate::winapi_ext::*;

// ---------- 命令列安全跳脫（Windows CommandLineToArgvW 規則） ----------
pub fn quote_arg(s: &str) -> String {
    let mut r = String::with_capacity(s.len() + 2);
    r.push('"');
    let mut bs = 0usize;
    for c in s.chars() {
        if c == '\\' {
            bs += 1;
        } else if c == '"' {
            for _ in 0..(bs * 2 + 1) {
                r.push('\\');
            }
            r.push('"');
            bs = 0;
        } else {
            for _ in 0..bs {
                r.push('\\');
            }
            bs = 0;
            r.push(c);
        }
    }
    for _ in 0..(bs * 2) {
        r.push('\\');
    }
    r.push('"');
    r
}

pub fn owner_of(full: &str) -> &str {
    full.split('/').next().unwrap_or(full)
}

pub fn file_tag(full: &str) -> String {
    full.replace('/', "@")
}

// ---------- 每執行緒 GH_TOKEN 隔離 ----------
thread_local! {
    static T_TOK: RefCell<String> = const { RefCell::new(String::new()) };
}

struct TokGuard;
impl TokGuard {
    fn new(tok: String) -> Self {
        T_TOK.with(|t| *t.borrow_mut() = tok);
        Self
    }
}
impl Drop for TokGuard {
    fn drop(&mut self) {
        T_TOK.with(|t| t.borrow_mut().clear());
    }
}

unsafe fn wait_job_empty(job: HANDLE) {
    if job.is_null() {
        return;
    }
    let mut ai: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = std::mem::zeroed();
    for _ in 0..100 {
        if QueryInformationJobObject(
            job,
            JobObjectBasicAccountingInformation,
            &mut ai as *mut _ as *mut _,
            std::mem::size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>() as u32,
            null_mut(),
        ) == 0
            || ai.ActiveProcesses == 0
        {
            break;
        }
        Sleep(50);
    }
}

unsafe fn build_token_env(tok: &str) -> Vec<u16> {
    let mut env = Vec::new();
    let raw = GetEnvironmentStringsW();
    if !raw.is_null() {
        let mut p = raw;
        while *p != 0 {
            let mut len = 0usize;
            while *p.add(len) != 0 {
                len += 1;
            }
            let slice = std::slice::from_raw_parts(p, len);
            let entry = String::from_utf16_lossy(slice);
            let up = entry.to_ascii_uppercase();
            if !up.starts_with("GH_TOKEN=") && !up.starts_with("GITHUB_TOKEN=") {
                env.extend_from_slice(slice);
                env.push(0);
            }
            p = p.add(len + 1);
        }
        FreeEnvironmentStringsW(raw);
    }
    let tk = to_wide(&format!("GH_TOKEN={}", tok));
    env.extend_from_slice(&tk); // 已含一個 0
    env.push(0);
    env
}

// 執行外部子程序並納入 Job Object；回傳 -2 = 逾時、-3 = 停止／關閉、-1 = 無法啟動
pub fn run_cmd(cmd: &str, out: Option<&mut String>, timeout_ms: u64, abort_on_stop: bool) -> i32 {
    if G_CLOSING.load(Ordering::Relaxed) {
        return -3;
    }
    unsafe {
        let mut sa = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: null_mut(),
            bInheritHandle: 1,
        };
        let mut r: HANDLE = null_mut();
        let mut w: HANDLE = null_mut();
        if CreatePipe(&mut r, &mut w, &mut sa, 0) == 0 {
            return -1;
        }
        SetHandleInformation(r, HANDLE_FLAG_INHERIT, 0);
        let nul_name = to_wide("NUL");
        let nul = CreateFileW(
            nul_name.as_ptr(),
            0x8000_0000, // GENERIC_READ
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            &sa,
            OPEN_EXISTING,
            0,
            null_mut(),
        );
        let mut si: STARTUPINFOW = std::mem::zeroed();
        si.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
        si.dwFlags = STARTF_USESTDHANDLES | STARTF_USESHOWWINDOW;
        si.wShowWindow = SW_HIDE as u16;
        si.hStdOutput = w;
        si.hStdError = w;
        si.hStdInput = nul;

        let mut pi: PROCESS_INFORMATION = std::mem::zeroed();
        let mut c = to_wide(cmd);
        let tok = T_TOK.with(|t| t.borrow().clone());
        let mut flags = CREATE_NO_WINDOW;
        let mut env_buf = Vec::new();
        if !tok.is_empty() {
            flags |= CREATE_UNICODE_ENVIRONMENT;
            env_buf = build_token_env(&tok);
        }

        let mut job = CreateJobObjectW(null(), null());
        let mut li: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        li.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if !job.is_null() {
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                &li as *const _ as *const _,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );
        }

        let ok = CreateProcessW(
            null(),
            c.as_mut_ptr(),
            null(),
            null(),
            1,
            flags,
            if env_buf.is_empty() { null() } else { env_buf.as_ptr() as *const _ },
            null(),
            &si,
            &mut pi,
        );
        CloseHandle(w);
        if nul != INVALID_HANDLE_VALUE {
            CloseHandle(nul);
        }
        if ok == 0 {
            CloseHandle(r);
            if !job.is_null() {
                CloseHandle(job);
            }
            if let Some(o) = out {
                o.push_str("無法啟動程式（路徑錯誤？）");
            }
            return -1;
        }
        if !job.is_null() && AssignProcessToJobObject(job, pi.hProcess) == 0 {
            CloseHandle(job);
            job = null_mut();
        }

        let mut raw_out = Vec::<u8>::new();
        let mut buf = [0u8; 4096];
        let mut n = 0u32;
        let mut avail = 0u32;
        let t0 = GetTickCount64();
        let mut abort_rc = 0i32;

        loop {
            let alive = WaitForSingleObject(pi.hProcess, 50) == WAIT_TIMEOUT;
            while PeekNamedPipe(r, null_mut(), 0, null_mut(), &mut avail, null_mut()) != 0
                && avail > 0
                && ReadFile(r, buf.as_mut_ptr(), buf.len() as u32, &mut n, null_mut()) != 0
                && n > 0
            {
                raw_out.extend_from_slice(&buf[..n as usize]);
            }
            if !alive {
                break;
            }
            if G_CLOSING.load(Ordering::Relaxed) || (abort_on_stop && G_STOP.load(Ordering::Relaxed)) {
                abort_rc = -3;
            } else if timeout_ms > 0 && GetTickCount64().saturating_sub(t0) > timeout_ms {
                abort_rc = -2;
            }
            if abort_rc != 0 {
                if !job.is_null() {
                    TerminateJobObject(job, 1);
                } else {
                    TerminateProcess(pi.hProcess, 1);
                }
                WaitForSingleObject(pi.hProcess, 5000);
                wait_job_empty(job);
                break;
            }
        }
        if let Some(o) = out {
            o.push_str(&String::from_utf8_lossy(&raw_out));
        }

        let mut code = 1u32;
        GetExitCodeProcess(pi.hProcess, &mut code);
        if !job.is_null() {
            li.BasicLimitInformation.LimitFlags = 0;
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                &li as *const _ as *const _,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );
            CloseHandle(job);
        }
        CloseHandle(pi.hProcess);
        CloseHandle(pi.hThread);
        CloseHandle(r);
        if abort_rc != 0 { abort_rc } else { code as i32 }
    }
}

// ---------- 記錄檔、剪貼簿與游標氣泡提示 ----------
pub fn log_to_file(s: &str) {
    static LOG_MTX: OnceLock<Mutex<()>> = OnceLock::new();
    let _lk = LOG_MTX.get_or_init(|| Mutex::new(())).lock().unwrap();
    let Ok(exe) = std::env::current_exe() else { return };
    let Some(parent) = exe.parent() else { return };
    let dir = parent.join("logs");
    let _ = fs::create_dir_all(&dir);
    let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    let fn_str = format!("{:04}{:02}{:02}.log", t.wYear, t.wMonth, t.wDay);
    let ts = format!("[{:02}:{:02}:{:02}] ", t.wHour, t.wMinute, t.wSecond);
    let body = s.trim_end_matches(['\r', '\n']);
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(dir.join(fn_str)) {
        let _ = write!(f, "{}{}\r\n", ts, body);
    }
}

pub fn log_msg(s: impl AsRef<str>) {
    let text = s.as_ref().to_string();
    log_to_file(&text);
    post_owned(WM_LOG, text, 0);
}

pub unsafe fn copy_text(owner: HWND, s: &str) -> bool {
    if OpenClipboard(owner) == 0 {
        return false;
    }
    EmptyClipboard();
    let w = to_wide(s);
    let bytes = w.len() * 2;
    let g = GlobalAlloc(GMEM_MOVEABLE, bytes);
    let mut ok = false;
    if !g.is_null() {
        let p = GlobalLock(g);
        if !p.is_null() {
            std::ptr::copy_nonoverlapping(w.as_ptr() as *const u8, p as *mut u8, bytes);
            GlobalUnlock(g);
            ok = !SetClipboardData(13 /* CF_UNICODETEXT */, g).is_null();
        }
        if !ok {
            GlobalFree(g);
        }
    }
    CloseClipboard();
    ok
}

unsafe fn tip_info(text: &mut [u16]) -> TTTOOLINFOW {
    let mut ti: TTTOOLINFOW = std::mem::zeroed();
    ti.cbSize = 72; // TTTOOLINFOW_V2_SIZE on x64 (offsetof(lpReserved))
    ti.uFlags = TTF_TRACK | TTF_ABSOLUTE;
    ti.hwnd = main_hwnd();
    ti.uId = 1;
    ti.lpszText = text.as_mut_ptr();
    ti
}

pub unsafe fn hide_tip() {
    let hm = main_hwnd();
    KillTimer(hm, 2);
    let tip = UI.with(|u| u.borrow().h_tip);
    if tip.is_null() {
        return;
    }
    let mut empty = to_wide("");
    let ti = tip_info(&mut empty);
    SendMessageW(tip, TTM_TRACKACTIVATE, 0, &ti as *const _ as LPARAM);
}

pub unsafe fn show_tip(text: &str) {
    let mut wt = to_wide(text);
    let ti = tip_info(&mut wt);
    let hm = main_hwnd();
    let mut tip = UI.with(|u| u.borrow().h_tip);
    if tip.is_null() {
        tip = CreateWindowExW(
            WS_EX_TOPMOST,
            TOOLTIPS_CLASSW,
            null(),
            WS_POPUP | TTS_NOPREFIX | TTS_ALWAYSTIP,
            0, 0, 0, 0,
            hm, null_mut(), null_mut(), null(),
        );
        SendMessageW(tip, TTM_ADDTOOLW, 0, &ti as *const _ as LPARAM);
        UI.with(|u| u.borrow_mut().h_tip = tip);
    }
    let mut p = POINT { x: 0, y: 0 };
    GetCursorPos(&mut p);
    SendMessageW(tip, TTM_UPDATETIPTEXTW, 0, &ti as *const _ as LPARAM);
    SendMessageW(tip, TTM_TRACKPOSITION, 0, makelparam(p.x + 12, p.y + 16));
    SendMessageW(tip, TTM_TRACKACTIVATE, 1, &ti as *const _ as LPARAM);
    SetTimer(hm, 2, 1500, None);
}

// ---------- 帳號與權限 ----------
fn acct_token(gh: &str, a: &str) -> String {
    let mut o = String::new();
    if run_cmd(&format!("{} auth token -h github.com -u {}", quote_arg(gh), quote_arg(a)), Some(&mut o), 30_000, false) != 0 {
        return String::new();
    }
    o.trim().to_string()
}

fn tok_for_repo(gh: &str, full: &str) -> String {
    let o = owner_of(full);
    for a in accts() {
        if eq_ignore_case(&a, o) {
            return acct_token(gh, &a);
        }
    }
    String::new()
}

pub fn check_auth(gh: String) {
    let _bg = BgGuard::new();
    if G_CLOSING.load(Ordering::Relaxed) {
        return;
    }
    let mut o = String::new();
    if run_cmd(&format!("{} auth status -h github.com", quote_arg(&gh)), Some(&mut o), 120_000, false) == -3 {
        return;
    }
    let mut list = Vec::new();
    for ln in o.lines() {
        if !ln.contains("Logged in to") {
            continue;
        }
        if let Some(pos) = ln.find("account ") {
            let rest = &ln[pos + 8..];
            let u = rest.split_whitespace().next().unwrap_or("");
            if !u.is_empty() {
                list.push(u.to_string());
            }
        }
    }
    set_accts(list.clone());
    let any = !list.is_empty();
    G_AUTH_OK.store(any, Ordering::Relaxed);
    let now = now_unix();
    let auth_t = G_AUTH_TIME.load(Ordering::Relaxed);
    if any && auth_t != 0 && now - auth_t > ttl_secs() {
        for a in &list {
            let mut lo = String::new();
            run_cmd(&format!("{} auth logout -h github.com -u {}", quote_arg(&gh), quote_arg(a)), Some(&mut lo), 120_000, false);
        }
        set_accts(Vec::new());
        G_AUTH_OK.store(false, Ordering::Relaxed);
        G_AUTH_TIME.store(0, Ordering::Relaxed);
        post_safe(WM_SAVE, 0, 0);
        log_msg("授權已逾期（超過設定天數），已自動登出，請重新登入");
        post_owned(WM_AUTH, "● 授權已逾期，請重新登入".to_string(), 0);
        return;
    }
    if any && auth_t == 0 {
        G_AUTH_TIME.store(now, Ordering::Relaxed);
        post_safe(WM_SAVE, 0, 0);
    }
    if !any && auth_t != 0 {
        G_AUTH_TIME.store(0, Ordering::Relaxed);
        post_safe(WM_SAVE, 0, 0);
    }
    let msg = if any {
        let joined = list.join("、");
        if list.len() > 1 {
            format!("● {}", joined)
        } else {
            format!("● 已登入 GitHub：{}", joined)
        }
    } else {
        "● 未登入".to_string()
    };
    post_owned(WM_AUTH, msg, 0);
}

// ---------- 環境檢查與版本解析 ----------
// 僅依環境變數 PATH 搜尋不帶路徑的工具名，避開 exe 同資料夾搜尋順序造成的同名假程式劫持風險
pub fn find_tool(spec: &str, fallbacks: &[&str]) -> String {
    let path_env = unsafe {
        let k = to_wide("PATH");
        let len = GetEnvironmentVariableW(k.as_ptr(), null_mut(), 0);
        if len > 1 {
            let mut buf = vec![0u16; len as usize];
            let got = GetEnvironmentVariableW(k.as_ptr(), buf.as_mut_ptr(), len);
            buf.truncate(got as usize);
            buf.push(0);
            Some(buf)
        } else {
            None
        }
    };
    let find_one = |n: &str| -> String {
        if n.is_empty() {
            return String::new();
        }
        if n.contains('\\') || n.contains('/') {
            return if Path::new(n).exists() { n.to_string() } else { String::new() };
        }
        let Some(ref penv) = path_env else { return String::new() };
        let wn = to_wide(n);
        let ext = to_wide(".exe");
        let mut out = [0u16; 260];
        let r = unsafe {
            SearchPathW(penv.as_ptr(), wn.as_ptr(), ext.as_ptr(), out.len() as u32, out.as_mut_ptr(), null_mut())
        };
        if r > 0 { from_wide_slice(&out) } else { String::new() }
    };
    let mut f = find_one(spec);
    for fb in fallbacks {
        if !f.is_empty() {
            break;
        }
        f = find_one(fb);
    }
    f
}

pub unsafe fn check_env(popup: bool, silent: bool) -> bool {
    let (h_main, h_git, h_gh, h_7z, h_out) = UI.with(|u| {
        let u = u.borrow();
        (u.h_main, u.h_git, u.h_gh, u.h_7z, u.h_out)
    });
    let mut bad = Vec::new();
    let mut fix = |ed: HWND, name: &str, fb: &[&str], hint: &str| -> String {
        let cur = get_window_text(ed);
        let p = find_tool(&cur, fb);
        if p.is_empty() {
            bad.push(format!("找不到 {}\n    安裝：{}", name, hint));
            return String::new();
        }
        if p != cur {
            set_window_text(ed, &p);
        }
        p
    };
    let git = fix(h_git, "git", &[r"C:\Program Files\Git\cmd\git.exe"], "winget install --id Git.Git");
    fix(h_gh, "gh（GitHub CLI）", &[r"C:\Program Files\GitHub CLI\gh.exe"], "winget install --id GitHub.cli");
    fix(
        h_7z,
        "7z.exe（7-Zip）",
        &[r"C:\Program Files\7-Zip\7z.exe", r"C:\Program Files (x86)\7-Zip\7z.exe", "7za", "7zr"],
        "winget install --id 7zip.7zip（或改用獨立版 7za.exe / 7zr.exe）",
    );

    if !git.is_empty() {
        if let Some(dir) = Path::new(&git).parent().and_then(|p| p.to_str()) {
            let k = to_wide("PATH");
            let mut cur = vec![0u16; 32767];
            let n = GetEnvironmentVariableW(k.as_ptr(), cur.as_mut_ptr(), cur.len() as u32);
            let cur_s = from_wide_slice(&cur[..n as usize]);
            if !cur_s.contains(dir) {
                let nv = to_wide(&format!("{};{}", dir, cur_s));
                SetEnvironmentVariableW(k.as_ptr(), nv.as_ptr());
            }
        }
    }

    let out = get_window_text(h_out);
    let _ = fs::create_dir_all(&out);
    let hf = if out.is_empty() {
        INVALID_HANDLE_VALUE
    } else {
        let probe = Path::new(&out).join(".write_test");
        let wp = to_wide(&probe.to_string_lossy());
        CreateFileW(
            wp.as_ptr(),
            0x4000_0000, // GENERIC_WRITE
            0,
            null(),
            CREATE_ALWAYS,
            FILE_ATTRIBUTE_TEMPORARY | FILE_FLAG_DELETE_ON_CLOSE,
            null_mut(),
        )
    };
    if hf == INVALID_HANDLE_VALUE {
        bad.push(format!("備份資料夾無法建立或寫入：{}\n    請在設定頁改選其他資料夾", out));
    } else {
        CloseHandle(hf);
        let mut fr = 0u64;
        let wo = to_wide(&out);
        if GetDiskFreeSpaceExW(wo.as_ptr(), &mut fr, null_mut(), null_mut()) != 0 && fr < (1u64 << 30) {
            bad.push("備份資料夾所在磁碟剩餘空間不足 1 GB".to_string());
        }
    }

    if bad.is_empty() {
        if popup {
            msg_box(h_main, "環境檢查通過：git、gh、7z、備份資料夾皆正常。", "環境檢查", MB_ICONINFORMATION);
        }
        return true;
    }
    let mut m = "環境檢查發現問題：\n\n".to_string();
    for b in &bad {
        m.push_str(&format!("• {}\n", b));
    }
    m.push_str("\n處理後請到「設定」頁按「檢查環境」重新確認。");
    post_owned(WM_LOG, m.clone(), 0);
    if !silent {
        msg_box(h_main, &m, "環境檢查", MB_ICONWARNING);
    }
    false
}

const VER_GH: &[u32] = &[2, 106, 1];
const VER_GIT: &[u32] = &[2, 56, 1];
const VER_7Z: &[u32] = &[26, 6];

pub fn parse_ver(s: &str) -> Vec<u32> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len()
        && !(bytes[i].is_ascii_digit()
            && i + 1 < bytes.len()
            && (bytes[i + 1].is_ascii_digit() || bytes[i + 1] == b'.'))
    {
        i += 1;
    }
    let mut v = Vec::new();
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if let Ok(n) = s[start..i].parse::<u32>() {
            v.push(n);
        }
        if i + 1 < bytes.len() && bytes[i] == b'.' && bytes[i + 1].is_ascii_digit() {
            i += 1;
        } else {
            break;
        }
    }
    v
}

pub fn ver_less(a: &[u32], b: &[u32]) -> bool {
    let n = a.len().max(b.len());
    for i in 0..n {
        let x = *a.get(i).unwrap_or(&0);
        let y = *b.get(i).unwrap_or(&0);
        if x != y {
            return x < y;
        }
    }
    false
}

fn ver_str(v: &[u32]) -> String {
    v.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(".")
}

fn env_scan(gen: u64, gh: String, git: String, z: String, out: String) {
    let _bg = BgGuard::new();
    let stale = || G_CLOSING.load(Ordering::Relaxed) || gen != G_ENV_GEN.load(Ordering::Relaxed);
    if stale() {
        return;
    }
    let mut rows: Vec<[String; 4]> = Vec::new();
    let ver = |exe: &str, arg: &str| -> String {
        let mut o = String::new();
        let cmd = if arg.is_empty() { quote_arg(exe) } else { format!("{} {}", quote_arg(exe), arg) };
        run_cmd(&cmd, Some(&mut o), 120_000, false);
        let first = o.lines().map(|l| l.trim()).find(|l| !l.is_empty()).unwrap_or("");
        first.chars().take(60).collect()
    };
    let mut tool = |item: &str, use_txt: &str, spec: &str, fb: &[&str], arg: &str, hint: &str, minv: &[u32]| -> String {
        let p = find_tool(spec, fb);
        if p.is_empty() {
            rows.push([item.into(), use_txt.into(), "✘ 未安裝".into(), format!("安裝：{}", hint)]);
        } else {
            let v = ver(&p, arg);
            let pv = parse_ver(&v);
            let old = !v.is_empty() && !pv.is_empty() && ver_less(&pv, minv);
            rows.push([
                item.into(),
                use_txt.into(),
                if old { "⚠ 版本偏舊" } else { "✔ 已安裝" }.into(),
                format!(
                    "{}{}{}{}",
                    if old { format!("低於已驗證版本 {}　", ver_str(minv)) } else { String::new() },
                    v,
                    if v.is_empty() { "" } else { "　" },
                    p
                ),
            ]);
        }
        p
    };

    let ghp = tool("GitHub CLI（gh）", "登入、列出與複製專案", &gh, &[r"C:\Program Files\GitHub CLI\gh.exe"], "--version", "winget install --id GitHub.cli", VER_GH);
    if stale() { return; }
    tool("Git", "gh 複製專案時使用", &git, &[r"C:\Program Files\Git\cmd\git.exe"], "--version", "winget install --id Git.Git", VER_GIT);
    if stale() { return; }
    tool("7-Zip（7z.exe）", "壓縮成 .7z", &z, &[r"C:\Program Files\7-Zip\7z.exe", r"C:\Program Files (x86)\7-Zip\7z.exe", "7za", "7zr"], "", "winget install --id 7zip.7zip（或獨立版 7za.exe / 7zr.exe）", VER_7Z);
    if stale() { return; }

    if !ghp.is_empty() {
        check_auth(ghp.clone());
    }
    if stale() { return; }

    if ghp.is_empty() {
        rows.push(["GitHub 登入".into(), "存取你的專案".into(), "✘ 未登入".into(), "請先安裝 gh".into()]);
    } else if G_AUTH_OK.load(Ordering::Relaxed) {
        let at = G_AUTH_TIME.load(Ordering::Relaxed);
        let left = if at != 0 { (ttl_secs() - (now_unix() - at)) / 86_400 } else { -1 };
        rows.push([
            "GitHub 登入".into(),
            "存取你的專案".into(),
            "✔ 已登入".into(),
            if left >= 0 { format!("授權剩餘約 {} 天", left) } else { String::new() },
        ]);
    } else {
        rows.push(["GitHub 登入".into(), "存取你的專案".into(), "✘ 未登入".into(), "請按右上角「登入 GitHub」".into()]);
    }

    if out.is_empty() {
        rows.push(["備份資料夾".into(), "存放 .7z 備份檔".into(), "✘ 未設定".into(), "請到「設定」頁指定".into()]);
    } else if !Path::new(&out).exists() {
        rows.push(["備份資料夾".into(), "存放 .7z 備份檔".into(), "✔ 將自動建立".into(), out.clone()]);
    } else {
        let probe = Path::new(&out).join(".write_test");
        let wp = to_wide(&probe.to_string_lossy());
        let hf = unsafe {
            CreateFileW(wp.as_ptr(), 0x4000_0000, 0, null(), CREATE_ALWAYS, FILE_ATTRIBUTE_TEMPORARY | FILE_FLAG_DELETE_ON_CLOSE, null_mut())
        };
        if hf == INVALID_HANDLE_VALUE {
            rows.push(["備份資料夾".into(), "存放 .7z 備份檔".into(), "✘ 無法寫入".into(), out.clone()]);
        } else {
            unsafe { CloseHandle(hf) };
            rows.push(["備份資料夾".into(), "存放 .7z 備份檔".into(), "✔ 可寫入".into(), out.clone()]);
        }
    }

    let root = if out.is_empty() {
        r"C:\".to_string()
    } else {
        Path::new(&out)
            .ancestors()
            .last()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| r"C:\".to_string())
    };
    let mut fr = 0u64;
    let wr = to_wide(&root);
    if unsafe { GetDiskFreeSpaceExW(wr.as_ptr(), &mut fr, null_mut(), null_mut()) } != 0 {
        rows.push([
            "磁碟空間".into(),
            "建議至少 1 GB".into(),
            if fr >= (1u64 << 30) { "✔ 足夠" } else { "✘ 不足" }.into(),
            format!("{:.1} GB 可用（{}）", fr as f64 / 1_073_741_824.0, root),
        ]);
    }
    if stale() {
        return;
    }
    post_owned(WM_ENVROWS, rows, gen as WPARAM);
}

pub unsafe fn start_env_scan() {
    let gen = G_ENV_GEN.fetch_add(1, Ordering::Relaxed) + 1;
    let (h_gh, h_git, h_7z, h_out) = UI.with(|u| {
        let u = u.borrow();
        (u.h_gh, u.h_git, u.h_7z, u.h_out)
    });
    let (gh, git, z, out) = (
        get_window_text(h_gh),
        get_window_text(h_git),
        get_window_text(h_7z),
        get_window_text(h_out),
    );
    thread::spawn(move || env_scan(gen, gh, git, z, out));
}

// ---------- Release 掃描與專案清單 ----------
fn rel_scan(gen: u64, gh: String, all: Vec<String>, rels: Vec<String>) {
    let _bg = BgGuard::new();
    let mut n_exe = 0usize;
    for row in &all {
        if G_CLOSING.load(Ordering::Relaxed) || gen != G_REL_GEN.load(Ordering::Relaxed) {
            return;
        }
        let full = row.split('\t').next().unwrap_or(row);
        let mut res = "無 Release".to_string();
        if rels.iter().any(|r| r == full) {
            let mut o = String::new();
            let _g = TokGuard::new(tok_for_repo(&gh, full));
            let rc = run_cmd(
                &format!("{} release view -R {} --json assets --jq \".assets[].name\"", quote_arg(&gh), quote_arg(full)),
                Some(&mut o),
                120_000,
                false,
            );
            if G_CLOSING.load(Ordering::Relaxed) || gen != G_REL_GEN.load(Ordering::Relaxed) {
                return;
            }
            if rc != 0 {
                res = "（查詢失敗）".to_string();
            } else {
                let mut ex = Vec::new();
                for ln in o.lines() {
                    let n = ln.trim();
                    let lo = n.to_ascii_lowercase();
                    if lo.ends_with(".exe") || lo.ends_with(".msi") {
                        ex.push(n.to_string());
                    }
                }
                res = if ex.is_empty() {
                    "無執行檔".to_string()
                } else if ex.len() > 1 {
                    format!("有：{} 等 {} 個", ex[0], ex.len())
                } else {
                    format!("有：{}", ex[0])
                };
            }
        }
        if res.starts_with("有：") {
            n_exe += 1;
        }
        post_owned(WM_REL_ITEM, format!("{}\t{}", full, res), gen as WPARAM);
    }
    if !G_CLOSING.load(Ordering::Relaxed) && gen == G_REL_GEN.load(Ordering::Relaxed) {
        log_msg(format!("Release 執行檔查詢完成：{} 個專案有執行檔", n_exe));
    }
}

pub fn local_date(iso: &str) -> String {
    if iso.len() < 19 {
        return String::new();
    }
    let parse_u16 = |s: &str| s.parse::<u16>().ok();
    let (Some(y), Some(mo), Some(d), Some(h), Some(mi), Some(se)) = (
        parse_u16(&iso[0..4]),
        parse_u16(&iso[5..7]),
        parse_u16(&iso[8..10]),
        parse_u16(&iso[11..13]),
        parse_u16(&iso[14..16]),
        parse_u16(&iso[17..19]),
    ) else {
        return String::new();
    };
    if y < 1970 || &iso[4..5] != "-" || &iso[7..8] != "-" || &iso[10..11] != "T" {
        return String::new();
    }
    let u = SYSTEMTIME {
        wYear: y,
        wMonth: mo,
        wDayOfWeek: 0,
        wDay: d,
        wHour: h,
        wMinute: mi,
        wSecond: se,
        wMilliseconds: 0,
    };
    let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
    if unsafe { SystemTimeToTzSpecificLocalTime(null(), &u, &mut t) } == 0 {
        return String::new();
    }
    format!("{:04}-{:02}-{:02} {:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute)
}

pub fn list_repos(gh: String) {
    let _bg = BgGuard::new();
    if G_CLOSING.load(Ordering::Relaxed) {
        return;
    }
    let mut account_list = accts();
    if account_list.is_empty() {
        account_list.push(String::new());
    }
    let mut v = Vec::new();
    let mut ok_acc = 0usize;
    let mut rels = Vec::new();
    let mut okv = Vec::new();

    for a in &account_list {
        if G_CLOSING.load(Ordering::Relaxed) {
            return;
        }
        let tok = if a.is_empty() { String::new() } else { acct_token(&gh, a) };
        if !a.is_empty() && tok.is_empty() {
            log_msg(format!("取得帳號 {} 的授權失敗，略過", a));
            continue;
        }
        let mut out = String::new();
        let rc = {
            let _g = TokGuard::new(tok);
            run_cmd(
                &format!(
                    "{} repo list --limit 1000 --json nameWithOwner,visibility,latestRelease,pushedAt --jq \".[]|[.nameWithOwner,.visibility,(.latestRelease.tagName // \\\"\\\"),(.pushedAt // \\\"\\\")]|@tsv\"",
                    quote_arg(&gh)
                ),
                Some(&mut out),
                120_000,
                false,
            )
        };
        if rc == -3 || G_CLOSING.load(Ordering::Relaxed) {
            return;
        }
        if rc != 0 {
            log_msg(format!(
                "取得專案失敗{}：{}",
                if a.is_empty() { "（請先執行 gh auth login）".to_string() } else { format!("（帳號 {}）", a) },
                out
            ));
            continue;
        }
        ok_acc += 1;
        if !a.is_empty() {
            okv.push(a.clone());
        }
        for line in out.lines() {
            let line = line.trim_end_matches(['\r', ' ']);
            if line.is_empty() {
                continue;
            }
            let parts: Vec<&str> = line.split('\t').collect();
            let name = parts.first().copied().unwrap_or("");
            let vis_raw = parts.get(1).copied().unwrap_or("").to_ascii_lowercase();
            let tag_name = parts.get(2).copied().unwrap_or("");
            let pushed_raw = parts.get(3).copied().unwrap_or("");
            if !tag_name.is_empty() {
                rels.push(name.to_string());
            }
            let pushed = local_date(pushed_raw);
            let vis = match vis_raw.as_str() {
                "public" => "公開",
                "private" => "私人",
                "internal" => "內部",
                other => other,
            };
            v.push(format!("{}\t{}\t{}", name, vis, pushed));
        }
    }
    if ok_acc == 0 {
        post_owned(WM_REPOS, ReposPayload { rows: None, ok_accts: None }, 0);
        return;
    }
    log_msg(format!("已取得 {} 個專案（{} 個帳號）", v.len(), ok_acc));
    let copy = v.clone();
    if !post_owned(WM_REPOS, ReposPayload { rows: Some(v), ok_accts: Some(okv) }, 0) {
        return;
    }
    let gen = G_REL_GEN.fetch_add(1, Ordering::Relaxed) + 1;
    thread::spawn(move || rel_scan(gen, gh, copy, rels));
}

// ---------- GitHub 登入與登出 ----------
pub fn login(gh: String) {
    let _bg = BgGuard::new();
    G_CANCEL_LOGIN.store(false, Ordering::Relaxed);
    G_LOGGING.store(true, Ordering::Relaxed);
    struct LoginReset;
    impl Drop for LoginReset {
        fn drop(&mut self) {
            G_LOGGING.store(false, Ordering::Relaxed);
            G_CANCEL_LOGIN.store(false, Ordering::Relaxed);
            G_LOGIN_DEL.store(false, Ordering::Relaxed);
        }
    }
    let _reset = LoginReset;
    log_msg("啟動 GitHub 登入…");

    unsafe {
        let mut sa = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: null_mut(),
            bInheritHandle: 1,
        };
        let (mut out_r, mut out_w, mut in_r, mut in_w) = (null_mut(), null_mut(), null_mut(), null_mut());
        if CreatePipe(&mut out_r, &mut out_w, &mut sa, 0) == 0 {
            log_msg("無法建立管線");
            return;
        }
        if CreatePipe(&mut in_r, &mut in_w, &mut sa, 0) == 0 {
            CloseHandle(out_r);
            CloseHandle(out_w);
            log_msg("無法建立管線");
            return;
        }
        SetHandleInformation(out_r, HANDLE_FLAG_INHERIT, 0);
        SetHandleInformation(in_w, HANDLE_FLAG_INHERIT, 0);
        let mut si: STARTUPINFOW = std::mem::zeroed();
        si.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
        si.dwFlags = STARTF_USESTDHANDLES | STARTF_USESHOWWINDOW;
        si.wShowWindow = SW_HIDE as u16;
        si.hStdOutput = out_w;
        si.hStdError = out_w;
        si.hStdInput = in_r;
        let mut pi: PROCESS_INFORMATION = std::mem::zeroed();
        let mut c = to_wide(&format!(
            "{} auth login -h github.com -p https -w{}",
            quote_arg(&gh),
            if G_LOGIN_DEL.load(Ordering::Relaxed) { " -s delete_repo" } else { "" }
        ));

        let mut job = CreateJobObjectW(null(), null());
        let mut li: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        li.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if !job.is_null() {
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                &li as *const _ as *const _,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );
        }

        let ok = CreateProcessW(null(), c.as_mut_ptr(), null(), null(), 1, CREATE_NO_WINDOW, null(), null(), &si, &mut pi);
        CloseHandle(out_w);
        CloseHandle(in_r);
        if ok == 0 {
            CloseHandle(out_r);
            CloseHandle(in_w);
            if !job.is_null() { CloseHandle(job); }
            log_msg("無法啟動 gh，請檢查設定頁的 gh 路徑");
            return;
        }
        if !job.is_null() && AssignProcessToJobObject(job, pi.hProcess) == 0 {
            CloseHandle(job);
            job = null_mut();
        }

        const LOGIN_TIMEOUT_MS: u64 = 900_000;
        let mut all = String::new();
        let mut buf = [0u8; 4096];
        let mut n = 0u32;
        let mut avail = 0u32;
        let mut sent = false;
        let mut abort_rc = 0i32;
        let t0 = GetTickCount64();

        loop {
            let alive = WaitForSingleObject(pi.hProcess, 50) == WAIT_TIMEOUT;
            while PeekNamedPipe(out_r, null_mut(), 0, null_mut(), &mut avail, null_mut()) != 0
                && avail > 0
                && ReadFile(out_r, buf.as_mut_ptr(), buf.len() as u32, &mut n, null_mut()) != 0
                && n > 0
            {
                let chunk = String::from_utf8_lossy(&buf[..n as usize]).to_string();
                all.push_str(&chunk);
                log_msg(&chunk);
                if !sent {
                    if let Some(k) = all.find("code (") {
                        if let Some(rel_e) = all[k + 6..].find(')') {
                            let code = all[k + 6..k + 6 + rel_e].to_string();
                            post_owned(WM_CODE, code, 0);
                            shell_open("https://github.com/login/device");
                            sent = true;
                        }
                    }
                }
            }
            if !alive {
                break;
            }
            if G_CANCEL_LOGIN.load(Ordering::Relaxed) || G_CLOSING.load(Ordering::Relaxed) {
                abort_rc = -3;
            } else if GetTickCount64().saturating_sub(t0) > LOGIN_TIMEOUT_MS {
                abort_rc = -2;
            }
            if abort_rc != 0 {
                if !job.is_null() {
                    TerminateJobObject(job, 1);
                } else {
                    TerminateProcess(pi.hProcess, 1);
                }
                WaitForSingleObject(pi.hProcess, 5000);
                wait_job_empty(job);
                break;
            }
        }
        let mut code = 1u32;
        GetExitCodeProcess(pi.hProcess, &mut code);
        if !job.is_null() {
            li.BasicLimitInformation.LimitFlags = 0;
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                &li as *const _ as *const _,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );
            CloseHandle(job);
        }
        CloseHandle(pi.hProcess);
        CloseHandle(pi.hThread);
        CloseHandle(out_r);
        CloseHandle(in_w);
        G_LOGGING.store(false, Ordering::Relaxed);

        if G_CLOSING.load(Ordering::Relaxed) {
            return;
        }
        if abort_rc == -3 {
            log_msg("已取消 GitHub 登入");
            check_auth(gh);
            return;
        }
        if abort_rc == -2 {
            log_msg("登入逾時（超過 15 分鐘），已中止");
            check_auth(gh);
            return;
        }
        if code != 0 {
            log_msg("登入未完成");
            check_auth(gh);
            return;
        }
        log_msg("登入成功");
        G_AUTH_TIME.store(now_unix(), Ordering::Relaxed);
        post_safe(WM_SAVE, 0, 0);
        check_auth(gh.clone());
        list_repos(gh);
    }
}

pub fn logout(gh: String, acct: String) {
    let _bg = BgGuard::new();
    let mut o = String::new();
    let rc = run_cmd(&format!("{} auth logout -h github.com -u {}", quote_arg(&gh), quote_arg(&acct)), Some(&mut o), 120_000, false);
    if rc != 0 {
        log_msg(format!("登出失敗：{}", o));
        return;
    }
    log_msg(format!("已登出 GitHub 帳號：{}", acct));
    check_auth(gh.clone());
    if G_AUTH_OK.load(Ordering::Relaxed) {
        list_repos(gh);
    } else {
        post_owned(WM_REPOS, ReposPayload { rows: Some(Vec::new()), ok_accts: None }, 0);
    }
}

// ---------- 備份、清理與倉庫管理 ----------
pub fn is_prunable_archive(filename: &str, tag: &str) -> bool {
    let suffix = format!("{}.7z", tag);
    if filename.len() != 16 + suffix.len() {
        return false;
    }
    let b = filename.as_bytes();
    b[8] == b'_'
        && b[15] == b'_'
        && b[0..8].iter().all(|c| c.is_ascii_digit())
        && b[9..15].iter().all(|c| c.is_ascii_digit())
        && &filename[16..] == suffix
}

fn prune(dir: &Path, tag: &str, keep: usize) {
    let mut files = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for e in entries.flatten() {
            if let Some(name) = e.file_name().to_str() {
                if is_prunable_archive(name, tag) {
                    files.push(name.to_string());
                }
            }
        }
    }
    files.sort_by(|a, b| b.cmp(a));
    for f in files.into_iter().skip(keep) {
        if fs::remove_file(dir.join(&f)).is_ok() {
            log_msg(format!("  已刪除舊備份：{}", f));
        }
    }
}

// 強制遞迴刪除目錄（Windows 上 git clone 產生的 .git/objects/pack/* 為唯讀檔，std::fs::remove_dir_all 會失敗）
pub fn remove_dir_all_force(path: &Path) -> std::io::Result<()> {
    if !path.exists() {
        return Ok(());
    }
    fn clear_and_remove(p: &Path) -> std::io::Result<()> {
        let meta = match fs::symlink_metadata(p) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e),
        };
        if meta.permissions().readonly() {
            let mut perms = meta.permissions();
            perms.set_readonly(false);
            let _ = fs::set_permissions(p, perms);
        }
        if meta.file_type().is_dir() {
            for entry in fs::read_dir(p)? {
                let entry = entry?;
                clear_and_remove(&entry.path())?;
            }
            fs::remove_dir(p)
        } else {
            fs::remove_file(p)
        }
    }

    let mut last_err = None;
    for attempt in 0..3 {
        match clear_and_remove(path) {
            Ok(()) => return Ok(()),
            Err(e) => {
                last_err = Some(e);
                if attempt < 2 {
                    unsafe { Sleep(100) };
                }
            }
        }
    }
    Err(last_err.unwrap())
}

pub fn backup(repos: Vec<String>, out_dir: String, gh: String, z: String) {
    let _bg = BgGuard::new();
    let base_dir = PathBuf::from(&out_dir);
    let _ = fs::create_dir_all(&base_dir);
    let mut ok = 0usize;
    let mut fail = 0usize;
    let total = repos.len();
    let tally = |ok: usize, fail: usize| {
        log_msg(format!(
            "進度：成功 {} / {}{}",
            ok,
            total,
            if fail > 0 { format!("，失敗 {}", fail) } else { String::new() }
        ));
    };

    for full in &repos {
        if G_STOP.load(Ordering::Relaxed) || G_CLOSING.load(Ordering::Relaxed) {
            log_msg("已停止");
            break;
        }
        let name = full.split('/').nth(1).unwrap_or(full);
        let tag = file_tag(full);
        let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
        unsafe { GetLocalTime(&mut t) };
        let stamp = format!("{:04}{:02}{:02}_{:02}{:02}{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
        let tmp = base_dir.join(format!("_tmp_{}", owner_of(full)));
        let clone_dir = tmp.join(name);
        let part = tmp.join("~.7z");
        let arc = base_dir.join(format!("{}_{}.7z", stamp, tag));

        log_msg(format!("▶ {}：複製中…", full));
        if let Err(e) = remove_dir_all_force(&tmp) {
            log_msg(format!("  警告：清除舊暫存資料夾失敗（{}）：{}", tmp.display(), e));
        }
        let _ = fs::remove_file(&arc);

        let mut o = String::new();
        let rc = {
            let _g = TokGuard::new(tok_for_repo(&gh, full));
            run_cmd(
                &format!("{} repo clone {} {}", quote_arg(&gh), quote_arg(full), quote_arg(&clone_dir.to_string_lossy())),
                Some(&mut o),
                3_600_000,
                true,
            )
        };
        if rc == -3 {
            log_msg("已停止");
            let _ = remove_dir_all_force(&tmp);
            break;
        }
        if rc == -2 {
            o = "逾時（60 分鐘）".to_string();
        }
        if rc != 0 {
            log_msg(format!("✘ 複製失敗：{}", o));
            let _ = remove_dir_all_force(&tmp);
            fail += 1;
            tally(ok, fail);
            continue;
        }

        log_msg("  壓縮中…");
        o.clear();
        let mut rc = run_cmd(
            &format!("{} a -t7z -mx=5 {} {}", quote_arg(&z), quote_arg(&part.to_string_lossy()), quote_arg(&clone_dir.to_string_lossy())),
            Some(&mut o),
            3_600_000,
            true,
        );
        if rc == 0 && fs::rename(&part, &arc).is_err() {
            rc = 1;
            o = "無法將壓縮檔移到備份資料夾".to_string();
        }
        if let Err(e) = remove_dir_all_force(&tmp) {
            log_msg(format!("  警告：清除暫存資料夾失敗（{}）：{}", tmp.display(), e));
        }
        if rc != 0 {
            if rc == -3 {
                log_msg("已停止");
                break;
            }
            if rc == -2 {
                o = "逾時（60 分鐘）".to_string();
            }
            log_msg(format!("✘ 壓縮失敗：{}", o));
            fail += 1;
            tally(ok, fail);
            continue;
        }
        log_msg(format!("✔ 完成：{}", arc.display()));
        ok += 1;
        prune(&base_dir, &tag, G_KEEP.load(Ordering::Relaxed).max(1) as usize);
        tally(ok, fail);
    }
    log_msg(format!(
        "結束：成功 {} / {}{}",
        ok,
        total,
        if fail > 0 { format!("，失敗 {}", fail) } else { String::new() }
    ));
    post_safe(WM_DONE, 0, 0);
}

pub fn apply_jobs(gh: String, todo: Vec<RepoJob>) {
    let _bg = BgGuard::new();
    for t in &todo {
        if G_STOP.load(Ordering::Relaxed) || G_CLOSING.load(Ordering::Relaxed) {
            log_msg("已停止套用變更");
            break;
        }
        let mut o = String::new();
        let _g = TokGuard::new(tok_for_repo(&gh, &t.name));
        if !t.vis.is_empty() {
            log_msg(format!("▶ {}：變更為「{}」…", t.name, t.vis));
            let v_arg = if t.vis == "公開" { "public" } else { "private" };
            let rc = run_cmd(
                &format!("{} repo edit {} --visibility {} --accept-visibility-change-consequences", quote_arg(&gh), quote_arg(&t.name), v_arg),
                Some(&mut o),
                120_000,
                true,
            );
            if rc == -3 {
                log_msg("已停止套用變更");
                break;
            }
            if rc != 0 {
                log_msg(format!("✘ 變更失敗：{}", o));
            } else {
                log_msg(format!("✔ 已變更：{} → {}", t.name, t.vis));
            }
        }
        if t.new_name != t.name && !G_STOP.load(Ordering::Relaxed) && !G_CLOSING.load(Ordering::Relaxed) {
            o.clear();
            log_msg(format!("▶ {}：改名為 {}…", t.name, t.new_name));
            let np = t.new_name.split('/').nth(1).unwrap_or(&t.new_name);
            let rc = run_cmd(
                &format!("{} repo rename {} -R {} --yes", quote_arg(&gh), quote_arg(np), quote_arg(&t.name)),
                Some(&mut o),
                120_000,
                true,
            );
            if rc == -3 {
                log_msg("已停止套用變更");
                break;
            }
            if rc != 0 {
                log_msg(format!("✘ 改名失敗：{}", o));
            } else {
                log_msg(format!("✔ 已改名：{} → {}", t.name, t.new_name));
                post_owned(WM_RENAMED, format!("{}\t{}", t.name, t.new_name), 0);
            }
        }
    }
    log_msg("套用變更結束");
    if !G_CLOSING.load(Ordering::Relaxed) {
        list_repos(gh);
    }
    post_safe(WM_DONE, 0, 0);
}

pub fn delete_jobs(gh: String, names: Vec<String>) {
    let _bg = BgGuard::new();
    let mut fail = 0usize;
    let mut scope = false;
    for cur in &names {
        if G_CLOSING.load(Ordering::Relaxed) {
            break;
        }
        let mut o = String::new();
        let _g = TokGuard::new(tok_for_repo(&gh, cur));
        log_msg(format!("▶ 刪除專案：{}…", cur));
        let rc = run_cmd(&format!("{} repo delete {} --yes", quote_arg(&gh), quote_arg(cur)), Some(&mut o), 120_000, false);
        if rc != 0 {
            log_msg(format!("✘ 刪除失敗：{}", o));
            fail += 1;
            if o.contains("delete_repo") {
                scope = true;
                log_msg("  缺少 delete_repo 權限，可在提示視窗選擇現在授權");
            }
        } else {
            log_msg(format!("✔ 已刪除：{}", cur));
        }
    }
    let ok = names.len().saturating_sub(fail);
    log_msg(format!("刪除結束：成功 {}、失敗 {}", ok, fail));
    if !G_CLOSING.load(Ordering::Relaxed) {
        list_repos(gh);
    }
    post_safe(WM_DONE, 0, 0);
    post_safe(WM_DEL_RESULT, ok | (fail << 16), if scope { 1 } else { 0 });
}

pub fn rel_download(gh: String, names: Vec<String>, dir: String) {
    let _bg = BgGuard::new();
    let base_dir = PathBuf::from(&dir);
    let mut ok = 0usize;
    let mut fail = 0usize;
    for full in &names {
        if G_STOP.load(Ordering::Relaxed) || G_CLOSING.load(Ordering::Relaxed) {
            log_msg("已停止");
            break;
        }
        let to = base_dir.join(file_tag(full));
        let _ = fs::create_dir_all(&to);
        let mut o = String::new();
        let _g = TokGuard::new(tok_for_repo(&gh, full));
        log_msg(format!("▶ {}：下載中…", full));
        let rc = run_cmd(
            &format!(
                "{} release download -R {} -D {} -p \"*.exe\" -p \"*.msi\" --clobber",
                quote_arg(&gh),
                quote_arg(full),
                quote_arg(&to.to_string_lossy())
            ),
            Some(&mut o),
            3_600_000,
            true,
        );
        if rc == -3 {
            log_msg("已停止");
            break;
        }
        if rc != 0 {
            log_msg(format!("✘ 下載失敗：{}", o));
            fail += 1;
        } else {
            log_msg(format!("✔ 已下載：{}", to.display()));
            ok += 1;
        }
    }
    log_msg(format!("下載結束：成功 {}、失敗 {}", ok, fail));
    post_safe(WM_DONE, 0, 0);
}

// 將選取的備份檔複製到指定資料夾（於背景執行，避免大檔案阻塞介面）
pub fn copy_backups(src_dir: String, dst_dir: String, files: Vec<String>) {
    let _bg = BgGuard::new();
    let src_base = PathBuf::from(&src_dir);
    let dst_base = PathBuf::from(&dst_dir);
    if let Err(e) = fs::create_dir_all(&dst_base) {
        log_msg(format!("✘ 無法建立目標資料夾 {}：{}", dst_dir, e));
        post_safe(WM_DONE, 0, 0);
        post_owned(WM_COPY_RESULT, dst_dir, (files.len() << 16) as WPARAM);
        return;
    }
    let mut ok = 0usize;
    let mut fail = 0usize;
    for f in &files {
        if G_STOP.load(Ordering::Relaxed) || G_CLOSING.load(Ordering::Relaxed) {
            log_msg("已停止複製備份檔");
            break;
        }
        let from = src_base.join(f);
        let to = dst_base.join(f);
        match fs::copy(&from, &to) {
            Ok(_) => {
                log_msg(format!("✔ 已複製備份檔：{} → {}", f, to.display()));
                ok += 1;
            }
            Err(e) => {
                log_msg(format!("✘ 複製失敗（{}）：{}", f, e));
                fail += 1;
            }
        }
    }
    log_msg(format!(
        "複製備份結束：成功 {} / {}{}",
        ok,
        files.len(),
        if fail > 0 { format!("，失敗 {}", fail) } else { String::new() }
    ));
    post_safe(WM_DONE, 0, 0);
    post_owned(WM_COPY_RESULT, dst_dir, ok | (fail << 16));
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::UI::Shell::CommandLineToArgvW;

    #[test]
    fn quote_arg_windows_roundtrip() {
        let cases = [
            r"D:\",
            r"D:\GitHubBackup\",
            r"D:\GitHubBackup",
            r"C:\Program Files\7-Zip\7z.exe",
            r#"a"b"#,
            r#"a\"b\"#,
            r"\\server\share\path with spaces\",
            "",
            r#""quoted""#,
        ];
        for c in cases {
            let cmd = to_wide(&format!("prog {} tail", quote_arg(c)));
            let mut argc = 0i32;
            unsafe {
                let argv = CommandLineToArgvW(cmd.as_ptr(), &mut argc);
                assert!(!argv.is_null());
                assert_eq!(argc, 3, "failed argc for {:?}", c);
                let got1 = from_wide_ptr(*argv.add(1));
                let got2 = from_wide_ptr(*argv.add(2));
                LocalFree(argv as _);
                assert_eq!(got1, c, "mismatch for {:?}", c);
                assert_eq!(got2, "tail");
            }
        }
    }

    #[test]
    fn version_parsing_and_comparison() {
        assert_eq!(parse_ver("gh version 2.106.1 (2026-12-01)"), vec![2, 106, 1]);
        assert_eq!(parse_ver("git version 2.56.1.windows.1"), vec![2, 56, 1]);
        assert_eq!(parse_ver("7-Zip 26.06 (x64) : Copyright"), vec![26, 6]);
        assert!(ver_less(&[2, 105, 9], VER_GH));
        assert!(!ver_less(&[2, 106, 1], VER_GH));
        assert!(!ver_less(&[26, 6], VER_7Z));
    }

    #[test]
    fn prunable_archive_matching() {
        assert!(is_prunable_archive("20261227_221025_bob@demo.7z", "bob@demo"));
        assert!(!is_prunable_archive("20261227_221025_demo.7z", "bob@demo"));
        assert!(!is_prunable_archive("20261227_demo.7z", "bob@demo"));
        assert!(!is_prunable_archive("20261227_221025_bob@demo.zip", "bob@demo"));
    }

    #[test]
    fn local_date_formats_valid_iso() {
        let s = local_date("2026-06-15T08:30:00Z");
        assert_eq!(s.len(), 16);
        assert_eq!(&s[4..5], "-");
        assert_eq!(&s[13..14], ":");
        assert_eq!(local_date(""), "");
        assert_eq!(local_date("invalid"), "");
    }

    #[test]
    fn remove_dir_all_force_deletes_readonly_tree() {
        // 於 target/（與工作區同磁碟，可覆蓋 exFAT / NTFS）建立含唯讀 .git/objects/pack 結構進行驗證
        let root = PathBuf::from("target").join(format!("_gh_bak_ro_test_{}", std::process::id()));
        let pack_dir = root.join("repo").join(".git").join("objects").join("pack");
        fs::create_dir_all(&pack_dir).unwrap();
        let f = pack_dir.join("pack-test.idx");
        fs::write(&f, b"readonly git pack").unwrap();
        let mut p = fs::metadata(&f).unwrap().permissions();
        p.set_readonly(true);
        fs::set_permissions(&f, p).unwrap();

        remove_dir_all_force(&root).unwrap();
        assert!(!root.exists());
    }
}
