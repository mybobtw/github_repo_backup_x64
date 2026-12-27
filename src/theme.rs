use std::cell::Cell;
use std::ptr::{null, null_mut};

use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateDIBSection, CreateFontW,
    CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint, ExcludeClipRect, FillRect,
    FrameRect, GdiFlush, GetStockObject, GetTextExtentPoint32W, GetWindowDC, InvalidateRect,
    MapWindowPoints, OffsetRect, RedrawWindow, ReleaseDC, SelectObject, SetBkColor, SetBkMode,
    SetTextColor, SetViewportOrgEx, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CLEARTYPE_QUALITY,
    DEFAULT_CHARSET, DIB_RGB_COLORS, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT,
    DT_SINGLELINE, DT_VCENTER, FW_BOLD, FW_NORMAL, HDC, HFONT, PAINTSTRUCT, RDW_ALLCHILDREN,
    RDW_ERASE, RDW_FRAME, RDW_INVALIDATE, SRCCOPY, TRANSPARENT, WHITE_BRUSH,
};
use windows_sys::Win32::Graphics::GdiPlus::{
    ColorAdjustTypeBitmap, FillModeAlternate, GdipAddPathArc, GdipClosePathFigure,
    GdipCreateBitmapFromResource, GdipCreateBitmapFromScan0, GdipCreateFromHDC,
    GdipCreateHICONFromBitmap, GdipCreateImageAttributes, GdipCreatePath, GdipCreatePen1,
    GdipCreateSolidFill, GdipDeleteBrush, GdipDeleteGraphics, GdipDeletePath, GdipDeletePen,
    GdipDisposeImage, GdipDisposeImageAttributes, GdipDrawImageRectRectI, GdipDrawLines,
    GdipDrawPath, GdipFillPath, GdipGetImageHeight, GdipGetImageWidth,
    GdipGetImageGraphicsContext, GdipSetImageAttributesColorKeys, GdipSetInterpolationMode,
    GdipSetSmoothingMode, GpBitmap, GpBrush, GpGraphics, GpImage, GpImageAttributes, GpPath,
    GpPen, GpSolidFill, InterpolationModeHighQualityBicubic, PointF, SmoothingModeAntiAlias,
    UnitPixel,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemServices::MK_LBUTTON;
use windows_sys::Win32::UI::Controls::{
    GetComboBoxInfo, ImageList_Create, ImageList_Destroy, ImageList_ReplaceIcon, SetWindowTheme,
    BST_CHECKED, CDDS_ITEMPREPAINT, CDDS_POSTPAINT, CDDS_PREPAINT, CDIS_SELECTED, CDRF_DODEFAULT,
    CDRF_NOTIFYITEMDRAW, CDRF_NOTIFYPOSTPAINT, CDRF_SKIPDEFAULT, COMBOBOXINFO, DRAWITEMSTRUCT,
    HDI_FORMAT, HDI_TEXT, HDHITTESTINFO, HDITEMW, HDM_HITTEST, HDF_SORTDOWN, HDF_SORTUP,
    HHT_ONHEADER, HIMAGELIST, ILC_COLOR, ILC_COLOR32, LVSIL_SMALL, LVSIL_STATE, LVS_EX_CHECKBOXES,
    NMCUSTOMDRAW, NMHDR, NM_CUSTOMDRAW, ODS_COMBOBOXEDIT, ODS_DISABLED, ODS_FOCUS, ODS_GRAYED,
    ODS_NOFOCUSRECT, ODS_SELECTED, ODT_COMBOBOX, ODT_MENU, ODT_STATIC, TCHITTESTINFO,
    WM_MOUSELEAVE,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, IsWindowEnabled, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, DestroyIcon, EnumChildWindows, GetClientRect, GetCursorPos, GetDlgCtrlID,
    GetDlgItem, GetPropW, GetWindowRect, IsWindow, IsWindowVisible, LoadImageW, RemovePropW,
    SendMessageW, SetMenuInfo, SetPropW, SetWindowPos, BM_GETCHECK, BM_GETSTATE, BM_SETCHECK,
    BM_SETSTATE, BST_PUSHED, CB_GETCURSEL, CB_GETDROPPEDSTATE, CB_GETLBTEXT, CB_GETLBTEXTLEN,
    CB_SETCURSEL, CB_SETITEMHEIGHT, CB_SHOWDROPDOWN, HMENU, IMAGE_ICON, MENUINFO, MF_OWNERDRAW,
    MIM_BACKGROUND, STM_SETICON, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_NOZORDER, WM_CAPTURECHANGED, WM_CTLCOLOREDIT, WM_DPICHANGED_AFTERPARENT, WM_ENABLE,
    WM_ERASEBKGND, WM_KEYDOWN, WM_KEYUP, WM_KILLFOCUS, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCDESTROY, WM_NCPAINT, WM_NOTIFY, WM_PAINT,
    WM_SETFOCUS, WM_SETFONT, WM_SETTEXT, WM_SYSCOLORCHANGE, WM_THEMECHANGED, WM_UPDATEUISTATE,
};

const CLR_NONE: COLORREF = 0xFFFF_FFFF;

use crate::state::*;
use crate::winapi_ext::*;

// ---------- 佈景主題色票表 ----------
pub struct Theme {
    pub name: &'static str,
    pub is_dark: bool,
    pub bg: COLORREF,
    pub card: COLORREF,
    pub border: COLORREF,
    pub text: COLORREF,
    pub sub: COLORREF,
    pub accent: COLORREF,
    pub tab: [COLORREF; PG_COUNT],
    pub primary: COLORREF,
    pub teal: COLORREF,
    pub purple: COLORREF,
    pub pink: COLORREF,
    pub slate: COLORREF,
}

pub const LOGO_PLATE: COLORREF = rgb(240, 240, 240);

pub const THEMES: &[Theme] = &[
    Theme {
        name: "清爽辦公（淺）", is_dark: false,
        bg: rgb(0xF4, 0xF6, 0xF9), card: rgb(0xFF, 0xFF, 0xFF), border: rgb(0xCB, 0xD5, 0xE1),
        text: rgb(0x1E, 0x29, 0x3B), sub: rgb(0x47, 0x55, 0x69), accent: rgb(0x25, 0x63, 0xEB),
        tab: [rgb(0x25, 0x63, 0xEB), rgb(0x0D, 0x7A, 0x5F), rgb(0xB4, 0x53, 0x09), rgb(0x7E, 0x3A, 0xA0), rgb(0x0E, 0x74, 0x90), rgb(0xB2, 0x3A, 0x48), rgb(0x57, 0x63, 0x78)],
        primary: rgb(0x25, 0x63, 0xEB), teal: rgb(0x08, 0x7E, 0x8B), purple: rgb(0x7C, 0x3A, 0xED), pink: rgb(0xBE, 0x18, 0x5D), slate: rgb(0x64, 0x74, 0x8B),
    },
    Theme {
        name: "護眼紙張（淺）", is_dark: false,
        bg: rgb(0xF5, 0xF3, 0xEF), card: rgb(0xFF, 0xFF, 0xFF), border: rgb(0xCB, 0xD5, 0xE1),
        text: rgb(0x29, 0x25, 0x24), sub: rgb(0x57, 0x53, 0x4E), accent: rgb(0x0F, 0x76, 0x6E),
        tab: [rgb(0x0F, 0x76, 0x6E), rgb(0x4D, 0x7C, 0x0F), rgb(0xB4, 0x53, 0x09), rgb(0x86, 0x46, 0x9C), rgb(0x03, 0x69, 0xA1), rgb(0xAA, 0x3E, 0x3E), rgb(0x78, 0x64, 0x54)],
        primary: rgb(0x0F, 0x76, 0x6E), teal: rgb(0x03, 0x69, 0xA1), purple: rgb(0x6D, 0x4C, 0x96), pink: rgb(0x9D, 0x3E, 0x62), slate: rgb(0x78, 0x71, 0x6C),
    },
    Theme {
        name: "極簡冷灰（淺）", is_dark: false,
        bg: rgb(0xEE, 0xF2, 0xF6), card: rgb(0xFF, 0xFF, 0xFF), border: rgb(0xCB, 0xD5, 0xE1),
        text: rgb(0x0F, 0x17, 0x2A), sub: rgb(0x47, 0x55, 0x69), accent: rgb(0x02, 0x84, 0xC7),
        tab: [rgb(0x02, 0x84, 0xC7), rgb(0x33, 0x78, 0x64), rgb(0xA1, 0x62, 0x07), rgb(0x63, 0x66, 0xF1), rgb(0x15, 0x5E, 0x75), rgb(0x9F, 0x46, 0x5A), rgb(0x47, 0x55, 0x69)],
        primary: rgb(0x02, 0x84, 0xC7), teal: rgb(0x0D, 0x7A, 0x5F), purple: rgb(0x5B, 0x5C, 0xBE), pink: rgb(0xA2, 0x3E, 0x76), slate: rgb(0x64, 0x74, 0x8B),
    },
    Theme {
        name: "晨霧鼠尾草（淺）", is_dark: false,
        bg: rgb(0xF2, 0xF6, 0xF4), card: rgb(0xFF, 0xFF, 0xFF), border: rgb(0xCB, 0xD5, 0xE1),
        text: rgb(0x1B, 0x2B, 0x25), sub: rgb(0x4A, 0x61, 0x58), accent: rgb(0x05, 0x96, 0x69),
        tab: [rgb(0x05, 0x96, 0x69), rgb(0x2F, 0x66, 0x90), rgb(0xA1, 0x62, 0x07), rgb(0x7E, 0x3A, 0xA0), rgb(0x0E, 0x74, 0x90), rgb(0xA8, 0x47, 0x5A), rgb(0x5B, 0x6B, 0x63)],
        primary: rgb(0x2F, 0x66, 0x90), teal: rgb(0x0E, 0x74, 0x90), purple: rgb(0x6D, 0x5B, 0xA8), pink: rgb(0xA8, 0x45, 0x6F), slate: rgb(0x64, 0x74, 0x8B),
    },
    Theme {
        name: "溫潤砂岩（淺）", is_dark: false,
        bg: rgb(0xF8, 0xF4, 0xF0), card: rgb(0xFF, 0xFF, 0xFF), border: rgb(0xD6, 0xD3, 0xD1),
        text: rgb(0x2E, 0x23, 0x1C), sub: rgb(0x61, 0x52, 0x47), accent: rgb(0xC2, 0x41, 0x0C),
        tab: [rgb(0xC2, 0x41, 0x0C), rgb(0x4D, 0x7C, 0x0F), rgb(0x0F, 0x76, 0x6E), rgb(0x7E, 0x3A, 0xA0), rgb(0x03, 0x69, 0xA1), rgb(0x9F, 0x1D, 0x5A), rgb(0x6B, 0x5E, 0x54)],
        primary: rgb(0x2F, 0x66, 0x90), teal: rgb(0x0F, 0x76, 0x6E), purple: rgb(0x7C, 0x4D, 0xA0), pink: rgb(0x9F, 0x1D, 0x5A), slate: rgb(0x78, 0x71, 0x6C),
    },
    Theme {
        name: "霧面薰衣（淺）", is_dark: false,
        bg: rgb(0xF5, 0xF3, 0xF8), card: rgb(0xFF, 0xFF, 0xFF), border: rgb(0xCB, 0xD5, 0xE1),
        text: rgb(0x24, 0x1E, 0x30), sub: rgb(0x57, 0x4D, 0x68), accent: rgb(0x6D, 0x28, 0xD9),
        tab: [rgb(0x6D, 0x28, 0xD9), rgb(0x0D, 0x7A, 0x5F), rgb(0xB4, 0x53, 0x09), rgb(0x2F, 0x66, 0x90), rgb(0x0E, 0x74, 0x90), rgb(0xB2, 0x3A, 0x48), rgb(0x63, 0x5B, 0x78)],
        primary: rgb(0x6D, 0x28, 0xD9), teal: rgb(0x08, 0x7E, 0x8B), purple: rgb(0x2F, 0x5F, 0xB3), pink: rgb(0xBE, 0x18, 0x5D), slate: rgb(0x6B, 0x64, 0x80),
    },
    Theme {
        name: "沉穩石墨（深）", is_dark: true,
        bg: rgb(0x1E, 0x22, 0x2A), card: rgb(0x28, 0x2C, 0x34), border: rgb(0x3E, 0x41, 0x48),
        text: rgb(0xE2, 0xE8, 0xF0), sub: rgb(0x94, 0xA3, 0xB8), accent: rgb(0x38, 0xBD, 0xF8),
        tab: [rgb(0x38, 0xBD, 0xF8), rgb(0x5E, 0xC8, 0xA8), rgb(0xE8, 0xA2, 0x5C), rgb(0xC4, 0xA1, 0xF0), rgb(0x5F, 0xC4, 0xD8), rgb(0xF0, 0x92, 0xA0), rgb(0xA3, 0xB1, 0xC6)],
        primary: rgb(0x38, 0xBD, 0xF8), teal: rgb(0x5F, 0xC4, 0xD8), purple: rgb(0xC4, 0xA1, 0xF0), pink: rgb(0xF0, 0x92, 0xC0), slate: rgb(0xA3, 0xB1, 0xC6),
    },
    Theme {
        name: "柔和深綠（深）", is_dark: true,
        bg: rgb(0x1A, 0x20, 0x1E), card: rgb(0x23, 0x2B, 0x28), border: rgb(0x39, 0x40, 0x3E),
        text: rgb(0xE2, 0xEC, 0xE9), sub: rgb(0x9B, 0xB0, 0xA8), accent: rgb(0x34, 0xD3, 0x99),
        tab: [rgb(0x34, 0xD3, 0x99), rgb(0xB8, 0xCC, 0x6A), rgb(0xE8, 0xA2, 0x5C), rgb(0xC4, 0xA1, 0xF0), rgb(0x5F, 0xC4, 0xD8), rgb(0xF0, 0x92, 0xA0), rgb(0xA3, 0xB1, 0xC6)],
        primary: rgb(0x7C, 0xB7, 0xF5), teal: rgb(0x5F, 0xC4, 0xD8), purple: rgb(0xC4, 0xA1, 0xF0), pink: rgb(0xF0, 0x92, 0xC0), slate: rgb(0xA3, 0xB1, 0xC6),
    },
    Theme {
        name: "午夜深藍（深）", is_dark: true,
        bg: rgb(0x14, 0x1B, 0x29), card: rgb(0x1D, 0x27, 0x3B), border: rgb(0x34, 0x3D, 0x4F),
        text: rgb(0xE2, 0xE8, 0xF0), sub: rgb(0x94, 0xA3, 0xB8), accent: rgb(0x60, 0xA5, 0xFA),
        tab: [rgb(0x60, 0xA5, 0xFA), rgb(0x5E, 0xC8, 0xA8), rgb(0xE8, 0xA2, 0x5C), rgb(0xC4, 0xA1, 0xF0), rgb(0x5F, 0xC4, 0xD8), rgb(0xF0, 0x92, 0xA0), rgb(0xA3, 0xB1, 0xC6)],
        primary: rgb(0x60, 0xA5, 0xFA), teal: rgb(0x5F, 0xC4, 0xD8), purple: rgb(0xC4, 0xA1, 0xF0), pink: rgb(0xF0, 0x92, 0xC0), slate: rgb(0xA3, 0xB1, 0xC6),
    },
    Theme {
        name: "暖炭琥珀（深）", is_dark: true,
        bg: rgb(0x1F, 0x1D, 0x1B), card: rgb(0x2A, 0x27, 0x24), border: rgb(0x3F, 0x3D, 0x3A),
        text: rgb(0xEF, 0xEC, 0xE6), sub: rgb(0xA8, 0xA2, 0x9E), accent: rgb(0xF5, 0x9E, 0x0B),
        tab: [rgb(0xF5, 0x9E, 0x0B), rgb(0x5E, 0xC8, 0xA8), rgb(0xB8, 0xCC, 0x6A), rgb(0xC4, 0xA1, 0xF0), rgb(0x5F, 0xC4, 0xD8), rgb(0xF0, 0x92, 0xA0), rgb(0xBE, 0xB4, 0xA8)],
        primary: rgb(0x7C, 0xB7, 0xF5), teal: rgb(0x5F, 0xC4, 0xD8), purple: rgb(0xC4, 0xA1, 0xF0), pink: rgb(0xF0, 0x92, 0xC0), slate: rgb(0xA3, 0xB1, 0xC6),
    },
];

thread_local! {
    static ROWS_IL: Cell<HIMAGELIST> = const { Cell::new(0) };
    static LOGO_BMP: Cell<*mut GpBitmap> = const { Cell::new(null_mut()) };
}

pub fn cur_theme() -> &'static Theme {
    let idx = UI.with(|u| u.borrow().theme_idx);
    &THEMES[idx.min(THEMES.len() - 1)]
}

pub fn c_run() -> COLORREF {
    if cur_theme().is_dark { rgb(0x4A, 0xDE, 0x80) } else { rgb(0x16, 0xA3, 0x4A) }
}
pub fn c_warn() -> COLORREF {
    if cur_theme().is_dark { rgb(0xFB, 0xBF, 0x24) } else { rgb(0xD9, 0x77, 0x06) }
}
pub fn c_stop() -> COLORREF {
    if cur_theme().is_dark { rgb(0xF8, 0x71, 0x71) } else { rgb(0xDC, 0x26, 0x26) }
}

pub fn on_color(c: COLORREF) -> COLORREF {
    let lin = |v: u8| {
        let x = v as f64 / 255.0;
        if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
    };
    let y = 0.2126 * lin(get_r(c)) + 0.7152 * lin(get_g(c)) + 0.0722 * lin(get_b(c));
    if y > 0.30 { rgb(17, 17, 17) } else { rgb(255, 255, 255) }
}

pub fn mix(a: COLORREF, b: COLORREF, pct: i32) -> COLORREF {
    let q = 100 - pct;
    rgb(
        ((get_r(a) as i32 * pct + get_r(b) as i32 * q) / 100) as u8,
        ((get_g(a) as i32 * pct + get_g(b) as i32 * q) / 100) as u8,
        ((get_b(a) as i32 * pct + get_b(b) as i32 * q) / 100) as u8,
    )
}

pub fn btn_color(id: i32) -> COLORREF {
    let t = cur_theme();
    match id {
        IDC_START | IDC_SCH_NOW => c_run(),
        IDC_STOP | IDC_STOP2 | IDC_DEL | IDC_HIST_DEL => c_stop(),
        IDC_VIS_SET | IDC_SAVE | IDC_SCH_SAVE => c_warn(),
        IDC_ALL | IDC_HIST_ALL | IDC_CHECK | IDC_ENV_REFRESH => t.teal,
        IDC_BROWSE | IDC_BROWSE_GIT | IDC_BROWSE_GH | IDC_BROWSE_7Z | IDC_REL | IDC_HIST_COPY => t.purple,
        IDC_LOGIN => t.pink,
        IDC_NONE | IDC_HIST_NONE | IDC_HIST_OPEN => t.slate,
        _ => t.primary,
    }
}

fn state_color(c: COLORREF, hot: bool, down: bool, disabled: bool) -> COLORREF {
    let t = cur_theme();
    if disabled {
        mix(c, t.card, 30)
    } else if down {
        mix(c, rgb(0, 0, 0), 72)
    } else if hot {
        mix(c, if t.is_dark { rgb(255, 255, 255) } else { rgb(0, 0, 0) }, 87)
    } else {
        c
    }
}

unsafe fn is_hot(h: HWND) -> bool {
    let k = to_wide("hot");
    !GetPropW(h, k.as_ptr()).is_null()
}

pub unsafe fn fill_rect_color(dc: HDC, r: RECT, c: COLORREF) {
    let b = CreateSolidBrush(c);
    FillRect(dc, &r, b);
    DeleteObject(b as _);
}

unsafe fn round_gp(g: *mut GpGraphics, r: RECT, rad: i32, fill: COLORREF, edge: COLORREF) {
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    let x = r.left as f32 + 0.5;
    let y = r.top as f32 + 0.5;
    let w = (r.right - r.left - 1).max(1) as f32;
    let h = (r.bottom - r.top - 1).max(1) as f32;
    let d = ((rad * 2) as f32).min(w).min(h);
    let mut path: *mut GpPath = null_mut();
    if GdipCreatePath(FillModeAlternate, &mut path) != 0 || path.is_null() {
        return;
    }
    GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
    GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
    GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
    GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
    GdipClosePathFigure(path);

    let mut br: *mut GpSolidFill = null_mut();
    if GdipCreateSolidFill(argb(255, fill), &mut br) == 0 && !br.is_null() {
        GdipFillPath(g, br as *mut GpBrush, path);
        GdipDeleteBrush(br as *mut GpBrush);
    }
    if edge != CLR_NONE {
        let mut pen: *mut GpPen = null_mut();
        if GdipCreatePen1(argb(255, edge), 1.0, UnitPixel, &mut pen) == 0 && !pen.is_null() {
            GdipDrawPath(g, pen, path);
            GdipDeletePen(pen);
        }
    }
    GdipDeletePath(path);
}

pub unsafe fn round_dc(dc: HDC, r: RECT, rad: i32, fill: COLORREF, edge: COLORREF) {
    let mut g: *mut GpGraphics = null_mut();
    if GdipCreateFromHDC(dc, &mut g) == 0 && !g.is_null() {
        round_gp(g, r, rad, fill, edge);
        GdipDeleteGraphics(g);
    }
}

pub unsafe fn draw_text_line(dc: HDC, s_txt: &str, mut r: RECT, f: HFONT, c: COLORREF, fmt: u32) {
    let of = SelectObject(dc, f as _);
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, c);
    let w = to_wide(s_txt);
    DrawTextW(dc, w.as_ptr(), -1, &mut r, fmt | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
    SelectObject(dc, of);
}

pub unsafe fn buffered<F: FnOnce(HDC)>(dc: HDC, r: RECT, draw: F) {
    let w = (r.right - r.left).max(1);
    let h = (r.bottom - r.top).max(1);
    let m = CreateCompatibleDC(dc);
    let b = CreateCompatibleBitmap(dc, w, h);
    let ob = SelectObject(m, b as _);
    SetViewportOrgEx(m, -r.left, -r.top, null_mut());
    draw(m);
    BitBlt(dc, r.left, r.top, r.right - r.left, r.bottom - r.top, m, r.left, r.top, SRCCOPY);
    SelectObject(m, ob);
    DeleteObject(b as _);
    DeleteDC(m);
}

unsafe fn inflate_rect(r: &mut RECT, dx: i32, dy: i32) {
    r.left -= dx;
    r.right += dx;
    r.top -= dy;
    r.bottom += dy;
}

pub unsafe fn draw_item(d: &DRAWITEMSTRUCT) {
    let r = d.rcItem;
    let t = cur_theme();
    let (h_font, h_bold, h_title, h_mono_b) = UI.with(|u| {
        let u = u.borrow();
        (u.h_font, u.h_bold, u.h_title, u.h_mono_b)
    });

    if d.CtlType == ODT_MENU {
        let off = (d.itemState & (ODS_GRAYED | ODS_DISABLED)) != 0;
        let hot = !off && (d.itemState & ODS_SELECTED) != 0;
        fill_rect_color(d.hDC, r, t.card);
        if hot {
            let mut inn = r;
            inflate_rect(&mut inn, -s(3), -s(1));
            round_dc(d.hDC, inn, s(6), t.accent, CLR_NONE);
        }
        let mut tr = r;
        tr.left += s(14);
        let label = from_wide_ptr(d.itemData as *const u16);
        let fg = if off { mix(t.sub, t.card, 50) } else if hot { on_color(t.accent) } else { t.text };
        draw_text_line(d.hDC, &label, tr, h_font, fg, DT_LEFT);
        return;
    }

    if d.CtlType == ODT_STATIC {
        fill_rect_color(d.hDC, r, t.card);
        let txt = get_window_text(d.hwndItem);
        let chars: Vec<char> = txt.chars().collect();
        let mut cur_r = r;
        let mut i = 0;
        while i < chars.len() {
            let is_ascii = chars[i].is_ascii();
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_ascii() == is_ascii {
                j += 1;
            }
            let run: String = chars[i..j].iter().collect();
            let f = if is_ascii { h_mono_b } else { h_title };
            let of = SelectObject(d.hDC, f as _);
            let w = to_wide(&run);
            let mut sz = SIZE { cx: 0, cy: 0 };
            GetTextExtentPoint32W(d.hDC, w.as_ptr(), (w.len() - 1) as i32, &mut sz);
            SelectObject(d.hDC, of);
            draw_text_line(d.hDC, &run, cur_r, f, t.text, DT_LEFT);
            cur_r.left += sz.cx;
            i = j;
        }
        return;
    }

    if d.CtlType == ODT_COMBOBOX {
        if (d.itemState & ODS_COMBOBOXEDIT) != 0 {
            InvalidateRect(d.hwndItem, null(), 0);
            return;
        }
        let sel = (d.itemState & ODS_SELECTED) != 0;
        fill_rect_color(d.hDC, r, if sel { t.accent } else { t.card });
        let mut buf = [0u16; 64];
        if (d.itemID as i32) >= 0 {
            let len = SendMessageW(d.hwndItem, CB_GETLBTEXTLEN, d.itemID as WPARAM, 0);
            if len >= 0 && (len as usize) < buf.len() {
                SendMessageW(d.hwndItem, CB_GETLBTEXT, d.itemID as WPARAM, buf.as_mut_ptr() as LPARAM);
            }
        }
        let label = from_wide_slice(&buf);
        let mut tr = r;
        tr.left += s(10);
        draw_text_line(d.hDC, &label, tr, h_font, if sel { on_color(t.accent) } else { t.text }, DT_LEFT);
        return;
    }

    buffered(d.hDC, r, |dc| {
        let txt = get_window_text(d.hwndItem);
        let off = (d.itemState & ODS_DISABLED) != 0;
        let down = (d.itemState & ODS_SELECTED) != 0;
        let base = btn_color(d.CtlID as i32);
        let bg = state_color(base, is_hot(d.hwndItem), down, off);
        fill_rect_color(dc, r, if d.CtlID as i32 == IDC_LOGIN { t.bg } else { t.card });
        round_dc(dc, r, s(8), bg, CLR_NONE);
        if (d.itemState & ODS_FOCUS) != 0 && (d.itemState & ODS_NOFOCUSRECT) == 0 {
            let mut inn = r;
            inflate_rect(&mut inn, -s(3), -s(3));
            round_dc(dc, inn, s(6), bg, on_color(base));
        }
        let fg = if off { mix(t.sub, bg, 70) } else { on_color(base) };
        draw_text_line(dc, &txt, r, h_bold, fg, DT_CENTER);
    });
}

// 按鈕、核取方塊、下拉選單共用：追蹤懸停並自繪
pub unsafe extern "system" fn ctl_proc(
    h: HWND,
    m: u32,
    w: WPARAM,
    l: LPARAM,
    kind: usize,
    _ref: usize,
) -> LRESULT {
    let k_hot = to_wide("hot");
    if m == WM_MOUSEMOVE && !is_hot(h) {
        SetPropW(h, k_hot.as_ptr(), 1usize as _);
        let mut tme = TRACKMOUSEEVENT {
            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: h,
            dwHoverTime: 0,
        };
        TrackMouseEvent(&mut tme);
        InvalidateRect(h, null(), 0);
    }
    if m == WM_MOUSELEAVE {
        RemovePropW(h, k_hot.as_ptr());
        InvalidateRect(h, null(), 0);
    }
    if m == WM_NCDESTROY {
        RemovePropW(h, k_hot.as_ptr());
        RemoveWindowSubclass(h, Some(ctl_proc), kind);
    }
    if kind == 1 {
        return DefSubclassProc(h, m, w, l);
    }
    if m == WM_ERASEBKGND {
        return 1;
    }
    if m == WM_PAINT {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let pdc = BeginPaint(h, &mut ps);
        let mut r: RECT = std::mem::zeroed();
        GetClientRect(h, &mut r);
        let t = cur_theme();
        let (h_font, h_bold) = UI.with(|u| {
            let u = u.borrow();
            (u.h_font, u.h_bold)
        });
        buffered(pdc, r, |dc| {
            let off = IsWindowEnabled(h) == 0;
            let hot = is_hot(h);
            let focus = GetFocus() == h;
            fill_rect_color(dc, r, if GetDlgCtrlID(h) == IDC_THEME { t.bg } else { t.card });
            let fg = if off { mix(t.sub, t.card, 50) } else { t.text };
            if kind == 2 {
                let on = SendMessageW(h, BM_GETCHECK, 0, 0) as u32 == BST_CHECKED;
                let down = (SendMessageW(h, BM_GETSTATE, 0, 0) as u32 & BST_PUSHED) != 0;
                let k = s(18);
                let top = (r.bottom - k) / 2;
                let bx = RECT { left: 0, top, right: k, bottom: top + k };
                let face = if on {
                    state_color(t.accent, hot, down, off)
                } else if off {
                    t.bg
                } else if down {
                    mix(t.accent, t.card, 28)
                } else if hot {
                    mix(t.accent, t.card, 12)
                } else {
                    t.card
                };
                let edge = if on {
                    face
                } else if (hot || focus) && !off {
                    t.accent
                } else {
                    mix(t.sub, t.card, 55)
                };
                round_dc(dc, bx, s(4), face, edge);
                if on {
                    draw_text_line(dc, "✓", bx, h_bold, on_color(t.accent), DT_CENTER);
                }
                let txt = get_window_text(h);
                let mut tr = r;
                tr.left = k + s(8);
                draw_text_line(dc, &txt, tr, h_font, fg, DT_LEFT);
            } else {
                let open = SendMessageW(h, CB_GETDROPPEDSTATE, 0, 0) != 0;
                let face = if off {
                    t.bg
                } else if open {
                    mix(t.accent, t.card, 20)
                } else if hot {
                    mix(t.accent, t.card, 8)
                } else {
                    t.card
                };
                let edge = if (hot || open || focus) && !off { t.accent } else { t.border };
                round_dc(dc, r, s(8), face, edge);
                let mut buf = [0u16; 64];
                let i = SendMessageW(h, CB_GETCURSEL, 0, 0) as i32;
                if i >= 0 {
                    let len = SendMessageW(h, CB_GETLBTEXTLEN, i as WPARAM, 0);
                    if len >= 0 && (len as usize) < buf.len() {
                        SendMessageW(h, CB_GETLBTEXT, i as WPARAM, buf.as_mut_ptr() as LPARAM);
                    }
                }
                let txt = from_wide_slice(&buf);
                let mut tr = r;
                tr.left += s(10);
                tr.right -= s(24);
                draw_text_line(dc, &txt, tr, h_font, fg, DT_LEFT | DT_END_ELLIPSIS);
                let mut ar = r;
                ar.left = r.right - s(26);
                draw_text_line(dc, "▾", ar, h_bold, if off { fg } else { t.sub }, DT_CENTER);
            }
        });
        EndPaint(h, &ps);
        return 0;
    }
    let res = DefSubclassProc(h, m, w, l);
    if matches!(
        m,
        BM_SETCHECK
            | BM_SETSTATE
            | CB_SETCURSEL
            | CB_SHOWDROPDOWN
            | WM_LBUTTONDOWN
            | WM_LBUTTONUP
            | WM_LBUTTONDBLCLK
            | WM_KEYDOWN
            | WM_KEYUP
            | WM_SETFOCUS
            | WM_KILLFOCUS
            | WM_ENABLE
            | WM_CAPTURECHANGED
            | WM_UPDATEUISTATE
            | WM_SETTEXT
            | WM_MOUSEWHEEL
    ) {
        InvalidateRect(h, null(), 0);
    }
    res
}

// 清單自繪核取方塊圖示（順序：未勾選、已勾選）
pub unsafe fn set_check_images(h: HWND) {
    if h.is_null() || (lv_get_ext_style(h) & LVS_EX_CHECKBOXES) == 0 {
        return;
    }
    let k = s(18).max(8);
    let il = ImageList_Create(k, k, ILC_COLOR32, 2, 0);
    if il == 0 {
        return;
    }
    let t = cur_theme();
    const PIXEL_FORMAT_32BPP_ARGB: i32 = 0x0026_200A;
    for on in [false, true] {
        let mut bm: *mut GpBitmap = null_mut();
        if GdipCreateBitmapFromScan0(k, k, 0, PIXEL_FORMAT_32BPP_ARGB, null(), &mut bm) != 0
            || bm.is_null()
        {
            ImageList_Destroy(il);
            return;
        }
        let mut g: *mut GpGraphics = null_mut();
        if GdipGetImageGraphicsContext(bm as *mut GpImage, &mut g) == 0 && !g.is_null() {
            let bx = RECT { left: s(1), top: s(1), right: k - s(1), bottom: k - s(1) };
            round_gp(
                g,
                bx,
                s(3),
                if on { t.accent } else { t.card },
                if on { t.accent } else { mix(t.sub, t.card, 70) },
            );
            if on {
                let mut pen: *mut GpPen = null_mut();
                if GdipCreatePen1(argb(255, on_color(t.accent)), k as f32 / 9.0, UnitPixel, &mut pen) == 0
                    && !pen.is_null()
                {
                    let pts = [
                        PointF { X: k as f32 * 0.27, Y: k as f32 * 0.52 },
                        PointF { X: k as f32 * 0.43, Y: k as f32 * 0.68 },
                        PointF { X: k as f32 * 0.74, Y: k as f32 * 0.34 },
                    ];
                    GdipDrawLines(g, pen, pts.as_ptr(), 3);
                    GdipDeletePen(pen);
                }
            }
            GdipDeleteGraphics(g);
        }
        let mut ic = null_mut();
        let st = GdipCreateHICONFromBitmap(bm, &mut ic);
        GdipDisposeImage(bm as *mut GpImage);
        if st != 0 || ic.is_null() || ImageList_ReplaceIcon(il, -1, ic) < 0 {
            if !ic.is_null() {
                DestroyIcon(ic);
            }
            ImageList_Destroy(il);
            return;
        }
        DestroyIcon(ic);
    }
    let old = lv_set_image_list(h, il, LVSIL_STATE);
    if old != 0 {
        ImageList_Destroy(old);
    }
}

// ListView：標題列自繪與就地編輯框配色
pub unsafe extern "system" fn list_proc(
    h: HWND,
    m: u32,
    w: WPARAM,
    l: LPARAM,
    _id: usize,
    _ref: usize,
) -> LRESULT {
    if m == WM_CTLCOLOREDIT {
        let t = cur_theme();
        SetTextColor(w as HDC, t.text);
        SetBkColor(w as HDC, t.card);
        return UI.with(|u| u.borrow().br_card as LRESULT);
    }
    if m == WM_THEMECHANGED || m == WM_SYSCOLORCHANGE || m == WM_DPICHANGED_AFTERPARENT {
        let r = DefSubclassProc(h, m, w, l);
        set_check_images(h);
        return r;
    }
    if m == WM_NOTIFY {
        let nm = &*(l as *const NMHDR);
        let hd = lv_get_header(h);
        if nm.code == NM_CUSTOMDRAW && nm.hwndFrom == hd {
            let cd = &*(l as *const NMCUSTOMDRAW);
            let t = cur_theme();
            let face = mix(t.border, t.card, 30);
            if cd.dwDrawStage == CDDS_PREPAINT {
                fill_rect_color(cd.hdc, cd.rc, face);
                return (CDRF_NOTIFYITEMDRAW | CDRF_NOTIFYPOSTPAINT) as LRESULT;
            }
            if cd.dwDrawStage == CDDS_ITEMPREPAINT {
                let i = cd.dwItemSpec as i32;
                let r = cd.rc;
                let mut ht: HDHITTESTINFO = std::mem::zeroed();
                GetCursorPos(&mut ht.pt);
                windows_sys::Win32::Graphics::Gdi::ScreenToClient(hd, &mut ht.pt);
                let hit = SendMessageW(hd, HDM_HITTEST, 0, &mut ht as *mut _ as LPARAM) as i32;
                let hot = hit == i && (ht.flags & HHT_ONHEADER) != 0;
                let down = (cd.uItemState & CDIS_SELECTED) != 0;
                let bg = if down {
                    mix(t.accent, face, 30)
                } else if hot {
                    mix(t.accent, face, 14)
                } else {
                    face
                };
                fill_rect_color(cd.hdc, r, bg);
                let ln = RECT { left: r.right - 1, top: r.top + s(5), right: r.right, bottom: r.bottom - s(5) };
                fill_rect_color(cd.hdc, ln, t.border);
                let mut buf = [0u16; 96];
                let mut hi: HDITEMW = std::mem::zeroed();
                hi.mask = HDI_TEXT | HDI_FORMAT;
                hi.pszText = buf.as_mut_ptr();
                hi.cchTextMax = buf.len() as i32;
                hdr_get_item(hd, i, &mut hi);
                let label = from_wide_slice(&buf);
                let mut tr = r;
                tr.left += s(6);
                tr.right -= s(6);
                let (h_font, h_bold) = UI.with(|u| {
                    let u = u.borrow();
                    (u.h_font, u.h_bold)
                });
                if (hi.fmt & (HDF_SORTUP | HDF_SORTDOWN)) != 0 {
                    let arrow = if (hi.fmt & HDF_SORTUP) != 0 { "▲" } else { "▼" };
                    draw_text_line(cd.hdc, arrow, tr, h_font, t.accent, DT_RIGHT);
                    tr.right -= s(18);
                }
                draw_text_line(cd.hdc, &label, tr, h_bold, t.sub, DT_LEFT | DT_END_ELLIPSIS);
                return CDRF_SKIPDEFAULT as LRESULT;
            }
            if cd.dwDrawStage == CDDS_POSTPAINT {
                let mut last: RECT = std::mem::zeroed();
                let n = hdr_get_item_count(hd);
                if n > 0 {
                    hdr_get_item_rect(hd, n - 1, &mut last);
                }
                let mut cr: RECT = std::mem::zeroed();
                GetClientRect(hd, &mut cr);
                cr.left = last.right;
                if cr.left < cr.right {
                    fill_rect_color(cd.hdc, cr, face);
                }
            }
            return CDRF_DODEFAULT as LRESULT;
        }
    }
    DefSubclassProc(h, m, w, l)
}

// 主視窗背景：標題、卡片、輸入框外框、清單外框、版權頁 logo
pub unsafe fn paint_main(dc: HDC, rc: RECT) {
    let t = cur_theme();
    fill_rect_color(dc, rc, t.bg);
    let (h_main, h_tab, h_title, edits, lists, pic_rect) = UI.with(|u| {
        let u = u.borrow();
        (
            u.h_main,
            u.h_tab,
            u.h_title,
            [u.h_out, u.h_git, u.h_gh, u.h_7z, u.h_days, u.h_keep],
            [u.h_list, u.h_log, u.h_env, u.h_hist],
            u.pic_rect,
        )
    });
    let title = RECT { left: s(16), top: s(6), right: s(236), bottom: s(44) };
    draw_text_line(dc, "GitHub 專案備份工具", title, h_title, t.text, DT_LEFT);
    let card = RECT { left: s(12), top: s(CARD_TOP), right: rc.right - s(12), bottom: rc.bottom - s(12) };
    round_dc(dc, card, s(10), t.card, t.border);

    let page = tab_get_cur_sel(h_tab) as usize;
    let child_rect = |h: HWND| -> RECT {
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(h, &mut r);
        MapWindowPoints(null_mut(), h_main, &mut r as *mut RECT as *mut POINT, 2);
        r
    };
    if page == PG_SETTINGS {
        let focus = GetFocus();
        for e in edits {
            let r = child_rect(e);
            let mid = (r.top + r.bottom) / 2;
            let f = RECT { left: r.left - s(10), top: mid - s(16), right: r.right + s(10), bottom: mid + s(16) };
            round_dc(dc, f, s(8), t.card, if focus == e { t.accent } else { t.border });
        }
    }
    if t.is_dark {
        let mut r = child_rect(GetDlgItem(h_main, IDC_LOGO));
        inflate_rect(&mut r, s(3), s(3));
        round_dc(dc, r, s(8), LOGO_PLATE, CLR_NONE);
    }
    let h_log = lists[1];
    for h in lists {
        if IsWindowVisible(h) != 0 {
            let mut r = child_rect(h);
            let pad = if h == h_log { s(4) } else { 1 };
            inflate_rect(&mut r, pad, pad);
            round_dc(dc, r, s(8), t.card, t.border);
        }
    }
    if page == PG_ABOUT {
        if t.is_dark {
            round_dc(dc, pic_rect, s(12), LOGO_PLATE, CLR_NONE);
        }
        let mut bmp = LOGO_BMP.with(|c| c.get());
        if bmp.is_null() {
            let mut loaded: *mut GpBitmap = null_mut();
            if GdipCreateBitmapFromResource(GetModuleHandleW(null()), make_int_resource(2), &mut loaded) == 0
                && !loaded.is_null()
            {
                LOGO_BMP.with(|c| c.set(loaded));
                bmp = loaded;
            }
        }
        if !bmp.is_null() {
            let mut g: *mut GpGraphics = null_mut();
            if GdipCreateFromHDC(dc, &mut g) == 0 && !g.is_null() {
                GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
                let mut ia: *mut GpImageAttributes = null_mut();
                if GdipCreateImageAttributes(&mut ia) == 0 && !ia.is_null() {
                    GdipSetImageAttributesColorKeys(
                        ia,
                        ColorAdjustTypeBitmap,
                        1,
                        argb(255, rgb(232, 232, 232)),
                        argb(255, rgb(248, 248, 248)),
                    );
                    let mut bw = 0u32;
                    let mut bh = 0u32;
                    GdipGetImageWidth(bmp as *mut GpImage, &mut bw);
                    GdipGetImageHeight(bmp as *mut GpImage, &mut bh);
                    GdipDrawImageRectRectI(
                        g,
                        bmp as *mut GpImage,
                        pic_rect.left,
                        pic_rect.top,
                        pic_rect.right - pic_rect.left,
                        pic_rect.bottom - pic_rect.top,
                        0,
                        0,
                        bw as i32,
                        bh as i32,
                        UnitPixel,
                        ia,
                        0,
                        null_mut(),
                    );
                    GdipDisposeImageAttributes(ia);
                }
                GdipDeleteGraphics(g);
            }
        }
    }
}

// 清單格線依主題自繪
pub unsafe fn draw_grid(h: HWND, dc: HDC) {
    let hd = lv_get_header(h);
    let mut cr: RECT = std::mem::zeroed();
    let mut hr: RECT = std::mem::zeroed();
    GetClientRect(h, &mut cr);
    GetWindowRect(hd, &mut hr);
    MapWindowPoints(null_mut(), h, &mut hr as *mut RECT as *mut POINT, 2);
    let top = hr.bottom;
    let mut row_h = s(29);
    let mut y = top;
    let mut ir: RECT = std::mem::zeroed();
    if lv_get_item_count(h) > 0 && lv_get_item_rect(h, lv_get_top_index(h), 0, &mut ir) {
        y = ir.top;
        row_h = (ir.bottom - ir.top).max(1);
    }
    let t = cur_theme();
    let c = mix(t.border, t.card, 70);
    y += row_h;
    while y < cr.bottom {
        if y > top {
            fill_rect_color(dc, RECT { left: 0, top: y - 1, right: cr.right, bottom: y }, c);
        }
        y += row_h;
    }
    let n = hdr_get_item_count(hd);
    for i in 0..n {
        let mut r: RECT = std::mem::zeroed();
        hdr_get_item_rect(hd, i, &mut r);
        MapWindowPoints(hd, h, &mut r as *mut RECT as *mut POINT, 2);
        fill_rect_color(dc, RECT { left: r.right - 1, top, right: r.right, bottom: cr.bottom }, c);
    }
}

// 時間選擇器深色像素轉換
pub unsafe extern "system" fn dtp_proc(
    h: HWND,
    m: u32,
    w: WPARAM,
    l: LPARAM,
    _id: usize,
    _ref: usize,
) -> LRESULT {
    let t = cur_theme();
    if !t.is_dark {
        return DefSubclassProc(h, m, w, l);
    }
    if m == WM_ERASEBKGND {
        return 1;
    }
    if m == WM_PAINT {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let dc = BeginPaint(h, &mut ps);
        let mut r: RECT = std::mem::zeroed();
        GetClientRect(h, &mut r);
        let cx = r.right.max(1);
        let cy = r.bottom.max(1);
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: cx,
            biHeight: -cy,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..std::mem::zeroed()
        };
        let mut bits: *mut core::ffi::c_void = null_mut();
        let mem = CreateCompatibleDC(dc);
        let bm = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let ob = SelectObject(mem, bm as _);
        FillRect(mem, &r, GetStockObject(WHITE_BRUSH) as _);
        DefSubclassProc(h, WM_PAINT, mem as WPARAM, 0);
        GdiFlush();
        if !bits.is_null() {
            let px = std::slice::from_raw_parts_mut(bits as *mut u32, (cx * cy) as usize);
            let (bg, fg) = (t.card, t.text);
            let ch = |a: u8, b: u8, dark: i32| -> u32 { (a as i32 + (b as i32 - a as i32) * dark / 255) as u32 };
            for p in px.iter_mut() {
                let lum = (((*p >> 16) & 255) * 30 + ((*p >> 8) & 255) * 59 + (*p & 255) * 11) / 100;
                let dark = 255 - lum as i32;
                *p = (ch(get_r(bg), get_r(fg), dark) << 16)
                    | (ch(get_g(bg), get_g(fg), dark) << 8)
                    | ch(get_b(bg), get_b(fg), dark);
            }
        }
        BitBlt(dc, 0, 0, cx, cy, mem, 0, 0, SRCCOPY);
        SelectObject(mem, ob);
        DeleteObject(bm as _);
        DeleteDC(mem);
        EndPaint(h, &ps);
        return 0;
    }
    if m == WM_NCPAINT {
        DefSubclassProc(h, m, w, l);
        let mut wr: RECT = std::mem::zeroed();
        let mut cr: RECT = std::mem::zeroed();
        GetWindowRect(h, &mut wr);
        GetClientRect(h, &mut cr);
        MapWindowPoints(h, null_mut(), &mut cr as *mut RECT as *mut POINT, 2);
        OffsetRect(&mut cr, -wr.left, -wr.top);
        OffsetRect(&mut wr, -wr.left, -wr.top);
        let dc = GetWindowDC(h);
        ExcludeClipRect(dc, cr.left, cr.top, cr.right, cr.bottom);
        fill_rect_color(dc, wr, t.card);
        let b = CreateSolidBrush(t.border);
        FrameRect(dc, &wr, b);
        DeleteObject(b as _);
        ReleaseDC(h, dc);
        return 0;
    }
    DefSubclassProc(h, m, w, l)
}

// 自繪圓角頁籤列
pub unsafe extern "system" fn tab_proc(
    h: HWND,
    m: u32,
    w: WPARAM,
    l: LPARAM,
    _id: usize,
    _ref: usize,
) -> LRESULT {
    if matches!(m, WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSELEAVE) {
        let i = if m != WM_MOUSELEAVE {
            let mut ht = TCHITTESTINFO {
                pt: POINT { x: loword(l as usize) as i16 as i32, y: hiword(l as usize) as i16 as i32 },
                flags: 0,
            };
            tab_hit_test(h, &mut ht)
        } else {
            -1
        };
        if m == WM_MOUSEMOVE {
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: h,
                dwHoverTime: 0,
            };
            TrackMouseEvent(&mut tme);
        }
        let changed = UI.with(|u| {
            let mut u = u.borrow_mut();
            let d = m == WM_LBUTTONDOWN || (u.tab_down && m == WM_MOUSEMOVE && (w & MK_LBUTTON as usize) != 0);
            if i != u.tab_hot || d != u.tab_down {
                u.tab_hot = i;
                u.tab_down = d;
                true
            } else {
                false
            }
        });
        if changed {
            InvalidateRect(h, null(), 0);
        }
    }
    if m == WM_ERASEBKGND {
        return 1;
    }
    if m == WM_PAINT {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let pdc = BeginPaint(h, &mut ps);
        let mut cr: RECT = std::mem::zeroed();
        GetClientRect(h, &mut cr);
        let t = cur_theme();
        let (hot, down, h_bold) = UI.with(|u| {
            let u = u.borrow();
            (u.tab_hot, u.tab_down, u.h_bold)
        });
        buffered(pdc, cr, |dc| {
            fill_rect_color(dc, cr, t.bg);
            let sel = tab_get_cur_sel(h);
            let n = tab_get_item_count(h);
            for i in 0..n {
                let mut r: RECT = std::mem::zeroed();
                tab_get_item_rect(h, i, &mut r);
                let is_sel = i == sel;
                let is_ho = i == hot;
                let c = t.tab[(i as usize).min(PG_COUNT - 1)];
                let bg = if is_sel {
                    state_color(c, is_ho, is_ho && down, false)
                } else {
                    let pct = if is_ho { if down { 36 } else { 24 } } else { 11 } + if t.is_dark { 7 } else { 0 };
                    mix(c, t.card, pct)
                };
                let tr = RECT { left: r.left, top: 0, right: r.right - s(2), bottom: s(32) };
                round_dc(dc, tr, s(8), bg, CLR_NONE);
                let txt = tab_get_item_text(h, i);
                let fg = if is_sel { on_color(c) } else { mix(c, t.text, 70) };
                draw_text_line(dc, &txt, tr, h_bold, fg, DT_CENTER);
            }
        });
        EndPaint(h, &ps);
        return 0;
    }
    DefSubclassProc(h, m, w, l)
}

pub unsafe fn apply_theme() {
    let t = cur_theme();
    let (h_main, h_list, h_env, h_hist, h_log, combos) = UI.with(|u| {
        let mut u = u.borrow_mut();
        if !u.br_bg.is_null() { DeleteObject(u.br_bg as _); }
        if !u.br_card.is_null() { DeleteObject(u.br_card as _); }
        u.br_bg = CreateSolidBrush(t.bg);
        u.br_card = CreateSolidBrush(t.card);
        (u.h_main, u.h_list, u.h_env, u.h_hist, u.h_log, [u.h_sch_freq, u.h_sch_day, u.h_theme])
    });
    let vs = to_wide(if t.is_dark { "DarkMode_Explorer" } else { "Explorer" });
    for h in [h_list, h_env, h_hist] {
        lv_set_colors(h, t.card, t.card, t.text);
        SetWindowTheme(h, vs.as_ptr(), null());
        set_check_images(h);
    }
    SetWindowTheme(h_log, vs.as_ptr(), null());
    for h in combos {
        let mut ci: COMBOBOXINFO = std::mem::zeroed();
        ci.cbSize = std::mem::size_of::<COMBOBOXINFO>() as u32;
        if GetComboBoxInfo(h, &mut ci) != 0 {
            SetWindowTheme(ci.hwndList, vs.as_ptr(), null());
        }
    }
    let dark: BOOL = bool_to_win(t.is_dark);
    DwmSetWindowAttribute(h_main, 20, &dark as *const _ as *const _, std::mem::size_of::<BOOL>() as u32);
    SetWindowPos(h_main, null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
    SendMessageW(h_log, EM_SETBKGNDCOLOR, 0, t.card as LPARAM);
    let mut cf = CharFormat2W::default();
    cf.dw_mask = CFM_COLOR;
    cf.cr_text_color = t.text;
    SendMessageW(h_log, EM_SETCHARFORMAT, SCF_ALL, &cf as *const _ as LPARAM);
    SendMessageW(h_log, EM_SETCHARFORMAT, SCF_DEFAULT, &cf as *const _ as LPARAM);
    RedrawWindow(h_main, null(), null_mut(), RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN);
}

pub unsafe fn show_menu_theme(mn: HMENU, items: &[Vec<u16>], ids: &[usize]) {
    let br_card = UI.with(|u| u.borrow().br_card);
    let mi = MENUINFO {
        cbSize: std::mem::size_of::<MENUINFO>() as u32,
        fMask: MIM_BACKGROUND,
        hbrBack: br_card,
        ..std::mem::zeroed()
    };
    SetMenuInfo(mn, &mi);
    for (w, &id) in items.iter().zip(ids.iter()) {
        AppendMenuW(mn, MF_OWNERDRAW, id, w.as_ptr());
    }
}

pub unsafe fn apply_dpi() {
    let mk = |px: i32, wt: i32, face: &str| -> HFONT {
        let wf = to_wide(face);
        CreateFontW(
            -s(px), 0, 0, 0, wt, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, wf.as_ptr(),
        )
    };
    let (h_main, h_tab, h_list, h_env, h_hist, h_days, h_keep, h_sch_time, combos, old_fonts) = UI.with(|u| {
        let mut u = u.borrow_mut();
        let old = [u.h_font, u.h_bold, u.h_title, u.h_mono, u.h_mono_b, u.h_icon];
        u.h_font = mk(14, FW_NORMAL as i32, "Microsoft JhengHei UI");
        u.h_bold = mk(14, FW_BOLD as i32, "Microsoft JhengHei UI");
        u.h_title = mk(19, FW_BOLD as i32, "Microsoft JhengHei UI");
        u.h_mono = mk(14, FW_NORMAL as i32, "Consolas");
        u.h_mono_b = mk(17, FW_BOLD as i32, "Consolas");
        u.h_icon = mk(14, FW_NORMAL as i32, "Segoe MDL2 Assets");
        (
            u.h_main, u.h_tab, u.h_list, u.h_env, u.h_hist, u.h_days, u.h_keep, u.h_sch_time,
            [u.h_sch_freq, u.h_sch_day, u.h_theme], old,
        )
    });
    let (h_font, h_mono, h_mono_b) = UI.with(|u| {
        let u = u.borrow();
        (u.h_font, u.h_mono, u.h_mono_b)
    });
    unsafe extern "system" fn set_child_font(h: HWND, l: LPARAM) -> BOOL {
        SendMessageW(h, WM_SETFONT, l as WPARAM, 1);
        1
    }
    EnumChildWindows(h_main, Some(set_child_font), h_font as LPARAM);
    SendMessageW(h_days, WM_SETFONT, h_mono_b as WPARAM, 1);
    SendMessageW(h_keep, WM_SETFONT, h_mono_b as WPARAM, 1);
    SendMessageW(h_sch_time, WM_SETFONT, h_mono as WPARAM, 1);
    for f in old_fonts {
        if !f.is_null() { DeleteObject(f as _); }
    }

    let nil = ImageList_Create(1, s(28), ILC_COLOR, 1, 1);
    for h in [h_list, h_env, h_hist] {
        lv_set_image_list(h, nil, LVSIL_SMALL);
    }
    let old_rows = ROWS_IL.with(|c| c.replace(nil));
    if old_rows != 0 {
        ImageList_Destroy(old_rows);
    }
    set_check_images(h_list);
    set_check_images(h_hist);

    let ew = [150, 180, 110];
    let hw = [200, 260, 90];
    for i in 0..3 {
        lv_set_column_width(h_env, i as i32, s(ew[i]));
        lv_set_column_width(h_hist, i as i32, s(hw[i]));
    }
    for h in combos {
        SendMessageW(h, CB_SETITEMHEIGHT, usize::MAX, s(26) as LPARAM);
        SendMessageW(h, CB_SETITEMHEIGHT, 0, s(28) as LPARAM);
    }
    tab_set_item_size(h_tab, s(84), s(32));
    let ic = LoadImageW(GetModuleHandleW(null()), make_int_resource(1), IMAGE_ICON, s(24), s(24), 0);
    let prev = SendMessageW(GetDlgItem(h_main, IDC_LOGO), STM_SETICON, ic as WPARAM, 0) as *mut core::ffi::c_void;
    if !prev.is_null() {
        DestroyIcon(prev);
    }
}

pub unsafe fn cleanup_theme_resources() {
    let (h_main, h_list, h_hist, h_env, br_bg, br_card, fonts) = UI.with(|u| {
        let mut u = u.borrow_mut();
        let res = (
            u.h_main,
            u.h_list,
            u.h_hist,
            u.h_env,
            u.br_bg,
            u.br_card,
            [u.h_font, u.h_bold, u.h_title, u.h_mono, u.h_mono_b, u.h_icon],
        );
        u.br_bg = null_mut();
        u.br_card = null_mut();
        u.h_font = null_mut();
        u.h_bold = null_mut();
        u.h_title = null_mut();
        u.h_mono = null_mut();
        u.h_mono_b = null_mut();
        u.h_icon = null_mut();
        res
    });
    for h in [h_list, h_hist] {
        if !h.is_null() && IsWindow(h) != 0 {
            let st = lv_set_image_list(h, 0, LVSIL_STATE);
            if st != 0 { ImageList_Destroy(st); }
            lv_set_image_list(h, 0, LVSIL_SMALL);
        }
    }
    if !h_env.is_null() && IsWindow(h_env) != 0 {
        lv_set_image_list(h_env, 0, LVSIL_SMALL);
    }
    let rows = ROWS_IL.with(|c| c.replace(0));
    if rows != 0 { ImageList_Destroy(rows); }
    if !h_main.is_null() {
        let logo_ctrl = GetDlgItem(h_main, IDC_LOGO);
        if !logo_ctrl.is_null() {
            let ic = SendMessageW(logo_ctrl, STM_SETICON, 0, 0) as *mut core::ffi::c_void;
            if !ic.is_null() { DestroyIcon(ic); }
        }
    }
    if !br_bg.is_null() { DeleteObject(br_bg as _); }
    if !br_card.is_null() { DeleteObject(br_card as _); }
    for f in fonts {
        if !f.is_null() { DeleteObject(f as _); }
    }
    let bmp = LOGO_BMP.with(|c| c.replace(null_mut()));
    if !bmp.is_null() {
        GdipDisposeImage(bmp as *mut GpImage);
    }
}
