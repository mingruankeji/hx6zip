use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

use crate::archive::ArchiveFormat;
use anyhow::{Context, Result, bail, ensure};

#[derive(Debug, Eq, PartialEq)]
pub enum StartupAction {
    Split {
        path: PathBuf,
    },
    Merge {
        sources: Vec<PathBuf>,
    },
    Open(PathBuf),
    Extract {
        path: PathBuf,
        named_folder: bool,
    },
    ConfigureExtract {
        path: PathBuf,
    },
    Create {
        format: ArchiveFormat,
        sources: Vec<PathBuf>,
    },
    ConfigureCreate {
        sources: Vec<PathBuf>,
    },
    CreateEach {
        sources: Vec<PathBuf>,
    },
    AddToArchive {
        archive: PathBuf,
        sources: Vec<PathBuf>,
    },
    ExtractTo {
        archive: PathBuf,
        destination: PathBuf,
        entries: Vec<String>,
    },
    DeleteFromArchive {
        archive: PathBuf,
        entries: Vec<String>,
    },
}

pub fn automatic_archive_path(sources: &[PathBuf], format: ArchiveFormat) -> Result<PathBuf> {
    let first = sources.first().context("右键菜单没有传入文件或文件夹")?;
    if sources.len() == 1 {
        return default_archive_path(first, format).context("无法确定压缩包保存位置");
    }
    let parent = first.parent().context("无法确定源文件夹")?;
    let name = parent
        .file_name()
        .unwrap_or_else(|| std::ffi::OsStr::new("archive"));
    let mut name = name.to_os_string();
    if matches!(format, ArchiveFormat::Compressed(_)) {
        name.push(".tar");
    }
    name.push(format!(".{}", format.extension()));
    Ok(parent.join(name))
}

pub fn default_archive_path(source: &Path, format: ArchiveFormat) -> Option<PathBuf> {
    let file_name = source.file_name()?.to_str()?;
    let parent = source.parent()?;
    let mut destination = parent.join(file_name);
    if matches!(format, ArchiveFormat::Compressed(_)) {
        let suffix = if source.is_file() { "" } else { ".tar" };
        destination.set_file_name(format!("{file_name}{suffix}.{}", format.extension()));
        return Some(destination);
    }
    if source
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case(format.extension()))
    {
        destination.set_file_name(format!("{file_name}.{}", format.extension()));
    } else {
        destination.set_extension(format.extension());
    }

    Some(destination)
}

pub fn compressed_sources_need_tar(sources: &[PathBuf]) -> bool {
    sources.len() != 1 || !sources[0].is_file()
}

pub fn parse_startup_action(args: impl Iterator<Item = OsString>) -> Result<Option<StartupAction>> {
    let args = args.collect::<Vec<_>>();
    let Some(command) = args.first().and_then(|arg| arg.to_str()) else {
        return Ok(startup_action(args.into_iter()));
    };

    match command.to_ascii_lowercase().as_str() {
        "a" => {
            ensure!(args.len() >= 3, "用法：hx6zip a <压缩包> <文件或文件夹>...");
            reject_switches(&args[1..])?;
            Ok(Some(StartupAction::AddToArchive {
                archive: args[1].clone().into(),
                sources: args[2..].iter().cloned().map(PathBuf::from).collect(),
            }))
        }
        "x" => {
            ensure!(
                args.len() >= 2,
                "用法：hx6zip x <压缩包> [-o<目标文件夹>] [条目...]"
            );
            reject_switches(&args[1..2])?;
            let archive = PathBuf::from(&args[1]);
            let mut destination = archive
                .parent()
                .filter(|path| !path.as_os_str().is_empty())
                .unwrap_or(Path::new("."))
                .to_path_buf();
            let mut entries = Vec::new();
            let mut destination_seen = false;
            let mut index = 2;
            while index < args.len() {
                let argument = &args[index];
                let argument_text = argument.to_str().context("命令选项必须是有效 Unicode")?;
                if argument_text == "-o" {
                    ensure!(!destination_seen, "只能指定一个 -o 目标文件夹");
                    ensure!(index + 1 < args.len(), "-o 后必须指定目标文件夹");
                    ensure!(!args[index + 1].is_empty(), "-o 后必须指定目标文件夹");
                    destination = PathBuf::from(&args[index + 1]);
                    destination_seen = true;
                    index += 2;
                } else if let Some(value) = argument_text.strip_prefix("-o") {
                    ensure!(!value.is_empty(), "-o 后必须指定目标文件夹");
                    ensure!(!destination_seen, "只能指定一个 -o 目标文件夹");
                    destination = PathBuf::from(value);
                    destination_seen = true;
                    index += 1;
                } else if argument_text.starts_with('-') {
                    bail!("不支持 7-Zip 选项 {argument_text}；Hx6Zip 仅支持 -o<目标文件夹>");
                } else {
                    entries.push(argument_text.to_owned());
                    index += 1;
                }
            }
            Ok(Some(StartupAction::ExtractTo {
                archive,
                destination,
                entries,
            }))
        }
        "l" => {
            ensure!(args.len() == 2, "用法：hx6zip l <压缩包>");
            reject_switches(&args[1..])?;
            Ok(Some(StartupAction::Open(PathBuf::from(&args[1]))))
        }
        "d" => {
            ensure!(args.len() >= 3, "用法：hx6zip d <压缩包> <条目>...");
            reject_switches(&args[1..])?;
            let entries = args[2..]
                .iter()
                .map(|entry| {
                    entry
                        .to_str()
                        .context("压缩包条目名称必须是有效 Unicode")
                        .map(str::to_owned)
                })
                .collect::<Result<Vec<_>>>()?;
            Ok(Some(StartupAction::DeleteFromArchive {
                archive: PathBuf::from(&args[1]),
                entries,
            }))
        }
        "e" | "t" | "u" | "b" | "h" | "i" | "rn" | "v" => {
            bail!(
                "当前 GUI 工作流不支持 7-Zip 命令“{command}”；支持 a、x、l、d。更多说明请参阅 README。"
            )
        }
        _ => Ok(startup_action(args.into_iter())),
    }
}

fn reject_switches(args: &[OsString]) -> Result<()> {
    for argument in args {
        if argument.to_string_lossy().starts_with('-') {
            bail!(
                "不支持 7-Zip 选项 {}；Hx6Zip 此命令不接受额外开关",
                argument.to_string_lossy()
            );
        }
    }
    Ok(())
}

pub fn startup_action(args: impl Iterator<Item = OsString>) -> Option<StartupAction> {
    let mut args = args;
    let first = args.next()?;
    if first == "--create-each-zip" {
        return Some(StartupAction::CreateEach {
            sources: args.map(PathBuf::from).collect(),
        });
    }
    if first == "--split-file" {
        return Some(StartupAction::Split {
            path: args.next()?.into(),
        });
    }
    if first == "--merge-files" {
        return Some(StartupAction::Merge {
            sources: args.map(PathBuf::from).collect(),
        });
    }
    if matches!(first.to_str(), Some("--extract-here" | "--extract-folder")) {
        return Some(StartupAction::Extract {
            path: args.next()?.into(),
            named_folder: first == "--extract-folder",
        });
    }
    if first == "--extract-to" {
        return Some(StartupAction::ConfigureExtract {
            path: args.next()?.into(),
        });
    }
    if first == "--add-to-archive" {
        return Some(StartupAction::ConfigureCreate {
            sources: args.map(PathBuf::from).collect(),
        });
    }
    let format = match first.to_str() {
        Some("--create-zip") => Some(ArchiveFormat::Zip),
        Some("--create-7z") => Some(ArchiveFormat::SevenZip),
        _ => None,
    };
    if let Some(format) = format {
        Some(StartupAction::Create {
            format,
            sources: args.map(PathBuf::from).collect(),
        })
    } else {
        Some(StartupAction::Open(first.into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_archive_open_arguments() {
        assert_eq!(
            startup_action([r"C:\archives\my archive.zip".into()].into_iter()),
            Some(StartupAction::Open(r"C:\archives\my archive.zip".into()))
        );
    }

    #[test]
    fn parses_quick_extraction_arguments() {
        for (flag, named_folder) in [("--extract-here", false), ("--extract-folder", true)] {
            assert_eq!(
                startup_action([flag.into(), r"C:\archives\my archive.zip".into()].into_iter()),
                Some(StartupAction::Extract {
                    path: r"C:\archives\my archive.zip".into(),
                    named_folder
                })
            );
            assert_eq!(startup_action([flag.into()].into_iter()), None);
        }
    }

    #[test]
    fn parses_compression_context_menu_arguments() {
        assert_eq!(
            startup_action(
                [
                    "--create-7z".into(),
                    r"C:\files\first file.txt".into(),
                    r"C:\files\second.txt".into(),
                ]
                .into_iter()
            ),
            Some(StartupAction::Create {
                format: ArchiveFormat::SevenZip,
                sources: vec![
                    r"C:\files\first file.txt".into(),
                    r"C:\files\second.txt".into()
                ]
            })
        );
    }

    #[test]
    fn parses_separate_compression_arguments() {
        assert_eq!(
            startup_action(
                [
                    "--create-each-zip".into(),
                    r"C:\files\first file.txt".into(),
                    r"D:\other\资料.txt".into(),
                ]
                .into_iter()
            ),
            Some(StartupAction::CreateEach {
                sources: vec![
                    r"C:\files\first file.txt".into(),
                    r"D:\other\资料.txt".into(),
                ]
            })
        );
    }

    #[test]
    fn parses_custom_context_menu_arguments() {
        assert_eq!(
            startup_action(
                [
                    "--add-to-archive".into(),
                    r"C:\files\first file.txt".into(),
                    r"C:\files\second.txt".into(),
                ]
                .into_iter()
            ),
            Some(StartupAction::ConfigureCreate {
                sources: vec![
                    r"C:\files\first file.txt".into(),
                    r"C:\files\second.txt".into()
                ]
            })
        );
        assert_eq!(
            startup_action(["--extract-to".into(), r"C:\files\archive.7z".into()].into_iter()),
            Some(StartupAction::ConfigureExtract {
                path: r"C:\files\archive.7z".into(),
            })
        );
        assert_eq!(startup_action(["--extract-to".into()].into_iter()), None);
    }

    #[test]
    fn parses_seven_zip_style_archive_commands() {
        assert_eq!(
            parse_startup_action(
                [
                    "a".into(),
                    r"C:\archives\project.7z".into(),
                    r"C:\source\资料".into(),
                    r"C:\source\readme.txt".into(),
                ]
                .into_iter()
            )
            .unwrap(),
            Some(StartupAction::AddToArchive {
                archive: r"C:\archives\project.7z".into(),
                sources: vec![r"C:\source\资料".into(), r"C:\source\readme.txt".into(),],
            })
        );
        assert_eq!(
            parse_startup_action(
                [
                    "x".into(),
                    r"C:\archives\project.7z".into(),
                    r"-oD:\output folder".into(),
                    "docs/readme.txt".into(),
                ]
                .into_iter()
            )
            .unwrap(),
            Some(StartupAction::ExtractTo {
                archive: r"C:\archives\project.7z".into(),
                destination: r"D:\output folder".into(),
                entries: vec!["docs/readme.txt".into()],
            })
        );
        assert_eq!(
            parse_startup_action(
                [
                    "x".into(),
                    r"C:\archives\project.7z".into(),
                    "-o".into(),
                    r"D:\output folder".into(),
                ]
                .into_iter()
            )
            .unwrap(),
            Some(StartupAction::ExtractTo {
                archive: r"C:\archives\project.7z".into(),
                destination: r"D:\output folder".into(),
                entries: vec![],
            })
        );
        assert_eq!(
            parse_startup_action(["x".into(), "archives/project.7z".into()].into_iter()).unwrap(),
            Some(StartupAction::ExtractTo {
                archive: "archives/project.7z".into(),
                destination: "archives".into(),
                entries: vec![],
            })
        );
        assert_eq!(
            parse_startup_action(["l".into(), r"C:\archives\project.7z".into()].into_iter())
                .unwrap(),
            Some(StartupAction::Open(r"C:\archives\project.7z".into()))
        );
        assert_eq!(
            parse_startup_action(
                ["d".into(), r"C:\archives\project.7z".into(), "docs".into(),].into_iter()
            )
            .unwrap(),
            Some(StartupAction::DeleteFromArchive {
                archive: r"C:\archives\project.7z".into(),
                entries: vec!["docs".into()],
            })
        );
    }

    #[test]
    fn rejects_unsupported_seven_zip_commands_and_switches() {
        assert!(
            parse_startup_action(["e".into(), "archive.zip".into()].into_iter())
                .unwrap_err()
                .to_string()
                .contains("不支持")
        );
        assert!(
            parse_startup_action(["x".into(), "archive.zip".into(), "-y".into()].into_iter())
                .unwrap_err()
                .to_string()
                .contains("-y")
        );
    }

    #[test]
    fn default_archive_path_does_not_replace_a_selected_archive() {
        assert_eq!(
            default_archive_path(Path::new(r"C:\files\source.zip"), ArchiveFormat::Zip),
            Some(PathBuf::from(r"C:\files\source.zip.zip"))
        );
        assert_eq!(
            default_archive_path(Path::new(r"C:\files\source.zip"), ArchiveFormat::SevenZip),
            Some(PathBuf::from(r"C:\files\source.7z"))
        );
        assert_eq!(
            default_archive_path(Path::new(r"C:\files\source.zip"), ArchiveFormat::Tar),
            Some(PathBuf::from(r"C:\files\source.tar"))
        );
    }
}
