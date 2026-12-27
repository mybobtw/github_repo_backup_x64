use std::fs;
use std::ptr::null_mut;
use std::sync::atomic::Ordering;

use windows_sys::Win32::Foundation::{ERROR_SUCCESS, SYSTEMTIME};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ,
};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SendMessageW, BM_GETCHECK, BM_SETCHECK, CB_GETCURSEL, CB_SETCURSEL,
};

use crate::state::*;
use crate::theme::{cur_theme, THEMES};
use crate::winapi_ext::*;

// 查詢 HKCU\...\Run 某個字串值；不存在時回傳 None
unsafe fn reg_query_str(k: HKEY, name: &str) -> Option<String> {
    let wn = to_wide(name);
    let mut ty = 0u32;
    let mut bytes = 0u32;
    if RegQueryValueExW(k, wn.as_ptr(), std::ptr::null(), &mut ty, null_mut(), &mut bytes) != ERROR_SUCCESS
        || ty != REG_SZ
        || bytes < 2
    {
        return None;
    }
    let mut buf = vec![0u16; (bytes as usize + 1) / 2];
    if RegQueryValueExW(
        k,
        wn.as_ptr(),
        std::ptr::null(),
        &mut ty,
        buf.as_mut_ptr() as *mut u8,
        &mut bytes,
    ) != ERROR_SUCCESS
    {
        return None;
    }
    Some(from_wide_slice(&buf))
}

// ---------- 開機自動啟動（HKCU\...\Run） ----------
// 先以唯讀權限檢查現況，僅在實際需要變更或清除舊名稱時才開啟 KEY_SET_VALUE，避免每次啟動無故異動 Run 登錄鍵
pub unsafe fn apply_auto_start() {
    let sub = to_wide(r"Software\Microsoft\Windows\CurrentVersion\Run");
    let want_on = G_AUTO_START.load(Ordering::Relaxed);
    let want_val = if want_on {
        match std::env::current_exe() {
            Ok(exe) => Some(format!("\"{}\" /tray", exe.display())),
            Err(_) => return,
        }
    } else {
        None
    };

    let mut rk: HKEY = null_mut();
    let (cur_val, has_old1, has_old2) = if RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, KEY_QUERY_VALUE, &mut rk) == ERROR_SUCCESS {
        let cur = reg_query_str(rk, "github_repo_backup_x64");
        let o1 = reg_query_str(rk, "github_Backup").is_some();
        let o2 = reg_query_str(rk, "github_backup_x64").is_some();
        RegCloseKey(rk);
        (cur, o1, o2)
    } else {
        (None, false, false)
    };

    // 狀態已完全吻合且無舊名稱殘留：不執行任何寫入／刪除操作
    if cur_val == want_val && !has_old1 && !has_old2 {
        return;
    }

    let mut k: HKEY = null_mut();
    if RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, KEY_SET_VALUE, &mut k) != ERROR_SUCCESS {
        return;
    }
    if has_old1 {
        let wo = to_wide("github_Backup");
        RegDeleteValueW(k, wo.as_ptr());
    }
    if has_old2 {
        let wo = to_wide("github_backup_x64");
        RegDeleteValueW(k, wo.as_ptr());
    }
    let val_name = to_wide("github_repo_backup_x64");
    if let Some(v) = want_val {
        if cur_val.as_deref() != Some(v.as_str()) {
            let wv = to_wide(&v);
            RegSetValueExW(
                k,
                val_name.as_ptr(),
                0,
                REG_SZ,
                wv.as_ptr() as *const u8,
                (wv.len() * 2) as u32,
            );
        }
    } else if cur_val.is_some() {
        RegDeleteValueW(k, val_name.as_ptr());
    }
    RegCloseKey(k);
}

// ---------- XML 跳脫與解析 ----------
pub fn esc_xml(s: &str) -> String {
    let mut r = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => r.push_str("&amp;"),
            '<' => r.push_str("&lt;"),
            '>' => r.push_str("&gt;"),
            _ => r.push(c),
        }
    }
    r
}

pub fn unesc_xml(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

pub fn tag_from<'a>(x: &'a str, t: &str, from: usize) -> Option<(String, usize)> {
    let open = format!("<{}>", t);
    let close = format!("</{}>", t);
    let rel_a = x.get(from..)?.find(&open)?;
    let a = from + rel_a + open.len();
    let rel_b = x.get(a..)?.find(&close)?;
    let b = a + rel_b;
    Some((unesc_xml(&x[a..b]), b + close.len()))
}

pub fn tag(x: &str, t: &str) -> String {
    tag_from(x, t, 0).map(|(v, _)| v).unwrap_or_default()
}

pub fn has_i(v: &[String], s: &str) -> bool {
    v.iter().any(|x| eq_ignore_case(x, s))
}

// 只改寫 XML 中的 <theme> 內容（v 須已跳脫）；其他位元組原樣保留
pub fn patch_theme(mut x: String, v: &str) -> String {
    if let Some(a) = x.find("<theme>") {
        if let Some(rel_b) = x[a + 7..].find("</theme>") {
            let b = a + 7 + rel_b;
            x.replace_range(a + 7..b, v);
            return x;
        }
    }
    if x.trim().is_empty() {
        return format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<settings>\n  <theme>{}</theme>\n</settings>\n",
            v
        );
    }
    let nl = if x.contains("\r\n") { "\r\n" } else { "\n" };
    let line = format!("  <theme>{}</theme>{}", v, nl);
    if let Some(e) = x.rfind("</settings>") {
        x.insert_str(e, &line);
        return x;
    }
    if !x.ends_with('\n') {
        x.push_str(nl);
    }
    x.push_str(&line);
    x
}

// 把清單上的勾選併回 UI.checked；不在清單上的保留原勾選
pub unsafe fn sync_checked() {
    let (h_list, name_orig, old_checked) = UI.with(|u| {
        let u = u.borrow();
        (u.h_list, u.name_orig.clone(), u.checked.clone())
    });
    let n = lv_get_item_count(h_list);
    let mut v = Vec::new();
    for i in 0..n {
        if (i as usize) < name_orig.len() && lv_get_check_state(h_list, i) {
            v.push(name_orig[i as usize].clone());
        }
    }
    for c in &old_checked {
        if !has_i(&name_orig, c) {
            v.push(c.clone());
        }
    }
    UI.with(|u| u.borrow_mut().checked = v);
}

pub unsafe fn save_settings() {
    sync_checked();
    let (h_days, h_auto, h_sch_en, h_sch_freq, h_sch_day, h_sch_time, h_keep, h_out, h_git, h_gh, h_7z, checked) =
        UI.with(|u| {
            let u = u.borrow();
            (
                u.h_days, u.h_auto, u.h_sch_en, u.h_sch_freq, u.h_sch_day, u.h_sch_time,
                u.h_keep, u.h_out, u.h_git, u.h_gh, u.h_7z, u.checked.clone(),
            )
        });
    let theme_name = cur_theme().name.to_string();

    let d = get_window_text(h_days).trim().parse::<i32>().unwrap_or(7).clamp(1, 365);
    G_AUTH_DAYS.store(d, Ordering::Relaxed);
    set_window_text(h_days, &d.to_string());

    if !h_auto.is_null() {
        let on = SendMessageW(h_auto, BM_GETCHECK, 0, 0) as u32 == BST_CHECKED;
        G_AUTO_START.store(on, Ordering::Relaxed);
        apply_auto_start();
    }
    if !h_sch_en.is_null() {
        G_SCH_EN.store(
            SendMessageW(h_sch_en, BM_GETCHECK, 0, 0) as u32 == BST_CHECKED,
            Ordering::Relaxed,
        );
        G_SCH_FREQ.store(SendMessageW(h_sch_freq, CB_GETCURSEL, 0, 0) as i32, Ordering::Relaxed);
        G_SCH_DAY.store(SendMessageW(h_sch_day, CB_GETCURSEL, 0, 0) as i32, Ordering::Relaxed);
        let mut st: SYSTEMTIME = std::mem::zeroed();
        if dtp_get_systemtime(h_sch_time, &mut st) {
            G_SCH_HOUR.store(st.wHour as i32, Ordering::Relaxed);
            G_SCH_MIN.store(st.wMinute as i32, Ordering::Relaxed);
        }
    }
    if !h_keep.is_null() {
        let k = get_window_text(h_keep).trim().parse::<i32>().unwrap_or(7).clamp(1, 999);
        G_KEEP.store(k, Ordering::Relaxed);
        set_window_text(h_keep, &k.to_string());
    }
    let out = get_window_text(h_out);
    let git = get_window_text(h_git);
    let gh = get_window_text(h_gh);
    let z = get_window_text(h_7z);

    let mut xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<settings>\n  <outputDir>{}</outputDir>\n  <gitPath>{}</gitPath>\n  <ghPath>{}</ghPath>\n  <sevenZipPath>{}</sevenZipPath>\n  <authDays>{}</authDays>\n  <keepCount>{}</keepCount>\n  <autoStart>{}</autoStart>\n  <schedEnabled>{}</schedEnabled>\n  <schedFreq>{}</schedFreq>\n  <schedDay>{}</schedDay>\n  <schedTime>{:02}:{:02}</schedTime>\n  <lastRun>{}</lastRun>\n  <authTime>{}</authTime>\n  <theme>{}</theme>\n  <repos>\n",
        esc_xml(&out),
        esc_xml(&git),
        esc_xml(&gh),
        esc_xml(&z),
        G_AUTH_DAYS.load(Ordering::Relaxed),
        G_KEEP.load(Ordering::Relaxed),
        if G_AUTO_START.load(Ordering::Relaxed) { 1 } else { 0 },
        if G_SCH_EN.load(Ordering::Relaxed) { 1 } else { 0 },
        G_SCH_FREQ.load(Ordering::Relaxed),
        G_SCH_DAY.load(Ordering::Relaxed),
        G_SCH_HOUR.load(Ordering::Relaxed),
        G_SCH_MIN.load(Ordering::Relaxed),
        G_LAST_RUN.load(Ordering::Relaxed),
        G_AUTH_TIME.load(Ordering::Relaxed),
        esc_xml(&theme_name),
    );
    for r in &checked {
        xml.push_str(&format!("    <repo>{}</repo>\n", esc_xml(r)));
    }
    xml.push_str("  </repos>\n</settings>\n");
    let _ = fs::write(ini_path(), xml.as_bytes());
}

// 切換佈景主題時只儲存主題名稱，不誤寫設定頁未儲存欄位
pub fn save_theme() {
    let path = ini_path();
    let x = if path.exists() {
        match fs::read_to_string(&path) {
            Ok(s) => s,
            Err(_) => return,
        }
    } else {
        String::new()
    };
    let n = patch_theme(x, &esc_xml(cur_theme().name));
    let _ = fs::write(&path, n.as_bytes());
}

pub unsafe fn load_settings() {
    let mut out = r"D:\GitHubBackup".to_string();
    let mut git = "git".to_string();
    let mut gh = "gh".to_string();
    let mut z = r"C:\Program Files\7-Zip\7z.exe".to_string();
    let mut repos = Vec::new();
    let mut theme_idx = 0usize;

    if let Ok(x) = fs::read_to_string(ini_path()) {
        let get_nonempty = |k: &str, dst: &mut String| {
            let v = tag(&x, k);
            if !v.is_empty() {
                *dst = v;
            }
        };
        get_nonempty("outputDir", &mut out);
        get_nonempty("gitPath", &mut git);
        get_nonempty("ghPath", &mut gh);
        get_nonempty("sevenZipPath", &mut z);

        let keep = tag(&x, "keepCount").trim().parse::<i32>().unwrap_or(0);
        G_KEEP.store(if keep < 1 { 7 } else { keep.min(999) }, Ordering::Relaxed);

        let days = tag(&x, "authDays").trim().parse::<i32>().unwrap_or(0);
        G_AUTH_DAYS.store(if days < 1 { 7 } else { days.min(365) }, Ordering::Relaxed);

        let num = |k: &str, d: i32, lo: i32, hi: i32| -> i32 {
            let v = tag(&x, k);
            if v.is_empty() {
                return d;
            }
            match v.trim().parse::<i32>() {
                Ok(n) if (lo..=hi).contains(&n) => n,
                _ => d,
            }
        };
        G_SCH_EN.store(num("schedEnabled", 0, 0, 1) == 1, Ordering::Relaxed);
        G_SCH_FREQ.store(num("schedFreq", 0, 0, 1), Ordering::Relaxed);
        G_SCH_DAY.store(num("schedDay", 0, 0, 6), Ordering::Relaxed);
        G_LAST_RUN.store(num("lastRun", 0, 0, 99_999_999), Ordering::Relaxed);
        G_AUTO_START.store(num("autoStart", 0, 0, 1) == 1, Ordering::Relaxed);

        let tm = tag(&x, "schedTime");
        let parts: Vec<&str> = tm.split(':').collect();
        if parts.len() == 2 && tm.len() == 5 {
            if let (Ok(hh), Ok(mm)) = (parts[0].parse::<i32>(), parts[1].parse::<i32>()) {
                if (0..24).contains(&hh) && (0..60).contains(&mm) {
                    G_SCH_HOUR.store(hh, Ordering::Relaxed);
                    G_SCH_MIN.store(mm, Ordering::Relaxed);
                }
            }
        }

        let th = tag(&x, "theme");
        if let Some(i) = THEMES.iter().position(|t| t.name == th) {
            theme_idx = i;
        }
        let at = tag(&x, "authTime").trim().parse::<i64>().unwrap_or(0);
        G_AUTH_TIME.store(at, Ordering::Relaxed);

        let mut pos = 0;
        while let Some((r, end)) = tag_from(&x, "repo", pos) {
            repos.push(r);
            pos = end;
        }
    }

    let (h_auto, h_sch_en, h_sch_freq, h_sch_day, h_sch_time, h_out, h_git, h_days, h_keep, h_gh, h_7z) = UI.with(|u| {
        let mut u = u.borrow_mut();
        u.theme_idx = theme_idx;
        u.checked = repos;
        (
            u.h_auto, u.h_sch_en, u.h_sch_freq, u.h_sch_day, u.h_sch_time,
            u.h_out, u.h_git, u.h_days, u.h_keep, u.h_gh, u.h_7z,
        )
    });

    SendMessageW(
        h_auto,
        BM_SETCHECK,
        if G_AUTO_START.load(Ordering::Relaxed) { BST_CHECKED } else { BST_UNCHECKED } as usize,
        0,
    );
    apply_auto_start();
    SendMessageW(
        h_sch_en,
        BM_SETCHECK,
        if G_SCH_EN.load(Ordering::Relaxed) { BST_CHECKED } else { BST_UNCHECKED } as usize,
        0,
    );
    SendMessageW(h_sch_freq, CB_SETCURSEL, G_SCH_FREQ.load(Ordering::Relaxed) as usize, 0);
    SendMessageW(h_sch_day, CB_SETCURSEL, G_SCH_DAY.load(Ordering::Relaxed) as usize, 0);
    let mut st: SYSTEMTIME = std::mem::zeroed();
    GetLocalTime(&mut st);
    st.wHour = G_SCH_HOUR.load(Ordering::Relaxed) as u16;
    st.wMinute = G_SCH_MIN.load(Ordering::Relaxed) as u16;
    dtp_set_systemtime(h_sch_time, &st);
    EnableWindow(h_sch_day, bool_to_win(G_SCH_FREQ.load(Ordering::Relaxed) == 1));
    set_window_text(h_out, &out);
    set_window_text(h_git, &git);
    set_window_text(h_days, &G_AUTH_DAYS.load(Ordering::Relaxed).to_string());
    set_window_text(h_keep, &G_KEEP.load(Ordering::Relaxed).to_string());
    set_window_text(h_gh, &gh);
    set_window_text(h_7z, &z);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_escape_and_tag_roundtrip() {
        let raw = "A & B <tag> > C";
        let escaped = esc_xml(raw);
        assert_eq!(escaped, "A &amp; B &lt;tag&gt; &gt; C");
        assert_eq!(unesc_xml(&escaped), raw);

        let xml = format!("<settings><outputDir>{}</outputDir><repo>a/b</repo><repo>c/d</repo></settings>", escaped);
        assert_eq!(tag(&xml, "outputDir"), raw);
        let (r1, p1) = tag_from(&xml, "repo", 0).unwrap();
        let (r2, p2) = tag_from(&xml, "repo", p1).unwrap();
        assert_eq!(r1, "a/b");
        assert_eq!(r2, "c/d");
        assert!(tag_from(&xml, "repo", p2).is_none());
    }

    #[test]
    fn patch_theme_handles_existing_missing_and_empty() {
        let empty = patch_theme(String::new(), "午夜深藍（深）");
        assert!(empty.contains("<theme>午夜深藍（深）</theme>"));

        let replaced = patch_theme(empty, "清爽辦公（淺）");
        assert!(replaced.contains("<theme>清爽辦公（淺）</theme>"));
        assert!(!replaced.contains("午夜深藍"));

        let no_tag = "<settings>\r\n  <keepCount>7</keepCount>\r\n</settings>\r\n".to_string();
        let inserted = patch_theme(no_tag, "暖炭琥珀（深）");
        assert!(inserted.contains("  <theme>暖炭琥珀（深）</theme>\r\n</settings>"));
    }
}
