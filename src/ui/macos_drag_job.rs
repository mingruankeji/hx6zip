use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender},
    time::Duration,
};

use anyhow::{Result, bail};
use hx6zip::archive::{ArchiveInfo, ArchiveKind, JobControl, extract_drag_entry_to};

use super::JobOutput;

pub(super) enum Message {
    Write {
        index: usize,
        target: PathBuf,
        response: Sender<std::result::Result<(), String>>,
    },
    Discard(usize),
    Failed(usize, String),
    End(bool),
}

pub(super) fn concurrency(format: ArchiveKind, entries: &[(String, bool)]) -> usize {
    if format == ArchiveKind::Zip && entries.len() > 1 && entries.iter().all(|(_, dir)| !dir) {
        4.min(entries.len())
    } else {
        1
    }
}

pub(super) fn run(
    info: ArchiveInfo,
    paths: Vec<String>,
    password: Option<String>,
    control: JobControl,
    receiver: Receiver<Message>,
    concurrency: usize,
) -> Result<JobOutput> {
    std::thread::scope(|scope| {
        let concurrency = concurrency.clamp(1, 4);
        let mut pending: VecDeque<(usize, PathBuf, Sender<std::result::Result<(), String>>)> =
            VecDeque::new();
        let mut requested = vec![false; paths.len()];
        let (completed_sender, completed_receiver) = mpsc::channel();
        let mut active = 0usize;
        let mut finished = vec![false; paths.len()];
        let mut ended = false;
        let mut written = 0usize;
        let mut discarded = 0usize;
        let mut failure = None;
        loop {
            control.check_cancelled()?;
            while let Ok((index, result)) = completed_receiver.try_recv() {
                active -= 1;
                finished[index] = true;
                match result {
                    Ok(()) => written += 1,
                    Err(error) if failure.is_none() => failure = Some(error),
                    Err(_) => {}
                }
            }
            while active < concurrency {
                let Some((index, target, response)) = pending.pop_front() else {
                    break;
                };
                let path = &paths[index];
                let info = &info;
                let control = &control;
                let password = password.as_deref();
                let sender = completed_sender.clone();
                std::thread::Builder::new()
                    .name("hx6zip-macos-promise".to_owned())
                    .spawn_scoped(scope, move || {
                        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            extract_drag_entry_to(info, path, &target, password, control)
                                .map_err(|error| format!("{error:#}"))
                        }))
                        .unwrap_or_else(|_| Err("拖放解压线程异常退出".to_owned()));
                        let completion = match response.send(result.clone()) {
                            Ok(()) => result,
                            Err(_) => Err("目标程序没有接收解压结果".to_owned()),
                        };
                        let _ = sender.send((index, completion));
                    })
                    .map_err(|error| anyhow::anyhow!("无法启动拖放解压线程：{error}"))?;
                active += 1;
            }
            if ended && finished.iter().all(|done| *done) {
                if let Some(error) = failure {
                    bail!("拖放解压失败：{error}");
                }
                if written == 0 {
                    bail!("目标程序没有接收拖放的文件");
                }
                if discarded != 0 {
                    bail!("目标程序未接收 {discarded} 个拖放项目");
                }
                return Ok(JobOutput::Dragged {
                    entries: None,
                    dropped: true,
                    destination: None,
                });
            }
            let delay = if active > 0 {
                Duration::from_millis(2)
            } else {
                Duration::from_millis(100)
            };
            let message = match receiver.recv_timeout(delay) {
                Ok(message) => message,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    bail!("macOS 拖放连接已断开");
                }
            };
            match message {
                Message::End(false) => {
                    return Ok(JobOutput::Dragged {
                        entries: None,
                        dropped: false,
                        destination: None,
                    });
                }
                Message::End(true) => ended = true,
                Message::Discard(index) => {
                    if let Some(done) = finished.get_mut(index) {
                        if requested[index] {
                            bail!("macOS 拖放条目状态冲突");
                        }
                        if !*done {
                            discarded += 1;
                        }
                        *done = true;
                    } else {
                        bail!("macOS 拖放条目索引无效");
                    }
                }
                Message::Failed(index, error) => {
                    if let Some(done) = finished.get_mut(index) {
                        if requested[index] {
                            bail!("macOS 拖放条目状态冲突");
                        }
                        *done = true;
                        if failure.is_none() {
                            failure = Some(error);
                        }
                    } else {
                        bail!("macOS 拖放条目索引无效");
                    }
                }
                Message::Write {
                    index,
                    target,
                    response,
                } => {
                    if index >= paths.len() || finished[index] || requested[index] {
                        let _ = response.send(Err("macOS 拖放条目无效或已处理".to_owned()));
                        bail!("macOS 拖放条目无效或已处理");
                    }
                    requested[index] = true;
                    pending.push_back((index, target, response));
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use std::{
        collections::HashSet,
        fs,
        sync::{Arc, Condvar, Mutex, mpsc},
        thread,
        time::Duration,
    };

    use hx6zip::archive::{
        ArchiveFormat, ArchiveKind, CancellationToken, CreateOptions, JobControl, create_archive,
        inspect_archive,
    };

    use super::{Message, concurrency, run};

    #[test]
    fn zip_file_promises_extract_in_parallel_without_parallelizing_solid_formats() {
        let entries = vec![("a".to_owned(), false), ("b".to_owned(), false)];
        assert_eq!(concurrency(ArchiveKind::Zip, &entries), 2);
        assert_eq!(concurrency(ArchiveKind::SevenZip, &entries), 1);
        assert_eq!(
            concurrency(
                ArchiveKind::Zip,
                &[("directory".to_owned(), true), ("file".to_owned(), false)]
            ),
            1
        );
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        fs::create_dir(&source).unwrap();
        fs::write(source.join("a.txt"), b"a").unwrap();
        fs::write(source.join("b.txt"), b"b").unwrap();
        let archive = temp.path().join("test.zip");
        create_archive(
            &CreateOptions {
                sources: vec![source],
                destination: archive.clone(),
                format: ArchiveFormat::Zip,
                password: None,
                overwrite: false,
            },
            &JobControl::default(),
        )
        .unwrap();
        let info = inspect_archive(&archive, None, &JobControl::default()).unwrap();
        let threads = Arc::new((Mutex::new(HashSet::new()), Condvar::new()));
        let observed = threads.clone();
        let control = JobControl::new(CancellationToken::default(), move |_| {
            let (lock, changed) = &*observed;
            let mut ids = lock.lock().unwrap();
            if ids.insert(thread::current().id()) {
                changed.notify_all();
                if ids.len() < 2 {
                    let _ = changed.wait_timeout(ids, Duration::from_secs(3)).unwrap();
                }
            }
        });
        let (sender, receiver) = mpsc::channel();
        let worker = thread::spawn(move || {
            run(
                info,
                vec!["source/a.txt".into(), "source/b.txt".into()],
                None,
                control,
                receiver,
                2,
            )
        });
        let (response_a, result_a) = mpsc::channel();
        let (response_b, result_b) = mpsc::channel();
        for (index, response) in [(0, response_a), (1, response_b)] {
            sender
                .send(Message::Write {
                    index,
                    target: temp.path().join(format!("{index}.txt")),
                    response,
                })
                .unwrap();
        }
        sender.send(Message::End(true)).unwrap();
        result_a.recv().unwrap().unwrap();
        result_b.recv().unwrap().unwrap();
        assert!(worker.join().unwrap().is_ok());
        assert_eq!(threads.0.lock().unwrap().len(), 2);
        assert_eq!(fs::read(temp.path().join("0.txt")).unwrap(), b"a");
        assert_eq!(fs::read(temp.path().join("1.txt")).unwrap(), b"b");
    }

    #[test]
    fn parallel_promises_cannot_overwrite_the_same_target() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        fs::create_dir(&source).unwrap();
        fs::write(source.join("a.txt"), b"a").unwrap();
        fs::write(source.join("b.txt"), b"b").unwrap();
        let archive = temp.path().join("test.zip");
        create_archive(
            &CreateOptions {
                sources: vec![source],
                destination: archive.clone(),
                format: ArchiveFormat::Zip,
                password: None,
                overwrite: false,
            },
            &JobControl::default(),
        )
        .unwrap();
        let info = inspect_archive(&archive, None, &JobControl::default()).unwrap();
        let (sender, receiver) = mpsc::channel();
        let worker = thread::spawn(move || {
            run(
                info,
                vec!["source/a.txt".into(), "source/b.txt".into()],
                None,
                JobControl::default(),
                receiver,
                2,
            )
        });
        let target = temp.path().join("target.txt");
        let mut results = Vec::new();
        for index in 0..2 {
            let (response, result) = mpsc::channel();
            sender
                .send(Message::Write {
                    index,
                    target: target.clone(),
                    response,
                })
                .unwrap();
            results.push(result);
        }
        sender.send(Message::End(true)).unwrap();
        let results = results
            .into_iter()
            .map(|result| result.recv().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
        assert!(worker.join().unwrap().is_err());
        let contents = fs::read(target).unwrap();
        assert!(contents == b"a" || contents == b"b");
    }

    #[test]
    #[ignore = "manual drag-out throughput comparison"]
    fn compare_zip_promise_concurrency() {
        use std::{io::Write, time::Instant};

        let temp = tempfile::tempdir().unwrap();
        let archive = temp.path().join("benchmark.zip");
        let mut writer = zip::ZipWriter::new(fs::File::create(&archive).unwrap());
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let mut data = vec![0u8; 4 * 1024 * 1024];
        let mut state = 0x1234_5678u32;
        for byte in &mut data {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            *byte = (state >> 24) as u8;
        }
        for index in 0..8 {
            writer.start_file(format!("{index}.bin"), options).unwrap();
            writer.write_all(&data).unwrap();
        }
        writer.finish().unwrap();
        let info = inspect_archive(&archive, None, &JobControl::default()).unwrap();
        let paths = (0..8)
            .map(|index| format!("{index}.bin"))
            .collect::<Vec<_>>();
        for concurrency in [1, 4] {
            let destination = temp.path().join(concurrency.to_string());
            fs::create_dir(&destination).unwrap();
            let (sender, receiver) = mpsc::channel();
            let info = info.clone();
            let paths = paths.clone();
            let started = Instant::now();
            let worker = thread::spawn(move || {
                run(
                    info,
                    paths,
                    None,
                    JobControl::default().with_integrity(hx6zip::archive::IntegrityMode::Normal),
                    receiver,
                    concurrency,
                )
            });
            let mut responses = Vec::new();
            for index in 0..8 {
                let (response, result) = mpsc::channel();
                sender
                    .send(Message::Write {
                        index,
                        target: destination.join(format!("{index}.bin")),
                        response,
                    })
                    .unwrap();
                responses.push(result);
            }
            sender.send(Message::End(true)).unwrap();
            for response in responses {
                response.recv().unwrap().unwrap();
            }
            assert!(worker.join().unwrap().is_ok());
            println!("{concurrency} workers: {:?}", started.elapsed());
            for index in 0..8 {
                assert_eq!(
                    fs::read(destination.join(format!("{index}.bin"))).unwrap(),
                    data
                );
            }
        }
    }

    #[test]
    fn promised_files_are_written_after_drop_and_discarded_items_report_failure() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        fs::create_dir(&source).unwrap();
        fs::write(source.join("a.txt"), b"content").unwrap();
        fs::write(source.join("b.txt"), b"other").unwrap();
        let archive = temp.path().join("test.zip");
        create_archive(
            &CreateOptions {
                sources: vec![source],
                destination: archive.clone(),
                format: ArchiveFormat::Zip,
                password: None,
                overwrite: false,
            },
            &JobControl::default(),
        )
        .unwrap();
        let info = inspect_archive(&archive, None, &JobControl::default()).unwrap();
        let info_again = info.clone();
        let (sender, receiver) = mpsc::channel();
        let worker = thread::spawn(move || {
            run(
                info,
                vec!["source/a.txt".into(), "source/b.txt".into()],
                None,
                JobControl::default(),
                receiver,
                1,
            )
        });
        sender.send(Message::End(true)).unwrap();
        let target = temp.path().join("renamed.txt");
        let (response, result) = mpsc::channel();
        sender
            .send(Message::Write {
                index: 0,
                target: target.clone(),
                response,
            })
            .unwrap();
        result.recv().unwrap().unwrap();
        sender.send(Message::Discard(1)).unwrap();
        assert!(worker.join().unwrap().is_err());
        assert_eq!(fs::read(target).unwrap(), b"content");

        let (sender, receiver) = mpsc::channel();
        let worker = thread::spawn(move || {
            run(
                info_again,
                vec!["source/a.txt".into()],
                None,
                JobControl::default(),
                receiver,
                1,
            )
        });
        let (response, result) = mpsc::channel();
        sender
            .send(Message::Write {
                index: 0,
                target: temp.path().join("another.txt"),
                response,
            })
            .unwrap();
        result.recv().unwrap().unwrap();
        sender.send(Message::End(true)).unwrap();
        assert!(worker.join().unwrap().is_ok());
    }

    #[test]
    fn cancellation_interrupts_waiting_for_a_promise() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source.txt");
        fs::write(&source, b"content").unwrap();
        let archive = temp.path().join("test.zip");
        create_archive(
            &CreateOptions {
                sources: vec![source],
                destination: archive.clone(),
                format: ArchiveFormat::Zip,
                password: None,
                overwrite: false,
            },
            &JobControl::default(),
        )
        .unwrap();
        let info = inspect_archive(&archive, None, &JobControl::default()).unwrap();
        let cancellation = CancellationToken::default();
        let control = JobControl::new(cancellation.clone(), |_| {});
        let (_sender, receiver) = mpsc::channel();
        let worker =
            thread::spawn(move || run(info, vec!["source.txt".into()], None, control, receiver, 1));
        cancellation.cancel();
        assert!(worker.join().unwrap().is_err());
    }

    #[test]
    fn coordination_failure_is_reported_after_the_drop() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source.txt");
        fs::write(&source, b"content").unwrap();
        let archive = temp.path().join("test.zip");
        create_archive(
            &CreateOptions {
                sources: vec![source],
                destination: archive.clone(),
                format: ArchiveFormat::Zip,
                password: None,
                overwrite: false,
            },
            &JobControl::default(),
        )
        .unwrap();
        let info = inspect_archive(&archive, None, &JobControl::default()).unwrap();
        let (sender, receiver) = mpsc::channel();
        sender
            .send(Message::Failed(0, "coordination failed".into()))
            .unwrap();
        sender.send(Message::End(true)).unwrap();
        let error = match run(
            info,
            vec!["source.txt".into()],
            None,
            JobControl::default(),
            receiver,
            1,
        ) {
            Ok(_) => panic!("coordination failure was ignored"),
            Err(error) => error,
        };
        assert!(format!("{error:#}").contains("coordination failed"));
    }
}
