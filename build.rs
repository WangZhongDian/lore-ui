use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-env-changed=RC");
    println!("cargo:rerun-if-env-changed=WINDRES");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    let rc_path = manifest_dir.join("assets/icon.rc");

    // 1. Explicit RC environment variable (trusted absolute path provided by user / CI).
    if let Ok(rc_env) = env::var("RC") {
        let p = PathBuf::from(&rc_env);
        if target_env == "msvc" {
            if embed_with_msvc_rc(&p, &rc_path, &out_dir, &manifest_dir) {
                return;
            }
        } else if embed_with_windres(&p, &rc_path, &out_dir, &manifest_dir) {
            return;
        }
        println!("cargo:warning=RC environment variable ({rc_env}) failed to compile icon resource");
    }

    if target_env == "msvc" {
        // 2. Locate Microsoft's SDK rc.exe via SDK root + strict version-directory filtering.
        //    Never invoke bare `rc.exe` from PATH on MSVC builds because Embarcadero/Delphi's
        //    `rc.exe` uses incompatible flags (/nologo is rejected with RC1106).
        for sdk_rc in find_microsoft_sdk_rc_candidates() {
            if embed_with_msvc_rc(&sdk_rc, &rc_path, &out_dir, &manifest_dir) {
                return;
            }
        }

        // 3. Optional llvm-rc (supported by Rust/LLVM projects) with Windows-style flags.
        if embed_with_msvc_rc(Path::new("llvm-rc"), &rc_path, &out_dir, &manifest_dir) {
            return;
        }

        // 4. Fallback: windres (e.g. MSYS2 environment) producing a COFF object.
        for wr in windres_candidates() {
            if embed_with_windres(&wr, &rc_path, &out_dir, &manifest_dir) {
                return;
            }
        }

        println!("cargo:warning=未能找到微软 Windows SDK 的 rc.exe 嵌入图标。请安装 Windows 10/11 SDK，或设置环境变量 RC 指向 rc.exe。");
    } else {
        // GNU / MinGW target
        for wr in windres_candidates() {
            if embed_with_windres(&wr, &rc_path, &out_dir, &manifest_dir) {
                return;
            }
        }
        // Last resort on MinGW: Microsoft rc.exe can also compile resources.
        for sdk_rc in find_microsoft_sdk_rc_candidates() {
            if embed_with_msvc_rc(&sdk_rc, &rc_path, &out_dir, &manifest_dir) {
                return;
            }
        }
        println!("cargo:warning=未能找到 windres 嵌入图标。请安装 mingw-w64 或设置 WINDRES 环境变量。");
    }
}

fn embed_with_msvc_rc(exe: &Path, rc_path: &Path, out_dir: &Path, manifest_dir: &Path) -> bool {
    let res_path = out_dir.join("lore_icon.res");
    let _ = std::fs::remove_file(&res_path);
    let status = Command::new(exe)
        .arg("/nologo")
        .arg(format!("/fo{}", res_path.display()))
        .arg(format!("/i{}", manifest_dir.display()))
        .current_dir(manifest_dir)
        .arg(rc_path)
        .output();
    match status {
        Ok(out) if out.status.success() && res_path.exists() => {
            println!("cargo:rustc-link-arg={}", res_path.display());
            true
        }
        Ok(out) => {
            // Suppress noisy output from non-Microsoft rc.exe candidates; only report verbose for explicit ones.
            if !out.stderr.is_empty() {
                let msg = String::from_utf8_lossy(&out.stderr);
                if msg.contains("Microsoft") || msg.contains("Resource Compiler") {
                    println!("cargo:warning=rc.exe failed ({}): {}", exe.display(), msg.trim());
                }
            }
            false
        }
        Err(_) => false,
    }
}

fn embed_with_windres(exe: &Path, rc_path: &Path, out_dir: &Path, manifest_dir: &Path) -> bool {
    let obj_path = out_dir.join("lore_icon.o");
    let _ = std::fs::remove_file(&obj_path);
    let status = Command::new(exe)
        .arg("--input-format=rc")
        .arg("--output-format=coff")
        .arg("-I")
        .arg(manifest_dir)
        .arg(rc_path)
        .arg("-o")
        .arg(&obj_path)
        .current_dir(manifest_dir)
        .output();
    match status {
        Ok(out) if out.status.success() && obj_path.exists() => {
            println!("cargo:rustc-link-arg={}", obj_path.display());
            true
        }
        _ => false,
    }
}

fn windres_candidates() -> Vec<PathBuf> {
    let target = env::var("TARGET").unwrap_or_default();
    let mut list = Vec::new();
    if let Ok(w) = env::var("WINDRES") {
        if !w.trim().is_empty() {
            list.push(PathBuf::from(w));
        }
    }
    list.push(PathBuf::from(format!("{target}-windres")));
    list.push(PathBuf::from("x86_64-w64-mingw32-windres"));
    list.push(PathBuf::from("windres"));
    list
}

/// Discover Microsoft `rc.exe` paths using WindowsSdkDir / registry KitsRoot10,
/// only ever selecting numeric version directories (never `x64` or `x86`).
fn find_microsoft_sdk_rc_candidates() -> Vec<PathBuf> {
    let mut kits_roots: Vec<PathBuf> = Vec::new();
    if let Ok(d) = env::var("WindowsSdkDir") {
        kits_roots.push(PathBuf::from(d));
    }
    if let Some(d) = query_kits_root_from_registry() {
        kits_roots.push(PathBuf::from(d));
    }
    kits_roots.push(PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10"));
    kits_roots.push(PathBuf::from(r"C:\Program Files\Windows Kits\10"));

    let mut out = Vec::new();
    for root in kits_roots {
        let bin = root.join("bin");
        if let Some(rc) = select_best_versioned_rc(&bin) {
            if !out.contains(&rc) {
                out.push(rc);
            }
        }
        let direct = bin.join("x64").join("rc.exe");
        if direct.is_file() && !out.contains(&direct) {
            out.push(direct);
        }
    }
    out
}

fn query_kits_root_from_registry() -> Option<String> {
    // Use reg.exe query (available on all Windows 10/11 systems) to read KitsRoot10.
    for key in [
        r"HKLM\SOFTWARE\Microsoft\Windows Kits\InstalledRoots",
        r"HKLM\SOFTWARE\WOW6432Node\Microsoft\Microsoft SDKs\Windows\v10.0",
    ] {
        let value_name = if key.contains("InstalledRoots") {
            "KitsRoot10"
        } else {
            "InstallationFolder"
        };
        let out = Command::new("reg.exe")
            .args(["query", key, "/v", value_name])
            .output()
            .ok()?;
        if !out.status.success() {
            continue;
        }
        let text = String::from_utf8_lossy(&out.stdout);
        for line in text.lines() {
            if line.contains(value_name) {
                if let Some(pos) = line.find("REG_SZ") {
                    let val = line[pos + 6..].trim();
                    if !val.is_empty() {
                        return Some(val.to_string());
                    }
                }
            }
        }
    }
    None
}

/// Given `<SDK>\bin`, pick `<version>\x64\rc.exe` where `<version>` consists purely
/// of numeric dot-separated parts (e.g. `10.0.26100.0`), sorted numerically.
fn select_best_versioned_rc(bin_dir: &Path) -> Option<PathBuf> {
    let entries = std::fs::read_dir(bin_dir).ok()?;
    let mut versions: Vec<(Vec<u64>, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let parts: Vec<&str> = name.split('.').collect();
        // Require a dotted version like 10.0.xxxxx.0 — excludes "x64", "x86", "arm64", etc.
        if parts.len() < 2 || parts.iter().any(|p| p.is_empty() || !p.chars().all(|c| c.is_ascii_digit())) {
            continue;
        }
        let nums: Vec<u64> = parts.iter().map(|p| p.parse::<u64>().unwrap_or(0)).collect();
        let candidate = path.join("x64").join("rc.exe");
        if candidate.is_file() {
            versions.push((nums, candidate));
        }
    }
    versions.sort_by(|a, b| a.0.cmp(&b.0));
    versions.pop().map(|(_, p)| p)
}
