use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

// 將 Unix 秒數轉換為本地時間（呼叫 Windows GetLocalTime，確保與系統時區完全一致）
#[repr(C)]
#[derive(Default)]
struct SystemTimeWin {
    year: u16,
    month: u16,
    day_of_week: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    milliseconds: u16,
}

extern "system" {
    fn GetLocalTime(lp_system_time: *mut SystemTimeWin);
}

fn find_rc_and_includes() -> (PathBuf, Vec<PathBuf>) {
    let kits_root = Path::new(r"C:\Program Files (x86)\Windows Kits\10");
    let bin_root = kits_root.join("bin");
    let inc_root = kits_root.join("Include");

    // 優先找最新版 Windows 10/11 SDK 的 x64\rc.exe 與對應 Include 目錄
    let mut versions: Vec<String> = fs::read_dir(&bin_root)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.starts_with("10."))
        .collect();
    versions.sort();
    versions.reverse();

    for ver in versions {
        let rc = bin_root.join(&ver).join("x64").join("rc.exe");
        if rc.exists() {
            let mut incs = Vec::new();
            let um = inc_root.join(&ver).join("um");
            let shared = inc_root.join(&ver).join("shared");
            if um.exists() {
                incs.push(um);
            }
            if shared.exists() {
                incs.push(shared);
            }
            return (rc, incs);
        }
    }
    (PathBuf::from("rc.exe"), Vec::new())
}

fn main() {
    println!("cargo:rerun-if-changed=src/app.rc");
    println!("cargo:rerun-if-changed=src/app.manifest");
    println!("cargo:rerun-if-changed=src/github-one.ico");
    println!("cargo:rerun-if-changed=src/bob-logo.bmp");
    println!("cargo:rerun-if-env-changed=BUILD_VER_STR");

    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    if target_arch != "x86_64" {
        panic!("This program requires an x64 (x86_64) target.");
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let mut st = SystemTimeWin::default();
    unsafe { GetLocalTime(&mut st) };

    // 允許由 build.bat 傳入統一時間戳，否則取目前本地時間 YYYYMMDD_HHMMSS
    let (ver_str, ver_num) = if let Ok(v) = env::var("BUILD_VER_STR") {
        let num = env::var("BUILD_VER_NUM").unwrap_or_else(|_| {
            format!(
                "{},{},{},{}",
                st.year,
                st.month as u32 * 100 + st.day as u32,
                st.hour as u32 * 100 + st.minute as u32,
                st.second
            )
        });
        (v, num)
    } else {
        let _ = SystemTime::now().duration_since(UNIX_EPOCH);
        let vs = format!(
            "{:04}{:02}{:02}_{:02}{:02}{:02}",
            st.year, st.month, st.day, st.hour, st.minute, st.second
        );
        let vn = format!(
            "{},{},{},{}",
            st.year,
            st.month as u32 * 100 + st.day as u32,
            st.hour as u32 * 100 + st.minute as u32,
            st.second
        );
        (vs, vn)
    };

    let ver_h = out_dir.join("version.h");
    let content = format!(
        "#define BUILD_VER_STR \"{}\"\r\n#define BUILD_VER_NUM {}\r\n",
        ver_str, ver_num
    );
    fs::write(&ver_h, content).expect("failed to write version.h");

    let res_path = out_dir.join("app.res");
    let (rc_exe, sdk_incs) = find_rc_and_includes();
    let mut cmd = Command::new(&rc_exe);
    cmd.arg("/nologo")
        .arg("/i")
        .arg(&out_dir);
    for inc in &sdk_incs {
        cmd.arg("/i").arg(inc);
    }
    cmd.arg("/fo").arg(&res_path).arg("src/app.rc");

    let status = cmd
        .status()
        .unwrap_or_else(|e| panic!("failed to run rc.exe ({:?}): {}", rc_exe, e));
    if !status.success() {
        panic!("rc.exe failed with status: {}", status);
    }

    // 僅嵌入最終二進位執行檔，避免影響 unit test binary
    println!(
        "cargo:rustc-link-arg-bin=github_repo_backup_x64={}",
        res_path.display()
    );
}
