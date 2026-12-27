use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{HBRUSH, HFONT};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

// ---------- 控制項 ID ----------
pub const IDC_TAB: i32 = 100;
pub const IDC_LIST: i32 = 101;
pub const IDC_REFRESH: i32 = 102;
pub const IDC_ALL: i32 = 103;
pub const IDC_NONE: i32 = 104;
pub const IDC_START: i32 = 105;
pub const IDC_STOP: i32 = 106;
pub const IDC_OUT: i32 = 107;
pub const IDC_GIT: i32 = 108;
pub const IDC_GH: i32 = 109;
pub const IDC_7Z: i32 = 110;
pub const IDC_BROWSE: i32 = 111;
pub const IDC_SAVE: i32 = 112;
pub const IDC_LOG: i32 = 113;
pub const IDC_LBL1: i32 = 114;
pub const IDC_LBL2: i32 = 115;
pub const IDC_LBL3: i32 = 116;
pub const IDC_LBL4: i32 = 117;
pub const IDC_LOGO: i32 = 118;
pub const IDC_LOGIN: i32 = 119;
pub const IDC_AUTH: i32 = 120;
pub const IDC_CHECK: i32 = 121;
pub const IDC_LBL5: i32 = 122;
pub const IDC_DAYS: i32 = 123;
pub const IDC_SCH_EN: i32 = 124;
pub const IDC_SCH_FREQ: i32 = 125;
pub const IDC_SCH_DAY: i32 = 126;
pub const IDC_SCH_TIME: i32 = 127;
pub const IDC_SCH_L1: i32 = 128;
pub const IDC_SCH_L2: i32 = 129;
pub const IDC_SCH_L3: i32 = 130;
pub const IDC_SCH_NEXT: i32 = 131;
pub const IDC_SCH_NOTE: i32 = 132;
pub const IDC_SCH_NOW: i32 = 133;
pub const IDC_AUTOSTART: i32 = 134;
pub const IDC_LBL6: i32 = 135;
pub const IDC_KEEP: i32 = 136;
pub const IDC_ENV_LIST: i32 = 137;
pub const IDC_ENV_REFRESH: i32 = 138;
pub const IDC_HIST_LIST: i32 = 139;
pub const IDC_HIST_REFRESH: i32 = 140;
pub const IDC_HIST_OPEN: i32 = 141;
pub const IDC_BROWSE_GIT: i32 = 142;
pub const IDC_BROWSE_GH: i32 = 143;
pub const IDC_BROWSE_7Z: i32 = 144;
pub const IDC_SCH_SAVE: i32 = 145;
pub const IDC_CR_L1: i32 = 146;
pub const IDC_CR_V1: i32 = 147;
pub const IDC_CR_L2: i32 = 148;
pub const IDC_CR_V2: i32 = 149;
pub const IDC_CR_L3: i32 = 150;
pub const IDC_CR_V3: i32 = 151;
pub const IDC_VIS_SET: i32 = 153;
pub const IDC_HIST_DEL: i32 = 154;
pub const IDC_HIST_ALL: i32 = 155;
pub const IDC_HIST_NONE: i32 = 156;
pub const IDC_STOP2: i32 = 157;
pub const IDC_DEL: i32 = 158;
pub const IDC_REL: i32 = 159;
pub const IDC_THEME_L: i32 = 160;
pub const IDC_THEME: i32 = 161;
pub const IDC_HIST_COPY: i32 = 162;

// ---------- 分頁與欄位索引 ----------
pub const PG_REPOS: usize = 0;
pub const PG_SETTINGS: usize = 1;
pub const PG_LOG: usize = 2;
#[allow(dead_code)]
pub const PG_SCHED: usize = 3;
pub const PG_ENV: usize = 4;
pub const PG_HIST: usize = 5;
pub const PG_ABOUT: usize = 6;
pub const PG_COUNT: usize = 7;

pub const COL_NO: i32 = 0;
pub const COL_NAME: i32 = 1;
pub const COL_WEB: i32 = 2;
pub const COL_VIS: i32 = 3;
pub const COL_REL: i32 = 4;
pub const COL_PUSHED: i32 = 5;
pub const COL_URL: i32 = 6;
pub const COL_COPY: i32 = 7;
pub const COL_COUNT: i32 = 8;

pub const HCOL_WHEN: i32 = 0;
pub const HCOL_NAME: i32 = 1;
pub const HCOL_SIZE: i32 = 2;
pub const HCOL_FILE: i32 = 3;
pub const HCOL_COUNT: i32 = 4;

// 專案清單固定欄寬（96 DPI）
pub const W_COL_NO: i32 = 80;
pub const W_COL_WEB: i32 = 100;
pub const W_COL_VIS: i32 = 180;
pub const W_COL_REL: i32 = 220;
pub const W_COL_PUSHED: i32 = 150;
pub const W_COL_URL: i32 = 360;
pub const W_COL_COPY: i32 = 44;
pub const W_COL_FIXED_OTHER: i32 =
    W_COL_NO + W_COL_WEB + W_COL_VIS + W_COL_REL + W_COL_PUSHED + W_COL_COPY;

pub const CARD_TOP: i32 = 92;
pub const TOP_CONTENT: i32 = 104;

// ---------- 自訂視窗訊息 ----------
pub const WM_LOG: u32 = WM_APP + 1;
pub const WM_DONE: u32 = WM_APP + 2;
pub const WM_REPOS: u32 = WM_APP + 3;
pub const WM_AUTH: u32 = WM_APP + 4;
pub const WM_ENV: u32 = WM_APP + 5;
pub const WM_CODE: u32 = WM_APP + 6;
pub const WM_SAVE: u32 = WM_APP + 7;
pub const WM_TRAY: u32 = WM_APP + 8;
pub const WM_ENVROWS: u32 = WM_APP + 9;
pub const WM_LOG_REDRAW: u32 = WM_APP + 20;
pub const WM_DEL_RESULT: u32 = WM_APP + 21;
pub const WM_REL_ITEM: u32 = WM_APP + 22;
pub const WM_RENAMED: u32 = WM_APP + 23;
pub const WM_COPY_RESULT: u32 = WM_APP + 24;

// ---------- 資料結構 ----------
#[derive(Clone)]
pub struct RepoJob {
    pub name: String,
    pub new_name: String,
    pub vis: String, // 空字串＝不變更公開狀態
}

#[derive(Clone)]
pub struct HistRow {
    pub key: String,
    pub when: String,
    pub name: String,
    pub size: String,
    pub file: String,
    pub mb: f64,
    pub grp: usize,
}

pub struct ReposPayload {
    pub rows: Option<Vec<String>>,
    pub ok_accts: Option<Vec<String>>,
}

// ---------- 跨執行緒原子與共享狀態 ----------
pub static G_MAIN_HWND: AtomicUsize = AtomicUsize::new(0);
pub static G_AUTH_OK: AtomicBool = AtomicBool::new(false);
pub static G_LOGGING: AtomicBool = AtomicBool::new(false);
pub static G_CANCEL_LOGIN: AtomicBool = AtomicBool::new(false);
pub static G_CLOSING: AtomicBool = AtomicBool::new(false);
pub static G_AUTH_TIME: AtomicI64 = AtomicI64::new(0);
pub static G_SCH_EN: AtomicBool = AtomicBool::new(false);
pub static G_AUTO_START: AtomicBool = AtomicBool::new(false);
pub static G_RUN: AtomicBool = AtomicBool::new(false);
pub static G_STOP: AtomicBool = AtomicBool::new(false);
pub static G_LOGIN_DEL: AtomicBool = AtomicBool::new(false);
pub static G_SCH_FREQ: AtomicI32 = AtomicI32::new(0);
pub static G_SCH_DAY: AtomicI32 = AtomicI32::new(0);
pub static G_SCH_HOUR: AtomicI32 = AtomicI32::new(2);
pub static G_SCH_MIN: AtomicI32 = AtomicI32::new(0);
pub static G_LAST_RUN: AtomicI32 = AtomicI32::new(0);
pub static G_KEEP: AtomicI32 = AtomicI32::new(7);
pub static G_AUTH_DAYS: AtomicI32 = AtomicI32::new(7);
pub static G_BG_THREADS: AtomicI32 = AtomicI32::new(0);
pub static G_ENV_GEN: AtomicU64 = AtomicU64::new(0);
pub static G_REL_GEN: AtomicU64 = AtomicU64::new(0);
pub static G_DPI: AtomicU32 = AtomicU32::new(96);

static G_ACCTS: OnceLock<Mutex<Vec<String>>> = OnceLock::new();
static G_INI_PATH: OnceLock<Mutex<PathBuf>> = OnceLock::new();

pub fn accts() -> Vec<String> {
    G_ACCTS
        .get_or_init(|| Mutex::new(Vec::new()))
        .lock()
        .unwrap()
        .clone()
}

pub fn set_accts(v: Vec<String>) {
    *G_ACCTS
        .get_or_init(|| Mutex::new(Vec::new()))
        .lock()
        .unwrap() = v;
}

pub fn ini_path() -> PathBuf {
    G_INI_PATH
        .get_or_init(|| Mutex::new(PathBuf::new()))
        .lock()
        .unwrap()
        .clone()
}

pub fn set_ini_path(p: PathBuf) {
    *G_INI_PATH
        .get_or_init(|| Mutex::new(PathBuf::new()))
        .lock()
        .unwrap() = p;
}

pub fn main_hwnd() -> HWND {
    G_MAIN_HWND.load(Ordering::Relaxed) as HWND
}

pub fn ttl_secs() -> i64 {
    G_AUTH_DAYS.load(Ordering::Relaxed) as i64 * 86_400
}

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn s(v: i32) -> i32 {
    unsafe { crate::winapi_ext::dpi_scale(v, G_DPI.load(Ordering::Relaxed)) }
}

// 背景執行緒生命週期守衛
pub struct BgGuard;
impl BgGuard {
    pub fn new() -> Self {
        G_BG_THREADS.fetch_add(1, Ordering::Relaxed);
        Self
    }
}
impl Drop for BgGuard {
    fn drop(&mut self) {
        G_BG_THREADS.fetch_sub(1, Ordering::Relaxed);
    }
}

// 安全跨執行緒發送視窗訊息：關閉中或發送失敗時自動回收 Box
pub fn post_safe(msg: u32, w: WPARAM, l: LPARAM) -> bool {
    if G_CLOSING.load(Ordering::Relaxed) {
        return false;
    }
    let h = main_hwnd();
    if h.is_null() {
        return false;
    }
    unsafe { PostMessageW(h, msg, w, l) != 0 }
}

pub fn post_owned<T>(msg: u32, val: T, w: WPARAM) -> bool {
    let raw = Box::into_raw(Box::new(val));
    if !post_safe(msg, w, raw as LPARAM) {
        unsafe { drop(Box::from_raw(raw)) };
        return false;
    }
    true
}

pub unsafe fn take_owned<T>(l: LPARAM) -> Option<Box<T>> {
    if l == 0 {
        None
    } else {
        Some(Box::from_raw(l as *mut T))
    }
}

// ---------- UI 主執行緒專用狀態（零 data-race） ----------
pub struct UiState {
    pub h_main: HWND,
    pub h_tab: HWND,
    pub h_list: HWND,
    pub h_log: HWND,
    pub h_out: HWND,
    pub h_git: HWND,
    pub h_gh: HWND,
    pub h_7z: HWND,
    pub h_days: HWND,
    pub h_sch_en: HWND,
    pub h_sch_freq: HWND,
    pub h_sch_day: HWND,
    pub h_sch_time: HWND,
    pub h_sch_next: HWND,
    pub h_auto: HWND,
    pub h_keep: HWND,
    pub h_env: HWND,
    pub h_hist: HWND,
    pub h_theme: HWND,
    pub h_tip: HWND,
    pub h_ed: HWND,
    pub ed_item: i32,

    pub h_font: HFONT,
    pub h_bold: HFONT,
    pub h_title: HFONT,
    pub h_mono: HFONT,
    pub h_mono_b: HFONT,
    pub h_icon: HFONT,
    pub br_bg: HBRUSH,
    pub br_card: HBRUSH,

    pub pic_rect: RECT,
    pub pages: [Vec<HWND>; PG_COUNT],

    pub theme_idx: usize,
    pub last_try: i32,
    pub auth_skip: bool,
    pub tray: bool,
    pub quit: bool,
    pub warned_day: i32,

    pub checked: Vec<String>,
    pub name_orig: Vec<String>,
    pub name_new: Vec<String>,
    pub vis_orig: Vec<String>,
    pub vis_new: Vec<String>,
    pub pushed: Vec<String>,
    pub rel: HashMap<String, String>,
    pub anchor: String,

    pub r_col: i32,
    pub r_asc: bool,

    pub hist: Vec<HistRow>,
    pub h_col: i32,
    pub h_asc: bool,

    pub tab_hot: i32,
    pub tab_down: bool,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            h_main: null_mut(),
            h_tab: null_mut(),
            h_list: null_mut(),
            h_log: null_mut(),
            h_out: null_mut(),
            h_git: null_mut(),
            h_gh: null_mut(),
            h_7z: null_mut(),
            h_days: null_mut(),
            h_sch_en: null_mut(),
            h_sch_freq: null_mut(),
            h_sch_day: null_mut(),
            h_sch_time: null_mut(),
            h_sch_next: null_mut(),
            h_auto: null_mut(),
            h_keep: null_mut(),
            h_env: null_mut(),
            h_hist: null_mut(),
            h_theme: null_mut(),
            h_tip: null_mut(),
            h_ed: null_mut(),
            ed_item: -1,

            h_font: null_mut(),
            h_bold: null_mut(),
            h_title: null_mut(),
            h_mono: null_mut(),
            h_mono_b: null_mut(),
            h_icon: null_mut(),
            br_bg: null_mut(),
            br_card: null_mut(),

            pic_rect: RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            },
            pages: Default::default(),

            theme_idx: 0,
            last_try: 0,
            auth_skip: false,
            tray: false,
            quit: false,
            warned_day: 0,

            checked: Vec::new(),
            name_orig: Vec::new(),
            name_new: Vec::new(),
            vis_orig: Vec::new(),
            vis_new: Vec::new(),
            pushed: Vec::new(),
            rel: HashMap::new(),
            anchor: String::new(),

            r_col: -1,
            r_asc: true,

            hist: Vec::new(),
            h_col: HCOL_NAME,
            h_asc: true,

            tab_hot: -1,
            tab_down: false,
        }
    }
}

thread_local! {
    pub static UI: RefCell<UiState> = RefCell::new(UiState::default());
}
