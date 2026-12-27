#![cfg_attr(not(test), windows_subsystem = "windows")]
#![allow(clippy::too_many_arguments, clippy::missing_safety_doc)]

mod runner;
mod settings;
mod state;
mod theme;
mod winapi_ext;

use std::cell::RefCell;
use std::fs;
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::atomic::Ordering;
use std::thread;

thread_local! {
    static DRAW_ACCTS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, FILETIME, HWND, LPARAM, LRESULT, POINT, RECT,
    SIZE, SYSTEMTIME, WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, FrameRect, GetDC, GetStockObject,
    GetTextExtentPoint32W, GetTextMetricsW, GetWindowDC, InvalidateRect, OffsetRect, RedrawWindow,
    ReleaseDC, SelectObject, SetBkColor, SetDCBrushColor, SetTextColor, UpdateWindow, DC_BRUSH,
    HDC, HFONT, PAINTSTRUCT, RDW_ALLCHILDREN, RDW_ERASE, RDW_FRAME, RDW_INVALIDATE, RDW_UPDATENOW,
    TEXTMETRICW,
};
use windows_sys::Win32::Graphics::GdiPlus::{GdiplusShutdown, GdiplusStartup, GdiplusStartupInput};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, LoadLibraryW};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::SystemServices::{
    SS_ICON, SS_OWNERDRAW, SS_REALSIZEIMAGE, SS_RIGHT,
};
use windows_sys::Win32::System::Threading::{CreateMutexW, Sleep};
use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToFileTime};
use windows_sys::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows_sys::Win32::UI::Controls::{
    InitCommonControlsEx, CDDS_ITEMPREPAINT, CDDS_POSTPAINT, CDDS_PREPAINT, CDDS_SUBITEM,
    CDRF_DODEFAULT, CDRF_NEWFONT, CDRF_NOTIFYITEMDRAW, CDRF_NOTIFYPOSTPAINT,
    CDRF_NOTIFYSUBITEMDRAW, DRAWITEMSTRUCT, DTN_DATETIMECHANGE, DTS_TIMEFORMAT, DTS_UPDOWN,
    EM_REPLACESEL, EM_SCROLLCARET, EM_SETLIMITTEXT, EM_SETREADONLY, EM_SETSEL, HDI_FORMAT,
    HDITEMW, HDF_SORTDOWN, HDF_SORTUP, ICC_DATE_CLASSES, ICC_LINK_CLASS, ICC_WIN95_CLASSES,
    INITCOMMONCONTROLSEX, LVCFMT_CENTER, LVHITTESTINFO, LVHT_ONITEMSTATEICON, LVIR_BOUNDS,
    LVKF_CONTROL, LVKF_SHIFT, LVN_COLUMNCLICK, LVN_KEYDOWN, LVS_EX_CHECKBOXES,
    LVS_EX_DOUBLEBUFFER, LVS_EX_FULLROWSELECT, LVS_REPORT, LVS_SHAREIMAGELISTS, LVS_SINGLESEL,
    MEASUREITEMSTRUCT, NMCUSTOMDRAW, NMHDR, NMITEMACTIVATE, NMLINK, NMLISTVIEW, NMLVCUSTOMDRAW,
    NMLVKEYDOWN, NM_CLICK, NM_CUSTOMDRAW, NM_DBLCLK, NM_RCLICK, NM_RETURN, ODT_MENU, TCN_SELCHANGE,
    TCS_BUTTONS, TCS_FIXEDWIDTH, TCS_FOCUSNEVER, WC_LISTVIEWW, WC_TABCONTROLW,
};
use windows_sys::Win32::UI::HiDpi::{
    GetDpiForSystem, GetDpiForWindow, GetSystemMetricsForDpi, SetProcessDpiAwarenessContext,
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, SetFocus, VK_DELETE, VK_ESCAPE, VK_RETURN,
};
use windows_sys::Win32::UI::Shell::{
    DefSubclassProc, SHBrowseForFolderW, SHFileOperationW, SHGetPathFromIDListW, SetWindowSubclass,
    Shell_NotifyIconW, BIF_NEWDIALOGSTYLE, BIF_RETURNONLYFSDIRS, BROWSEINFOW, FOF_ALLOWUNDO,
    FOF_NOCONFIRMATION, FOF_SILENT, FO_DELETE, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP,
    NIIF_INFO, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIN_BALLOONUSERCLICK, NOTIFYICONDATAW,
    SHFILEOPSTRUCTW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu, DestroyWindow,
    DispatchMessageW, EnumChildWindows, FindWindowW, GetClassNameW, GetClientRect, GetCursorPos,
    GetDlgCtrlID, GetDlgItem, GetMessageW, GetWindow, GetWindowLongW, GetWindowRect,
    GetWindowTextLengthW, IsIconic, IsWindowVisible, KillTimer, LoadCursorW, LoadIconW, LoadImageW,
    MoveWindow, PostMessageW, PostQuitMessage, RegisterClassW, SendMessageW, SetForegroundWindow,
    SetTimer, SetWindowPos, ShowWindow, TrackPopupMenu, TranslateMessage, BS_AUTOCHECKBOX,
    BS_OWNERDRAW, BS_TYPEMASK, CBN_SELCHANGE, CBS_DROPDOWNLIST, CBS_HASSTRINGS,
    CBS_OWNERDRAWFIXED, CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL, CW_USEDEFAULT, DLGC_WANTALLKEYS,
    EN_KILLFOCUS, EN_SETFOCUS, ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE, ES_NUMBER,
    ES_READONLY, GWL_STYLE, GW_CHILD, IDC_ARROW, IDYES, IMAGE_ICON, MB_DEFBUTTON2, MB_ICONERROR,
    MB_ICONINFORMATION, MB_ICONQUESTION, MB_ICONSTOP, MB_ICONWARNING, MB_TOPMOST, MB_YESNO,
    MINMAXINFO, MSG, SM_CXVSCROLL, SWP_NOACTIVATE, SWP_NOZORDER, SW_HIDE, SW_RESTORE, SW_SHOW,
    TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_CLOSE, WM_COMMAND, WM_CREATE, WM_CTLCOLORBTN,
    WM_CTLCOLOREDIT, WM_CTLCOLORLISTBOX, WM_CTLCOLORSTATIC, WM_DESTROY, WM_DPICHANGED,
    WM_DRAWITEM, WM_ERASEBKGND, WM_GETDLGCODE, WM_GETMINMAXINFO, WM_KEYDOWN, WM_KILLFOCUS,
    WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_MEASUREITEM, WM_NCPAINT, WM_NOTIFY, WM_PAINT, WM_RBUTTONUP,
    WM_SETFONT, WM_SETREDRAW, WM_SIZE, WM_TIMER, WNDCLASSW, WS_BORDER, WS_CHILD, WS_CLIPCHILDREN,
    WS_CLIPSIBLINGS, WS_OVERLAPPEDWINDOW, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

use crate::runner::*;
use crate::settings::*;
use crate::state::*;
use crate::theme::*;
use crate::winapi_ext::*;

// ---------- 專案清單輔助、就地編輯與排序 ----------
fn vis_cell(v: &str) -> String {
    match v {
        "公開" => "☑ 公開".to_string(),
        "私人" => "☐ 私人".to_string(),
        _ => v.to_string(),
    }
}

fn pushed_cell(p: &str) -> &str {
    if p.is_empty() { "—" } else { p }
}

fn clone_url(full: &str) -> String {
    format!("https://github.com/{}.git", full)
}

unsafe fn edit_done(ok: bool) {
    let (e, idx, h_main, h_list) = UI.with(|u| {
        let mut u = u.borrow_mut();
        let e = u.h_ed;
        u.h_ed = null_mut();
        (e, u.ed_item, u.h_main, u.h_list)
    });
    if e.is_null() {
        return;
    }
    let raw = get_window_text(e);
    DestroyWindow(e);
    if !ok || idx < 0 {
        return;
    }
    let nm = raw.trim();
    if nm.is_empty() {
        return;
    }
    if !nm.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')) {
        msg_box(h_main, "專案名稱只能使用英文字母、數字、- _ .", "提示", MB_ICONWARNING);
        return;
    }
    let updated = UI.with(|u| {
        let mut u = u.borrow_mut();
        let i = idx as usize;
        if i >= u.name_new.len() || i >= u.name_orig.len() {
            return None;
        }
        let prefix = match u.name_orig[i].find('/') {
            Some(p) => &u.name_orig[i][..=p],
            None => "",
        };
        let full = format!("{}{}", prefix, nm);
        u.name_new[i] = full.clone();
        Some(full)
    });
    if let Some(full) = updated {
        lv_set_item_text(h_list, idx, COL_NAME, &full);
    }
}

unsafe extern "system" fn ed_proc(
    h: HWND,
    m: u32,
    w: WPARAM,
    l: LPARAM,
    _id: usize,
    _ref: usize,
) -> LRESULT {
    if m == WM_GETDLGCODE {
        return DLGC_WANTALLKEYS as LRESULT;
    }
    if m == WM_NCPAINT {
        let dc = GetWindowDC(h);
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(h, &mut r);
        OffsetRect(&mut r, -r.left, -r.top);
        let b = CreateSolidBrush(cur_theme().accent);
        FrameRect(dc, &r, b);
        DeleteObject(b as _);
        ReleaseDC(h, dc);
        return 0;
    }
    if m == WM_KEYDOWN && w == VK_RETURN as usize {
        edit_done(true);
        return 0;
    }
    if m == WM_KEYDOWN && w == VK_ESCAPE as usize {
        edit_done(false);
        return 0;
    }
    if m == WM_KILLFOCUS {
        edit_done(true);
        return 0;
    }
    DefSubclassProc(h, m, w, l)
}

unsafe fn begin_edit(i: i32) {
    if UI.with(|u| !u.borrow().h_ed.is_null()) {
        edit_done(true);
    }
    let (h_list, h_font, cur) = UI.with(|u| {
        let u = u.borrow();
        let full = u.name_new.get(i as usize).cloned().unwrap_or_default();
        let short = full.split('/').nth(1).unwrap_or(&full).to_string();
        (u.h_list, u.h_font, short)
    });
    let mut rc: RECT = std::mem::zeroed();
    lv_get_subitem_rect(h_list, i, COL_NAME, LVIR_BOUNDS as i32, &mut rc);
    let cls = to_wide("EDIT");
    let txt = to_wide(&cur);
    let ed = CreateWindowExW(
        0,
        cls.as_ptr(),
        txt.as_ptr(),
        WS_CHILD | WS_VISIBLE | WS_BORDER | ES_AUTOHSCROLL as u32,
        rc.left,
        rc.top,
        rc.right - rc.left,
        rc.bottom - rc.top,
        h_list,
        null_mut(),
        null_mut(),
        null(),
    );
    UI.with(|u| {
        let mut u = u.borrow_mut();
        u.ed_item = i;
        u.h_ed = ed;
    });
    SendMessageW(ed, WM_SETFONT, h_font as WPARAM, 1);
    SetWindowSubclass(ed, Some(ed_proc), 1, 0);
    SetFocus(ed);
    SendMessageW(ed, EM_SETSEL, 0, -1);
}

unsafe fn sort_repos() {
    if UI.with(|u| !u.borrow().h_ed.is_null()) {
        edit_done(true);
    }
    let (h_list, r_col, r_asc, n) = UI.with(|u| {
        let u = u.borrow();
        (u.h_list, u.r_col, u.r_asc, u.name_new.len())
    });
    if r_col < COL_NAME || n < 2 || lv_get_item_count(h_list) as usize != n {
        return;
    }
    let mut ck = Vec::with_capacity(n);
    for i in 0..n {
        ck.push(lv_get_check_state(h_list, i as i32));
    }
    let reordered_ck = UI.with(|u| {
        let mut u = u.borrow_mut();
        let mut ix: Vec<usize> = (0..n).collect();
        let rank_vis = |v: &str| match v {
            "公開" => 0,
            "私人" => 1,
            _ => 2,
        };
        let rank_rel = |r: &str| {
            if r.starts_with("有：") { 0 }
            else if r == "無執行檔" { 1 }
            else if r == "無 Release" { 2 }
            else { 3 }
        };
        ix.sort_by(|&a, &b| {
            let ord = match r_col {
                COL_REL => {
                    let ra = u.rel.get(&u.name_orig[a]).map(|s| s.as_str()).unwrap_or("");
                    let rb = u.rel.get(&u.name_orig[b]).map(|s| s.as_str()).unwrap_or("");
                    let d = rank_rel(ra).cmp(&rank_rel(rb));
                    if d != std::cmp::Ordering::Equal {
                        if r_asc { d } else { d.reverse() }
                    } else {
                        cmp_ignore_case(&u.name_new[a], &u.name_new[b])
                    }
                }
                COL_PUSHED => {
                    let x = &u.pushed[a];
                    let y = &u.pushed[b];
                    if x.is_empty() != y.is_empty() {
                        if y.is_empty() { std::cmp::Ordering::Less } else { std::cmp::Ordering::Greater }
                    } else {
                        let d = x.cmp(y);
                        if d != std::cmp::Ordering::Equal {
                            if r_asc { d } else { d.reverse() }
                        } else {
                            cmp_ignore_case(&u.name_new[a], &u.name_new[b])
                        }
                    }
                }
                COL_VIS => {
                    let d = rank_vis(&u.vis_new[a]).cmp(&rank_vis(&u.vis_new[b]));
                    if d != std::cmp::Ordering::Equal {
                        if r_asc { d } else { d.reverse() }
                    } else {
                        cmp_ignore_case(&u.name_new[a], &u.name_new[b])
                    }
                }
                _ => {
                    let d = cmp_ignore_case(&u.name_new[a], &u.name_new[b]);
                    if r_asc { d } else { d.reverse() }
                }
            };
            ord
        });
        let no = u.name_orig.clone();
        let nn = u.name_new.clone();
        let vo = u.vis_orig.clone();
        let vn = u.vis_new.clone();
        let pu = u.pushed.clone();
        let mut new_ck = Vec::with_capacity(n);
        for (dst, &src) in ix.iter().enumerate() {
            u.name_orig[dst] = no[src].clone();
            u.name_new[dst] = nn[src].clone();
            u.vis_orig[dst] = vo[src].clone();
            u.vis_new[dst] = vn[src].clone();
            u.pushed[dst] = pu[src].clone();
            new_ck.push(ck[src]);
        }
        new_ck
    });

    SendMessageW(h_list, WM_SETREDRAW, 0, 0);
    let snapshot: Vec<(String, String, String, String, String)> = UI.with(|u| {
        let u = u.borrow();
        (0..n)
            .map(|i| {
                let rel_txt = u.rel.get(&u.name_orig[i]).cloned().unwrap_or_default();
                (
                    u.name_new[i].clone(),
                    vis_cell(&u.vis_new[i]),
                    rel_txt,
                    pushed_cell(&u.pushed[i]).to_string(),
                    clone_url(&u.name_orig[i]),
                )
            })
            .collect()
    });
    for (i, (nm, vc, rel_txt, push_txt, url)) in snapshot.iter().enumerate() {
        lv_set_item_text(h_list, i as i32, COL_NO, &(i + 1).to_string());
        lv_set_item_text(h_list, i as i32, COL_NAME, nm);
        lv_set_item_text(h_list, i as i32, COL_WEB, "開啟網頁");
        lv_set_item_text(h_list, i as i32, COL_VIS, vc);
        lv_set_item_text(h_list, i as i32, COL_REL, rel_txt);
        lv_set_item_text(h_list, i as i32, COL_PUSHED, push_txt);
        lv_set_item_text(h_list, i as i32, COL_URL, url);
        lv_set_check_state(h_list, i as i32, reordered_ck[i]);
    }
    let hd = lv_get_header(h_list);
    for c in 0..COL_COUNT {
        let mut hi: HDITEMW = std::mem::zeroed();
        hi.mask = HDI_FORMAT;
        hdr_get_item(hd, c, &mut hi);
        hi.fmt &= !(HDF_SORTUP | HDF_SORTDOWN);
        if c == r_col {
            hi.fmt |= if r_asc { HDF_SORTUP } else { HDF_SORTDOWN };
        }
        hdr_set_item(hd, c, &hi);
    }
    SendMessageW(h_list, WM_SETREDRAW, 1, 0);
    InvalidateRect(h_list, null(), 1);
}

// ---------- 備份記錄頁 ----------
unsafe fn hist_checked(h_hist: HWND) -> Vec<String> {
    let mut v = Vec::new();
    for i in 0..lv_get_item_count(h_hist) {
        if lv_get_check_state(h_hist, i) {
            v.push(lv_get_item_text(h_hist, i, HCOL_FILE));
        }
    }
    v
}

unsafe fn fill_history() {
    let (h_hist, h_col, h_asc) = UI.with(|u| {
        let u = u.borrow();
        (u.h_hist, u.h_col, u.h_asc)
    });
    let keep = hist_checked(h_hist);
    UI.with(|u| {
        let mut u = u.borrow_mut();
        u.hist.sort_by(|a, b| {
            let d = match h_col {
                HCOL_NAME => cmp_ignore_case(&a.name, &b.name),
                HCOL_SIZE => a.mb.partial_cmp(&b.mb).unwrap_or(std::cmp::Ordering::Equal),
                HCOL_FILE => cmp_ignore_case(&a.file, &b.file),
                _ => a.key.cmp(&b.key),
            };
            if d != std::cmp::Ordering::Equal {
                return if h_asc { d } else { d.reverse() };
            }
            let d2 = cmp_ignore_case(&a.name, &b.name);
            if d2 != std::cmp::Ordering::Equal { d2 } else { a.key.cmp(&b.key) }
        });
    });

    SendMessageW(h_hist, WM_SETREDRAW, 0, 0);
    lv_delete_all_items(h_hist);
    let hist_snap = UI.with(|u| u.borrow().hist.clone());
    for (i, r) in hist_snap.iter().enumerate() {
        lv_insert_item(h_hist, i as i32, &r.when);
        lv_set_item_text(h_hist, i as i32, HCOL_NAME, &r.name);
        lv_set_item_text(h_hist, i as i32, HCOL_SIZE, &r.size);
        lv_set_item_text(h_hist, i as i32, HCOL_FILE, &r.file);
        if keep.iter().any(|k| k == &r.file) {
            lv_set_check_state(h_hist, i as i32, true);
        }
    }
    let hd = lv_get_header(h_hist);
    for c in 0..HCOL_COUNT {
        let mut hi: HDITEMW = std::mem::zeroed();
        hi.mask = HDI_FORMAT;
        hdr_get_item(hd, c, &mut hi);
        hi.fmt &= !(HDF_SORTUP | HDF_SORTDOWN);
        if c == h_col {
            hi.fmt |= if h_asc { HDF_SORTUP } else { HDF_SORTDOWN };
        }
        hdr_set_item(hd, c, &hi);
    }
    SendMessageW(h_hist, WM_SETREDRAW, 1, 0);
}

unsafe fn delete_history() {
    let (h_main, h_hist, h_out) = UI.with(|u| {
        let u = u.borrow();
        (u.h_main, u.h_hist, u.h_out)
    });
    let dir = get_window_text(h_out);
    if G_RUN.load(Ordering::Relaxed) {
        msg_box(h_main, "備份進行中，請稍後再刪除。", "提示", MB_ICONINFORMATION);
        return;
    }
    let mut files = Vec::new();
    let mut paths_w = Vec::<u16>::new();
    for i in 0..lv_get_item_count(h_hist) {
        if !lv_get_check_state(h_hist, i) {
            continue;
        }
        let f = lv_get_item_text(h_hist, i, HCOL_FILE);
        let full = Path::new(&dir).join(&f);
        paths_w.extend_from_slice(&to_wide(&full.to_string_lossy()));
        files.push(f);
    }
    if files.is_empty() {
        msg_box(h_main, "請先勾選要刪除的備份檔。", "提示", MB_ICONINFORMATION);
        return;
    }
    let mut msg = format!("要刪除以下 {} 個備份檔嗎？（會移到資源回收筒）\n", files.len());
    for f in files.iter().take(10) {
        msg.push_str(&format!("\n    {}", f));
    }
    if files.len() > 10 {
        msg.push_str("\n    …");
    }
    if msg_box(h_main, &msg, "刪除備份", MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2) != IDYES {
        return;
    }
    paths_w.push(0); // double NUL terminator
    let mut op: SHFILEOPSTRUCTW = std::mem::zeroed();
    op.hwnd = h_main;
    op.wFunc = FO_DELETE;
    op.pFrom = paths_w.as_ptr();
    op.fFlags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT) as u16;
    let rc = SHFileOperationW(&mut op);
    if rc != 0 || op.fAnyOperationsAborted != 0 {
        log_msg("✘ 刪除備份未完成");
    } else {
        log_msg(format!("✔ 已刪除 {} 個備份檔（資源回收筒）", files.len()));
    }
}

// 複製備份記錄至指定路徑：優先採用已勾選列，若無勾選則採用目前點選（反白）列；指定 explicit_row 時優先使用該列（若不在勾選集合內）
unsafe fn copy_history(explicit_row: Option<i32>) {
    let (h_main, h_hist, h_out) = UI.with(|u| {
        let u = u.borrow();
        (u.h_main, u.h_hist, u.h_out)
    });
    let src_dir = get_window_text(h_out);
    if G_RUN.load(Ordering::Relaxed) {
        msg_box(h_main, "作業進行中，請稍候再複製。", "提示", MB_ICONINFORMATION);
        return;
    }
    let mut files = hist_checked(h_hist);
    if let Some(row) = explicit_row {
        if row >= 0 {
            let f = lv_get_item_text(h_hist, row, HCOL_FILE);
            if !f.is_empty() && !files.iter().any(|x| x == &f) {
                files = vec![f];
            }
        }
    }
    if files.is_empty() {
        for row in lv_get_selected_rows(h_hist) {
            let f = lv_get_item_text(h_hist, row, HCOL_FILE);
            if !f.is_empty() {
                files.push(f);
            }
        }
    }
    if files.is_empty() {
        msg_box(h_main, "請先點選或勾選要複製的備份檔。", "提示", MB_ICONINFORMATION);
        return;
    }

    let mut p = [0u16; 260];
    let title = to_wide("選擇複製目標資料夾");
    let mut bi: BROWSEINFOW = std::mem::zeroed();
    bi.hwndOwner = h_main;
    bi.pszDisplayName = p.as_mut_ptr();
    bi.lpszTitle = title.as_ptr();
    bi.ulFlags = BIF_NEWDIALOGSTYLE | BIF_RETURNONLYFSDIRS;
    let pidl = SHBrowseForFolderW(&mut bi);
    if pidl.is_null() {
        return;
    }
    let got = SHGetPathFromIDListW(pidl, p.as_mut_ptr()) != 0;
    CoTaskMemFree(pidl as _);
    if !got {
        return;
    }
    let dst_dir = from_wide_slice(&p);
    if dst_dir.is_empty() {
        return;
    }
    let norm = |s: &str| s.trim_end_matches(['\\', '/']).to_ascii_lowercase();
    if norm(&dst_dir) == norm(&src_dir) {
        msg_box(h_main, "目標資料夾與備份資料夾相同，無需複製。", "提示", MB_ICONINFORMATION);
        return;
    }

    let existing: Vec<&String> = files
        .iter()
        .filter(|f| Path::new(&dst_dir).join(f).exists())
        .collect();
    if !existing.is_empty() {
        let mut warn = format!(
            "目標資料夾已有 {} 個同名檔案，要覆蓋嗎？\n",
            existing.len()
        );
        for f in existing.iter().take(10) {
            warn.push_str(&format!("\n    {}", f));
        }
        if existing.len() > 10 {
            warn.push_str("\n    …");
        }
        if msg_box(h_main, &warn, "覆蓋確認", MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2) != IDYES {
            return;
        }
    }

    G_STOP.store(false, Ordering::Relaxed);
    set_busy(true);
    log_msg(format!("開始複製 {} 個備份檔 → {}", files.len(), dst_dir));
    thread::spawn(move || copy_backups(src_dir, dst_dir, files));
}

unsafe fn refresh_history() {
    let h_out = UI.with(|u| u.borrow().h_out);
    let dir = get_window_text(h_out);
    let mut rows = Vec::new();
    if let Ok(entries) = fs::read_dir(&dir) {
        for e in entries.flatten() {
            let Ok(meta) = e.metadata() else { continue };
            if !meta.is_file() { continue; }
            let Some(f) = e.file_name().to_str().map(|s| s.to_string()) else { continue };
            let b = f.as_bytes();
            if f.len() < 13 || !f.ends_with(".7z") || b[8] != b'_' || !b[0..8].iter().all(|c| c.is_ascii_digit()) {
                continue;
            }
            let d = format!("{}-{}-{}", &f[0..4], &f[4..6], &f[6..8]);
            let (tm, key, mut name) = if f.len() > 16
                && b[15] == b'_'
                && b[9..15].iter().all(|c| c.is_ascii_digit())
            {
                (
                    format!("{}:{}:{}", &f[9..11], &f[11..13], &f[13..15]),
                    format!("{}{}", &f[0..8], &f[9..15]),
                    f[16..f.len() - 3].to_string(),
                )
            } else {
                ("00:00:00".to_string(), format!("{}000000", &f[0..8]), f[9..f.len() - 3].to_string())
            };
            if let Some(at) = name.find('@') {
                name.replace_range(at..at + 1, "/");
            }
            let mb = meta.len() as f64 / 1_048_576.0;
            let sz = if mb >= 1024.0 { format!("{:.2} GB", mb / 1024.0) } else { format!("{:.1} MB", mb) };
            rows.push(HistRow { key, when: format!("{} {}", d, tm), name, size: sz, file: f, mb, grp: 0 });
        }
    }
    let mut names: Vec<String> = rows.iter().map(|r| r.name.clone()).collect();
    names.sort_by(|a, b| cmp_ignore_case(a, b));
    names.dedup_by(|a, b| eq_ignore_case(a, b));
    for r in &mut rows {
        if let Some(i) = names.iter().position(|n| eq_ignore_case(n, &r.name)) {
            r.grp = i;
        }
    }
    UI.with(|u| u.borrow_mut().hist = rows);
    fill_history();
}

// ---------- 版面與頁面切換 ----------
unsafe fn mk(cls: &str, txt: &str, st: u32, id: i32, ex: u32) -> HWND {
    let h_main = main_hwnd();
    let wc = to_wide(cls);
    let wt = to_wide(txt);
    CreateWindowExW(ex, wc.as_ptr(), wt.as_ptr(), WS_CHILD | st, 0, 0, 0, 0, h_main, id as isize as _, null_mut(), null())
}

unsafe fn mk_wc(cls: *const u16, txt: &str, st: u32, id: i32, ex: u32) -> HWND {
    let h_main = main_hwnd();
    let wt = to_wide(txt);
    CreateWindowExW(ex, cls, wt.as_ptr(), WS_CHILD | st, 0, 0, 0, 0, h_main, id as isize as _, null_mut(), null())
}

unsafe fn show_page(p: usize) {
    let (h_main, h_tab, h_log, pages) = UI.with(|u| {
        let u = u.borrow();
        (u.h_main, u.h_tab, u.h_log, u.pages.clone())
    });
    for (i, ctrls) in pages.iter().enumerate() {
        let sw = if i == p { SW_SHOW } else { SW_HIDE };
        for &h in ctrls {
            ShowWindow(h, sw);
        }
    }
    InvalidateRect(h_main, null(), 0);
    if p == PG_ENV {
        start_env_scan();
    }
    if p == PG_HIST {
        refresh_history();
    }
    if p == PG_LOG {
        layout();
        UpdateWindow(h_tab);
        SendMessageW(h_log, EM_SCROLLCARET, 0, 0);
        RedrawWindow(h_log, null(), null_mut(), RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_UPDATENOW);
        post_safe(WM_LOG_REDRAW, 0, 0);
    }
}

unsafe fn mv(h: HWND, x: i32, y: i32, w: i32, ht: i32) {
    MoveWindow(h, x, y, w, ht, 1);
}
unsafe fn mv_id(h_main: HWND, id: i32, x: i32, y: i32, w: i32, ht: i32) {
    mv(GetDlgItem(h_main, id), x, y, w, ht);
}
unsafe fn line_h(h_main: HWND, f: HFONT) -> i32 {
    let dc = GetDC(h_main);
    let of = SelectObject(dc, f as _);
    let mut tm: TEXTMETRICW = std::mem::zeroed();
    GetTextMetricsW(dc, &mut tm);
    SelectObject(dc, of);
    ReleaseDC(h_main, dc);
    tm.tmHeight
}

unsafe fn layout() {
    let (h_main, h_tab, h_theme, h_list, h_log, h_env, h_hist, h_auto, h_sch_en, h_sch_freq, h_sch_day, h_sch_time, h_sch_next, h_font, edits) = UI.with(|u| {
        let u = u.borrow();
        (
            u.h_main, u.h_tab, u.h_theme, u.h_list, u.h_log, u.h_env, u.h_hist, u.h_auto,
            u.h_sch_en, u.h_sch_freq, u.h_sch_day, u.h_sch_time, u.h_sch_next, u.h_font,
            [u.h_out, u.h_git, u.h_gh, u.h_7z, u.h_days, u.h_keep],
        )
    });
    let mut rc: RECT = std::mem::zeroed();
    GetClientRect(h_main, &mut rc);
    let (w_all, h_all) = (rc.right, rc.bottom);
    mv(h_tab, s(12), s(50), w_all - s(24), s(36));

    let lh = line_h(h_main, h_font);
    let mut rx = w_all - s(16) - s(24);
    mv_id(h_main, IDC_LOGO, rx, s(13), s(24), s(24));
    rx -= s(10) + s(108);
    mv_id(h_main, IDC_LOGIN, rx, s(9), s(108), s(32));
    rx -= s(14) + s(156);
    mv(h_theme, rx, s(10), s(156), s(240));
    rx -= s(8) + s(64);
    mv_id(h_main, IDC_THEME_L, rx, s(25) - lh / 2, s(64), lh);
    mv_id(h_main, IDC_AUTH, s(240), s(25) - lh / 2, s(60).max(rx - s(14) - s(240)), lh);

    let x = s(24);
    let y = s(TOP_CONTENT);
    let w = w_all - s(48);
    let by = h_all - s(56);
    let bh = s(32);
    let lb = by - s(12) - y;
    let dpi = G_DPI.load(Ordering::Relaxed);
    let vscroll = GetSystemMetricsForDpi(SM_CXVSCROLL, dpi);

    mv(h_list, x, y, w, lb);
    lv_set_column_width(h_list, COL_NO, s(W_COL_NO));
    lv_set_column_width(h_list, COL_WEB, s(W_COL_WEB));
    lv_set_column_width(h_list, COL_VIS, s(W_COL_VIS));
    lv_set_column_width(h_list, COL_REL, s(W_COL_REL));
    lv_set_column_width(h_list, COL_PUSHED, s(W_COL_PUSHED));
    let avail = w - s(W_COL_FIXED_OTHER) - vscroll - s(4);
    lv_set_column_width(h_list, COL_NAME, s(100).max(avail.min(s(W_COL_URL)).max(avail - s(W_COL_URL))));
    lv_set_column_width(h_list, COL_URL, s(W_COL_URL));
    lv_set_column_width(h_list, COL_COPY, s(W_COL_COPY));
    let ids = [IDC_REFRESH, IDC_ALL, IDC_NONE, IDC_START, IDC_STOP, IDC_VIS_SET, IDC_DEL, IDC_REL];
    for (i, &id) in ids.iter().enumerate() {
        mv_id(h_main, id, x + i as i32 * s(104), by, s(if i == 7 { 130 } else { 96 }), bh);
    }

    let lbls = [IDC_LBL1, IDC_LBL2, IDC_LBL3, IDC_LBL4, IDC_LBL5, IDC_LBL6];
    for i in 0..6 {
        let ry = y + s(i as i32 * 40);
        let mid = ry + s(16);
        mv_id(h_main, lbls[i], x, mid - lh / 2, s(135), lh);
        mv(edits[i], x + s(150), mid - lh / 2, if i >= 4 { s(70) } else { w - s(150) - s(122) }, lh);
    }
    mv(h_auto, x, y + s(244), w, s(26));
    for (i, &bid) in [IDC_BROWSE, IDC_BROWSE_GIT, IDC_BROWSE_GH, IDC_BROWSE_7Z].iter().enumerate() {
        mv_id(h_main, bid, x + w - s(100), y + s(i as i32 * 40), s(100), bh);
    }
    mv_id(h_main, IDC_SAVE, x, y + s(280), s(120), bh);
    mv_id(h_main, IDC_CHECK, x + s(130), y + s(280), s(120), bh);
    mv(h_log, x + s(4), y + s(4), w - s(8), lb - s(8));
    mv_id(h_main, IDC_STOP2, x, by, s(120), bh);

    mv(h_env, x, y, w, lb);
    lv_set_column_width(h_env, 3, s(100).max(w - s(440) - s(24)));
    mv_id(h_main, IDC_ENV_REFRESH, x, by, s(110), bh);

    {
        let dc = GetDC(h_main);
        let of = SelectObject(dc, h_font as _);
        let w1 = to_wide("作　　者：");
        let w2 = to_wide("授權說明：");
        let mut s1 = SIZE { cx: 0, cy: 0 };
        let mut s2 = SIZE { cx: 0, cy: 0 };
        GetTextExtentPoint32W(dc, w1.as_ptr(), 5, &mut s1);
        GetTextExtentPoint32W(dc, w2.as_ptr(), 5, &mut s2);
        SelectObject(dc, of);
        ReleaseDC(h_main, dc);
        let lw = s1.cx.max(s2.cx) + 2;
        let vx = x + lw + s(14);
        let rh = s(26);
        mv_id(h_main, IDC_CR_L1, x, y + s(8), lw, rh);
        mv_id(h_main, IDC_CR_V1, vx, y + s(8), w - lw - s(14), rh);
        mv_id(h_main, IDC_CR_L2, x, y + s(44), lw, rh);
        mv_id(h_main, IDC_CR_V2, vx, y + s(44), w - lw - s(14), s(56));
        mv_id(h_main, IDC_CR_L3, x, y + s(108), lw, rh);
        mv_id(h_main, IDC_CR_V3, vx, y + s(108), w - lw - s(14), rh);
        let px = x + w - s(220);
        let py = (y + s(140)).max(h_all - s(24) - s(220));
        UI.with(|u| u.borrow_mut().pic_rect = RECT { left: px, top: py, right: px + s(220), bottom: py + s(220) });
    }

    mv(h_hist, x, y, w, lb);
    lv_set_column_width(h_hist, HCOL_FILE, s(100).max(w - s(550) - vscroll - s(4)));
    mv_id(h_main, IDC_HIST_REFRESH, x, by, s(110), bh);
    mv_id(h_main, IDC_HIST_ALL, x + s(118), by, s(80), bh);
    mv_id(h_main, IDC_HIST_NONE, x + s(206), by, s(96), bh);
    mv_id(h_main, IDC_HIST_OPEN, x + s(310), by, s(140), bh);
    mv_id(h_main, IDC_HIST_DEL, x + s(458), by, s(110), bh);
    mv_id(h_main, IDC_HIST_COPY, x + s(576), by, s(120), bh);

    mv(h_sch_en, x, y, w, s(26));
    mv_id(h_main, IDC_SCH_L1, x, y + s(56) - lh / 2, s(100), lh);
    mv(h_sch_freq, x + s(110), y + s(40), s(140), s(240));
    mv_id(h_main, IDC_SCH_L2, x, y + s(100) - lh / 2, s(100), lh);
    mv(h_sch_day, x + s(110), y + s(84), s(140), s(260));
    mv_id(h_main, IDC_SCH_L3, x, y + s(144) - lh / 2, s(100), lh);
    mv(h_sch_time, x + s(110), y + s(130), s(110), s(28));
    mv(h_sch_next, x, y + s(174), w, s(28));
    mv_id(h_main, IDC_SCH_NOTE, x, y + s(210), w, s(42));
    mv_id(h_main, IDC_SCH_NOW, x, y + s(262), s(140), bh);
    mv_id(h_main, IDC_SCH_SAVE, x + s(150), y + s(262), s(120), bh);
    InvalidateRect(h_main, null(), 0);
}

unsafe fn set_busy(b: bool) {
    G_RUN.store(b, Ordering::Relaxed);
    let hm = main_hwnd();
    EnableWindow(GetDlgItem(hm, IDC_START), bool_to_win(!b));
    EnableWindow(GetDlgItem(hm, IDC_REFRESH), bool_to_win(!b));
    EnableWindow(GetDlgItem(hm, IDC_VIS_SET), bool_to_win(!b));
    EnableWindow(GetDlgItem(hm, IDC_DEL), bool_to_win(!b));
    EnableWindow(GetDlgItem(hm, IDC_REL), bool_to_win(!b));
    EnableWindow(GetDlgItem(hm, IDC_HIST_DEL), bool_to_win(!b));
    EnableWindow(GetDlgItem(hm, IDC_HIST_COPY), bool_to_win(!b));
    EnableWindow(GetDlgItem(hm, IDC_STOP), bool_to_win(b));
    EnableWindow(GetDlgItem(hm, IDC_STOP2), bool_to_win(b));
}

// ---------- 排程與系統匣 ----------
unsafe fn copy_wstr(dst: &mut [u16], s_txt: &str) {
    let w = to_wide(s_txt);
    let n = w.len().min(dst.len());
    dst[..n].copy_from_slice(&w[..n]);
    if !dst.is_empty() {
        dst[dst.len() - 1] = 0;
    }
}

unsafe fn tray_add() {
    if UI.with(|u| u.borrow().tray) {
        return;
    }
    let mut n: NOTIFYICONDATAW = std::mem::zeroed();
    n.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    n.hWnd = main_hwnd();
    n.uID = 1;
    n.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    n.uCallbackMessage = WM_TRAY;
    n.hIcon = LoadImageW(GetModuleHandleW(null()), make_int_resource(1), IMAGE_ICON, 16, 16, 0) as _;
    copy_wstr(&mut n.szTip, "GitHub 專案備份工具（排程待命中）");
    let ok = Shell_NotifyIconW(NIM_ADD, &n) != 0;
    if !n.hIcon.is_null() {
        DestroyIcon(n.hIcon);
    }
    UI.with(|u| u.borrow_mut().tray = ok);
}

unsafe fn tray_del() {
    if !UI.with(|u| u.borrow().tray) {
        return;
    }
    let mut n: NOTIFYICONDATAW = std::mem::zeroed();
    n.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    n.hWnd = main_hwnd();
    n.uID = 1;
    Shell_NotifyIconW(NIM_DELETE, &n);
    UI.with(|u| u.borrow_mut().tray = false);
}

unsafe fn tray_balloon(msg: &str) {
    if !UI.with(|u| u.borrow().tray) {
        return;
    }
    let mut n: NOTIFYICONDATAW = std::mem::zeroed();
    n.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    n.hWnd = main_hwnd();
    n.uID = 1;
    n.uFlags = NIF_INFO;
    copy_wstr(&mut n.szInfoTitle, "GitHub 專案備份工具");
    copy_wstr(&mut n.szInfo, msg);
    n.dwInfoFlags = NIIF_INFO;
    if Shell_NotifyIconW(NIM_MODIFY, &n) == 0 {
        UI.with(|u| u.borrow_mut().tray = false);
        tray_add();
        Shell_NotifyIconW(NIM_MODIFY, &n);
    }
}

unsafe fn notify(msg: &str) {
    tray_add();
    tray_balloon(msg);
}

unsafe fn restore_window() {
    let hm = main_hwnd();
    ShowWindow(hm, if IsIconic(hm) != 0 { SW_RESTORE } else { SW_SHOW });
    SetForegroundWindow(hm);
    tray_del();
}

unsafe fn start_backup(sched: bool) -> bool {
    if G_RUN.load(Ordering::Relaxed) {
        return false;
    }
    sync_checked();
    let (h_main, h_tab, checked, name_orig, h_out, h_gh, h_7z) = UI.with(|u| {
        let u = u.borrow();
        (u.h_main, u.h_tab, u.checked.clone(), u.name_orig.clone(), u.h_out, u.h_gh, u.h_7z)
    });
    let (out_dir, gh, z) = (get_window_text(h_out), get_window_text(h_gh), get_window_text(h_7z));
    let skip = |why: &str, title: &str, icon: u32| -> bool {
        if sched {
            log_msg(format!("⏰ 排程略過：{}", why));
            notify(&format!("排程備份已略過：{}", why));
        } else {
            msg_box(h_main, why, title, icon);
        }
        false
    };
    if checked.is_empty() {
        return skip("請先勾選要備份的專案。", "提示", MB_ICONINFORMATION);
    }
    if !check_env(false, sched) {
        return if sched { skip("環境檢查未通過，詳見「執行記錄」。", "環境檢查", MB_ICONWARNING) } else { false };
    }
    let ac = accts();
    let sel: Vec<String> = checked
        .iter()
        .filter(|c| has_i(&name_orig, c) || has_i(&ac, owner_of(c)))
        .cloned()
        .collect();
    let at = G_AUTH_TIME.load(Ordering::Relaxed);
    let expired = at != 0 && now_unix() - at > ttl_secs();
    if sched {
        UI.with(|u| u.borrow_mut().auth_skip = expired || !G_AUTH_OK.load(Ordering::Relaxed) || sel.is_empty());
    }
    if expired {
        let gh2 = gh.clone();
        thread::spawn(move || check_auth(gh2));
        return skip("GitHub 授權已逾期，需重新登入。", "授權過期", MB_ICONWARNING);
    }
    if !G_AUTH_OK.load(Ordering::Relaxed) {
        return skip("尚未登入 GitHub，請先按「登入 GitHub」。", "提示", MB_ICONWARNING);
    }
    if sel.is_empty() {
        return skip("已勾選專案的所屬帳號尚未登入，請先登入該帳號。", "提示", MB_ICONWARNING);
    }
    save_settings();
    G_STOP.store(false, Ordering::Relaxed);
    set_busy(true);
    if sched {
        log_msg("⏰ 排程啟動備份");
    } else {
        tab_set_cur_sel(h_tab, PG_LOG as i32);
        show_page(PG_LOG);
    }
    let miss = checked.len().saturating_sub(sel.len());
    if miss > 0 {
        let s = format!("略過 {} 個已勾選專案：所屬帳號未登入", miss);
        log_msg(&s);
        if sched { notify(&s); }
    }
    log_msg(format!("開始備份：共 {} 個專案 → {}", sel.len(), out_dir));
    thread::spawn(move || backup(sel, out_dir, gh, z));
    true
}

unsafe fn update_next() {
    let mut txt = "下次執行：排程未啟用".to_string();
    if G_SCH_EN.load(Ordering::Relaxed) {
        const DAY: u64 = 864_000_000_000;
        let to_u = |st: &SYSTEMTIME| -> u64 {
            let mut f: FILETIME = std::mem::zeroed();
            SystemTimeToFileTime(st, &mut f);
            ((f.dwHighDateTime as u64) << 32) | (f.dwLowDateTime as u64)
        };
        let mut now: SYSTEMTIME = std::mem::zeroed();
        GetLocalTime(&mut now);
        let mut c = now;
        c.wHour = G_SCH_HOUR.load(Ordering::Relaxed) as u16;
        c.wMinute = G_SCH_MIN.load(Ordering::Relaxed) as u16;
        c.wSecond = 0;
        c.wMilliseconds = 0;
        let mut u = to_u(&c);
        let n = to_u(&now);
        let freq = G_SCH_FREQ.load(Ordering::Relaxed);
        let day = G_SCH_DAY.load(Ordering::Relaxed);
        let wd = ["日", "一", "二", "三", "四", "五", "六"];
        for _ in 0..9 {
            let f = FILETIME { dwLowDateTime: u as u32, dwHighDateTime: (u >> 32) as u32 };
            let mut cs: SYSTEMTIME = std::mem::zeroed();
            FileTimeToSystemTime(&f, &mut cs);
            if u > n && (freq == 0 || cs.wDayOfWeek == ((day + 1) % 7) as u16) {
                txt = format!(
                    "下次執行：{:04}-{:02}-{:02}（週{}） {:02}:{:02}",
                    cs.wYear, cs.wMonth, cs.wDay, wd[(cs.wDayOfWeek as usize) % 7], cs.wHour, cs.wMinute
                );
                break;
            }
            u += DAY;
        }
    }
    let h_next = UI.with(|u| u.borrow().h_sch_next);
    set_window_text(h_next, &txt);
}

unsafe fn sch_changed() {
    save_settings();
    let h_day = UI.with(|u| u.borrow().h_sch_day);
    EnableWindow(h_day, bool_to_win(G_SCH_FREQ.load(Ordering::Relaxed) == 1));
    update_next();
}

unsafe fn sched_tick() {
    update_next();
    if !G_SCH_EN.load(Ordering::Relaxed) || G_RUN.load(Ordering::Relaxed) || G_LOGGING.load(Ordering::Relaxed) {
        return;
    }
    let mut st: SYSTEMTIME = std::mem::zeroed();
    GetLocalTime(&mut st);
    let today = st.wYear as i32 * 10000 + st.wMonth as i32 * 100 + st.wDay as i32;
    let at = G_AUTH_TIME.load(Ordering::Relaxed);
    let left = ttl_secs() - (now_unix() - at);
    let should_warn = UI.with(|u| {
        let mut u = u.borrow_mut();
        if at != 0 && u.warned_day != today && left > 0 && left <= 86_400.min(ttl_secs() / 2) {
            u.warned_day = today;
            true
        } else {
            false
        }
    });
    if should_warn {
        let s = format!(
            "GitHub 授權將在 {} 小時內到期並自動登出，之後排程備份會停止。請按「帳號管理」→「新增帳號…」重新授權。",
            left / 3600 + 1
        );
        log_msg(format!("⏰ {}", s));
        notify(&s);
    }
    if G_SCH_FREQ.load(Ordering::Relaxed) == 1
        && st.wDayOfWeek != ((G_SCH_DAY.load(Ordering::Relaxed) + 1) % 7) as u16
    {
        return;
    }
    let last_try = UI.with(|u| u.borrow().last_try);
    if today == G_LAST_RUN.load(Ordering::Relaxed) || today == last_try {
        return;
    }
    if (st.wHour as i32) * 60 + (st.wMinute as i32)
        < G_SCH_HOUR.load(Ordering::Relaxed) * 60 + G_SCH_MIN.load(Ordering::Relaxed)
    {
        return;
    }
    if !G_AUTH_OK.load(Ordering::Relaxed) && at != 0 {
        return;
    }
    UI.with(|u| u.borrow_mut().last_try = today);
    if start_backup(true) {
        G_LAST_RUN.store(today, Ordering::Relaxed);
        save_settings();
    }
}

// ---------- 控制項建立 ----------
unsafe fn create_ui() {
    let ic = INITCOMMONCONTROLSEX {
        dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_WIN95_CLASSES | ICC_DATE_CLASSES | ICC_LINK_CLASS,
    };
    InitCommonControlsEx(&ic);

    let hm = main_hwnd();
    let h_tab = CreateWindowExW(
        0, WC_TABCONTROLW, to_wide("").as_ptr(),
        WS_CHILD | WS_VISIBLE | TCS_BUTTONS | TCS_FIXEDWIDTH | TCS_FOCUSNEVER | WS_CLIPSIBLINGS,
        0, 0, 0, 0, hm, IDC_TAB as isize as _, null_mut(), null(),
    );
    SetWindowSubclass(h_tab, Some(tab_proc), 1, 0);
    for (i, name) in ["專案備份", "設定", "執行記錄", "排程", "環境需求", "備份記錄", "版權"].iter().enumerate() {
        tab_insert_item(h_tab, i as i32, name);
    }

    mk("STATIC", "佈景主題", SS_RIGHT | WS_VISIBLE, IDC_THEME_L, 0);
    let h_theme = mk("COMBOBOX", "", CBS_DROPDOWNLIST as u32 | CBS_OWNERDRAWFIXED as u32 | CBS_HASSTRINGS as u32 | WS_TABSTOP | WS_VSCROLL | WS_VISIBLE, IDC_THEME, 0);
    for t in THEMES {
        let wt = to_wide(t.name);
        SendMessageW(h_theme, CB_ADDSTRING, 0, wt.as_ptr() as LPARAM);
    }
    mk("STATIC", "● 檢查登入狀態…", SS_RIGHT | WS_VISIBLE, IDC_AUTH, 0);
    mk("BUTTON", "登入 GitHub", BS_OWNERDRAW as u32 | WS_TABSTOP | WS_VISIBLE, IDC_LOGIN, 0);
    mk("STATIC", "", SS_ICON | SS_REALSIZEIMAGE | WS_VISIBLE, IDC_LOGO, 0);

    let h_list = mk_wc(WC_LISTVIEWW, "", LVS_REPORT | LVS_SINGLESEL | LVS_SHAREIMAGELISTS, IDC_LIST, 0);
    lv_set_ext_style(h_list, LVS_EX_CHECKBOXES | LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER);
    lv_insert_column(h_list, COL_NO, "序號", W_COL_NO, None);
    lv_insert_column(h_list, COL_NAME, "專案名稱（雙擊改名）", 430, None);
    lv_insert_column(h_list, COL_WEB, "開啟網頁", 230, None);
    lv_insert_column(h_list, COL_VIS, "公開狀態（勾選＝公開）", 200, None);
    lv_insert_column(h_list, COL_REL, "Release 執行檔", W_COL_REL, None);
    lv_insert_column(h_list, COL_PUSHED, "上次更新", W_COL_PUSHED, None);
    lv_insert_column(h_list, COL_URL, "Clone URL", W_COL_URL, None);
    lv_insert_column(h_list, COL_COPY, "", W_COL_COPY, Some(LVCFMT_CENTER));
    lv_set_column_order_array(h_list, &[COL_NO, COL_NAME, COL_WEB, COL_VIS, COL_REL, COL_PUSHED, COL_COPY, COL_URL]);

    let mut pg0 = vec![h_list];
    for (id, t) in [
        (IDC_REFRESH, "重新整理"), (IDC_ALL, "全選"), (IDC_NONE, "全不選"), (IDC_START, "開始備份"),
        (IDC_STOP, "停止"), (IDC_VIS_SET, "設定"), (IDC_DEL, "刪除專案"), (IDC_REL, "下載 Release"),
    ] {
        pg0.push(mk("BUTTON", t, BS_OWNERDRAW as u32 | WS_TABSTOP, id, 0));
    }

    let mut pg1 = Vec::new();
    for (id, t) in [
        (IDC_LBL1, "備份資料夾"), (IDC_LBL2, "git 路徑"), (IDC_LBL3, "gh 路徑"),
        (IDC_LBL4, "7z 路徑"), (IDC_LBL5, "授權有效天數"), (IDC_LBL6, "保留備份份數"),
    ] {
        pg1.push(mk("STATIC", t, 0, id, 0));
    }
    let h_out = mk("EDIT", "", ES_AUTOHSCROLL as u32 | WS_TABSTOP, IDC_OUT, 0);
    let h_git = mk("EDIT", "", ES_AUTOHSCROLL as u32 | WS_TABSTOP, IDC_GIT, 0);
    let h_gh = mk("EDIT", "", ES_AUTOHSCROLL as u32 | WS_TABSTOP, IDC_GH, 0);
    let h_7z = mk("EDIT", "", ES_AUTOHSCROLL as u32 | WS_TABSTOP, IDC_7Z, 0);
    let h_days = mk("EDIT", "", ES_NUMBER as u32 | ES_AUTOHSCROLL as u32 | WS_TABSTOP, IDC_DAYS, 0);
    SendMessageW(h_days, EM_SETLIMITTEXT, 3, 0);
    let h_auto = mk("BUTTON", "開機時自動啟動（縮在系統匣待命，需啟用排程）", BS_AUTOCHECKBOX as u32 | WS_TABSTOP, IDC_AUTOSTART, 0);
    let h_keep = mk("EDIT", "", ES_NUMBER as u32 | ES_AUTOHSCROLL as u32 | WS_TABSTOP, IDC_KEEP, 0);
    SendMessageW(h_keep, EM_SETLIMITTEXT, 3, 0);
    pg1.extend_from_slice(&[h_out, h_git, h_gh, h_7z, h_days, h_keep, h_auto]);
    for id in [IDC_BROWSE, IDC_BROWSE_GIT, IDC_BROWSE_GH, IDC_BROWSE_7Z] {
        pg1.push(mk("BUTTON", "瀏覽…", BS_OWNERDRAW as u32 | WS_TABSTOP, id, 0));
    }
    pg1.push(mk("BUTTON", "檢查環境", BS_OWNERDRAW as u32 | WS_TABSTOP, IDC_CHECK, 0));
    pg1.push(mk("BUTTON", "儲存設定", BS_OWNERDRAW as u32 | WS_TABSTOP, IDC_SAVE, 0));

    LoadLibraryW(to_wide("Msftedit.dll").as_ptr());
    let h_log = mk("RICHEDIT50W", "", ES_MULTILINE as u32 | ES_READONLY as u32 | ES_AUTOVSCROLL as u32 | WS_VSCROLL, IDC_LOG, 0);
    SendMessageW(h_log, EM_AUTOURLDETECT, AURL_ENABLEURL, 0);
    SendMessageW(h_log, EM_SETEVENTMASK, 0, ENM_LINK);
    let pg2 = vec![h_log, mk("BUTTON", "停止備份", BS_OWNERDRAW as u32 | WS_TABSTOP, IDC_STOP2, 0)];

    let h_env = mk_wc(WC_LISTVIEWW, "", LVS_REPORT | LVS_SINGLESEL | LVS_SHAREIMAGELISTS, IDC_ENV_LIST, 0);
    lv_set_ext_style(h_env, LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER);
    for (i, (hd, wd)) in [("項目", 150), ("用途", 170), ("狀態", 110), ("版本／位置／說明", 400)].iter().enumerate() {
        lv_insert_column(h_env, i as i32, hd, *wd, None);
    }
    let pg4 = vec![h_env, mk("BUTTON", "重新檢查", BS_OWNERDRAW as u32 | WS_TABSTOP, IDC_ENV_REFRESH, 0)];

    let h_hist = mk_wc(WC_LISTVIEWW, "", LVS_REPORT | LVS_SHAREIMAGELISTS, IDC_HIST_LIST, 0);
    lv_set_ext_style(h_hist, LVS_EX_CHECKBOXES | LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER);
    for (i, (hd, wd)) in [("備份時間", 200), ("專案名稱", 260), ("大小", 90), ("檔名", 400)].iter().enumerate() {
        lv_insert_column(h_hist, i as i32, hd, *wd, None);
    }
    let pg5 = vec![
        h_hist,
        mk("BUTTON", "重新整理", BS_OWNERDRAW as u32 | WS_TABSTOP, IDC_HIST_REFRESH, 0),
        mk("BUTTON", "全選", BS_OWNERDRAW as u32 | WS_TABSTOP, IDC_HIST_ALL, 0),
        mk("BUTTON", "全不選", BS_OWNERDRAW as u32 | WS_TABSTOP, IDC_HIST_NONE, 0),
        mk("BUTTON", "開啟備份資料夾", BS_OWNERDRAW as u32 | WS_TABSTOP, IDC_HIST_OPEN, 0),
        mk("BUTTON", "刪除所選", BS_OWNERDRAW as u32 | WS_TABSTOP, IDC_HIST_DEL, 0),
        mk("BUTTON", "複製到…", BS_OWNERDRAW as u32 | WS_TABSTOP, IDC_HIST_COPY, 0),
    ];

    let pg6 = vec![
        mk("STATIC", "作　　者：", 0, IDC_CR_L1, 0),
        mk("STATIC", "嘸用", 0, IDC_CR_V1, 0),
        mk("STATIC", "授權說明：", 0, IDC_CR_L2, 0),
        mk("STATIC", "專案網址：", 0, IDC_CR_L3, 0),
        mk("SysLink", "<a href=\"https://github.com/mybobtw\">https://github.com/mybobtw</a>", 0, IDC_CR_V3, 0),
        mk("SysLink", "凡用於推廣 <a href=\"https://web.ija.one\">https://web.ija.one</a> 者，形式不限，\n所有檔案皆可自由使用、修改與散佈。", 0, IDC_CR_V2, 0),
    ];

    let h_sch_en = mk("BUTTON", "啟用排程備份（備份「專案備份」頁勾選的專案）", BS_AUTOCHECKBOX as u32 | WS_TABSTOP, IDC_SCH_EN, 0);
    let h_sch_freq = mk("COMBOBOX", "", CBS_DROPDOWNLIST as u32 | CBS_OWNERDRAWFIXED as u32 | CBS_HASSTRINGS as u32 | WS_TABSTOP | WS_VSCROLL, IDC_SCH_FREQ, 0);
    let h_sch_day = mk("COMBOBOX", "", CBS_DROPDOWNLIST as u32 | CBS_OWNERDRAWFIXED as u32 | CBS_HASSTRINGS as u32 | WS_TABSTOP | WS_VSCROLL, IDC_SCH_DAY, 0);
    for t in ["每日", "每週"] { SendMessageW(h_sch_freq, CB_ADDSTRING, 0, to_wide(t).as_ptr() as LPARAM); }
    for t in ["週一", "週二", "週三", "週四", "週五", "週六", "週日"] { SendMessageW(h_sch_day, CB_ADDSTRING, 0, to_wide(t).as_ptr() as LPARAM); }
    let h_sch_time = mk("SysDateTimePick32", "", DTS_TIMEFORMAT | DTS_UPDOWN | WS_TABSTOP, IDC_SCH_TIME, 0);
    dtp_set_format(h_sch_time, "HH:mm");
    SetWindowSubclass(h_sch_time, Some(dtp_proc), 1, 0);
    let ud = GetWindow(h_sch_time, GW_CHILD);
    if !ud.is_null() { SetWindowSubclass(ud, Some(dtp_proc), 1, 0); }
    let h_sch_next = mk("STATIC", "", SS_OWNERDRAW, IDC_SCH_NEXT, 0);
    let pg3 = vec![
        h_sch_en, h_sch_freq, h_sch_day, h_sch_time, h_sch_next,
        mk("STATIC", "頻率", 0, IDC_SCH_L1, 0),
        mk("STATIC", "星期", 0, IDC_SCH_L2, 0),
        mk("STATIC", "時間", 0, IDC_SCH_L3, 0),
        mk("STATIC", "程式需保持開啟才會執行。開啟時若已超過排程時間且當天尚未備份，會立即補跑一次。", 0, IDC_SCH_NOTE, 0),
        mk("BUTTON", "立即執行備份", BS_OWNERDRAW as u32 | WS_TABSTOP, IDC_SCH_NOW, 0),
        mk("BUTTON", "儲存設定", BS_OWNERDRAW as u32 | WS_TABSTOP, IDC_SCH_SAVE, 0),
    ];

    UI.with(|u| {
        let mut u = u.borrow_mut();
        u.h_tab = h_tab; u.h_theme = h_theme; u.h_list = h_list; u.h_log = h_log;
        u.h_out = h_out; u.h_git = h_git; u.h_gh = h_gh; u.h_7z = h_7z;
        u.h_days = h_days; u.h_auto = h_auto; u.h_keep = h_keep;
        u.h_env = h_env; u.h_hist = h_hist;
        u.h_sch_en = h_sch_en; u.h_sch_freq = h_sch_freq; u.h_sch_day = h_sch_day;
        u.h_sch_time = h_sch_time; u.h_sch_next = h_sch_next;
        u.pages = [pg0, pg1, pg2, pg3, pg4, pg5, pg6];
    });

    unsafe extern "system" fn attach_ctl_subclass(h: HWND, _: LPARAM) -> BOOL {
        let mut cls = [0u16; 32];
        GetClassNameW(h, cls.as_mut_ptr(), 32);
        let name = from_wide_slice(&cls);
        let st = GetWindowLongW(h, GWL_STYLE) as u32;
        if eq_ignore_case(&name, "Button") {
            let kind = if (st & BS_TYPEMASK as u32) == BS_OWNERDRAW as u32 { 1 } else { 2 };
            SetWindowSubclass(h, Some(ctl_proc), kind, 0);
        } else if eq_ignore_case(&name, "ComboBox") {
            SetWindowSubclass(h, Some(ctl_proc), 3, 0);
        }
        1
    }
    EnumChildWindows(hm, Some(attach_ctl_subclass), 0);
    for h in [h_list, h_env, h_hist] {
        SetWindowSubclass(h, Some(list_proc), 1, 0);
    }

    apply_dpi();
    load_settings();
    let idx = UI.with(|u| u.borrow().theme_idx);
    SendMessageW(h_theme, CB_SETCURSEL, idx, 0);
    apply_theme();
    set_busy(false);
    layout();
    show_page(PG_REPOS);
    post_safe(WM_ENV, 0, 0);
    update_next();
    SetTimer(hm, 1, 20_000, None);
}

// ---------- 主視窗訊息處理 ----------
unsafe extern "system" fn wnd_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_CREATE => {
            G_MAIN_HWND.store(h as usize, Ordering::Relaxed);
            G_DPI.store(GetDpiForWindow(h), Ordering::Relaxed);
            UI.with(|u| u.borrow_mut().h_main = h);
            create_ui();
            0
        }
        WM_SIZE => {
            if UI.with(|u| !u.borrow().h_tab.is_null()) {
                layout();
            }
            0
        }
        WM_GETMINMAXINFO => {
            let mm = &mut *(l as *mut MINMAXINFO);
            mm.ptMinTrackSize = POINT { x: s(1020), y: s(520) };
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(h, &mut ps);
            let mut rc: RECT = std::mem::zeroed();
            GetClientRect(h, &mut rc);
            let ready = UI.with(|u| {
                let u = u.borrow();
                !u.h_tab.is_null() && !u.br_card.is_null()
            });
            if ready {
                buffered(dc, rc, |m2| paint_main(m2, rc));
            }
            EndPaint(h, &ps);
            0
        }
        WM_DPICHANGED => {
            if UI.with(|u| !u.borrow().h_ed.is_null()) {
                edit_done(true);
            }
            G_DPI.store(hiword(w) as u32, Ordering::Relaxed);
            apply_dpi();
            let r = &*(l as *const RECT);
            SetWindowPos(h, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            layout();
            RedrawWindow(h, null(), null_mut(), RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN);
            0
        }
        WM_MEASUREITEM => {
            let mi = &mut *(l as *mut MEASUREITEMSTRUCT);
            if mi.CtlType == ODT_MENU {
                let dc = GetDC(h);
                let h_font = UI.with(|u| u.borrow().h_font);
                let of = SelectObject(dc, h_font as _);
                let txt = from_wide_ptr(mi.itemData as *const u16);
                let wt = to_wide(&txt);
                let mut sz = SIZE { cx: 0, cy: 0 };
                GetTextExtentPoint32W(dc, wt.as_ptr(), (wt.len() - 1) as i32, &mut sz);
                SelectObject(dc, of);
                ReleaseDC(h, dc);
                mi.itemWidth = (sz.cx + s(28)) as u32;
                mi.itemHeight = s(30) as u32;
            } else {
                mi.itemHeight = s(28) as u32;
            }
            1
        }
        WM_DRAWITEM => {
            draw_item(&*(l as *const DRAWITEMSTRUCT));
            1
        }
        WM_NOTIFY => handle_notify(h, l),
        WM_TIMER => {
            if w == 1 { sched_tick(); } else if w == 2 { hide_tip(); }
            0
        }
        WM_COMMAND => handle_command(h, w),
        WM_REL_ITEM => {
            if let Some(r) = take_owned::<String>(l) {
                if w == G_REL_GEN.load(Ordering::Relaxed) as WPARAM {
                    if let Some((full, res)) = r.split_once('\t') {
                        let (h_list, r_col, idx) = UI.with(|u| {
                            let mut u = u.borrow_mut();
                            u.rel.insert(full.to_string(), res.to_string());
                            let idx = u.name_orig.iter().position(|x| x == full);
                            (u.h_list, u.r_col, idx)
                        });
                        if let Some(i) = idx {
                            lv_set_item_text(h_list, i as i32, COL_REL, res);
                        }
                        if r_col == COL_REL {
                            sort_repos();
                        }
                    }
                }
            }
            0
        }
        WM_RENAMED => {
            if let Some(r) = take_owned::<String>(l) {
                if let Some((a, b)) = r.split_once('\t') {
                    sync_checked();
                    let (h_list, matches) = UI.with(|u| {
                        let mut u = u.borrow_mut();
                        for x in &mut u.checked {
                            if eq_ignore_case(x, a) { *x = b.to_string(); }
                        }
                        let mut idxs = Vec::new();
                        for i in 0..u.name_orig.len() {
                            if eq_ignore_case(&u.name_orig[i], a) {
                                u.name_orig[i] = b.to_string();
                                u.name_new[i] = b.to_string();
                                idxs.push(i);
                            }
                        }
                        (u.h_list, idxs)
                    });
                    let url = clone_url(b);
                    for i in matches {
                        lv_set_item_text(h_list, i as i32, COL_NAME, b);
                        lv_set_item_text(h_list, i as i32, COL_URL, &url);
                    }
                }
            }
            0
        }
        WM_DEL_RESULT => {
            let ok = w & 0xFFFF;
            let fail = w >> 16;
            if fail == 0 {
                msg_box(h, &format!("已刪除 {} 個專案。", ok), "刪除專案", MB_ICONINFORMATION);
            } else {
                let mut mt = format!("刪除失敗 {} 個、成功 {} 個。詳見「執行記錄」。", fail, ok);
                if l != 0 {
                    mt.push_str("\n\n原因：目前登入的 gh 授權缺少 delete_repo 權限。\n要現在授權嗎？（會開啟瀏覽器，請輸入顯示的驗證碼並同意）\n授權後請重新勾選要刪除的專案（清單已還原為備份用的勾選）。");
                    if msg_box(h, &mt, "刪除專案", MB_YESNO | MB_ICONWARNING) == IDYES {
                        G_LOGIN_DEL.store(true, Ordering::Relaxed);
                        let h_gh = UI.with(|u| u.borrow().h_gh);
                        let gh = get_window_text(h_gh);
                        thread::spawn(move || login(gh));
                    }
                } else {
                    msg_box(h, &mt, "刪除專案", MB_ICONERROR);
                }
            }
            0
        }
        WM_COPY_RESULT => {
            if let Some(dst_dir) = take_owned::<String>(l) {
                let ok = w & 0xFFFF;
                let fail = w >> 16;
                if fail == 0 {
                    msg_box(
                        h,
                        &format!("已複製 {} 個備份檔至：\n{}", ok, dst_dir),
                        "複製備份",
                        MB_ICONINFORMATION,
                    );
                } else {
                    msg_box(
                        h,
                        &format!("複製完成：成功 {} 個、失敗 {} 個。\n目標位置：{}\n詳見「執行記錄」。", ok, fail, dst_dir),
                        "複製備份",
                        MB_ICONWARNING,
                    );
                }
            }
            0
        }
        WM_LOG_REDRAW => {
            let (h_tab, h_log) = UI.with(|u| { let u = u.borrow(); (u.h_tab, u.h_log) });
            if tab_get_cur_sel(h_tab) as usize == PG_LOG {
                ShowWindow(h_log, SW_HIDE);
                ShowWindow(h_log, SW_SHOW);
            }
            RedrawWindow(h_log, null(), null_mut(), RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_UPDATENOW);
            0
        }
        WM_LOG => {
            if let Some(s_txt) = take_owned::<String>(l) {
                let h_log = UI.with(|u| u.borrow().h_log);
                let n = GetWindowTextLengthW(h_log);
                SendMessageW(h_log, EM_SETSEL, n as WPARAM, n as LPARAM);
                let clean = format!("{}\r\n", s_txt.trim_end_matches(['\r', '\n']));
                let wc = to_wide(&clean);
                SendMessageW(h_log, EM_SETREADONLY, 0, 0);
                SendMessageW(h_log, EM_REPLACESEL, 0, wc.as_ptr() as LPARAM);
                SendMessageW(h_log, EM_SETREADONLY, 1, 0);
                SendMessageW(h_log, EM_SCROLLCARET, 0, 0);
                if IsWindowVisible(h_log) != 0 {
                    RedrawWindow(h_log, null(), null_mut(), RDW_INVALIDATE | RDW_UPDATENOW);
                }
            }
            0
        }
        WM_REPOS => {
            if let Some(payload) = take_owned::<ReposPayload>(l) {
                let ReposPayload { rows, ok_accts } = *payload;
                if let Some(rows) = rows {
                    sync_checked();
                    if UI.with(|u| !u.borrow().h_ed.is_null()) {
                        edit_done(false);
                    }
                    let h_list = UI.with(|u| u.borrow().h_list);
                    SendMessageW(h_list, WM_SETREDRAW, 0, 0);
                    lv_delete_all_items(h_list);

                    let mut parsed = Vec::with_capacity(rows.len());
                    for row in &rows {
                        let mut parts = row.split('\t');
                        let r = parts.next().unwrap_or("").to_string();
                        let vis = parts.next().unwrap_or("").to_string();
                        let pushed = parts.next().unwrap_or("").to_string();
                        parsed.push((r, vis, pushed));
                    }

                    let checked_snap = UI.with(|u| {
                        let mut u = u.borrow_mut();
                        u.vis_orig.clear(); u.vis_new.clear();
                        u.name_orig.clear(); u.name_new.clear();
                        u.pushed.clear(); u.rel.clear();
                        u.vis_orig.reserve(parsed.len()); u.vis_new.reserve(parsed.len());
                        u.name_orig.reserve(parsed.len()); u.name_new.reserve(parsed.len());
                        u.pushed.reserve(parsed.len());
                        for (r, vis, pushed) in &parsed {
                            u.vis_orig.push(vis.clone());
                            u.vis_new.push(vis.clone());
                            u.name_orig.push(r.clone());
                            u.name_new.push(r.clone());
                            u.pushed.push(pushed.clone());
                        }
                        if let Some(ok_accts) = ok_accts {
                            let orig = u.name_orig.clone();
                            u.checked.retain(|c| !(has_i(&ok_accts, owner_of(c)) && !has_i(&orig, c)));
                        }
                        u.checked.clone()
                    });

                    for (i, (r, vis, pushed)) in parsed.iter().enumerate() {
                        lv_insert_item(h_list, i as i32, &(i + 1).to_string());
                        lv_set_item_text(h_list, i as i32, COL_NAME, r);
                        lv_set_item_text(h_list, i as i32, COL_WEB, "開啟網頁");
                        lv_set_item_text(h_list, i as i32, COL_VIS, &vis_cell(vis));
                        lv_set_item_text(h_list, i as i32, COL_PUSHED, pushed_cell(pushed));
                        lv_set_item_text(h_list, i as i32, COL_URL, &clone_url(r));
                        lv_set_item_text(h_list, i as i32, COL_COPY, "\u{E8C8}");
                        if has_i(&checked_snap, r) {
                            lv_set_check_state(h_list, i as i32, true);
                        }
                    }
                    SendMessageW(h_list, WM_SETREDRAW, 1, 0);
                    InvalidateRect(h_list, null(), 1);
                    sort_repos();
                }
            }
            0
        }
        WM_AUTH => {
            if let Some(s_txt) = take_owned::<String>(l) {
                if G_AUTH_OK.load(Ordering::Relaxed) {
                    UI.with(|u| {
                        let mut u = u.borrow_mut();
                        if u.auth_skip { u.auth_skip = false; u.last_try = 0; }
                    });
                }
                set_window_text(GetDlgItem(h, IDC_LOGIN), if G_AUTH_OK.load(Ordering::Relaxed) { "帳號管理" } else { "登入 GitHub" });
                if !G_LOGGING.load(Ordering::Relaxed) {
                    set_window_text(GetDlgItem(h, IDC_AUTH), &s_txt);
                }
            }
            0
        }
        WM_CTLCOLORSTATIC => {
            let id = GetDlgCtrlID(l as HWND);
            let t = cur_theme();
            let header = matches!(id, IDC_AUTH | IDC_THEME_L | IDC_LOGO);
            let label = (IDC_LBL1..=IDC_LBL4).contains(&id)
                || matches!(id, IDC_LBL5 | IDC_LBL6 | IDC_SCH_L1 | IDC_SCH_L2 | IDC_SCH_L3 | IDC_SCH_NOTE | IDC_THEME_L | IDC_CR_L1 | IDC_CR_L2 | IDC_CR_L3);
            if id == IDC_LOGO && t.is_dark {
                SetDCBrushColor(w as HDC, LOGO_PLATE);
                SetBkColor(w as HDC, LOGO_PLATE);
                return GetStockObject(DC_BRUSH) as LRESULT;
            }
            let fg = if id == IDC_AUTH {
                mix(if G_AUTH_OK.load(Ordering::Relaxed) { c_run() } else { c_stop() }, t.text, 80)
            } else if label {
                t.sub
            } else {
                t.text
            };
            SetTextColor(w as HDC, fg);
            SetBkColor(w as HDC, if header { t.bg } else { t.card });
            UI.with(|u| {
                let u = u.borrow();
                (if header { u.br_bg } else { u.br_card }) as LRESULT
            })
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let t = cur_theme();
            SetTextColor(w as HDC, t.text);
            SetBkColor(w as HDC, t.card);
            UI.with(|u| u.borrow().br_card as LRESULT)
        }
        WM_CTLCOLORBTN => UI.with(|u| u.borrow().br_card as LRESULT),
        WM_CODE => {
            if let Some(c) = take_owned::<String>(l) {
                copy_text(h, &c);
                // 保留原有 G_AUTH_OK（多帳號新增登入時不洗掉既有已登入狀態）
                set_window_text(GetDlgItem(h, IDC_AUTH), &format!("● 驗證碼 {}", c));
                let h_tab = UI.with(|u| u.borrow().h_tab);
                tab_set_cur_sel(h_tab, PG_LOG as i32);
                show_page(PG_LOG);
            }
            0
        }
        WM_SAVE => { save_settings(); 0 }
        WM_ENV => {
            check_env(false, false);
            let h_gh = UI.with(|u| u.borrow().h_gh);
            let gh = get_window_text(h_gh);
            thread::spawn(move || {
                check_auth(gh.clone());
                list_repos(gh);
            });
            0
        }
        WM_ENVROWS => {
            if let Some(rows) = take_owned::<Vec<[String; 4]>>(l) {
                if w == G_ENV_GEN.load(Ordering::Relaxed) as WPARAM {
                    let h_env = UI.with(|u| u.borrow().h_env);
                    lv_delete_all_items(h_env);
                    for (i, row) in rows.iter().enumerate() {
                        lv_insert_item(h_env, i as i32, &row[0]);
                        for c in 1..4 {
                            lv_set_item_text(h_env, i as i32, c as i32, &row[c]);
                        }
                    }
                }
            }
            0
        }
        WM_DONE => {
            set_busy(false);
            refresh_history();
            if IsWindowVisible(h) == 0 {
                tray_balloon("作業已結束，詳見「執行記錄」。");
            }
            0
        }
        WM_TRAY => {
            let ev = loword(l as usize) as u32;
            if ev == WM_LBUTTONDBLCLK || ev == NIN_BALLOONUSERCLICK {
                restore_window();
            } else if ev == WM_RBUTTONUP {
                let mn = CreatePopupMenu();
                let items = vec![to_wide("開啟"), to_wide("結束")];
                show_menu_theme(mn, &items, &[1, 2]);
                let mut pt = POINT { x: 0, y: 0 };
                GetCursorPos(&mut pt);
                SetForegroundWindow(h);
                let c = TrackPopupMenu(mn, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, h, null());
                DestroyMenu(mn);
                if c == 1 {
                    restore_window();
                } else if c == 2 {
                    UI.with(|u| u.borrow_mut().quit = true);
                    restore_window();
                    post_safe(WM_CLOSE, 0, 0);
                }
            }
            0
        }
        WM_CLOSE => {
            let quit = UI.with(|u| u.borrow().quit);
            if G_SCH_EN.load(Ordering::Relaxed) && !quit {
                save_settings();
                ShowWindow(h, SW_HIDE);
                tray_add();
                if UI.with(|u| u.borrow().tray) {
                    tray_balloon("已縮到系統匣，排程持續執行。右鍵圖示可結束。");
                    return 0;
                }
                ShowWindow(h, SW_SHOW);
            }
            if (G_RUN.load(Ordering::Relaxed) || G_LOGGING.load(Ordering::Relaxed))
                && msg_box(h, "作業進行中，確定要結束？", "確認", MB_YESNO | MB_ICONQUESTION) != IDYES
            {
                return 0;
            }
            save_settings();
            DestroyWindow(h);
            0
        }
        WM_DESTROY => {
            G_CLOSING.store(true, Ordering::Relaxed);
            G_STOP.store(true, Ordering::Relaxed);
            G_CANCEL_LOGIN.store(true, Ordering::Relaxed);
            KillTimer(h, 1);
            KillTimer(h, 2);
            let tip = UI.with(|u| {
                let mut u = u.borrow_mut();
                let t = u.h_tip;
                u.h_tip = null_mut();
                t
            });
            if !tip.is_null() {
                DestroyWindow(tip);
            }
            tray_del();
            cleanup_theme_resources();
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}

unsafe fn handle_notify(h: HWND, l: LPARAM) -> LRESULT {
    let nm = &*(l as *const NMHDR);
    let id_from = nm.idFrom as i32;
    let code = nm.code;

    if id_from == IDC_LOG && code == EN_LINK {
        let e = &*(l as *const EnLink);
        if e.msg == WM_LBUTTONUP {
            let chrg = e.chrg;
            if chrg.cp_max - chrg.cp_min < 500 && chrg.cp_max > chrg.cp_min {
                let mut buf = [0u16; 512];
                let mut tr = TextRangeW { chrg, lpstr_text: buf.as_mut_ptr() };
                let h_log = UI.with(|u| u.borrow().h_log);
                SendMessageW(h_log, EM_GETTEXTRANGE, 0, &mut tr as *mut _ as LPARAM);
                let url = from_wide_slice(&buf);
                if url.starts_with("https://") {
                    shell_open(&url);
                }
            }
        }
        return 0;
    }

    if id_from == IDC_HIST_LIST && code == NM_CUSTOMDRAW {
        let cd = &mut *(l as *mut NMLVCUSTOMDRAW);
        let t = cur_theme();
        match cd.nmcd.dwDrawStage {
            CDDS_PREPAINT => return (CDRF_NOTIFYITEMDRAW | CDRF_NOTIFYPOSTPAINT) as LRESULT,
            CDDS_POSTPAINT => {
                let h_hist = UI.with(|u| u.borrow().h_hist);
                draw_grid(h_hist, cd.nmcd.hdc);
                return CDRF_DODEFAULT as LRESULT;
            }
            CDDS_ITEMPREPAINT => return CDRF_NOTIFYSUBITEMDRAW as LRESULT,
            x if x == (CDDS_ITEMPREPAINT | CDDS_SUBITEM) => {
                let i = cd.nmcd.dwItemSpec;
                let (h_mono, h_font, grp) = UI.with(|u| {
                    let u = u.borrow();
                    (u.h_mono, u.h_font, u.hist.get(i).map(|r| r.grp))
                });
                if let Some(g) = grp {
                    cd.clrTextBk = mix(t.tab[g % PG_COUNT], t.card, 14);
                    cd.clrText = t.text;
                }
                let f = if cd.iSubItem == HCOL_WHEN || cd.iSubItem == HCOL_SIZE { h_mono } else { h_font };
                SelectObject(cd.nmcd.hdc, f as _);
                return CDRF_NEWFONT as LRESULT;
            }
            _ => return CDRF_DODEFAULT as LRESULT,
        }
    }

    if id_from == IDC_ENV_LIST && code == NM_CUSTOMDRAW {
        let cd = &mut *(l as *mut NMLVCUSTOMDRAW);
        let t = cur_theme();
        match cd.nmcd.dwDrawStage {
            CDDS_PREPAINT => return CDRF_NOTIFYITEMDRAW as LRESULT,
            CDDS_ITEMPREPAINT => return CDRF_NOTIFYSUBITEMDRAW as LRESULT,
            x if x == (CDDS_ITEMPREPAINT | CDDS_SUBITEM) => {
                cd.clrTextBk = t.card;
                cd.clrText = t.text;
                if cd.iSubItem == 2 {
                    let h_env = UI.with(|u| u.borrow().h_env);
                    let v = lv_get_item_text(h_env, cd.nmcd.dwItemSpec as i32, 2);
                    cd.clrText = if v.starts_with('✔') { c_run() }
                        else if v.starts_with('⚠') { c_warn() }
                        else if v.starts_with('✘') { c_stop() }
                        else { t.text };
                }
                return CDRF_NEWFONT as LRESULT;
            }
            _ => return CDRF_DODEFAULT as LRESULT,
        }
    }

    if id_from == IDC_LIST && code == NM_CUSTOMDRAW {
        let cd = &mut *(l as *mut NMLVCUSTOMDRAW);
        let t = cur_theme();
        match cd.nmcd.dwDrawStage {
            CDDS_PREPAINT => {
                DRAW_ACCTS.with(|a| *a.borrow_mut() = accts());
                return (CDRF_NOTIFYITEMDRAW | CDRF_NOTIFYPOSTPAINT) as LRESULT;
            }
            CDDS_POSTPAINT => {
                let h_list = UI.with(|u| u.borrow().h_list);
                draw_grid(h_list, cd.nmcd.hdc);
                return CDRF_DODEFAULT as LRESULT;
            }
            CDDS_ITEMPREPAINT => return CDRF_NOTIFYSUBITEMDRAW as LRESULT,
            x if x == (CDDS_ITEMPREPAINT | CDDS_SUBITEM) => {
                cd.clrTextBk = t.card;
                cd.clrText = t.text;
                let row = cd.nmcd.dwItemSpec;
                let sub = cd.iSubItem;
                let (font, bk, fg) = UI.with(|u| {
                    let u = u.borrow();
                    let f = if sub == COL_NO { u.h_mono } else if sub == COL_COPY { u.h_icon } else { u.h_font };
                    let mut bk = t.card;
                    let mut fg = t.text;
                    let tint = |bk: &mut u32, fg: &mut u32, c: u32| {
                        *bk = mix(c, t.card, 14);
                        *fg = mix(c, t.text, 65);
                    };
                    if sub < COL_VIS && row < u.name_orig.len() {
                        DRAW_ACCTS.with(|da| {
                            let da = da.borrow();
                            if da.len() > 1 {
                                let hue = [t.primary, c_warn(), t.purple, c_run()];
                                let ow = owner_of(&u.name_orig[row]);
                                if let Some(k) = da.iter().position(|a| eq_ignore_case(a, ow)) {
                                    tint(&mut bk, &mut fg, hue[k % 4]);
                                }
                            }
                        });
                    }
                    if sub == COL_NAME && row < u.name_new.len() && u.name_new[row] != u.name_orig[row] {
                        tint(&mut bk, &mut fg, c_warn());
                    }
                    if matches!(sub, COL_WEB | COL_URL | COL_COPY) {
                        fg = t.accent;
                    }
                    if sub == COL_REL && row < u.name_orig.len() {
                        if let Some(r) = u.rel.get(&u.name_orig[row]) {
                            if r.starts_with("有：") {
                                fg = mix(c_run(), t.text, 70);
                            }
                        }
                    }
                    if sub == COL_VIS && row < u.vis_new.len() {
                        let v = u.vis_new[row].as_str();
                        if u.vis_new[row] != u.vis_orig[row] { tint(&mut bk, &mut fg, c_warn()); }
                        else if v == "公開" { tint(&mut bk, &mut fg, c_stop()); }
                        else if v == "私人" { tint(&mut bk, &mut fg, c_run()); }
                        else if v == "內部" { tint(&mut bk, &mut fg, t.accent); }
                    }
                    (f, bk, fg)
                });
                cd.clrTextBk = bk;
                cd.clrText = fg;
                SelectObject(cd.nmcd.hdc, font as _);
                return CDRF_NEWFONT as LRESULT;
            }
            _ => return CDRF_DODEFAULT as LRESULT,
        }
    }

    if id_from == IDC_HIST_LIST && code == LVN_KEYDOWN {
        let kd = &*(l as *const NMLVKEYDOWN);
        if kd.wVKey == VK_DELETE {
            delete_history();
            refresh_history();
        }
        return 0;
    }

    if id_from == IDC_HIST_LIST && code == NM_RCLICK {
        let ia = &*(l as *const NMITEMACTIVATE);
        let h_hist = UI.with(|u| u.borrow().h_hist);
        let mut hti: LVHITTESTINFO = std::mem::zeroed();
        hti.pt = ia.ptAction;
        if lv_subitem_hittest(h_hist, &mut hti) < 0 || hti.iItem < 0 {
            return 0;
        }
        let mn = CreatePopupMenu();
        let items = vec![to_wide("複製到指定路徑…")];
        show_menu_theme(mn, &items, &[1]);
        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        let c = TrackPopupMenu(mn, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, h, null());
        DestroyMenu(mn);
        if c == 1 {
            copy_history(Some(hti.iItem));
        }
        return 0;
    }

    if id_from == IDC_HIST_LIST && code == LVN_COLUMNCLICK {
        let c = (*(l as *const NMLISTVIEW)).iSubItem;
        UI.with(|u| {
            let mut u = u.borrow_mut();
            if c == u.h_col { u.h_asc = !u.h_asc; } else { u.h_col = c; u.h_asc = c != HCOL_WHEN; }
        });
        fill_history();
        return 0;
    }

    if id_from == IDC_LIST && code == LVN_COLUMNCLICK {
        let c = (*(l as *const NMLISTVIEW)).iSubItem;
        if !matches!(c, COL_NAME | COL_VIS | COL_REL | COL_PUSHED) {
            return 0;
        }
        UI.with(|u| {
            let mut u = u.borrow_mut();
            if c == u.r_col { u.r_asc = !u.r_asc; } else { u.r_col = c; u.r_asc = true; }
        });
        sort_repos();
        return 0;
    }

    if id_from == IDC_LIST && code == NM_DBLCLK {
        let ia = &*(l as *const NMITEMACTIVATE);
        let h_list = UI.with(|u| u.borrow().h_list);
        let mut hti: LVHITTESTINFO = std::mem::zeroed();
        hti.pt = ia.ptAction;
        if lv_subitem_hittest(h_list, &mut hti) < 0 || hti.iSubItem != COL_NAME || hti.iItem < 0 {
            return 0;
        }
        let valid = UI.with(|u| (hti.iItem as usize) < u.borrow().name_new.len());
        if !valid { return 0; }
        if G_RUN.load(Ordering::Relaxed) {
            msg_box(h, "作業進行中，請稍後再變更。", "提示", MB_ICONINFORMATION);
            return 0;
        }
        begin_edit(hti.iItem);
        return 0;
    }

    if id_from == IDC_LIST && code == NM_CLICK {
        let ia = &*(l as *const NMITEMACTIVATE);
        let h_list = UI.with(|u| u.borrow().h_list);
        let mut hti: LVHITTESTINFO = std::mem::zeroed();
        hti.pt = ia.ptAction;
        if lv_subitem_hittest(h_list, &mut hti) < 0 || hti.iItem < 0 {
            return 0;
        }
        let row = hti.iItem as usize;
        let len_ok = UI.with(|u| row < u.borrow().vis_new.len() && row < u.borrow().name_orig.len());
        if !len_ok { return 0; }

        let shift_range = UI.with(|u| {
            let mut u = u.borrow_mut();
            let from = u.anchor.clone();
            u.anchor = u.name_orig[row].clone();
            if (ia.uKeyFlags & LVKF_SHIFT) != 0 {
                let k = u.name_orig.iter().position(|x| x == &from).unwrap_or(row);
                if !from.is_empty() {
                    u.anchor = from;
                }
                return Some((k.min(row), k.max(row)));
            }
            None
        });
        if let Some((lo, hi)) = shift_range {
            for i in lo..=hi {
                lv_set_check_state(h_list, i as i32, true);
            }
            return 0;
        }
        if (ia.uKeyFlags & LVKF_CONTROL) != 0 {
            if (hti.flags & LVHT_ONITEMSTATEICON) == 0 {
                let cur = lv_get_check_state(h_list, hti.iItem);
                lv_set_check_state(h_list, hti.iItem, !cur);
            }
            return 0;
        }

        let orig = UI.with(|u| u.borrow().name_orig[row].clone());
        if hti.iSubItem == COL_WEB {
            shell_open(&format!("https://github.com/{}", orig));
            return 0;
        }
        if hti.iSubItem == COL_URL || hti.iSubItem == COL_COPY {
            let u_str = clone_url(&orig);
            let ok = copy_text(h, &u_str);
            log_msg(format!("{}{}", if ok { "✔ 已複製 Clone URL：" } else { "✘ 無法複製到剪貼簿：" }, u_str));
            show_tip(if ok { "✔ 已複製 Clone URL" } else { "✘ 無法複製到剪貼簿" });
            return 0;
        }
        if hti.iSubItem != COL_VIS { return 0; }
        if G_RUN.load(Ordering::Relaxed) {
            msg_box(h, "作業進行中，請稍後再變更。", "提示", MB_ICONINFORMATION);
            return 0;
        }
        let next_txt = UI.with(|u| {
            let mut u = u.borrow_mut();
            let v = &mut u.vis_new[row];
            if v != "公開" && v != "私人" { return None; }
            *v = if v == "公開" { "私人".to_string() } else { "公開".to_string() };
            Some(vis_cell(v))
        });
        if let Some(txt) = next_txt {
            lv_set_item_text(h_list, hti.iItem, COL_VIS, &txt);
        }
        return 0;
    }

    if (id_from == IDC_CR_V2 || id_from == IDC_CR_V3) && (code == NM_CLICK || code == NM_RETURN) {
        let nl = &*(l as *const NMLINK);
        let url = from_wide_slice(&nl.item.szUrl);
        shell_open(&url);
        return 0;
    }

    if (id_from == IDC_CR_V2 || id_from == IDC_CR_V3) && code == NM_CUSTOMDRAW {
        let cd = &*(l as *const NMCUSTOMDRAW);
        if cd.dwDrawStage == CDDS_PREPAINT { return CDRF_NOTIFYITEMDRAW as LRESULT; }
        if cd.dwDrawStage == CDDS_ITEMPREPAINT {
            let t = cur_theme();
            if windows_sys::Win32::Graphics::Gdi::GetTextColor(cd.hdc) != t.text {
                SetTextColor(cd.hdc, t.accent);
            }
            return CDRF_NEWFONT as LRESULT;
        }
        return CDRF_DODEFAULT as LRESULT;
    }

    if id_from == IDC_TAB && code == TCN_SELCHANGE {
        let sel = UI.with(|u| tab_get_cur_sel(u.borrow().h_tab));
        if sel >= 0 { show_page(sel as usize); }
    } else if id_from == IDC_SCH_TIME && code == DTN_DATETIMECHANGE {
        sch_changed();
    }
    0
}

unsafe fn handle_command(h: HWND, w: WPARAM) -> LRESULT {
    let id = loword(w) as i32;
    let notify_code = hiword(w) as u32;
    match id {
        IDC_THEME => {
            if notify_code == CBN_SELCHANGE {
                let h_theme = UI.with(|u| u.borrow().h_theme);
                let i = SendMessageW(h_theme, CB_GETCURSEL, 0, 0) as i32;
                if i >= 0 && (i as usize) < THEMES.len() {
                    UI.with(|u| u.borrow_mut().theme_idx = i as usize);
                    apply_theme();
                    save_theme();
                }
            }
        }
        IDC_OUT | IDC_GIT | IDC_GH | IDC_7Z | IDC_DAYS | IDC_KEEP => {
            if notify_code == EN_SETFOCUS || notify_code == EN_KILLFOCUS {
                InvalidateRect(h, null(), 0);
            }
        }
        IDC_REFRESH => {
            log_msg("取得專案清單…");
            let h_gh = UI.with(|u| u.borrow().h_gh);
            let gh = get_window_text(h_gh);
            thread::spawn(move || { check_auth(gh.clone()); list_repos(gh); });
        }
        IDC_CHECK => { check_env(true, false); }
        IDC_LOGIN => {
            if G_RUN.load(Ordering::Relaxed) {
                msg_box(h, "作業進行中，無法操作帳號。", "提示", MB_ICONINFORMATION);
                return 0;
            }
            if G_LOGGING.load(Ordering::Relaxed) {
                if msg_box(h, "GitHub 登入進行中，要取消本次登入嗎？", "取消登入", MB_YESNO | MB_ICONQUESTION) == IDYES {
                    G_CANCEL_LOGIN.store(true, Ordering::Relaxed);
                }
                return 0;
            }
            let h_gh = UI.with(|u| u.borrow().h_gh);
            let gh = get_window_text(h_gh);
            if G_AUTH_OK.load(Ordering::Relaxed) {
                let ac = accts();
                let pm = CreatePopupMenu();
                let mut items = vec![to_wide("新增帳號…")];
                let mut ids = vec![1usize];
                for (k, a) in ac.iter().enumerate() {
                    items.push(to_wide(&format!("登出 {}", a)));
                    ids.push(100 + k);
                }
                show_menu_theme(pm, &items, &ids);
                let mut br: RECT = std::mem::zeroed();
                GetWindowRect(GetDlgItem(h, IDC_LOGIN), &mut br);
                let c = TrackPopupMenu(pm, TPM_RETURNCMD | TPM_RIGHTBUTTON, br.left, br.bottom, 0, h, null());
                DestroyMenu(pm);
                if c >= 100 && ((c - 100) as usize) < ac.len() {
                    let acct = ac[(c - 100) as usize].clone();
                    if msg_box(h, &format!("確定要登出帳號 {}？登出後需重新授權才能備份該帳號的專案。", acct), "登出", MB_YESNO | MB_ICONQUESTION) == IDYES {
                        thread::spawn(move || logout(gh, acct));
                    }
                } else if c == 1 && check_env(false, false) {
                    thread::spawn(move || login(gh));
                }
                return 0;
            }
            if check_env(false, false) {
                thread::spawn(move || login(gh));
            }
        }
        IDC_ALL | IDC_NONE => {
            let h_list = UI.with(|u| u.borrow().h_list);
            let on = id == IDC_ALL;
            for i in 0..lv_get_item_count(h_list) {
                lv_set_check_state(h_list, i, on);
            }
        }
        IDC_START | IDC_SCH_NOW => { start_backup(false); }
        IDC_ENV_REFRESH => { start_env_scan(); }
        IDC_HIST_REFRESH => { refresh_history(); }
        IDC_HIST_ALL | IDC_HIST_NONE => {
            let h_hist = UI.with(|u| u.borrow().h_hist);
            let on = id == IDC_HIST_ALL;
            for i in 0..lv_get_item_count(h_hist) {
                lv_set_check_state(h_hist, i, on);
            }
        }
        IDC_HIST_DEL => { delete_history(); refresh_history(); }
        IDC_HIST_COPY => { copy_history(None); }
        IDC_HIST_OPEN => {
            let h_out = UI.with(|u| u.borrow().h_out);
            let out = get_window_text(h_out);
            let _ = fs::create_dir_all(&out);
            shell_open(&out);
        }
        IDC_SCH_EN => { sch_changed(); }
        IDC_AUTOSTART => { save_settings(); }
        IDC_SCH_FREQ | IDC_SCH_DAY => { if notify_code == CBN_SELCHANGE { sch_changed(); } }
        IDC_VIS_SET => {
            if G_RUN.load(Ordering::Relaxed) {
                msg_box(h, "作業進行中，請稍候再操作。", "提示", MB_ICONINFORMATION);
                return 0;
            }
            if UI.with(|u| !u.borrow().h_ed.is_null()) { edit_done(true); }
            let (todo, list, to_pub, h_gh, h_tab) = UI.with(|u| {
                let u = u.borrow();
                let mut todo = Vec::new();
                let mut list = String::new();
                let mut to_pub = false;
                for i in 0..u.vis_new.len() {
                    let dv = u.vis_new[i] != u.vis_orig[i];
                    let dn = u.name_new[i] != u.name_orig[i];
                    if !dv && !dn { continue; }
                    todo.push(RepoJob {
                        name: u.name_orig[i].clone(),
                        new_name: u.name_new[i].clone(),
                        vis: if dv { u.vis_new[i].clone() } else { String::new() },
                    });
                    list.push_str(&format!("\n    {}", u.name_orig[i]));
                    if dn { list.push_str(&format!(" → {}", u.name_new[i])); }
                    if dv {
                        list.push_str(&format!("（{} → {}）", u.vis_orig[i], u.vis_new[i]));
                        if u.vis_new[i] == "公開" { to_pub = true; }
                    }
                }
                (todo, list, to_pub, u.h_gh, u.h_tab)
            });
            let gh = get_window_text(h_gh);
            if todo.is_empty() {
                msg_box(h, "沒有待套用的變更。", "提示", MB_ICONINFORMATION);
                return 0;
            }
            let mut msg = format!("要套用以下變更嗎？\n{}", list);
            if to_pub {
                msg.push_str("\n\n公開後，任何人都能看到原始碼與完整提交歷史。");
            }
            if msg_box(h, &msg, "變更專案", MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2) != IDYES {
                return 0;
            }
            G_STOP.store(false, Ordering::Relaxed);
            set_busy(true);
            tab_set_cur_sel(h_tab, PG_LOG as i32);
            show_page(PG_LOG);
            log_msg(format!("開始套用變更：共 {} 個專案", todo.len()));
            thread::spawn(move || apply_jobs(gh, todo));
        }
        IDC_DEL => {
            if G_RUN.load(Ordering::Relaxed) {
                msg_box(h, "作業進行中，請稍候再操作。", "提示", MB_ICONINFORMATION);
                return 0;
            }
            if UI.with(|u| !u.borrow().h_ed.is_null()) { edit_done(true); }
            let (h_list, h_tab, h_gh, keep, name_orig) = UI.with(|u| {
                let u = u.borrow();
                (u.h_list, u.h_tab, u.h_gh, u.checked.clone(), u.name_orig.clone())
            });
            let gh = get_window_text(h_gh);
            let mut del = Vec::new();
            let mut list = String::new();
            let n = lv_get_item_count(h_list) as usize;
            for i in 0..n.min(name_orig.len()) {
                if lv_get_check_state(h_list, i as i32) {
                    del.push(name_orig[i].clone());
                    list.push_str(&format!("\n    {}", name_orig[i]));
                }
            }
            if del.is_empty() {
                msg_box(h, "請先勾選要刪除的專案。", "提示", MB_ICONINFORMATION);
                return 0;
            }
            if msg_box(
                h,
                &format!("即將從 GitHub 永久刪除以下專案：\n{}\n\n刪除後無法復原（含原始碼、議題、發行版）。\n建議先備份。\n\n確定要刪除嗎？", list),
                "刪除專案",
                MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
            ) != IDYES { return 0; }
            if msg_box(
                h,
                &format!("最後確認：永久刪除 {} 個專案，無法復原。\n\n仍要執行？", del.len()),
                "刪除專案",
                MB_YESNO | MB_ICONSTOP | MB_DEFBUTTON2,
            ) != IDYES { return 0; }

            let orig2 = UI.with(|u| {
                let mut u = u.borrow_mut();
                u.checked = keep.clone();
                u.name_orig.clone()
            });
            let n2 = lv_get_item_count(h_list) as usize;
            for i in 0..n2.min(orig2.len()) {
                lv_set_check_state(h_list, i as i32, has_i(&keep, &orig2[i]));
            }
            G_STOP.store(false, Ordering::Relaxed);
            set_busy(true);
            tab_set_cur_sel(h_tab, PG_LOG as i32);
            show_page(PG_LOG);
            log_msg(format!("開始刪除：共 {} 個專案", del.len()));
            thread::spawn(move || delete_jobs(gh, del));
        }
        IDC_REL => {
            if G_RUN.load(Ordering::Relaxed) {
                msg_box(h, "作業進行中，請稍候再操作。", "提示", MB_ICONINFORMATION);
                return 0;
            }
            let (h_list, h_tab, h_gh, h_out, name_orig, rel_map) = UI.with(|u| {
                let u = u.borrow();
                (u.h_list, u.h_tab, u.h_gh, u.h_out, u.name_orig.clone(), u.rel.clone())
            });
            let gh = get_window_text(h_gh);
            let out_dir = get_window_text(h_out);
            let mut pick = Vec::new();
            let mut list = String::new();
            let n = lv_get_item_count(h_list) as usize;
            for i in 0..n.min(name_orig.len()) {
                if lv_get_check_state(h_list, i as i32) {
                    if let Some(r) = rel_map.get(&name_orig[i]) {
                        if let Some(rest) = r.strip_prefix("有：") {
                            pick.push(name_orig[i].clone());
                            list.push_str(&format!("\n    {}（{}）", name_orig[i], rest));
                        }
                    }
                }
            }
            if pick.is_empty() {
                msg_box(h, "請先勾選「Release 執行檔」欄顯示「有」的專案。", "提示", MB_ICONINFORMATION);
                return 0;
            }
            let dir = Path::new(&out_dir).join("Release執行檔").to_string_lossy().to_string();
            if msg_box(
                h,
                &format!("要下載以下專案最新 Release 的執行檔嗎？\n{}\n\n存放位置：{}", list, dir),
                "下載 Release",
                MB_YESNO | MB_ICONQUESTION,
            ) != IDYES { return 0; }
            G_STOP.store(false, Ordering::Relaxed);
            set_busy(true);
            tab_set_cur_sel(h_tab, PG_LOG as i32);
            show_page(PG_LOG);
            log_msg(format!("開始下載 Release 執行檔：共 {} 個專案", pick.len()));
            thread::spawn(move || rel_download(gh, pick, dir));
        }
        IDC_STOP | IDC_STOP2 => {
            G_STOP.store(true, Ordering::Relaxed);
            log_msg("停止中…");
        }
        IDC_SAVE | IDC_SCH_SAVE => {
            save_settings();
            msg_box(h, "設定已儲存。", "提示", MB_ICONINFORMATION);
        }
        IDC_BROWSE_GIT | IDC_BROWSE_GH | IDC_BROWSE_7Z => {
            let ed = UI.with(|u| {
                let u = u.borrow();
                match id { IDC_BROWSE_GIT => u.h_git, IDC_BROWSE_GH => u.h_gh, _ => u.h_7z }
            });
            let mut p = [0u16; 260];
            let cur = to_wide(&get_window_text(ed));
            let n = cur.len().min(p.len() - 1);
            p[..n].copy_from_slice(&cur[..n]);
            let filter: Vec<u16> = "程式 (*.exe)\0*.exe\0所有檔案 (*.*)\0*.*\0\0".encode_utf16().collect();
            let title = to_wide("選擇執行檔");
            let mut of: OPENFILENAMEW = std::mem::zeroed();
            of.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
            of.hwndOwner = h;
            of.lpstrFile = p.as_mut_ptr();
            of.nMaxFile = p.len() as u32;
            of.lpstrFilter = filter.as_ptr();
            of.lpstrTitle = title.as_ptr();
            of.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;
            if GetOpenFileNameW(&mut of) != 0 {
                set_window_text(ed, &from_wide_slice(&p));
            }
        }
        IDC_BROWSE => {
            let mut p = [0u16; 260];
            let title = to_wide("選擇備份資料夾");
            let mut bi: BROWSEINFOW = std::mem::zeroed();
            bi.hwndOwner = h;
            bi.pszDisplayName = p.as_mut_ptr();
            bi.lpszTitle = title.as_ptr();
            bi.ulFlags = BIF_NEWDIALOGSTYLE | BIF_RETURNONLYFSDIRS;
            let pidl = SHBrowseForFolderW(&mut bi);
            if !pidl.is_null() {
                if SHGetPathFromIDListW(pidl, p.as_mut_ptr()) != 0 {
                    let h_out = UI.with(|u| u.borrow().h_out);
                    set_window_text(h_out, &from_wide_slice(&p));
                }
                CoTaskMemFree(pidl as _);
            }
        }
        _ => {}
    }
    0
}

fn main() {
    std::panic::set_hook(Box::new(|info| {
        let msg = format!("程式發生未預期錯誤：{}", info);
        log_to_file(&msg);
        unsafe {
            msg_box(null_mut(), &msg, "GitHub 專案備份工具 - 錯誤", MB_ICONERROR | MB_TOPMOST);
        }
    }));
    unsafe {
        let mtx_name = to_wide(r"Local\github_repo_backup_x64_SingleInstance");
        let h_mtx = CreateMutexW(null(), 1, mtx_name.as_ptr());
        if h_mtx.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
            let cls = to_wide("github_repo_backup_x64");
            let e = FindWindowW(cls.as_ptr(), null());
            if !e.is_null() {
                PostMessageW(e, WM_TRAY, 0, WM_LBUTTONDBLCLK as LPARAM);
                if IsWindowVisible(e) != 0 {
                    if IsIconic(e) != 0 { ShowWindow(e, SW_RESTORE); }
                    SetForegroundWindow(e);
                }
            }
            if !h_mtx.is_null() { CloseHandle(h_mtx); }
            msg_box(
                null_mut(),
                "程式已在執行中，不可同時開啟多個。\n已為你切換到既有視窗（若在系統匣，請從系統匣開啟）。",
                "GitHub 專案備份工具",
                MB_ICONINFORMATION | MB_TOPMOST,
            );
            return;
        }

        if let Ok(exe) = std::env::current_exe() {
            let ini = exe.with_extension("xml");
            if let Some(parent) = exe.parent() {
                let old = parent.join("backup_settings.xml");
                if old.exists() && !ini.exists() {
                    let _ = fs::rename(&old, &ini);
                }
            }
            set_ini_path(ini);
        }

        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        G_DPI.store(GetDpiForSystem(), Ordering::Relaxed);

        let gsi = GdiplusStartupInput {
            GdiplusVersion: 1,
            DebugEventCallback: 0,
            SuppressBackgroundThread: 0,
            SuppressExternalCodecs: 0,
        };
        let mut gdip = 0usize;
        GdiplusStartup(&mut gdip, &gsi, null_mut());

        let hi = GetModuleHandleW(null());
        let cls = to_wide("github_repo_backup_x64");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hi,
            lpszClassName: cls.as_ptr(),
            hIcon: LoadIconW(hi, make_int_resource(1)),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);

        let title = to_wide("GitHub 專案備份工具");
        let w = CreateWindowExW(
            0,
            cls.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            s(1020),
            s(600),
            null_mut(),
            null_mut(),
            hi,
            null(),
        );

        let start_in_tray = std::env::args().any(|a| a.eq_ignore_ascii_case("/tray"));
        if start_in_tray && G_SCH_EN.load(Ordering::Relaxed) {
            tray_add();
        } else {
            ShowWindow(w, SW_SHOW);
        }

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        for _ in 0..40 {
            if G_BG_THREADS.load(Ordering::Relaxed) <= 0 {
                break;
            }
            Sleep(50);
        }
        if gdip != 0 {
            GdiplusShutdown(gdip);
        }
        CloseHandle(h_mtx);
    }
}
