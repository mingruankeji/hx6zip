use std::{
    env, fs,
    ffi::OsString,
    io::Write,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

use crate::ui::localization::Language;

const APPIMAGE_NAME: &str = "Hx6Zip.AppImage";
const OWNER_MARKER: &str = "# X-Hx6Zip-Managed: true";
const APPIMAGE_ICON: &[u8] = include_bytes!("../installer/linux/hx6zip.png");
const ARCHIVE_MIME_TYPES: &str = "application/zip;application/x-7z-compressed;application/vnd.rar;application/x-rar;application/vnd.ms-cab-compressed;application/x-iso9660-image;application/x-tar;application/gzip;application/x-bzip2;application/x-xz;application/zstd;application/x-lzip;application/x-cpio;application/x-lzma;";

struct MenuAction {
    id: &'static str,
    flag: &'static str,
    english: &'static str,
    chinese: &'static str,
}

const CREATE_ACTIONS: &[MenuAction] = &[
    MenuAction {
        id: "CreateZip",
        flag: "--create-zip",
        english: "Create ZIP",
        chinese: "压缩为 ZIP",
    },
    MenuAction {
        id: "CreateSevenZip",
        flag: "--create-7z",
        english: "Create 7z",
        chinese: "压缩为 7z",
    },
    MenuAction {
        id: "CreateEachZip",
        flag: "--create-each-zip",
        english: "Create separate ZIPs",
        chinese: "分别压缩为 ZIP",
    },
    MenuAction {
        id: "ConfigureCreate",
        flag: "--add-to-archive",
        english: "Add to archive...",
        chinese: "添加到压缩文件...",
    },
];

const EXTRACT_ACTIONS: &[MenuAction] = &[
    MenuAction {
        id: "ExtractHere",
        flag: "--extract-here",
        english: "Extract here",
        chinese: "解压到此处",
    },
    MenuAction {
        id: "ExtractFolder",
        flag: "--extract-folder",
        english: "Extract to folder",
        chinese: "解压到同名文件夹",
    },
    MenuAction {
        id: "ConfigureExtract",
        flag: "--extract-to",
        english: "Choose extraction location...",
        chinese: "选择解压位置...",
    },
];

#[derive(Debug, Deserialize, Serialize)]
struct IntegrationState {
    version: u32,
    data_home: PathBuf,
}

struct Paths {
    app_dir: PathBuf,
    appimage: PathBuf,
    owner_marker: PathBuf,
    state: PathBuf,
    desktop_entry: PathBuf,
    icon: PathBuf,
    dolphin_create: PathBuf,
    dolphin_extract: PathBuf,
    deepin_create: PathBuf,
    deepin_extract: PathBuf,
    nautilus_scripts: PathBuf,
    caja_scripts: PathBuf,
}

pub fn handle_command_line(args: &[OsString]) -> Result<bool> {
    let mut args = args.iter();
    let Some(command) = args.next() else {
        return Ok(false);
    };

    match command.to_str() {
        Some("--install-desktop-integration") => {
            ensure!(
                args.next().is_none(),
                "--install-desktop-integration does not accept extra arguments"
            );
            let source =
                env::var_os("APPIMAGE").context("Run this command from the Hx6Zip AppImage")?;
            let source =
                fs::canonicalize(source).context("Could not locate the running AppImage")?;
            let home = user_home()?;
            let data_home = xdg_data_home(&home);
            let language = Language::system_default();
            install(&source, &home, &data_home, language)?;
            refresh_desktop_database(&data_home)?;
            println!(
                "Hx6Zip desktop integration installed for {}.",
                if language == Language::Chinese {
                    "Simplified Chinese"
                } else {
                    "English"
                }
            );
            println!("Menu actions are available in supported file managers.");
            Ok(true)
        }
        Some("--uninstall-desktop-integration") => {
            ensure!(
                args.next().is_none(),
                "--uninstall-desktop-integration does not accept extra arguments"
            );
            let home = user_home()?;
            if let Some(data_home) = uninstall(&home)? {
                refresh_desktop_database(&data_home)?;
                println!("Hx6Zip desktop integration and its installed AppImage were removed.");
            } else {
                println!("Hx6Zip desktop integration is not installed.");
            }
            Ok(true)
        }
        _ => Ok(false),
    }
}

fn user_home() -> Result<PathBuf> {
    directories::BaseDirs::new()
        .map(|dirs| dirs.home_dir().to_path_buf())
        .context("Could not determine the current user's home directory")
}

fn xdg_data_home(home: &Path) -> PathBuf {
    env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home.join(".local/share"))
}

fn paths(home: &Path, data_home: &Path) -> Paths {
    let app_dir = home.join(".local/opt/hx6zip");
    let applications = data_home.join("applications");
    Paths {
        appimage: app_dir.join(APPIMAGE_NAME),
        owner_marker: app_dir.join(".hx6zip-integration"),
        state: app_dir.join(".hx6zip-integration-state.json"),
        app_dir,
        desktop_entry: applications.join("hx6zip-appimage.desktop"),
        icon: data_home.join("icons/hicolor/512x512/apps/hx6zip-appimage.png"),
        dolphin_create: data_home.join("kio/servicemenus/hx6zip-create.desktop"),
        dolphin_extract: data_home.join("kio/servicemenus/hx6zip-extract.desktop"),
        deepin_create: data_home.join("deepin/dde-file-manager/context-menus/hx6zip-create.conf"),
        deepin_extract: data_home.join("deepin/dde-file-manager/context-menus/hx6zip-extract.conf"),
        nautilus_scripts: data_home.join("nautilus/scripts/Hx6Zip"),
        caja_scripts: home.join(".config/caja/scripts/Hx6Zip"),
    }
}

fn install(source: &Path, home: &Path, data_home: &Path, language: Language) -> Result<()> {
    ensure!(
        source.is_file(),
        "The AppImage source is not a regular file"
    );
    let source = fs::canonicalize(source).context("Could not resolve the AppImage path")?;
    let current_paths = paths(home, data_home);
    ensure_app_dir(&current_paths)?;

    if let Some(old_data_home) = read_state(&current_paths)?.map(|state| state.data_home) {
        if old_data_home != data_home {
            remove_integration_files(&paths(home, &old_data_home))?;
        }
    }

    write_state(
        &current_paths,
        &IntegrationState {
            version: 1,
            data_home: data_home.to_path_buf(),
        },
    )?;
    install_appimage(&source, &current_paths.appimage)?;
    write_owned_file(
        &current_paths.desktop_entry,
        &desktop_entry(&current_paths)?,
        0o644,
    )?;
    install_icon(&current_paths.icon)?;
    write_owned_file(
        &current_paths.dolphin_create,
        &dolphin_menu(&current_paths, CREATE_ACTIONS, false, language)?,
        0o755,
    )?;
    write_owned_file(
        &current_paths.dolphin_extract,
        &dolphin_menu(&current_paths, EXTRACT_ACTIONS, true, language)?,
        0o755,
    )?;
    write_owned_file(
        &current_paths.deepin_create,
        &deepin_menu(&current_paths, CREATE_ACTIONS, false, language)?,
        0o644,
    )?;
    write_owned_file(
        &current_paths.deepin_extract,
        &deepin_menu(&current_paths, EXTRACT_ACTIONS, true, language)?,
        0o644,
    )?;
    install_file_manager_scripts(&current_paths, language)?;
    Ok(())
}

fn ensure_app_dir(paths: &Paths) -> Result<()> {
    match fs::symlink_metadata(&paths.app_dir) {
        Ok(metadata) => ensure!(
            metadata.is_dir() && !metadata.file_type().is_symlink(),
            "Refusing to use a non-directory Hx6Zip integration path"
        ),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir_all(&paths.app_dir)
                .context("Could not create the user-local Hx6Zip directory")?;
        }
        Err(error) => return Err(error).context("Could not inspect the Hx6Zip directory"),
    }

    match fs::symlink_metadata(&paths.owner_marker) {
        Ok(metadata) => {
            ensure!(
                metadata.is_file() && !metadata.file_type().is_symlink(),
                "The Hx6Zip integration marker is not a regular file"
            );
            let contents = fs::read_to_string(&paths.owner_marker)
                .context("Could not read the Hx6Zip integration marker")?;
            ensure!(
                contents == format!("{OWNER_MARKER}\n"),
                "The Hx6Zip integration marker is invalid; refusing to overwrite files"
            );
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let mut entries =
                fs::read_dir(&paths.app_dir).context("Could not inspect the Hx6Zip directory")?;
            ensure!(
                entries
                    .next()
                    .transpose()
                    .context("Could not inspect the Hx6Zip directory")?
                    .is_none(),
                "The Hx6Zip integration directory already contains unmanaged files"
            );
            fs::write(&paths.owner_marker, format!("{OWNER_MARKER}\n"))
                .context("Could not create the Hx6Zip integration marker")?;
        }
        Err(error) => return Err(error).context("Could not inspect the Hx6Zip integration marker"),
    }
    Ok(())
}

fn read_state(paths: &Paths) -> Result<Option<IntegrationState>> {
    match read_regular_file(&paths.state)? {
        Some(contents) => {
            let state: IntegrationState =
                serde_json::from_slice(&contents).context("Invalid Hx6Zip integration state")?;
            ensure!(
                state.version == 1,
                "Unsupported Hx6Zip integration state version"
            );
            Ok(Some(state))
        }
        None => Ok(None),
    }
}

fn write_state(paths: &Paths, state: &IntegrationState) -> Result<()> {
    let contents =
        serde_json::to_vec_pretty(state).context("Could not encode integration state")?;
    write_binary_file(&paths.state, &contents, 0o600)
}

fn install_appimage(source: &Path, destination: &Path) -> Result<()> {
    match fs::symlink_metadata(destination) {
        Ok(metadata) => ensure!(
            metadata.is_file() && !metadata.file_type().is_symlink(),
            "Refusing to replace a non-regular file at the Hx6Zip AppImage path"
        ),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error).context("Could not inspect the installed AppImage"),
    }
    if fs::canonicalize(destination).ok().as_deref() == Some(source) {
        return Ok(());
    }

    let temporary = NamedTempFile::new_in(
        destination
            .parent()
            .context("AppImage path has no parent")?,
    )
    .context("Could not prepare a temporary AppImage file")?;
    fs::copy(source, temporary.path()).context("Could not copy the AppImage")?;
    temporary
        .as_file()
        .set_permissions(fs::Permissions::from_mode(0o755))
        .context("Could not mark the AppImage executable")?;
    temporary
        .persist(destination)
        .with_context(|| format!("Could not install AppImage at {}", destination.display()))?;
    Ok(())
}

fn desktop_entry(paths: &Paths) -> Result<String> {
    let executable = desktop_exec_arg(&paths.appimage)?;
    let icon = paths
        .icon
        .to_str()
        .context("The installed icon path must be valid UTF-8")?;
    Ok(format!(
        r#"{OWNER_MARKER}
[Desktop Entry]
Type=Application
Name=Hx6Zip
Comment=Archive manager
Exec={executable} %f
Icon={icon}
Terminal=false
Categories=Utility;Archiving;
MimeType={ARCHIVE_MIME_TYPES}
StartupWMClass=hx6zip.desktop
X-Hx6Zip-Managed=true
"#
    ))
}

fn dolphin_menu(
    paths: &Paths,
    actions: &[MenuAction],
    archives_only: bool,
    language: Language,
) -> Result<String> {
    let executable = desktop_exec_arg(&paths.appimage)?;
    let icon = paths
        .icon
        .to_str()
        .context("The installed icon path must be valid UTF-8")?;
    let mime_types = if archives_only {
        ARCHIVE_MIME_TYPES
    } else {
        "application/octet-stream;inode/directory;"
    };
    let mut menu = format!(
        r#"{OWNER_MARKER}
[Desktop Entry]
Type=Service
MimeType={mime_types}
Actions={}
X-KDE-Submenu=Hx6Zip
X-KDE-Submenu[zh_CN]=Hx6Zip
"#,
        action_ids(actions, ';', true)
    );
    for action in actions {
        let file_code = if archives_only { "%f" } else { "%F" };
        menu.push_str(&format!(
            r#"
[Desktop Action {id}]
Name={default_name}
Name[zh_CN]={chinese}
Name[zh_Hans]={chinese}
Name[en]={english}
Icon={icon}
Exec={executable} {flag} {file_code}
"#,
            id = action.id,
            default_name = localized_name(language, action),
            english = action.english,
            chinese = action.chinese,
            flag = action.flag,
        ));
    }
    Ok(menu)
}

fn deepin_menu(
    paths: &Paths,
    actions: &[MenuAction],
    archives_only: bool,
    language: Language,
) -> Result<String> {
    let executable = desktop_exec_arg(&paths.appimage)?;
    let (context_types, mime_types, file_code) = if archives_only {
        (
            "SingleFile",
            ARCHIVE_MIME_TYPES
                .split(';')
                .filter(|mime| !mime.is_empty())
                .collect::<Vec<_>>()
                .join(":"),
            "%f",
        )
    } else {
        (
            "SingleFile:MultiFiles:SingleDir:MultiDirs:FileAndDir",
            "*".to_owned(),
            "%F",
        )
    };
    let mut menu = format!(
        r#"{OWNER_MARKER}
[Menu Entry]
Version=1.0
Actions=Hx6Zip

[Menu Action Hx6Zip]
Name=Hx6Zip
Name[zh_CN]=Hx6Zip
X-DFM-MenuTypes={context_types}
MimeType={mime_types}
X-DFM-SupportSchemes=file
Actions={}
"#,
        action_ids(actions, ':', false)
    );
    for action in actions {
        menu.push_str(&format!(
            r#"
[Menu Action {id}]
Name={default_name}
Name[zh_CN]={chinese}
Name[zh_Hans]={chinese}
Name[en]={english}
Exec={executable} {flag} {file_code}
"#,
            id = action.id,
            default_name = localized_name(language, action),
            english = action.english,
            chinese = action.chinese,
            flag = action.flag,
        ));
    }
    Ok(menu)
}

fn localized_name(language: Language, action: &MenuAction) -> &'static str {
    if language == Language::Chinese {
        action.chinese
    } else {
        action.english
    }
}

fn action_ids(actions: &[MenuAction], separator: char, trailing_separator: bool) -> String {
    let actions = actions
        .iter()
        .map(|action| action.id)
        .collect::<Vec<_>>()
        .join(&separator.to_string());
    if trailing_separator {
        actions + &separator.to_string()
    } else {
        actions
    }
}

fn desktop_exec_arg(path: &Path) -> Result<String> {
    let path = path
        .to_str()
        .context("The installed AppImage path must be valid UTF-8")?;
    let mut escaped = String::with_capacity(path.len() + 2);
    escaped.push('"');
    for character in path.chars() {
        match character {
            '"' | '\\' | '$' | '`' => {
                escaped.push('\\');
                escaped.push(character);
            }
            '%' => escaped.push_str("%%"),
            _ => escaped.push(character),
        }
    }
    escaped.push('"');
    Ok(escaped)
}

fn install_file_manager_scripts(paths: &Paths, language: Language) -> Result<()> {
    for directory in [&paths.nautilus_scripts, &paths.caja_scripts] {
        for action in CREATE_ACTIONS.iter().chain(EXTRACT_ACTIONS) {
            let localized = if language == Language::Chinese {
                action.chinese
            } else {
                action.english
            };
            let script_path = directory.join(format!("Hx6Zip - {localized}"));
            write_owned_file(&script_path, &nautilus_script(action.flag), 0o755)?;
        }
        for action in CREATE_ACTIONS.iter().chain(EXTRACT_ACTIONS) {
            for name in [action.english, action.chinese] {
                let path = directory.join(format!("Hx6Zip - {name}"));
                let active_name = if language == Language::Chinese {
                    action.chinese
                } else {
                    action.english
                };
                if name != active_name {
                    remove_owned_file(&path)?;
                }
            }
        }
    }
    Ok(())
}

fn nautilus_script(flag: &str) -> String {
    format!(
        r#"#!/bin/sh
{OWNER_MARKER}
set -eu
APP="$HOME/.local/opt/hx6zip/{APPIMAGE_NAME}"
if [ ! -x "$APP" ]; then
    if command -v notify-send >/dev/null 2>&1; then
        notify-send "Hx6Zip" "The installed AppImage was not found. Reinstall desktop integration."
    else
        echo "Hx6Zip AppImage not found; reinstall desktop integration." >&2
    fi
    exit 1
fi
SELECTED="${{NAUTILUS_SCRIPT_SELECTED_FILE_PATHS:-${{CAJA_SCRIPT_SELECTED_FILE_PATHS:-}}}}"
if [ -z "$SELECTED" ]; then
    exit 0
fi
OLD_IFS=$IFS
IFS='
'
set -f
set -- $SELECTED
set +f
IFS=$OLD_IFS
nohup "$APP" "{flag}" "$@" >/dev/null 2>&1 </dev/null &
"#
    )
}

fn install_icon(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            ensure!(
                metadata.is_file() && !metadata.file_type().is_symlink(),
                "Refusing to replace a non-regular Hx6Zip icon"
            );
            let existing = fs::read(path).context("Could not read the Hx6Zip icon")?;
            ensure!(
                existing == APPIMAGE_ICON,
                "Refusing to replace an unmanaged Hx6Zip icon"
            );
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            write_binary_file(path, APPIMAGE_ICON, 0o644)?;
        }
        Err(error) => return Err(error).context("Could not inspect the Hx6Zip icon"),
    }
    Ok(())
}

fn write_owned_file(path: &Path, contents: &str, mode: u32) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            ensure!(
                metadata.is_file() && !metadata.file_type().is_symlink(),
                "Refusing to replace a non-regular integration file: {}",
                path.display()
            );
            let existing =
                fs::read(path).with_context(|| format!("Could not read {}", path.display()))?;
            ensure!(
                String::from_utf8_lossy(&existing).contains(OWNER_MARKER),
                "Refusing to overwrite an unmanaged file: {}",
                path.display()
            );
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(error).with_context(|| format!("Could not inspect {}", path.display()));
        }
    }
    write_binary_file(path, contents.as_bytes(), mode)
}

fn write_binary_file(path: &Path, contents: &[u8], mode: u32) -> Result<()> {
    let parent = path
        .parent()
        .context("Integration file path has no parent")?;
    fs::create_dir_all(parent).with_context(|| format!("Could not create {}", parent.display()))?;
    match fs::symlink_metadata(path) {
        Ok(metadata) => ensure!(
            metadata.is_file() && !metadata.file_type().is_symlink(),
            "Refusing to replace a non-regular file: {}",
            path.display()
        ),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(error).with_context(|| format!("Could not inspect {}", path.display()));
        }
    }
    let mut temporary = NamedTempFile::new_in(parent)
        .with_context(|| format!("Could not write {}", path.display()))?;
    temporary
        .write_all(contents)
        .with_context(|| format!("Could not write {}", path.display()))?;
    temporary
        .as_file()
        .set_permissions(fs::Permissions::from_mode(mode))
        .with_context(|| format!("Could not set permissions for {}", path.display()))?;
    temporary
        .persist(path)
        .with_context(|| format!("Could not install {}", path.display()))?;
    Ok(())
}

fn uninstall(home: &Path) -> Result<Option<PathBuf>> {
    let app_dir = home.join(".local/opt/hx6zip");
    let marker = app_dir.join(".hx6zip-integration");
    match fs::symlink_metadata(&app_dir) {
        Ok(metadata) => ensure!(
            metadata.is_dir() && !metadata.file_type().is_symlink(),
            "Refusing to uninstall from a non-directory Hx6Zip path"
        ),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error).context("Could not inspect the Hx6Zip directory"),
    }
    let Some(marker_contents) = read_regular_file(&marker)? else {
        return Ok(None);
    };
    ensure!(
        marker_contents == format!("{OWNER_MARKER}\n").as_bytes(),
        "The Hx6Zip integration marker is invalid; refusing to remove files"
    );

    let data_home = match read_state_from_app_dir(&app_dir)? {
        Some(state) => state.data_home,
        None => xdg_data_home(home),
    };
    let paths = paths(home, &data_home);
    remove_integration_files(&paths)?;

    remove_regular_file(&paths.appimage)?;
    remove_regular_file(&paths.state)?;
    remove_regular_file(&paths.owner_marker)?;
    remove_empty_dir(&paths.nautilus_scripts)?;
    remove_empty_dir(&paths.caja_scripts)?;
    remove_empty_dir(&paths.app_dir)?;
    Ok(Some(data_home))
}

fn remove_integration_files(paths: &Paths) -> Result<()> {
    for path in [
        &paths.desktop_entry,
        &paths.dolphin_create,
        &paths.dolphin_extract,
        &paths.deepin_create,
        &paths.deepin_extract,
    ] {
        remove_owned_file(path)?;
    }
    for directory in [&paths.nautilus_scripts, &paths.caja_scripts] {
        for action in CREATE_ACTIONS.iter().chain(EXTRACT_ACTIONS) {
            for name in [action.english, action.chinese] {
                remove_owned_file(&directory.join(format!("Hx6Zip - {name}")))?;
            }
        }
    }
    remove_icon(&paths.icon)?;
    remove_empty_dir(&paths.nautilus_scripts)?;
    remove_empty_dir(&paths.caja_scripts)?;
    Ok(())
}

fn remove_owned_file(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            ensure!(
                metadata.is_file() && !metadata.file_type().is_symlink(),
                "Refusing to remove a non-regular integration file: {}",
                path.display()
            );
            let contents =
                fs::read(path).with_context(|| format!("Could not read {}", path.display()))?;
            ensure!(
                String::from_utf8_lossy(&contents).contains(OWNER_MARKER),
                "Refusing to remove an unmanaged file: {}",
                path.display()
            );
            fs::remove_file(path)
                .with_context(|| format!("Could not remove {}", path.display()))?;
            Ok(())
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error).with_context(|| format!("Could not inspect {}", path.display())),
    }
}

fn remove_icon(path: &Path) -> Result<()> {
    match read_regular_file(path)? {
        Some(contents) => {
            ensure!(
                contents == APPIMAGE_ICON,
                "Refusing to remove an icon that is not managed by Hx6Zip"
            );
            fs::remove_file(path)
                .with_context(|| format!("Could not remove {}", path.display()))?;
            Ok(())
        }
        None => Ok(()),
    }
}

fn remove_regular_file(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            ensure!(
                metadata.is_file() && !metadata.file_type().is_symlink(),
                "Refusing to remove a non-regular file: {}",
                path.display()
            );
            fs::remove_file(path)
                .with_context(|| format!("Could not remove {}", path.display()))?;
            Ok(())
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error).with_context(|| format!("Could not inspect {}", path.display())),
    }
}

fn remove_empty_dir(path: &Path) -> Result<()> {
    match fs::remove_dir(path) {
        Ok(()) => Ok(()),
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::DirectoryNotEmpty
            ) =>
        {
            Ok(())
        }
        Err(error) => Err(error).with_context(|| format!("Could not remove {}", path.display())),
    }
}

fn read_state_from_app_dir(app_dir: &Path) -> Result<Option<IntegrationState>> {
    let state_path = app_dir.join(".hx6zip-integration-state.json");
    match read_regular_file(&state_path)? {
        Some(contents) => {
            let state: IntegrationState =
                serde_json::from_slice(&contents).context("Invalid Hx6Zip integration state")?;
            ensure!(
                state.version == 1,
                "Unsupported Hx6Zip integration state version"
            );
            Ok(Some(state))
        }
        None => Ok(None),
    }
}

fn read_regular_file(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            ensure!(
                metadata.is_file() && !metadata.file_type().is_symlink(),
                "Refusing to read a non-regular file: {}",
                path.display()
            );
            fs::read(path)
                .map(Some)
                .with_context(|| format!("Could not read {}", path.display()))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("Could not inspect {}", path.display())),
    }
}

fn refresh_desktop_database(data_home: &Path) -> Result<()> {
    let applications = data_home.join("applications");
    match Command::new("update-desktop-database")
        .arg(&applications)
        .status()
    {
        Ok(status) => ensure!(
            status.success(),
            "update-desktop-database failed for {}",
            applications.display()
        ),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            eprintln!(
                "Warning: update-desktop-database is unavailable; file-manager integration is installed, but the Open With list may need a desktop refresh."
            );
        }
        Err(error) => {
            return Err(error).context("Could not update the desktop application database");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_exec_arg_quotes_paths_and_escapes_field_codes() {
        assert_eq!(
            desktop_exec_arg(Path::new("/home/test name/100% \"quoted\".AppImage")).unwrap(),
            "\"/home/test name/100%% \\\"quoted\\\".AppImage\""
        );
    }

    #[test]
    fn integration_installs_localized_context_actions_and_uninstalls_only_managed_files() {
        let temporary = tempfile::tempdir().unwrap();
        let home = temporary.path().join("home");
        let data_home = home.join(".local/share");
        fs::create_dir_all(&home).unwrap();
        let source = temporary.path().join("source.AppImage");
        fs::write(&source, b"test AppImage").unwrap();

        install(&source, &home, &data_home, Language::Chinese).unwrap();

        let paths = paths(&home, &data_home);
        assert_eq!(fs::read(&paths.appimage).unwrap(), b"test AppImage");
        assert!(fs::metadata(&paths.appimage).unwrap().permissions().mode() & 0o111 != 0);
        assert!(fs::read_to_string(&paths.desktop_entry)
            .unwrap()
            .contains("MimeType=application/zip;"));
        let dolphin_create = fs::read_to_string(&paths.dolphin_create).unwrap();
        assert!(dolphin_create.contains("Name[zh_CN]=压缩为 ZIP"));
        assert!(dolphin_create
            .contains("Actions=CreateZip;CreateSevenZip;CreateEachZip;ConfigureCreate;"));
        let deepin_create = fs::read_to_string(&paths.deepin_create).unwrap();
        assert!(deepin_create.contains("Name[zh_CN]=压缩为 ZIP"));
        assert!(deepin_create.lines().any(|line| {
            line == "Actions=CreateZip:CreateSevenZip:CreateEachZip:ConfigureCreate"
        }));
        assert!(!deepin_create.contains("Actions=CreateZip;"));
        assert!(deepin_create.contains("Name[zh_Hans]=压缩为 ZIP"));
        let chinese_script = paths.nautilus_scripts.join("Hx6Zip - 压缩为 ZIP");
        assert!(chinese_script.is_file());
        assert!(!paths.nautilus_scripts.join("Hx6Zip - Create ZIP").exists());
        let script = fs::read_to_string(chinese_script).unwrap();
        let shell_check = Command::new("/bin/sh")
            .args(["-n", "-c"])
            .arg(&script)
            .status()
            .unwrap();
        assert!(shell_check.success());

        let unrelated = paths.deepin_create.parent().unwrap().join("user-menu.conf");
        fs::write(&unrelated, "user-owned").unwrap();
        assert_eq!(uninstall(&home).unwrap(), Some(data_home));
        assert!(unrelated.exists());
        assert!(!paths.appimage.exists());
        assert!(!paths.desktop_entry.exists());
        assert!(!paths.deepin_create.exists());
    }

    #[test]
    fn reinstall_updates_nautilus_labels_when_system_language_changes() {
        let temporary = tempfile::tempdir().unwrap();
        let home = temporary.path().join("home");
        let data_home = home.join(".local/share");
        fs::create_dir_all(&home).unwrap();
        let source = temporary.path().join("source.AppImage");
        fs::write(&source, b"test AppImage").unwrap();

        install(&source, &home, &data_home, Language::Chinese).unwrap();
        install(&source, &home, &data_home, Language::English).unwrap();

        let paths = paths(&home, &data_home);
        assert!(paths.nautilus_scripts.join("Hx6Zip - Create ZIP").exists());
        assert!(fs::read_to_string(&paths.dolphin_create)
            .unwrap()
            .contains("Name=Create ZIP"));
        assert!(!paths.nautilus_scripts.join("Hx6Zip - 压缩为 ZIP").exists());
        uninstall(&home).unwrap();
    }
}
