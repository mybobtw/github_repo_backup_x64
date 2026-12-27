use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr::{null, null_mut};

use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, RECT, WPARAM};
use windows_sys::Win32::System::WindowsProgramming::MulDiv;
use windows_sys::Win32::UI::Controls::{
    DTM_GETSYSTEMTIME, DTM_SETFORMATW, DTM_SETSYSTEMTIME, HDITEMW, HDM_GETITEMCOUNT,
    HDM_GETITEMRECT, HDM_GETITEMW, HDM_SETITEMW, HIMAGELIST, LVHITTESTINFO, LVIF_TEXT, LVITEMW,
    LVIS_STATEIMAGEMASK, LVM_DELETEALLITEMS, LVM_GETEXTENDEDLISTVIEWSTYLE, LVM_GETHEADER,
    LVM_GETITEMCOUNT, LVM_GETITEMRECT, LVM_GETITEMSTATE, LVM_GETITEMTEXTW, LVM_GETNEXTITEM,
    LVM_GETSUBITEMRECT, LVM_GETTOPINDEX, LVM_INSERTCOLUMNW, LVM_INSERTITEMW, LVM_SETBKCOLOR,
    LVM_SETCOLUMNORDERARRAY, LVM_SETCOLUMNWIDTH, LVM_SETEXTENDEDLISTVIEWSTYLE, LVM_SETIMAGELIST,
    LVM_SETITEMSTATE, LVM_SETITEMTEXTW, LVM_SETTEXTBKCOLOR, LVM_SETTEXTCOLOR, LVM_SUBITEMHITTEST,
    LVNI_SELECTED, LVCOLUMNW, NMHDR,
    TCITEMW, TCM_GETCURSEL, TCM_GETITEMCOUNT, TCM_GETITEMRECT, TCM_GETITEMW, TCM_HITTEST,
    TCM_INSERTITEMW, TCM_SETCURSEL, TCM_SETITEMSIZE, TCHITTESTINFO,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetWindowTextLengthW, GetWindowTextW, SendMessageW, SetWindowTextW, WM_USER,
};

// ---------- RGB 與位元組輔助 ----------
pub const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}
pub const fn get_r(c: COLORREF) -> u8 {
    (c & 0xFF) as u8
}
pub const fn get_g(c: COLORREF) -> u8 {
    ((c >> 8) & 0xFF) as u8
}
pub const fn get_b(c: COLORREF) -> u8 {
    ((c >> 16) & 0xFF) as u8
}
pub const fn argb(a: u8, c: COLORREF) -> u32 {
    ((a as u32) << 24) | ((get_r(c) as u32) << 16) | ((get_g(c) as u32) << 8) | (get_b(c) as u32)
}
pub const fn loword(v: usize) -> u16 {
    (v & 0xFFFF) as u16
}
pub const fn hiword(v: usize) -> u16 {
    ((v >> 16) & 0xFFFF) as u16
}
pub const fn makelparam(lo: i32, hi: i32) -> LPARAM {
    ((lo as u16 as usize) | ((hi as u16 as usize) << 16)) as LPARAM
}
pub const fn make_int_resource(id: u16) -> *const u16 {
    id as usize as *const u16
}

// ---------- UTF-16 字串輔助 ----------
pub fn to_wide(s: &str) -> Vec<u16> {
    let mut v: Vec<u16> = OsStr::new(s).encode_wide().collect();
    v.push(0);
    v
}

pub fn from_wide_slice(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

pub unsafe fn from_wide_ptr(ptr: *const u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while *ptr.add(len) != 0 {
        len += 1;
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len))
}

pub unsafe fn get_window_text(h: HWND) -> String {
    if h.is_null() {
        return String::new();
    }
    let n = GetWindowTextLengthW(h);
    if n <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; (n + 1) as usize];
    let got = GetWindowTextW(h, buf.as_mut_ptr(), n + 1);
    if got <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..got as usize])
}

pub unsafe fn set_window_text(h: HWND, s: &str) {
    if h.is_null() {
        return;
    }
    let w = to_wide(s);
    SetWindowTextW(h, w.as_ptr());
}

pub unsafe fn dpi_scale(v: i32, dpi: u32) -> i32 {
    MulDiv(v, dpi as i32, 96)
}

// ---------- RichEdit 結構體與常數（依 Windows SDK richedit.h 採用 4-byte packed） ----------
pub const EM_AUTOURLDETECT: u32 = WM_USER + 91;
pub const AURL_ENABLEURL: usize = 1;
pub const EM_SETEVENTMASK: u32 = WM_USER + 69;
pub const ENM_LINK: isize = 0x0400_0000;
pub const EN_LINK: u32 = 0x070B;
pub const EM_GETTEXTRANGE: u32 = WM_USER + 75;
pub const EM_SETBKGNDCOLOR: u32 = WM_USER + 67;
pub const EM_SETCHARFORMAT: u32 = WM_USER + 68;
pub const SCF_DEFAULT: WPARAM = 0;
pub const SCF_ALL: WPARAM = 4;
pub const CFM_COLOR: u32 = 0x4000_0000;

#[repr(C, packed(4))]
#[derive(Copy, Clone, Default)]
pub struct CharRange {
    pub cp_min: i32,
    pub cp_max: i32,
}

#[repr(C, packed(4))]
#[derive(Copy, Clone)]
pub struct EnLink {
    pub nmhdr: NMHDR,
    pub msg: u32,
    pub w_param: WPARAM,
    pub l_param: LPARAM,
    pub chrg: CharRange,
}

#[repr(C, packed(4))]
pub struct TextRangeW {
    pub chrg: CharRange,
    pub lpstr_text: *mut u16,
}

#[repr(C, packed(4))]
pub struct CharFormat2W {
    pub cb_size: u32,
    pub dw_mask: u32,
    pub dw_effects: u32,
    pub y_height: i32,
    pub y_offset: i32,
    pub cr_text_color: COLORREF,
    pub b_char_set: u8,
    pub b_pitch_and_family: u8,
    pub sz_face_name: [u16; 32],
    pub w_weight: u16,
    pub s_spacing: i16,
    pub cr_back_color: COLORREF,
    pub lcid: u32,
    pub dw_cookie: u32,
    pub s_style: i16,
    pub w_kerning: u16,
    pub b_underline_type: u8,
    pub b_animation: u8,
    pub b_rev_author: u8,
    pub b_underline_color: u8,
}

impl Default for CharFormat2W {
    fn default() -> Self {
        let mut s: Self = unsafe { std::mem::zeroed() };
        s.cb_size = std::mem::size_of::<Self>() as u32;
        s
    }
}

// ---------- ListView / Header / Tab / DateTimePicker 封裝 ----------
pub unsafe fn lv_get_item_count(h: HWND) -> i32 {
    SendMessageW(h, LVM_GETITEMCOUNT, 0, 0) as i32
}

pub unsafe fn lv_delete_all_items(h: HWND) {
    SendMessageW(h, LVM_DELETEALLITEMS, 0, 0);
}

pub unsafe fn lv_insert_column(h: HWND, col: i32, title: &str, width: i32, fmt: Option<i32>) {
    let mut w = to_wide(title);
    let mut lvc: LVCOLUMNW = std::mem::zeroed();
    lvc.mask = windows_sys::Win32::UI::Controls::LVCF_WIDTH
        | windows_sys::Win32::UI::Controls::LVCF_TEXT
        | if fmt.is_some() {
            windows_sys::Win32::UI::Controls::LVCF_FMT
        } else {
            0
        };
    lvc.fmt = fmt.unwrap_or(0);
    lvc.cx = width;
    lvc.pszText = w.as_mut_ptr();
    SendMessageW(h, LVM_INSERTCOLUMNW, col as WPARAM, &lvc as *const _ as LPARAM);
}

pub unsafe fn lv_set_column_width(h: HWND, col: i32, width: i32) {
    SendMessageW(h, LVM_SETCOLUMNWIDTH, col as WPARAM, width as LPARAM);
}

pub unsafe fn lv_set_column_order_array(h: HWND, order: &[i32]) {
    SendMessageW(
        h,
        LVM_SETCOLUMNORDERARRAY,
        order.len() as WPARAM,
        order.as_ptr() as LPARAM,
    );
}

pub unsafe fn lv_set_ext_style(h: HWND, style: u32) {
    SendMessageW(h, LVM_SETEXTENDEDLISTVIEWSTYLE, 0, style as LPARAM);
}

pub unsafe fn lv_get_ext_style(h: HWND) -> u32 {
    SendMessageW(h, LVM_GETEXTENDEDLISTVIEWSTYLE, 0, 0) as u32
}

pub unsafe fn lv_insert_item(h: HWND, row: i32, text: &str) {
    let mut w = to_wide(text);
    let mut it: LVITEMW = std::mem::zeroed();
    it.mask = LVIF_TEXT;
    it.iItem = row;
    it.pszText = w.as_mut_ptr();
    SendMessageW(h, LVM_INSERTITEMW, 0, &it as *const _ as LPARAM);
}

pub unsafe fn lv_set_item_text(h: HWND, row: i32, col: i32, text: &str) {
    let mut w = to_wide(text);
    let mut it: LVITEMW = std::mem::zeroed();
    it.iSubItem = col;
    it.pszText = w.as_mut_ptr();
    SendMessageW(h, LVM_SETITEMTEXTW, row as WPARAM, &it as *const _ as LPARAM);
}

pub unsafe fn lv_get_item_text(h: HWND, row: i32, col: i32) -> String {
    let mut buf = vec![0u16; 512];
    let mut it: LVITEMW = std::mem::zeroed();
    it.iSubItem = col;
    it.pszText = buf.as_mut_ptr();
    it.cchTextMax = buf.len() as i32;
    let n = SendMessageW(h, LVM_GETITEMTEXTW, row as WPARAM, &it as *const _ as LPARAM);
    if n <= 0 {
        return String::new();
    }
    from_wide_slice(&buf[..n as usize])
}

pub unsafe fn lv_get_check_state(h: HWND, row: i32) -> bool {
    let st = SendMessageW(h, LVM_GETITEMSTATE, row as WPARAM, LVIS_STATEIMAGEMASK as LPARAM) as u32;
    (st >> 12) > 1
}

pub unsafe fn lv_set_check_state(h: HWND, row: i32, checked: bool) {
    let mut it: LVITEMW = std::mem::zeroed();
    it.stateMask = LVIS_STATEIMAGEMASK;
    it.state = if checked { 2u32 << 12 } else { 1u32 << 12 };
    SendMessageW(h, LVM_SETITEMSTATE, row as WPARAM, &it as *const _ as LPARAM);
}

pub unsafe fn lv_get_selected_rows(h: HWND) -> Vec<i32> {
    let mut rows = Vec::new();
    let mut idx = -1isize;
    loop {
        let next = SendMessageW(h, LVM_GETNEXTITEM, idx as WPARAM, LVNI_SELECTED as LPARAM);
        if next < 0 {
            break;
        }
        rows.push(next as i32);
        idx = next;
    }
    rows
}

pub unsafe fn lv_get_header(h: HWND) -> HWND {
    SendMessageW(h, LVM_GETHEADER, 0, 0) as HWND
}

pub unsafe fn lv_subitem_hittest(h: HWND, hti: &mut LVHITTESTINFO) -> i32 {
    SendMessageW(h, LVM_SUBITEMHITTEST, 0, hti as *mut _ as LPARAM) as i32
}

pub unsafe fn lv_get_subitem_rect(h: HWND, row: i32, col: i32, code: i32, rc: &mut RECT) -> bool {
    rc.top = col;
    rc.left = code;
    SendMessageW(h, LVM_GETSUBITEMRECT, row as WPARAM, rc as *mut _ as LPARAM) != 0
}

pub unsafe fn lv_get_item_rect(h: HWND, row: i32, code: i32, rc: &mut RECT) -> bool {
    rc.left = code;
    SendMessageW(h, LVM_GETITEMRECT, row as WPARAM, rc as *mut _ as LPARAM) != 0
}

pub unsafe fn lv_get_top_index(h: HWND) -> i32 {
    SendMessageW(h, LVM_GETTOPINDEX, 0, 0) as i32
}

pub unsafe fn lv_set_colors(h: HWND, bg: COLORREF, text_bg: COLORREF, fg: COLORREF) {
    SendMessageW(h, LVM_SETBKCOLOR, 0, bg as LPARAM);
    SendMessageW(h, LVM_SETTEXTBKCOLOR, 0, text_bg as LPARAM);
    SendMessageW(h, LVM_SETTEXTCOLOR, 0, fg as LPARAM);
}

pub unsafe fn lv_set_image_list(h: HWND, il: HIMAGELIST, kind: u32) -> HIMAGELIST {
    SendMessageW(h, LVM_SETIMAGELIST, kind as WPARAM, il as LPARAM) as HIMAGELIST
}

pub unsafe fn hdr_get_item_count(hd: HWND) -> i32 {
    SendMessageW(hd, HDM_GETITEMCOUNT, 0, 0) as i32
}

pub unsafe fn hdr_get_item(hd: HWND, idx: i32, hi: &mut HDITEMW) -> bool {
    SendMessageW(hd, HDM_GETITEMW, idx as WPARAM, hi as *mut _ as LPARAM) != 0
}

pub unsafe fn hdr_set_item(hd: HWND, idx: i32, hi: &HDITEMW) -> bool {
    SendMessageW(hd, HDM_SETITEMW, idx as WPARAM, hi as *const _ as LPARAM) != 0
}

pub unsafe fn hdr_get_item_rect(hd: HWND, idx: i32, rc: &mut RECT) -> bool {
    SendMessageW(hd, HDM_GETITEMRECT, idx as WPARAM, rc as *mut _ as LPARAM) != 0
}

pub unsafe fn tab_insert_item(h: HWND, idx: i32, title: &str) {
    let mut w = to_wide(title);
    let mut ti: TCITEMW = std::mem::zeroed();
    ti.mask = windows_sys::Win32::UI::Controls::TCIF_TEXT;
    ti.pszText = w.as_mut_ptr();
    SendMessageW(h, TCM_INSERTITEMW, idx as WPARAM, &ti as *const _ as LPARAM);
}

pub unsafe fn tab_get_cur_sel(h: HWND) -> i32 {
    SendMessageW(h, TCM_GETCURSEL, 0, 0) as i32
}

pub unsafe fn tab_set_cur_sel(h: HWND, idx: i32) {
    SendMessageW(h, TCM_SETCURSEL, idx as WPARAM, 0);
}

pub unsafe fn tab_get_item_count(h: HWND) -> i32 {
    SendMessageW(h, TCM_GETITEMCOUNT, 0, 0) as i32
}

pub unsafe fn tab_get_item_rect(h: HWND, idx: i32, rc: &mut RECT) -> bool {
    SendMessageW(h, TCM_GETITEMRECT, idx as WPARAM, rc as *mut _ as LPARAM) != 0
}

pub unsafe fn tab_get_item_text(h: HWND, idx: i32) -> String {
    let mut buf = [0u16; 64];
    let mut ti: TCITEMW = std::mem::zeroed();
    ti.mask = windows_sys::Win32::UI::Controls::TCIF_TEXT;
    ti.pszText = buf.as_mut_ptr();
    ti.cchTextMax = buf.len() as i32;
    if SendMessageW(h, TCM_GETITEMW, idx as WPARAM, &mut ti as *mut _ as LPARAM) == 0 {
        return String::new();
    }
    from_wide_slice(&buf)
}

pub unsafe fn tab_hit_test(h: HWND, ht: &mut TCHITTESTINFO) -> i32 {
    SendMessageW(h, TCM_HITTEST, 0, ht as *mut _ as LPARAM) as i32
}

pub unsafe fn tab_set_item_size(h: HWND, cx: i32, cy: i32) {
    SendMessageW(h, TCM_SETITEMSIZE, 0, makelparam(cx, cy));
}

pub unsafe fn dtp_set_format(h: HWND, fmt: &str) {
    let w = to_wide(fmt);
    SendMessageW(h, DTM_SETFORMATW, 0, w.as_ptr() as LPARAM);
}

pub unsafe fn dtp_get_systemtime(h: HWND, st: &mut windows_sys::Win32::Foundation::SYSTEMTIME) -> bool {
    SendMessageW(h, DTM_GETSYSTEMTIME, 0, st as *mut _ as LPARAM) == 0
}

pub unsafe fn dtp_set_systemtime(h: HWND, st: &windows_sys::Win32::Foundation::SYSTEMTIME) {
    SendMessageW(h, DTM_SETSYSTEMTIME, 0, st as *const _ as LPARAM);
}

pub unsafe fn msg_box(owner: HWND, text: &str, title: &str, flags: u32) -> i32 {
    let wt = to_wide(text);
    let wc = to_wide(title);
    windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(owner, wt.as_ptr(), wc.as_ptr(), flags)
}

pub unsafe fn shell_open(target: &str) {
    let op = to_wide("open");
    let wt = to_wide(target);
    windows_sys::Win32::UI::Shell::ShellExecuteW(
        null_mut(),
        op.as_ptr(),
        wt.as_ptr(),
        null(),
        null(),
        windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
    );
}

pub fn eq_ignore_case(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

pub fn cmp_ignore_case(a: &str, b: &str) -> std::cmp::Ordering {
    a.to_ascii_lowercase().cmp(&b.to_ascii_lowercase())
}

pub fn bool_to_win(b: bool) -> BOOL {
    if b { 1 } else { 0 }
}
