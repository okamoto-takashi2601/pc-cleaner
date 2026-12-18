use serde::Serialize;
use std::{
    env, fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

#[derive(Serialize)]
pub struct Category {
    pub id: &'static str,
    pub admin: bool,
}

pub const CATEGORIES: &[Category] = &[
    Category { id: "temp", admin: false },
    Category { id: "browser", admin: false },
    Category { id: "thumbs", admin: false },
    Category { id: "update", admin: true },
    Category { id: "recycle", admin: false },
];

#[derive(Serialize, Default, Clone)]
pub struct CatResult {
    pub id: String,
    pub bytes: u64,
    pub files: u64,
    pub skipped: u64,
}

struct Root {
    path: PathBuf,
    prefix: Option<&'static str>,
}

fn root(path: PathBuf) -> Root {
    Root { path, prefix: None }
}

fn roots(id: &str) -> Vec<Root> {
    let local = env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let win = PathBuf::from(env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()));
    match id {
        "temp" => vec![root(env::temp_dir()), root(win.join("Temp")), root(win.join("Prefetch"))],
        "browser" => local.map(|l| browser_roots(&l)).unwrap_or_default(),
        "thumbs" => local
            .map(|l| {
                vec![Root {
                    path: l.join("Microsoft/Windows/Explorer"),
                    prefix: Some("thumbcache_"),
                }]
            })
            .unwrap_or_default(),
        "update" => vec![root(win.join("SoftwareDistribution/Download"))],
        _ => vec![],
    }
}

fn browser_roots(local: &Path) -> Vec<Root> {
    let mut out = vec![];
    for base in [
        "Google/Chrome/User Data",
        "Microsoft/Edge/User Data",
        "BraveSoftware/Brave-Browser/User Data",
    ] {
        let user_data = local.join(base);
        let Ok(entries) = fs::read_dir(&user_data) else { continue };
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name == "Default" || name.starts_with("Profile ") {
                for sub in ["Cache", "Code Cache", "GPUCache"] {
                    out.push(root(user_data.join(&name).join(sub)));
                }
            }
        }
    }
    if let Ok(entries) = fs::read_dir(local.join("Mozilla/Firefox/Profiles")) {
        for e in entries.flatten() {
            out.push(root(e.path().join("cache2")));
        }
    }
    out
}

fn walk(dir: &Path, prefix: Option<&str>, cutoff: SystemTime, delete: bool, r: &mut CatResult) -> bool {
    let Ok(entries) = fs::read_dir(dir) else { return false };
    let mut empty = true;
    for e in entries.flatten() {
        let Ok(ft) = e.file_type() else { empty = false; continue };
        if ft.is_symlink() {
            empty = false;
        } else if ft.is_dir() {
            let child_empty = walk(&e.path(), prefix, cutoff, delete, r);
            if delete && prefix.is_none() && child_empty && fs::remove_dir(e.path()).is_ok() {
                continue;
            }
            empty = false;
        } else {
            let name = e.file_name();
            let matches = prefix.map_or(true, |p| name.to_string_lossy().starts_with(p));
            let Ok(meta) = e.metadata() else { empty = false; continue };
            let old = meta.modified().map_or(false, |m| m <= cutoff);
            if !matches || !old {
                empty = false;
                continue;
            }
            if !delete {
                r.bytes += meta.len();
                r.files += 1;
            } else if fs::remove_file(e.path()).is_ok() {
                r.bytes += meta.len();
                r.files += 1;
            } else {
                r.skipped += 1;
                empty = false;
            }
        }
    }
    empty
}

#[cfg(windows)]
fn recycle_bin(delete: bool) -> CatResult {
    use windows_sys::Win32::UI::Shell::{SHEmptyRecycleBinW, SHQueryRecycleBinW, SHQUERYRBINFO};
    let mut r = CatResult { id: "recycle".into(), ..Default::default() };
    unsafe {
        let mut info = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32, i64Size: 0, i64NumItems: 0 };
        if SHQueryRecycleBinW(std::ptr::null(), &mut info) == 0 {
            r.bytes = info.i64Size.max(0) as u64;
            r.files = info.i64NumItems.max(0) as u64;
        }
        if delete && r.files > 0 {
            const NO_CONFIRM_PROGRESS_SOUND: u32 = 0x1 | 0x2 | 0x4;
            SHEmptyRecycleBinW(std::ptr::null_mut(), std::ptr::null(), NO_CONFIRM_PROGRESS_SOUND);
        }
    }
    r
}

pub fn run(ids: &[String], min_age_days: u64, delete: bool) -> Vec<CatResult> {
    let cutoff = SystemTime::now()
        .checked_sub(Duration::from_secs(min_age_days * 86400))
        .unwrap_or(SystemTime::UNIX_EPOCH);
    ids.iter()
        .filter(|id| CATEGORIES.iter().any(|c| c.id == id.as_str()))
        .map(|id| {
            if id == "recycle" {
                return recycle_bin(delete);
            }
            let mut r = CatResult { id: id.clone(), ..Default::default() };
            for root in roots(id) {
                walk(&root.path, root.prefix, cutoff, delete, &mut r);
            }
            r
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;

    #[test]
    fn deletes_only_old_files_and_empty_dirs() {
        let base = env::temp_dir().join(format!("pcc_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("old_dir")).unwrap();
        fs::create_dir_all(base.join("mixed")).unwrap();
        fs::write(base.join("old_dir/a.tmp"), [0u8; 100]).unwrap();
        fs::write(base.join("mixed/old.tmp"), [0u8; 50]).unwrap();
        fs::write(base.join("mixed/new.tmp"), [0u8; 10]).unwrap();
        let old = SystemTime::now() - Duration::from_secs(10 * 86400);
        for p in ["old_dir/a.tmp", "mixed/old.tmp"] {
            File::options().write(true).open(base.join(p)).unwrap().set_modified(old).unwrap();
        }
        let cutoff = SystemTime::now() - Duration::from_secs(3 * 86400);

        let mut scan = CatResult::default();
        walk(&base, None, cutoff, false, &mut scan);
        assert_eq!((scan.bytes, scan.files), (150, 2));
        assert!(base.join("old_dir/a.tmp").exists());

        let mut del = CatResult::default();
        walk(&base, None, cutoff, true, &mut del);
        assert_eq!((del.bytes, del.files, del.skipped), (150, 2, 0));
        assert!(!base.join("old_dir").exists());
        assert!(!base.join("mixed/old.tmp").exists());
        assert!(base.join("mixed/new.tmp").exists());
        fs::remove_dir_all(&base).unwrap();
    }
}
