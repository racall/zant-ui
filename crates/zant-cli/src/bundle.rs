//! Packaging: compile, the macOS `.app` bundle (icon, Info.plist, codesign),
//! the Windows program folder and the entity the package scripts receive.
//! Artifacts come from `target/{debug,release}/<name>` and outputs go under
//! `target/`.

use crate::generate::{self, PlistExtras};
use crate::png;
use crate::{IS_WINDOWS, app_exe_path, fail, ok, run_inherit, step};
use std::path::{Path, PathBuf};

pub fn compile_app(root: &str, release: bool) {
    if let Err(err) = crate::ensure_rust_project(root) {
        fail(tr!(en: "Could not compile: {err}", zh: "无法编译：{err}", err = err));
    }
    let args = crate::build_args(release);
    step(if release {
        tr!(en: "Compiling (release)", zh: "正在编译（release）")
    } else {
        tr!(en: "Compiling", zh: "正在编译")
    });
    run_inherit(&args, root);
    ok(tr!(en: "Build complete", zh: "编译完成"));
}

/// `zant package`: build and make the local-test artifact. Returns its path.
pub fn package_app(root: &str, cfg: &crate::app_config::AppConfig, release: bool) -> String {
    compile_app(root, release);
    if IS_WINDOWS {
        return package_windows(root, cfg).unwrap_or_else(|err| {
            fail(tr!(en: "Could not create application directory: {err}", zh: "生成程序目录失败：{err}", err = err));
        });
    }
    let exe = app_exe_path(root, release);
    let ent = if cfg.sandbox || cfg.entitlements.is_some() {
        Some(format!("{root}/app.entitlements"))
    } else {
        None
    };
    build_mac_bundle(
        root,
        cfg,
        &exe,
        &BundleOptions {
            identity: cfg.signing_identity.clone(),
            entitlements: ent,
            ..BundleOptions::default()
        },
    )
}

#[derive(Debug, Clone)]
pub struct BundleOptions {
    /// codesign identity; "none" = ad-hoc
    pub identity: String,
    pub entitlements: Option<String>,
    /// Contents/embedded.provisionprofile (Mac App Store)
    pub provisioning_profile: Option<String>,
    /// a keychain to find the identity in (`zant build` with a CI certificate)
    pub keychain: Option<String>,
    pub plist: PlistExtras,
}

impl Default for BundleOptions {
    fn default() -> Self {
        BundleOptions {
            identity: "none".to_string(),
            entitlements: None,
            provisioning_profile: None,
            keychain: None,
            plist: PlistExtras::default(),
        }
    }
}

/// `target/<title>.app` from the compiled executable: icon, Info.plist,
/// signature (hardened runtime and a secure timestamp with a real identity).
pub fn build_mac_bundle(
    root: &str,
    cfg: &crate::app_config::AppConfig,
    exe: &Path,
    opts: &BundleOptions,
) -> String {
    let app_name = &cfg.title;
    if app_name.contains('/') {
        fail(tr!(en: "App title cannot contain '/'", zh: "应用标题不能包含 '/'"));
    }
    let app_path = format!("{root}/target/{app_name}.app");
    let _ = std::fs::remove_dir_all(&app_path);
    let macos_path = format!("{app_path}/Contents/MacOS");
    std::fs::create_dir_all(&macos_path).unwrap_or_else(|err| {
        fail(tr!(en: "Could not create {macos_path}: {err}", zh: "无法创建 {macos_path}：{err}", err = err, macos_path = macos_path));
    });

    let dst_exe = format!("{macos_path}/app");
    std::fs::copy(exe, &dst_exe).unwrap_or_else(|err| {
        fail(
            tr!(en: "Could not copy {} to {dst_exe}: {err}", zh: "无法复制 {} 到 {dst_exe}：{err}",
            exe.to_string_lossy()
        , dst_exe = dst_exe, err = err),
        );
    });

    let mut extras = opts.plist.clone();
    extras.icon = write_mac_icon(root, &app_path).unwrap_or_else(|err| {
        fail(
            tr!(en: "Could not generate app icon: {err}", zh: "生成应用图标失败：{err}", err = err),
        );
    });
    let plist = generate::generate_info_plist_for(cfg, &extras);
    let plist_path = format!("{app_path}/Contents/Info.plist");
    crate::write_file(Path::new(&plist_path), plist.as_bytes()).unwrap_or_else(|err| {
        fail(tr!(en: "Could not write {plist_path}: {err}", zh: "无法写入 {plist_path}：{err}", err = err, plist_path = plist_path));
    });
    if let Some(profile) = &opts.provisioning_profile {
        let dst = format!("{app_path}/Contents/embedded.provisionprofile");
        std::fs::copy(profile, &dst).unwrap_or_else(|err| {
            fail(tr!(en: "Could not copy provisioning profile {profile}: {err}", zh: "无法复制描述文件 {profile}：{err}", err = err, profile = profile));
        });
    }

    let identity = if opts.identity.is_empty() {
        "none"
    } else {
        &opts.identity
    };
    let mut sign_argv: Vec<String> = vec![
        "codesign".to_string(),
        "--force".to_string(),
        "--deep".to_string(),
    ];
    if let Some(ent) = &opts.entitlements {
        sign_argv.push("--entitlements".to_string());
        sign_argv.push(ent.clone());
    }
    if let Some(kc) = &opts.keychain {
        sign_argv.push("--keychain".to_string());
        sign_argv.push(kc.clone());
    }
    if identity == "none" {
        sign_argv.push("--sign".to_string());
        sign_argv.push("-".to_string());
    } else {
        sign_argv.push("--options".to_string());
        sign_argv.push("runtime".to_string());
        sign_argv.push("--timestamp".to_string());
        sign_argv.push("--sign".to_string());
        sign_argv.push(identity.to_string());
    }
    sign_argv.push(app_path.clone());
    step(&tr!(en: "Signing ({})", zh: "正在签名（{}）",
        if identity == "none" {
            "Ad-hoc"
        } else {
            identity
        }
    ));
    run_inherit(&sign_argv, root);
    ok(&tr!(en: "Generated {app_path}", zh: "已生成 {app_path}", app_path = app_path));
    app_path
}

/// `Contents/Resources/AppIcon.icns` from assets/icons/app-macos.png
/// (1024×1024, Apple icon grid): the ten iconset sizes are resized here,
/// iconutil packs them. Returns false when the project has no icon.
fn write_mac_icon(root: &str, app_path: &str) -> std::io::Result<bool> {
    let source = Path::new(root).join("assets/icons/app-macos.png");
    let data = match crate::read_file(&source) {
        Ok(data) => data,
        Err(_) => return Ok(false),
    };
    let img = png::decode(&data).unwrap_or_else(|err| {
        fail(tr!(en: "Could not read {} ({err}): expected an 8-bit, non-interlaced PNG", zh: "{} 无法读取（{err}）：需要 8 位、非隔行扫描的 PNG",
            source.to_string_lossy()
        , err = err));
    });
    if img.width != 1024 || img.height != 1024 {
        fail(
            tr!(en: "{} is {}×{}; macOS app icons must be 1024×1024 (Apple icon grid: centered 824×824 artwork)", zh: "{} 是 {}×{}；macOS 应用图标需要 1024×1024（苹果图标网格：主体 824×824 居中）",
                source.to_string_lossy(),
                img.width,
                img.height
            ),
        );
    }
    step(tr!(en: "Generating app icon AppIcon.icns", zh: "生成应用图标 AppIcon.icns"));
    let iconset = PathBuf::from(root).join("target/AppIcon.iconset");
    let _ = std::fs::remove_dir_all(&iconset);
    std::fs::create_dir_all(&iconset)?;
    for size in [16u32, 32, 128, 256, 512] {
        for scale in [1u32, 2] {
            let px = size * scale;
            let resized = if px == img.width {
                img.clone()
            } else {
                png::resize(&img, px, px)
            };
            let name = if scale == 1 {
                format!("icon_{size}x{size}.png")
            } else {
                format!("icon_{size}x{size}@2x.png")
            };
            let encoded = png::encode(&resized).unwrap_or_else(|err| {
                fail(tr!(en: "Could not encode icon: {err}", zh: "无法编码图标：{err}", err = err));
            });
            crate::write_file(&iconset.join(name), &encoded)?;
        }
    }
    let resources = Path::new(app_path).join("Contents/Resources");
    std::fs::create_dir_all(&resources)?;
    let icns = resources.join("AppIcon.icns");
    run_inherit(
        &[
            "iconutil".to_string(),
            "-c".to_string(),
            "icns".to_string(),
            "-o".to_string(),
            icns.to_string_lossy().into_owned(),
            iconset.to_string_lossy().into_owned(),
        ],
        root,
    );
    let _ = std::fs::remove_dir_all(&iconset);
    ok(tr!(en: "App icon generated", zh: "应用图标已生成"));
    Ok(true)
}

/// Windows: a folder with the exe, pdfium.dll and the MSVC runtime, ready to
/// zip or run anywhere on Windows 10+. (The Skia bridge is linked statically,
/// so there is no Skia DLL to copy.)
pub fn package_windows(root: &str, cfg: &crate::app_config::AppConfig) -> std::io::Result<String> {
    for bad in ['/', '\\', ':', '*', '?', '"', '<', '>', '|'] {
        if cfg.title.contains(bad) {
            fail(
                tr!(en: "App title cannot contain {bad}", zh: "应用标题不能包含 {bad}", bad = bad),
            );
        }
    }
    let out = PathBuf::from(root).join("target").join(&cfg.title);
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out)?;
    let release_dir = app_exe_path(root, true)
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from(root).join("target/release"));
    let exe_name = format!("{}.exe", cfg.title);
    let files = [
        (
            release_dir.join(format!("{}.exe", crate::app_target(root).name)),
            exe_name.clone(),
        ),
        (release_dir.join("pdfium.dll"), "pdfium.dll".to_string()),
    ];
    for (src, dst) in files {
        let dst = out.join(dst);
        if let Err(err) = std::fs::copy(&src, &dst)
            && src.file_name().and_then(|n| n.to_str()) != Some("pdfium.dll")
        {
            return Err(err);
        }
    }
    // Ship the MSVC runtime the exe needs next to it (the copy installed with
    // a prebuilt bridge, else the system's).
    let system_root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string());
    for name in ["vcruntime140.dll", "vcruntime140_1.dll", "msvcp140.dll"] {
        let local = release_dir.join(name);
        let src = if local.is_file() {
            local
        } else {
            Path::new(&system_root).join("System32").join(name)
        };
        let _ = std::fs::copy(src, out.join(name));
    }
    if let Some(command) = &cfg.cli_command {
        let launcher = build_launcher(root, &exe_name)?;
        std::fs::create_dir_all(out.join("bin"))?;
        std::fs::copy(launcher, out.join("bin").join(format!("{command}.exe")))?;
    }
    ok(&tr!(en: "Generated {}", zh: "已生成 {}", out.to_string_lossy()));
    Ok(out.to_string_lossy().into_owned())
}

/// `cli.command` on Windows: the console launcher (`crates/zant-launcher`)
/// that runs `..\<exe_name>` from a terminal and waits for it. Built from the
/// installed Zant sources into `target/zant-launcher`.
fn build_launcher(root: &str, exe_name: &str) -> std::io::Result<PathBuf> {
    let zant_root = crate::zant_root();
    let target = PathBuf::from(root).join("target").join("zant-launcher");
    step(tr!(en: "Compiling the command-line launcher", zh: "正在编译命令行启动器"));
    let status = std::process::Command::new(crate::cargo_exe())
        .args([
            "build",
            "--release",
            "-p",
            "zant-launcher",
            "--manifest-path",
        ])
        .arg(zant_root.join("Cargo.toml"))
        // the Zant checkout's rust-toolchain.toml
        .current_dir(zant_root)
        .env("CARGO_TARGET_DIR", &target)
        .env("ZANT_LAUNCHER_TARGET", exe_name)
        .status()?;
    if !status.success() {
        return Err(std::io::Error::other("zant-launcher build failed"));
    }
    let exe = target.join("release").join(if IS_WINDOWS {
        "zant-launcher.exe"
    } else {
        "zant-launcher"
    });
    Ok(exe)
}

/// The Windows app icon (`assets/icons/app-windows.png`) as a decoded image,
/// for the `.ico` / MSIX logos; `None` when the project has no icon.
pub fn app_icon(root: &str) -> std::io::Result<Option<png::Image>> {
    let source = Path::new(root).join("assets/icons/app-windows.png");
    let data = match crate::read_file(&source) {
        Ok(data) => data,
        Err(_) => return Ok(None),
    };
    let img = png::decode(&data).unwrap_or_else(|err| {
        fail(tr!(en: "Could not read {} ({err}): expected an 8-bit, non-interlaced PNG", zh: "{} 无法读取（{err}）：需要 8 位、非隔行扫描的 PNG",
            source.to_string_lossy()
        , err = err));
    });
    Ok(Some(img))
}
