//! Per-user Windows setup. The release asset is the application itself.
use anyhow::{Context, Result};
use std::{
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use windows::{
    Win32::{
        System::Com::*,
        UI::Shell::{IShellLinkW, ShellLink},
    },
    core::{HSTRING, Interface},
};
pub const ASSET: &str = "SunTap-Beta-Setup.exe";

pub fn installed_path() -> Result<PathBuf> {
    Ok(
        PathBuf::from(std::env::var_os("LOCALAPPDATA").context("Missing LocalAppData")?)
            .join("Programs")
            .join("SunTap Beta")
            .join("suntapbeta.exe"),
    )
}

fn copy_app(source: &Path, target: &Path, shortcut: &Path) -> Result<()> {
    let folder = target.parent().context("Missing installation folder")?;
    fs::create_dir_all(folder)?;
    fs::create_dir_all(shortcut.parent().context("Missing Start menu")?)?;
    let temp = target.with_extension(format!("{}.tmp", std::process::id()));
    fs::copy(source, &temp)?;
    if let Err(err) = fs::rename(&temp, target) {
        let _ = fs::remove_file(&temp);
        return Err(err).context("Close SunTap Beta and try setup again");
    }
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let result = (|| -> Result<()> {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(&HSTRING::from(target))?;
            link.SetWorkingDirectory(&HSTRING::from(folder))?;
            link.cast::<IPersistFile>()?
                .Save(&HSTRING::from(shortcut), true)?;
            Ok(())
        })();
        CoUninitialize();
        result
    }
}

pub fn setup(source: &Path, launch: bool) -> Result<()> {
    let target = installed_path()?;
    let shortcut = PathBuf::from(std::env::var_os("APPDATA").context("Missing AppData")?)
        .join(r"Microsoft\Windows\Start Menu\Programs\SunTap Beta.lnk");
    copy_app(source, &target, &shortcut)?;
    if launch {
        // Explorer launches setup with a private console. main() may already
        // have detached it, so never inherit its invalid standard handles.
        Command::new(&target)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .current_dir(target.parent().unwrap())
            .creation_flags(0x08000000)
            .spawn().context("SunTap Beta was installed, but could not start")?;
    }
    Ok(())
}

pub fn is_setup(path: &Path) -> bool {
    path.file_name().and_then(|f| f.to_str()).is_some_and(|s| {
        s.eq_ignore_ascii_case(ASSET) || s.to_ascii_lowercase().starts_with("suntap-beta-setup (")
    })
}

pub fn report_error(error: &anyhow::Error) {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW};
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(format!("{error:#}")),
            windows::core::w!("SunTap Beta setup"),
            MB_ICONERROR,
        );
    }
}

#[test]
fn install_and_replace_in_isolated_profile() -> Result<()> {
    let folder = std::env::temp_dir().join(format!("suntap-package-{}", std::process::id()));
    fs::create_dir(&folder)?;
    let source = folder.join(ASSET);
    let target = folder.join("app").join("suntapbeta.exe");
    let link = folder.join("Start Menu").join("SunTap Beta.lnk");
    for data in [b"old", b"new"] {
        fs::write(&source, data)?;
        copy_app(&source, &target, &link)?;
        assert_eq!(fs::read(&target)?, data);
        assert!(link.metadata()?.len() > 0);
    }
    fs::remove_dir_all(folder)?;
    Ok(())
}

#[test]
fn setup_and_profile_are_specific_to_suntap() {
    assert!(is_setup(Path::new("SunTap-Beta-Setup.exe")));
    assert!(is_setup(Path::new("SunTap-Beta-Setup (1).exe")));
    assert!(!is_setup(Path::new("BUA-Dive-Setup.exe")));
    assert!(!is_setup(Path::new("suntapbeta.exe")));
    assert!(installed_path().unwrap().ends_with(r"Programs\SunTap Beta\suntapbeta.exe"));
    assert!(buadive_core::AppConfig::config_path().ends_with(r"SunTapBeta\config.json"));
}
