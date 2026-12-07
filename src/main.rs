#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod api_client_ui;
#[cfg(target_os = "linux")]
mod linux_integration;
#[cfg(target_os = "macos")]
mod macos_open;
mod ui;
#[cfg(windows)]
mod window_icon;

use gpui_kit::*;

const API_TESTER_FLAG: &str = "--api-tester";

fn main() {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();

    #[cfg(target_os = "linux")]
    let args = {
        use std::os::unix::process::CommandExt;

        let mut args = args;
        let software_ready = args.first().is_some_and(|arg| arg == "--hx6zip-software-ready");
        if software_ready {
            args.remove(0);
        }
        let force_software = args.first().is_some_and(|arg| arg == "--software-opengl");
        if force_software {
            args.remove(0);
        }
        if !software_ready && (force_software || !ui::settings::load_linux_hardware_acceleration()) {
            // Re-exec before GPU initialization so software mode cannot select Vulkan.
            let executable = std::env::current_exe().unwrap_or_else(|error| {
                eprintln!("Hx6Zip: 无法获取程序路径：{error}");
                std::process::exit(1);
            });
            let error = std::process::Command::new(executable)
                .arg("--hx6zip-software-ready")
                .args(&args)
                .env("LIBGL_ALWAYS_SOFTWARE", "1")
                .env("VK_DRIVER_FILES", "/dev/null")
                .env("VK_ICD_FILENAMES", "/dev/null")
                .exec();
            eprintln!("Hx6Zip: 无法启用软件渲染：{error}");
            std::process::exit(1);
        }
        args
    };

    #[cfg(target_os = "linux")]
    match linux_integration::handle_command_line(&args) {
        Ok(true) => return,
        Ok(false) => {}
        Err(error) => {
            eprintln!("Hx6Zip desktop integration failed: {error:#}");
            std::process::exit(1);
        }
    }

    #[cfg(all(windows, not(debug_assertions)))]
    install_panic_handler();

    if args.first().is_some_and(|arg| arg == API_TESTER_FLAG) {
        let language = args
            .get(1)
            .and_then(|arg| arg.to_str())
            .map(ui::localization::Language::from_code)
            .unwrap_or_else(ui::settings::load_language);
        api_client_ui::run(language);
        return;
    }

    let language = ui::settings::load_language();
    let initial_action = match initial_action(&args) {
        Ok(action) => action,
        Err(error) => {
            rfd::MessageDialog::new()
                .set_title(ui::localization::text(language, "Hx6Zip 错误"))
                .set_description(format!("{error:#}"))
                .set_level(rfd::MessageLevel::Error)
                .show();
            return;
        }
    };
    #[cfg(windows)]
    if args.first().is_some_and(|arg| arg == "--shell-server") {
        return;
    }
    let compact = matches!(
        initial_action,
        Some(
            hx6zip::cli::StartupAction::Create { .. }
                | hx6zip::cli::StartupAction::CreateEach { .. }
                | hx6zip::cli::StartupAction::AddToArchive { .. }
                | hx6zip::cli::StartupAction::ExtractTo { .. }
                | hx6zip::cli::StartupAction::DeleteFromArchive { .. }
                | hx6zip::cli::StartupAction::Extract { .. }
                | hx6zip::cli::StartupAction::ConfigureCreate { .. }
                | hx6zip::cli::StartupAction::ConfigureExtract { .. }
                | hx6zip::cli::StartupAction::Split { .. }
                | hx6zip::cli::StartupAction::Merge { .. }
        )
    );
    let setup = matches!(
        initial_action,
        Some(
            hx6zip::cli::StartupAction::ConfigureCreate { .. }
                | hx6zip::cli::StartupAction::ConfigureExtract { .. }
                | hx6zip::cli::StartupAction::Split { .. }
        )
    );
    let create_setup = matches!(
        initial_action,
        Some(hx6zip::cli::StartupAction::ConfigureCreate { .. })
    );
    let title = match &initial_action {
        Some(hx6zip::cli::StartupAction::CreateEach { .. }) => {
            format!(
                "Hx6Zip - {}",
                ui::localization::text(language, "压缩每个到单独的压缩包中")
            )
        }
        Some(hx6zip::cli::StartupAction::AddToArchive { archive, .. }) => {
            format!(
                "Hx6Zip - {}",
                archive.file_name().unwrap_or_default().to_string_lossy()
            )
        }
        Some(hx6zip::cli::StartupAction::ExtractTo { archive, .. }) => {
            format!(
                "Hx6Zip - {}",
                archive.file_name().unwrap_or_default().to_string_lossy()
            )
        }
        Some(hx6zip::cli::StartupAction::DeleteFromArchive { archive, .. }) => {
            format!(
                "Hx6Zip - {}",
                archive.file_name().unwrap_or_default().to_string_lossy()
            )
        }
        Some(hx6zip::cli::StartupAction::Split { .. }) => {
            format!("Hx6Zip - {}", ui::localization::text(language, "分割文件"))
        }
        Some(hx6zip::cli::StartupAction::Merge { .. }) => {
            format!("Hx6Zip - {}", ui::localization::text(language, "合并文件"))
        }
        Some(hx6zip::cli::StartupAction::Create { format, sources }) => {
            hx6zip::cli::automatic_archive_path(sources, *format)
                .ok()
                .and_then(|path| {
                    path.file_name()
                        .map(|name| format!("Hx6Zip - {}", name.to_string_lossy()))
                })
                .unwrap_or_else(|| "Hx6Zip".to_owned())
        }
        Some(hx6zip::cli::StartupAction::ConfigureCreate { .. }) => format!(
            "Hx6Zip - {}",
            ui::localization::text(language, "添加到压缩文件")
        ),
        Some(hx6zip::cli::StartupAction::ConfigureExtract { .. }) => {
            format!("Hx6Zip - {}", ui::localization::text(language, "解压到"))
        }
        _ => "Hx6Zip".to_owned(),
    };
    #[cfg(target_os = "macos")]
    let (open_sender, open_receiver) = async_channel::unbounded();
    let application = application().with_assets(assets::Assets);
    #[cfg(target_os = "macos")]
    application.on_open_urls(move |urls| {
        if let Err(error) = open_sender.try_send(urls) {
            eprintln!("无法接收 Finder 打开文件请求：{error}");
        }
    });
    application.run(move |cx| {
        init(cx);
        let dimensions = if create_setup {
            size(px(680.0), px(620.0))
        } else if setup {
            size(px(680.0), px(520.0))
        } else if compact {
            size(px(640.0), px(410.0))
        } else {
            size(px(1200.0), px(800.0))
        };
        let bounds = Bounds::centered(None, dimensions, cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(if create_setup {
                size(px(600.0), px(580.0))
            } else if setup {
                size(px(600.0), px(480.0))
            } else if compact {
                size(px(560.0), px(390.0))
            } else {
                size(px(900.0), px(620.0))
            }),
            titlebar: Some(TitlebarOptions {
                title: Some(title.clone().into()),
                ..Default::default()
            }),
            app_id: Some("hx6zip.desktop".to_owned()),
            ..Default::default()
        };
        open_window(options, cx, move |window, cx| {
            #[cfg(windows)]
            window_icon::set_window_icon(window).expect("无法设置 Hx6Zip 窗口图标");
            let view = cx.new(|cx| ui::AppView::new(window, cx));
            #[cfg(target_os = "macos")]
            view.update(cx, |_, cx| ui::AppView::receive_finder_urls(open_receiver, cx));
            let weak_view = view.downgrade();
            window.on_window_should_close(cx, move |_, cx| {
                weak_view
                    .update(cx, |view, cx| view.request_close(cx))
                    .unwrap_or(true)
            });
            if let Some(action) = initial_action {
                view.update(cx, |view, cx| match action {
                    hx6zip::cli::StartupAction::Split { path } => {
                        view.configure_split(path, window, cx)
                    }
                    hx6zip::cli::StartupAction::Merge { sources } => view.start_merge(sources, cx),
                    hx6zip::cli::StartupAction::Extract { path, named_folder } => {
                        view.start_extract_from_path(path, named_folder, cx);
                    }
                    hx6zip::cli::StartupAction::Open(path) => view.open_path(path, cx),
                    hx6zip::cli::StartupAction::Create { format, sources } => {
                        view.start_create_from_sources(sources, format, cx);
                    }
                    hx6zip::cli::StartupAction::CreateEach { sources } => {
                        view.start_create_each(sources, cx);
                    }
                    hx6zip::cli::StartupAction::AddToArchive { archive, sources } => {
                        view.start_archive_add_command(archive, sources, cx);
                    }
                    hx6zip::cli::StartupAction::ExtractTo {
                        archive,
                        destination,
                        entries,
                    } => {
                        view.start_extract_command(archive, destination, entries, cx);
                    }
                    hx6zip::cli::StartupAction::DeleteFromArchive { archive, entries } => {
                        view.start_archive_delete_command(archive, entries, cx);
                    }
                    hx6zip::cli::StartupAction::ConfigureCreate { sources } => {
                        view.configure_create_from_sources(sources, cx);
                    }
                    hx6zip::cli::StartupAction::ConfigureExtract { path } => {
                        view.configure_extract_from_path(path, cx);
                    }
                });
            }
            view
        })
        .expect("无法打开 Hx6Zip 窗口");
        cx.activate(true);
    });
}

fn initial_action(args: &[std::ffi::OsString]) -> anyhow::Result<Option<hx6zip::cli::StartupAction>> {
    #[cfg(windows)]
    match args.first().and_then(|arg| arg.to_str())
    {
        Some("--shell-server") => {
            hx6zip::shell::run_server()?;
            return Ok(None);
        }
        Some(
            flag @ ("--shell-create-zip"
            | "--shell-create-each-zip"
            | "--shell-create-7z"
            | "--shell-add-to-archive"
            | "--shell-split-file"
            | "--shell-merge-files"),
        ) => {
            let sources = hx6zip::shell::read_sources(std::io::stdin().lock())?;
            return Ok(Some(match flag {
                "--shell-create-each-zip" => hx6zip::cli::StartupAction::CreateEach { sources },
                "--shell-split-file" => {
                    anyhow::ensure!(sources.len() == 1, "分割需要且只能指定一个文件");
                    hx6zip::cli::StartupAction::Split {
                        path: sources.into_iter().next().unwrap(),
                    }
                }
                "--shell-merge-files" => hx6zip::cli::StartupAction::Merge { sources },
                "--shell-add-to-archive" => hx6zip::cli::StartupAction::ConfigureCreate { sources },
                _ => hx6zip::cli::StartupAction::Create {
                    format: if flag == "--shell-create-zip" {
                        hx6zip::archive::ArchiveFormat::Zip
                    } else {
                        hx6zip::archive::ArchiveFormat::SevenZip
                    },
                    sources,
                },
            }));
        }
        _ => {}
    }
    if args.first().is_some_and(|arg| arg == "--split-file") {
        anyhow::ensure!(args.len() == 2, "分割需要且只能指定一个文件路径");
    }
    if args.first().is_some_and(|arg| arg == "--merge-files") {
        anyhow::ensure!(args.len() >= 3, "合并需要指定至少两个连续分片");
    }
    if args.first().is_some_and(|arg| {
        arg == "--extract-here" || arg == "--extract-folder" || arg == "--extract-to"
    }) {
        anyhow::ensure!(args.len() == 2, "解压需要且只能指定一个压缩包路径");
    }
    if args
        .first()
        .is_some_and(|arg| arg == "--add-to-archive" || arg == "--create-each-zip")
    {
        anyhow::ensure!(args.len() > 1, "请指定要压缩的文件或文件夹");
    }
    hx6zip::cli::parse_startup_action(args.iter().cloned())
}

#[cfg(all(windows, not(debug_assertions)))]
fn install_panic_handler() {
    let language = ui::settings::load_language();
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        default_hook(info);
        rfd::MessageDialog::new()
            .set_title(ui::localization::text(language, "Hx6Zip 错误"))
            .set_description(if language == ui::localization::Language::English {
                format!("The application encountered an unexpected error. Save this information and restart:\n\n{info}")
            } else {
                format!("程序遇到意外错误，请保存以下信息并重新启动：\n\n{info}")
            })
            .set_level(rfd::MessageLevel::Error)
            .show();
    }));
}
