use std::{
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context as _, Result, bail};
use gpui_kit::Window;
use hx6zip::archive::{
    ArchiveInfo, ExportedEntries, JobControl, drag_conflicts, extract_drag_entries,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use x11rb::{
    connection::Connection,
    protocol::{
        Event,
        xproto::{
            Atom, AtomEnum, ClientMessageEvent, ConnectionExt, CreateWindowAux, EventMask,
            KeyButMask, PropMode, SELECTION_NOTIFY_EVENT, SelectionNotifyEvent,
            SelectionRequestEvent, Window as XWindow, WindowClass,
        },
    },
    rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
};

use super::overwrite::{ConfirmationCancelled, OverwriteDialog};

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        XdndAware,
        XdndEnter,
        XdndLeave,
        XdndPosition,
        XdndStatus,
        XdndDrop,
        XdndFinished,
        XdndSelection,
        XdndActionCopy,
        XdndDirectSave0,
        XdndProxy,
        text_plain: b"text/plain",
        text_uri_list: b"text/uri-list",
        TARGETS,
    }
}

pub(super) enum DragOutcome {
    Cancelled,
    Direct(PathBuf),
    UriList(ExportedEntries),
}

pub(super) fn source_window(window: &Window) -> Result<XWindow> {
    let handle = HasWindowHandle::window_handle(window).context("无法获取主窗口")?;
    match handle.as_raw() {
        RawWindowHandle::Xcb(handle) => Ok(handle.window.get()),
        RawWindowHandle::Xlib(handle) => {
            u32::try_from(handle.window).context("无效的 X11 窗口句柄")
        }
        _ => bail!("Linux 拖出目前只支持 X11；请使用解压所选。"),
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
struct Target {
    window: XWindow,
    recipient: XWindow,
    version: u8,
}

fn atom_value(conn: &RustConnection, window: XWindow, property: Atom) -> Result<Option<u32>> {
    let reply = conn
        .get_property(false, window, property, AtomEnum::ANY, 0, 1)?
        .reply()?;
    Ok(reply.value32().and_then(|mut values| values.next()))
}

fn target_at_pointer(
    conn: &RustConnection,
    atoms: &Atoms,
    root: XWindow,
    app_window: XWindow,
) -> Result<Option<Target>> {
    let mut window = root;
    let mut candidates = Vec::new();
    loop {
        let child = conn.query_pointer(window)?.reply()?.child;
        if child == x11rb::NONE {
            break;
        }
        if child == app_window {
            return Ok(None);
        }
        candidates.push(child);
        window = child;
    }
    for window in candidates.into_iter().rev() {
        let recipient = match atom_value(conn, window, atoms.XdndProxy)? {
            Some(proxy)
                if proxy != x11rb::NONE
                    && atom_value(conn, proxy, atoms.XdndProxy)? == Some(proxy) =>
            {
                proxy
            }
            _ => window,
        };
        if let Some(version) = atom_value(conn, recipient, atoms.XdndAware)?
            && version >= 3
        {
            return Ok(Some(Target {
                window,
                recipient,
                version: version.min(5) as u8,
            }));
        }
    }
    Ok(None)
}

fn send(conn: &RustConnection, target: Target, kind: Atom, data: [u32; 5]) -> Result<()> {
    let event = ClientMessageEvent::new(32, target.window, kind, data);
    conn.send_event(false, target.recipient, EventMask::NO_EVENT, event)?
        .check()?;
    conn.flush()?;
    Ok(())
}

fn destination_from_uri(uri: &[u8]) -> Result<PathBuf> {
    let uri = std::str::from_utf8(uri).context("拖放目标不是有效的 UTF-8 地址")?;
    let url = url::Url::parse(uri.trim_end_matches('\0')).context("拖放目标地址无效")?;
    if url.scheme() != "file" || url.query().is_some() || url.fragment().is_some() {
        bail!("拖放目标必须是本地文件夹");
    }
    let path = url
        .to_file_path()
        .map_err(|_| anyhow::anyhow!("拖放目标必须是本地文件夹"))?;
    let parent = path.parent().context("拖放目标没有父文件夹")?;
    if !parent.is_dir() {
        bail!("拖放目标文件夹不存在：{}", parent.display());
    }
    Ok(parent.to_path_buf())
}

fn uri_list_data(paths: &[PathBuf]) -> Result<Vec<u8>> {
    anyhow::ensure!(!paths.is_empty(), "没有可拖出的文件");
    let mut data = Vec::new();
    for path in paths {
        let url = url::Url::from_file_path(path)
            .map_err(|_| anyhow::anyhow!("无法构造本地文件 URI：{}", path.display()))?;
        data.extend_from_slice(url.as_str().as_bytes());
        data.extend_from_slice(b"\r\n");
    }
    Ok(data)
}

fn reply_selection(
    conn: &RustConnection,
    request: &SelectionRequestEvent,
    property: Atom,
) -> Result<()> {
    let event = SelectionNotifyEvent {
        response_type: SELECTION_NOTIFY_EVENT,
        sequence: 0,
        time: request.time,
        requestor: request.requestor,
        selection: request.selection,
        target: request.target,
        property,
    };
    conn.send_event(false, request.requestor, EventMask::NO_EVENT, event)?
        .check()?;
    conn.flush()?;
    Ok(())
}

fn escape_keycodes(conn: &RustConnection) -> Result<Vec<u8>> {
    let setup = conn.setup();
    let count = setup.max_keycode - setup.min_keycode + 1;
    let mapping = conn
        .get_keyboard_mapping(setup.min_keycode, count)?
        .reply()?;
    Ok(mapping
        .keysyms
        .chunks(usize::from(mapping.keysyms_per_keycode))
        .enumerate()
        .filter_map(|(index, symbols)| {
            symbols
                .contains(&0xff1b)
                .then_some(setup.min_keycode + index as u8)
        })
        .collect())
}

fn escape_pressed(conn: &RustConnection, keycodes: &[u8]) -> Result<bool> {
    let keys = conn.query_keymap()?.reply()?.keys;
    Ok(keycodes
        .iter()
        .any(|code| keys[usize::from(*code / 8)] & (1 << (*code % 8)) != 0))
}

pub(super) fn drag_archive(
    app_window: XWindow,
    info: ArchiveInfo,
    paths: Vec<String>,
    password: Option<String>,
    control: JobControl,
    dialog: OverwriteDialog,
) -> Result<DragOutcome> {
    hx6zip::archive::archive_selection(&info, &paths)?;
    let (conn, screen) = x11rb::connect(None).context("无法连接 X11 显示服务器")?;
    let root = conn.setup().roots[screen].root;
    let atoms = Atoms::new(&conn)?.reply()?;
    let source = conn.generate_id()?;
    conn.create_window(
        x11rb::COPY_DEPTH_FROM_PARENT,
        source,
        root,
        0,
        0,
        1,
        1,
        0,
        WindowClass::INPUT_OUTPUT,
        0,
        &CreateWindowAux::new(),
    )?
    .check()?;
    conn.change_property8(
        PropMode::REPLACE,
        source,
        atoms.XdndDirectSave0,
        atoms.text_plain,
        b"hx6zip-drag",
    )?
    .check()?;
    conn.set_selection_owner(source, atoms.XdndSelection, x11rb::CURRENT_TIME)?
        .check()?;
    conn.flush()?;
    if conn
        .get_selection_owner(atoms.XdndSelection)?
        .reply()?
        .owner
        != source
    {
        bail!("无法取得 X11 拖放选择的所有权");
    }
    let escape = escape_keycodes(&conn)?;
    let mut target: Option<Target> = None;
    let mut accepted = false;
    let mut drop_at = None;
    let mut extraction: Option<Result<DragOutcome>> = None;

    loop {
        if control.is_cancelled() || (drop_at.is_none() && escape_pressed(&conn, &escape)?) {
            if let Some(target) = target.filter(|_| drop_at.is_none()) {
                send(&conn, target, atoms.XdndLeave, [source, 0, 0, 0, 0])?;
            }
            control.check_cancelled()?;
            return Ok(DragOutcome::Cancelled);
        }

        while let Some(event) = conn.poll_for_event()? {
            match event {
                Event::ClientMessage(event)
                    if event.type_ == atoms.XdndStatus && drop_at.is_none() =>
                {
                    let data = event.data.as_data32();
                    if target.is_some_and(|target| target.window == data[0]) {
                        accepted = data[1] & 1 != 0 && data[4] == atoms.XdndActionCopy;
                    }
                }
                Event::ClientMessage(event) if event.type_ == atoms.XdndFinished => {
                    let data = event.data.as_data32();
                    if target.is_some_and(|target| target.window == data[0]) {
                        return match extraction.take() {
                            Some(result) => result,
                            None => bail!("目标没有请求可用的拖出格式；请使用解压所选。"),
                        };
                    }
                }
                Event::SelectionRequest(request) if request.selection == atoms.XdndSelection => {
                    let property = if request.property == x11rb::NONE {
                        request.target
                    } else {
                        request.property
                    };
                    if request.target == atoms.TARGETS {
                        conn.change_property32(
                            PropMode::REPLACE,
                            request.requestor,
                            property,
                            AtomEnum::ATOM,
                            &[atoms.TARGETS, atoms.XdndDirectSave0, atoms.text_uri_list],
                        )?
                        .check()?;
                        reply_selection(&conn, &request, property)?;
                    } else if request.target == atoms.XdndDirectSave0
                        && drop_at.is_some()
                        && extraction.is_none()
                    {
                        let result = (|| {
                            let uri = conn
                                .get_property(
                                    false,
                                    source,
                                    atoms.XdndDirectSave0,
                                    AtomEnum::ANY,
                                    0,
                                    16384,
                                )?
                                .reply()?;
                            if uri.bytes_after != 0 || uri.format != 8 {
                                bail!("拖放目标地址无效或过长");
                            }
                            let destination = destination_from_uri(&uri.value)?;
                            let conflicts = drag_conflicts(&info, &paths, &destination, &control)?;
                            let overwrite = if conflicts.is_empty() {
                                false
                            } else if dialog.confirm(&conflicts)? {
                                true
                            } else {
                                return Err(ConfirmationCancelled.into());
                            };
                            extract_drag_entries(
                                &info,
                                &paths,
                                &destination,
                                password.as_deref(),
                                overwrite,
                                &control,
                            )?;
                            Ok(DragOutcome::Direct(destination))
                        })();
                        let status = if result.is_ok() { b"S" } else { b"E" };
                        conn.change_property8(
                            PropMode::REPLACE,
                            request.requestor,
                            property,
                            AtomEnum::STRING,
                            status,
                        )?
                        .check()?;
                        reply_selection(&conn, &request, property)?;
                        extraction = Some(result);
                        drop_at = Some(Instant::now());
                    } else if request.target == atoms.text_uri_list
                        && drop_at.is_some()
                        && extraction.is_none()
                    {
                        let result = (|| {
                            let directory =
                                tempfile::Builder::new().prefix("hx6zip-drag-").tempdir()?;
                            extract_drag_entries(
                                &info,
                                &paths,
                                directory.path(),
                                password.as_deref(),
                                false,
                                &control,
                            )?;
                            let mut exported_paths = std::fs::read_dir(directory.path())
                                .context("无法读取拖出临时文件夹")?
                                .map(|entry| entry.map(|entry| entry.path()))
                                .collect::<std::io::Result<Vec<_>>>()?;
                            exported_paths.sort();
                            let data = uri_list_data(&exported_paths)?;
                            conn.change_property8(
                                PropMode::REPLACE,
                                request.requestor,
                                property,
                                atoms.text_uri_list,
                                &data,
                            )?
                            .check()?;
                            reply_selection(&conn, &request, property)?;
                            Ok(DragOutcome::UriList(ExportedEntries {
                                paths: exported_paths,
                                directory,
                            }))
                        })();
                        if result.is_err() {
                            reply_selection(&conn, &request, x11rb::NONE)?;
                        }
                        extraction = Some(result);
                        drop_at = Some(Instant::now());
                    } else {
                        reply_selection(&conn, &request, x11rb::NONE)?;
                    }
                }
                Event::SelectionClear(event) if event.selection == atoms.XdndSelection => {
                    bail!("X11 拖放被其他操作中断");
                }
                _ => {}
            }
        }

        if let Some(dropped) = drop_at {
            if dropped.elapsed() >= Duration::from_secs(15) {
                return match extraction.take() {
                    Some(result) => result,
                    None => bail!("目标未响应文件拖出请求；请使用解压所选。"),
                };
            }
        } else {
            let pointer = conn.query_pointer(root)?.reply()?;
            let next_target = target_at_pointer(&conn, &atoms, root, app_window)?;
            if target != next_target {
                if let Some(old) = target {
                    send(&conn, old, atoms.XdndLeave, [source, 0, 0, 0, 0])?;
                }
                target = next_target;
                accepted = false;
                if let Some(new) = target {
                    send(
                        &conn,
                        new,
                        atoms.XdndEnter,
                        [
                            source,
                            u32::from(new.version) << 24,
                            atoms.XdndDirectSave0,
                            atoms.text_uri_list,
                            0,
                        ],
                    )?;
                }
            }
            if let Some(target) = target {
                let position =
                    (u32::from(pointer.root_x as u16) << 16) | u32::from(pointer.root_y as u16);
                send(
                    &conn,
                    target,
                    atoms.XdndPosition,
                    [
                        source,
                        0,
                        position,
                        x11rb::CURRENT_TIME,
                        atoms.XdndActionCopy,
                    ],
                )?;
            }
            if u16::from(pointer.mask) & u16::from(KeyButMask::BUTTON1) == 0 {
                if let Some(target) = target {
                    if accepted {
                        send(
                            &conn,
                            target,
                            atoms.XdndDrop,
                            [source, 0, x11rb::CURRENT_TIME, 0, 0],
                        )?;
                        drop_at = Some(Instant::now());
                    } else {
                        send(&conn, target, atoms.XdndLeave, [source, 0, 0, 0, 0])?;
                        return Ok(DragOutcome::Cancelled);
                    }
                } else {
                    return Ok(DragOutcome::Cancelled);
                }
            }
        }
        thread::sleep(Duration::from_millis(15));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_uri_destination_handles_escaped_names() {
        let dir = tempfile::tempdir().unwrap();
        let name = dir.path().join("空 格");
        std::fs::create_dir(&name).unwrap();
        let uri = url::Url::from_file_path(name.join("hx6zip-drag")).unwrap();
        assert_eq!(destination_from_uri(uri.as_str().as_bytes()).unwrap(), name);
    }

    #[test]
    fn invalid_or_remote_destinations_are_rejected() {
        for uri in [
            "https://example.com/file",
            "file://example.com/file",
            "file:///nonexistent-hx6zip-test-dir/file",
            "file:///tmp/file?query",
            "not a uri",
        ] {
            assert!(destination_from_uri(uri.as_bytes()).is_err(), "{uri}");
        }
    }

    #[test]
    fn uri_list_uses_escaped_local_uris_and_crlf_separators() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("空 格.txt");
        let expected = url::Url::from_file_path(&path).unwrap().to_string() + "\r\n";
        assert_eq!(
            String::from_utf8(uri_list_data(&[path]).unwrap()).unwrap(),
            expected
        );
    }

    #[test]
    fn uri_list_rejects_empty_exports() {
        assert!(uri_list_data(&[]).is_err());
    }
}
