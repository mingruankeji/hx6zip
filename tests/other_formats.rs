use std::{
    collections::BTreeSet,
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

use hx6zip::archive::{
    ArchiveKind, CancellationToken, Compression, ExtractOptions, JobControl, SUPPORTED_EXTENSIONS,
    extract_archive, inspect_archive, smart_destination,
};
use tempfile::TempDir;

#[path = "support/direct_drag.rs"]
mod direct_drag;

fn tar_sample() -> Vec<u8> {
    let mut builder = tar::Builder::new(Vec::new());
    for (name, contents) in [
        ("folder/alpha.txt", b"alpha".as_slice()),
        ("folder/nested/beta.txt", b"beta".as_slice()),
        ("sibling.txt", b"sibling".as_slice()),
    ] {
        let mut header = tar::Header::new_gnu();
        header.set_size(contents.len() as u64);
        header.set_mode(0o644);
        header.set_mtime(1_600_000_000);
        header.set_cksum();
        builder.append_data(&mut header, name, contents).unwrap();
    }
    builder.into_inner().unwrap()
}

#[test]
fn compressed_tar_write_queues_preserve_selected_implicit_directories() {
    let mut builder = tar::Builder::new(Vec::new());
    for index in 0..32 {
        let contents = vec![index as u8; 4096];
        let mut header = tar::Header::new_gnu();
        header.set_size(contents.len() as u64);
        header.set_mode(0o644);
        header.set_mtime(1_600_000_000);
        header.set_cksum();
        builder
            .append_data(
                &mut header,
                format!("implicit/nested/{index:03}.bin"),
                contents.as_slice(),
            )
            .unwrap();
    }
    let contents = builder.into_inner().unwrap();
    let temp = TempDir::new().unwrap();
    for (suffix, compression) in [
        ("tar", Compression::None),
        ("tar.gz", Compression::Gzip),
        ("tar.bz2", Compression::Bzip2),
        ("tar.xz", Compression::Xz),
        ("tar.zst", Compression::Zstd),
        ("tar.br", Compression::Brotli),
    ] {
        let archive = temp.path().join(format!("queue.{suffix}"));
        fs::write(&archive, compress(&contents, compression)).unwrap();
        let info = inspect_archive(&archive, None, &JobControl::default()).unwrap();
        let selected = (0..24).collect::<BTreeSet<_>>();
        for mode in [
            hx6zip::archive::IntegrityMode::Safe,
            hx6zip::archive::IntegrityMode::Normal,
        ] {
            let destination = temp.path().join(format!("{suffix}-{}", mode.label()));
            extract_archive(
                &info,
                &ExtractOptions {
                    destination: destination.clone(),
                    password: None,
                    selected: Some(selected.clone()),
                    overwrite: false,
                },
                &JobControl::default().with_integrity(mode),
            )
            .unwrap();
            for index in 0..24 {
                assert_eq!(
                    fs::read(
                        destination
                            .join("implicit")
                            .join("nested")
                            .join(format!("{index:03}.bin"))
                    )
                    .unwrap(),
                    vec![index as u8; 4096]
                );
            }
            assert!(
                !destination
                    .join("implicit")
                    .join("nested")
                    .join("024.bin")
                    .exists()
            );
        }
    }
}

fn compress(contents: &[u8], compression: Compression) -> Vec<u8> {
    match compression {
        Compression::None => contents.to_vec(),
        Compression::Gzip => {
            let mut writer =
                flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
            writer.write_all(contents).unwrap();
            writer.finish().unwrap()
        }
        Compression::Bzip2 => {
            let mut writer =
                bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::default());
            writer.write_all(contents).unwrap();
            writer.finish().unwrap()
        }
        Compression::Xz => {
            let mut writer =
                lzma_rust2::XzWriter::new(Vec::new(), lzma_rust2::XzOptions::default()).unwrap();
            writer.write_all(contents).unwrap();
            writer.finish().unwrap()
        }
        Compression::Zstd => zstd::stream::encode_all(contents, 0).unwrap(),
        Compression::Brotli => {
            let mut writer = brotli::CompressorWriter::new(Vec::new(), 4096, 5, 22);
            writer.write_all(contents).unwrap();
            writer.into_inner()
        }
        Compression::Lzip => {
            let mut writer =
                lzma_rust2::LzipWriter::new(Vec::new(), lzma_rust2::LzipOptions::default());
            writer.write_all(contents).unwrap();
            writer.finish().unwrap()
        }
        Compression::Lzma => {
            let mut writer = lzma_rust2::LzmaWriter::new_use_header(
                Vec::new(),
                &lzma_rust2::LzmaOptions::default(),
                Some(contents.len() as u64),
            )
            .unwrap();
            writer.write_all(contents).unwrap();
            writer.finish().unwrap()
        }
    }
}

fn extract(
    path: &Path,
    destination: &Path,
    selected: Option<BTreeSet<usize>>,
) -> anyhow::Result<()> {
    let info = inspect_archive(path, None, &JobControl::default())?;
    extract_archive(
        &info,
        &ExtractOptions {
            destination: destination.to_owned(),
            password: None,
            selected,
            overwrite: false,
        },
        &JobControl::default(),
    )
}

fn write_archive(directory: &TempDir, name: &str, data: &[u8]) -> PathBuf {
    let path = directory.path().join(name);
    fs::write(&path, data).unwrap();
    path
}

fn append_newc_entry(archive: &mut Vec<u8>, name: &str, mode: u32, links: u32, data: &[u8], crc: bool) {
    let checksum = if crc {
        data.iter().fold(0u32, |sum, byte| sum.wrapping_add(u32::from(*byte)))
    } else {
        0
    };
    let fields = [
        1, mode, 0, 0, links, 1_600_000_000, data.len() as u32, 0, 0, 0, 0,
        name.len() as u32 + 1, checksum,
    ];
    archive.extend_from_slice(if crc { b"070702" } else { b"070701" });
    for field in fields {
        archive.extend_from_slice(format!("{field:08x}").as_bytes());
    }
    archive.extend_from_slice(name.as_bytes());
    archive.push(0);
    while archive.len() % 4 != 0 {
        archive.push(0);
    }
    archive.extend_from_slice(data);
    while archive.len() % 4 != 0 {
        archive.push(0);
    }
}

fn newc_sample(name: &str, mode: u32, links: u32, data: &[u8], crc: bool) -> Vec<u8> {
    let mut archive = Vec::new();
    append_newc_entry(&mut archive, name, mode, links, data, crc);
    append_newc_entry(&mut archive, "TRAILER!!!", 0, 1, b"", crc);
    archive
}

#[test]
fn cpio_newc_handles_checksum_truncation_and_unsupported_variants() {
    let directory = TempDir::new().unwrap();
    for crc in [false, true] {
        let bytes = newc_sample("folder/数据.txt", 0o100644, 1, b"contents", crc);
        let archive = write_archive(&directory, "sample.CPIO", &bytes);
        let output = directory.path().join(if crc { "crc" } else { "newc" });
        extract(&archive, &output, None).unwrap();
        assert_eq!(fs::read(output.join("folder/数据.txt")).unwrap(), b"contents");

        let data_offset = (110 + "folder/数据.txt".len() + 1 + 3) & !3;
        for (name, broken) in [
            ("missing-trailer.cpio", &bytes[..bytes.len() - 124]),
            ("truncated-header.cpio", &bytes[..112]),
            ("truncated-payload.cpio", &bytes[..data_offset + 2]),
        ] {
            let path = write_archive(&directory, name, broken);
            assert!(inspect_archive(&path, None, &JobControl::default()).is_err());
        }
        if crc {
            let mut corrupted = bytes.clone();
            corrupted[data_offset] ^= 1;
            let path = write_archive(&directory, "bad-checksum.cpio", &corrupted);
            assert!(format!("{:#}", inspect_archive(&path, None, &JobControl::default()).unwrap_err())
                .contains("校验和"));
        }
    }
    let mut old = newc_sample("x", 0o100644, 1, b"", false);
    old[..6].copy_from_slice(b"070707");
    let path = write_archive(&directory, "old.cpio", &old);
    assert!(format!("{:#}", inspect_archive(&path, None, &JobControl::default()).unwrap_err())
        .contains("仅支持"));
    let mut oversized = newc_sample("x", 0o100644, 1, b"", false);
    oversized[94..102].copy_from_slice(b"ffffffff");
    let path = write_archive(&directory, "oversized.cpio", &oversized);
    assert!(inspect_archive(&path, None, &JobControl::default()).is_err());
    let mut invalid_name = newc_sample("x", 0o100644, 1, b"", false);
    invalid_name[110] = 0xff;
    let path = write_archive(&directory, "invalid-name.cpio", &invalid_name);
    assert!(inspect_archive(&path, None, &JobControl::default()).is_err());
    let path = write_archive(&directory, "empty-name.cpio", &newc_sample("", 0o040755, 2, b"", false));
    assert!(inspect_archive(&path, None, &JobControl::default()).is_err());
}

#[test]
fn cpio_rejects_unsafe_paths_links_and_special_entries() {
    let directory = TempDir::new().unwrap();
    for (index, (name, mode, links)) in [
        ("../escape.txt", 0o100644, 1),
        ("/absolute.txt", 0o100644, 1),
        ("hardlink", 0o100644, 2),
        ("symlink", 0o120777, 1),
        ("device", 0o020644, 1),
    ].into_iter().enumerate() {
        let path = write_archive(
            &directory,
            &format!("unsafe-{index}.cpio"),
            &newc_sample(name, mode, links, b"", false),
        );
        assert!(extract(&path, &directory.path().join(format!("out-{index}")), None).is_err());
        assert!(!directory.path().join("escape.txt").exists());
    }
}

#[test]
fn cpio_checksum_entries_extract_in_parallel_writer_path() {
    let directory = TempDir::new().unwrap();
    let mut bytes = Vec::new();
    for index in 0..24 {
        append_newc_entry(
            &mut bytes,
            &format!("folder/{index}.txt"),
            0o100644,
            1,
            &[index as u8; 128],
            true,
        );
    }
    append_newc_entry(&mut bytes, "TRAILER!!!", 0, 1, b"", true);
    let path = write_archive(&directory, "many.cpio", &bytes);
    let output = directory.path().join("many");
    extract(&path, &output, None).unwrap();
    for index in 0..24 {
        assert_eq!(
            fs::read(output.join(format!("folder/{index}.txt"))).unwrap(),
            vec![index as u8; 128]
        );
    }
}

#[test]
fn cpio_entry_limit_counts_root_directory_records() {
    let directory = TempDir::new().unwrap();
    let mut root = Vec::new();
    append_newc_entry(&mut root, ".", 0o040755, 2, b"", false);
    let mut trailer = Vec::new();
    append_newc_entry(&mut trailer, "TRAILER!!!", 0, 1, b"", false);
    let mut bytes = root.repeat(hx6zip::archive::MAX_ARCHIVE_ENTRIES);
    bytes.extend_from_slice(&trailer);
    let path = write_archive(&directory, "limit.cpio", &bytes);
    assert!(inspect_archive(&path, None, &JobControl::default()).is_ok());
    bytes.truncate(bytes.len() - trailer.len());
    bytes.extend_from_slice(&root);
    bytes.extend_from_slice(&trailer);
    let path = write_archive(&directory, "over-limit.cpio", &bytes);
    assert!(format!("{:#}", inspect_archive(&path, None, &JobControl::default()).unwrap_err())
        .contains("条目超过"));
}

#[cfg(target_os = "macos")]
#[test]
fn system_cpio_newc_and_checksum_are_browsable_and_extractable() {
    let directory = TempDir::new().unwrap();
    let folder = directory.path().join("资料");
    fs::create_dir(&folder).unwrap();
    let contents = vec![0xa5; 1024 * 1024 + 17];
    fs::write(folder.join("large.bin"), &contents).unwrap();
    fs::write(folder.join("empty.txt"), []).unwrap();
    for format in ["sv4cpio", "sv4crc"] {
        let archive = directory.path().join(format!("{format}.cpio"));
        let result = std::process::Command::new("/bin/pax")
            .current_dir(directory.path())
            .env("COPYFILE_DISABLE", "1")
            .args(["-w", "-x", format, "-f"])
            .arg(&archive)
            .arg("资料")
            .output()
            .unwrap();
        assert!(result.status.success(), "pax failed: {}", String::from_utf8_lossy(&result.stderr));
        let info = inspect_archive(&archive, None, &JobControl::default()).unwrap();
        assert_eq!(info.format, ArchiveKind::Cpio);
        let selected = info.entries.iter().find(|entry| entry.name == "资料/large.bin").unwrap().index;
        let output = directory.path().join(format!("{format}-selected"));
        extract(&archive, &output, Some(BTreeSet::from([selected]))).unwrap();
        assert_eq!(fs::read(output.join("资料/large.bin")).unwrap(), contents);
        assert!(!output.join("资料/empty.txt").exists());
        let output = directory.path().join(format!("{format}-all"));
        extract(&archive, &output, None).unwrap();
        assert_eq!(fs::read(output.join("资料/empty.txt")).unwrap(), b"");
        assert_eq!(fs::read(output.join("资料/large.bin")).unwrap(), contents);
    }
}

#[test]
fn all_advertised_extensions_are_registered_and_detected() {
    let manifest = include_str!("../installer/Package.wxs");
    for extension in SUPPORTED_EXTENSIONS {
        let path = PathBuf::from(format!("sample.{extension}"));
        assert!(ArchiveKind::from_path(&path).is_ok(), "{extension}");
        assert!(
            manifest.contains(&format!("Name=\".{extension}\" Value=\"Hx6Zip.Archive.1\"")),
            "missing default-app registration for {extension}"
        );
        assert!(
            manifest.contains(&format!("Software\\Classes\\.{extension}\\OpenWithProgids")),
            "missing Open With registration for {extension}"
        );
        assert!(hx6zip_shell_protocol::can_attempt_extraction(&path));
    }
    assert_eq!(
        ArchiveKind::from_path(Path::new("example.TAR.GZ")).unwrap(),
        ArchiveKind::Tar(Compression::Gzip)
    );
    assert_eq!(
        ArchiveKind::from_path(Path::new("example.TLZ")).unwrap(),
        ArchiveKind::Tar(Compression::Lzma)
    );
    assert_eq!(
        ArchiveKind::from_path(Path::new("example.PAX")).unwrap(),
        ArchiveKind::Tar(Compression::None)
    );
    assert!(ArchiveKind::from_path(Path::new("example.exe")).is_err());
    assert!(manifest.contains(r"Software\RegisteredApplications"));
    assert!(manifest.contains(r"Software\Hx6Zip\Capabilities"));
    assert!(!manifest.contains("UserChoice"));
}

#[test]
fn bsdtar_lzip_and_tlz_interoperate_with_extraction() {
    let Some(bsdtar) = std::env::var_os("HX6ZIP_BSDTAR") else {
        eprintln!("HX6ZIP_BSDTAR not set; skipping independent tar interoperability test");
        return;
    };
    let temp = TempDir::new().unwrap();
    fs::write(temp.path().join("input.txt"), b"independent tar payload").unwrap();
    for extension in ["tlz", "tar.lz"] {
        let archive = temp.path().join(format!("sample.{extension}"));
        let status = std::process::Command::new(&bsdtar)
            .arg("-acf")
            .arg(&archive)
            .arg("-C")
            .arg(temp.path())
            .arg("input.txt")
            .status()
            .expect("failed to start HX6ZIP_BSDTAR");
        assert!(status.success(), "bsdtar {extension} creation failed");
        let destination = temp.path().join(format!("output-{extension}"));
        extract(&archive, &destination, None).unwrap();
        assert_eq!(
            fs::read(destination.join("input.txt")).unwrap(),
            b"independent tar payload"
        );
    }
}

#[test]
fn zip_based_package_extensions_are_browsable_and_extractable() {
    let temp = TempDir::new().unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    writer
        .start_file("payload/file.txt", zip::write::SimpleFileOptions::default())
        .unwrap();
    writer.write_all(b"package contents").unwrap();
    let bytes = writer.finish().unwrap().into_inner();
    for extension in ["war", "ipa", "apk", "appx", "xpi"] {
        let archive = write_archive(&temp, &format!("package.{extension}"), &bytes);
        let info = inspect_archive(&archive, None, &JobControl::default()).unwrap();
        assert_eq!(info.format, ArchiveKind::Zip);
        let output = temp.path().join(extension);
        extract_archive(
            &info,
            &ExtractOptions {
                destination: output.clone(),
                password: None,
                selected: None,
                overwrite: false,
            },
            &JobControl::default(),
        )
        .unwrap();
        assert_eq!(fs::read(output.join("payload/file.txt")).unwrap(), b"package contents");
    }
}

#[test]
fn lzip_and_lzma_streams_and_tarballs_extract() {
    let temp = TempDir::new().unwrap();
    for (compression, extension, tar_extension) in [
        (Compression::Lzip, "lz", "tar.lz"),
        (Compression::Lzma, "lzma", "tar.lzma"),
    ] {
        let archive = write_archive(
            &temp,
            &format!("single.txt.{extension}"),
            &compress(b"compressed payload", compression),
        );
        let output = temp.path().join(format!("single-{extension}"));
        extract(&archive, &output, None).unwrap();
        assert_eq!(fs::read(output.join("single.txt")).unwrap(), b"compressed payload");

        let archive = write_archive(
            &temp,
            &format!("package.{tar_extension}"),
            &compress(&tar_sample(), compression),
        );
        let output = temp.path().join(format!("tar-{extension}"));
        extract(&archive, &output, None).unwrap();
        assert_eq!(fs::read(output.join("folder/alpha.txt")).unwrap(), b"alpha");
        assert_eq!(fs::read(output.join("folder/nested/beta.txt")).unwrap(), b"beta");
    }
}

#[test]
fn python_lzma_encoder_interoperates_with_lzip_and_lzma_extraction() {
    use std::process::{Command, Stdio};

    let Some(python) = std::env::var_os("HX6ZIP_PYTHON3") else {
        eprintln!("HX6ZIP_PYTHON3 not set; skipping independent LZMA interoperability test");
        return;
    };
    let script = r#"
import lzma, struct, sys, zlib
data = sys.stdin.buffer.read()
if sys.argv[1] == "lzma":
    result = lzma.compress(data, format=lzma.FORMAT_ALONE)
else:
    payload = lzma.compress(data, format=lzma.FORMAT_RAW, filters=[
        {"id": lzma.FILTER_LZMA1, "dict_size": 1 << 22, "lc": 3, "lp": 0, "pb": 2}
    ])
    result = b"LZIP\x01\x16" + payload
    result += struct.pack("<IQQ", zlib.crc32(data), len(data), len(result) + 20)
sys.stdout.buffer.write(result)
"#;
    let encode = |contents: &[u8], format: &str| {
        let mut child = Command::new(&python)
            .args(["-c", script, format])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("failed to start HX6ZIP_PYTHON3");
        child.stdin.take().unwrap().write_all(contents).unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success(), "Python encoder failed");
        output.stdout
    };

    let temp = TempDir::new().unwrap();
    for (format, extension) in [("lzip", "lz"), ("lzma", "lzma")] {
        let archive = write_archive(
            &temp,
            &format!("independent.txt.{extension}"),
            &encode(b"independent encoder", format),
        );
        let output = temp.path().join(format!("independent-{extension}"));
        extract(&archive, &output, None).unwrap();
        assert_eq!(
            fs::read(output.join("independent.txt")).unwrap(),
            b"independent encoder"
        );

        let archive = write_archive(
            &temp,
            &format!("independent.tar.{extension}"),
            &encode(&tar_sample(), format),
        );
        let output = temp.path().join(format!("independent-tar-{extension}"));
        extract(&archive, &output, None).unwrap();
        assert_eq!(
            fs::read(output.join("folder/nested/beta.txt")).unwrap(),
            b"beta"
        );
    }
}

#[test]
fn lzip_rejects_oversized_dictionary_in_every_member() {
    let temp = TempDir::new().unwrap();
    let mut bytes = compress(b"first", Compression::Lzip);
    bytes.extend_from_slice(b"LZIP\x01\x1d");
    let archive = write_archive(&temp, "large.lz", &bytes);
    let error = inspect_archive(&archive, None, &JobControl::default()).unwrap_err();
    assert!(format!("{error:#}").contains("memory too big"));
}

#[cfg(target_os = "macos")]
#[test]
fn macos_document_types_match_supported_extensions() {
    let plist = concat!(env!("CARGO_MANIFEST_DIR"), "/installer/macos/Info.plist");
    let output = std::process::Command::new("/usr/bin/plutil")
        .args(["-convert", "json", "-o", "-", plist])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let documents = value["CFBundleDocumentTypes"].as_array().unwrap();
    assert_eq!(documents.len(), 1);
    assert_eq!(documents[0]["LSHandlerRank"], "Alternate");
    let extensions: BTreeSet<_> = documents[0]["CFBundleTypeExtensions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_str().unwrap())
        .collect();
    assert_eq!(extensions, SUPPORTED_EXTENSIONS.iter().copied().collect());
}

#[cfg(target_os = "macos")]
#[test]
fn finder_workflows_quote_apostrophes_in_paths() {
    use std::os::unix::fs::PermissionsExt;

    let temp = TempDir::new().unwrap();
    let root = temp.path().join("Finder's 资料");
    let installer = root.join("installer");
    fs::create_dir_all(&installer).unwrap();
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("installer/macos");
    for name in [
        "finder-service.plist",
        "finder-workflow.plist",
        "finder-action.sh",
        "ServicesMenu.strings",
        "ServicesMenu.en.strings",
    ] {
        fs::copy(source.join(name), installer.join(name)).unwrap();
    }
    let script = fs::read_to_string(source.join("install-finder-actions.sh")).unwrap();
    assert!(script.contains("/System/Library/CoreServices/pbs -update"));
    fs::write(
        installer.join("install-finder-actions.sh"),
        script.replace("/System/Library/CoreServices/pbs -update", ":"),
    ).unwrap();
    let app = root.join("Hx6Zip's app.app");
    let executable = app.join("Contents/MacOS/hx6zip");
    fs::create_dir_all(executable.parent().unwrap()).unwrap();
    fs::write(&executable, "").unwrap();
    fs::set_permissions(&executable, fs::Permissions::from_mode(0o755)).unwrap();
    let home = root.join("home");
    let status = std::process::Command::new("/bin/bash")
        .arg(installer.join("install-finder-actions.sh"))
        .arg(&app)
        .env("HOME", &home)
        .status()
        .unwrap();
    assert!(status.success());

    let workflow = home.join("Library/Services/Hx6Zip - Compress to ZIP.workflow/Contents/document.wflow");
    let output = std::process::Command::new("/usr/bin/plutil")
        .args(["-convert", "json", "-o", "-"])
        .arg(workflow)
        .output()
        .unwrap();
    assert!(output.status.success());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let command = value["actions"][0]["action"]["ActionParameters"]["COMMAND_STRING"]
        .as_str().unwrap();
    assert!(std::process::Command::new("/bin/bash")
        .args(["-n", "-c", command])
        .status().unwrap().success());
    let strings = home.join("Library/Services/Hx6Zip - Compress to ZIP.workflow/Contents/Resources/zh-Hans.lproj/ServicesMenu.strings");
    let output = std::process::Command::new("/usr/bin/plutil")
        .args(["-convert", "json", "-o", "-"])
        .arg(strings)
        .output()
        .unwrap();
    assert!(output.status.success());
    let translations: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(translations["Hx6Zip - Compress to ZIP"], "Hx6Zip - 压缩为 ZIP");
    let workflows = home.join("Library/Services");
    let entries: Vec<_> = fs::read_dir(workflows).unwrap().collect();
    assert_eq!(entries.len(), 9);
    for entry in entries {
        let contents = entry.unwrap().path().join("Contents");
        let output = std::process::Command::new("/usr/bin/plutil")
            .args(["-convert", "json", "-o", "-"])
            .arg(contents.join("Info.plist"))
            .output()
            .unwrap();
        assert!(output.status.success());
        let info: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let name = info["NSServices"][0]["NSMenuItem"]["default"].as_str().unwrap();
        assert!(translations[name].as_str().is_some_and(|value| value != name), "{name}");
        assert!(contents.join("Resources/zh-Hans.lproj/ServicesMenu.strings").is_file());
        assert_eq!(
            fs::read(contents.join("Resources/zh_CN.lproj/ServicesMenu.strings")).unwrap(),
            fs::read(contents.join("Resources/zh-Hans.lproj/ServicesMenu.strings")).unwrap()
        );
        let output = std::process::Command::new("/usr/bin/plutil")
            .args(["-convert", "json", "-o", "-"])
            .arg(contents.join("Resources/en.lproj/ServicesMenu.strings"))
            .output()
            .unwrap();
        assert!(output.status.success());
        let english: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(english[name].as_str(), Some(name));
    }
    let rerun = std::process::Command::new("/bin/bash")
        .arg(installer.join("install-finder-actions.sh"))
        .arg(&app)
        .env("HOME", &home)
        .output()
        .unwrap();
    assert!(rerun.status.success(), "{}", String::from_utf8_lossy(&rerun.stderr));
    let customized = home.join("Library/Services/Hx6Zip - Split file.workflow/custom");
    fs::write(&customized, b"user data").unwrap();
    let conflict = std::process::Command::new("/bin/bash")
        .arg(installer.join("install-finder-actions.sh"))
        .arg(&app)
        .env("HOME", &home)
        .output()
        .unwrap();
    assert!(!conflict.status.success());
    assert!(String::from_utf8_lossy(&conflict.stderr).contains("Refusing to alter"));
    assert_eq!(fs::read(customized).unwrap(), b"user data");
}

#[cfg(target_os = "macos")]
#[test]
fn package_postinstall_sets_up_console_user_actions() {
    use std::os::unix::fs::PermissionsExt;

    let temp = TempDir::new().unwrap();
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("installer/macos");
    let app = temp.path().join("Hx6Zip's app.app");
    let executable = app.join("Contents/MacOS/hx6zip");
    fs::create_dir_all(executable.parent().unwrap()).unwrap();
    fs::write(&executable, "").unwrap();
    fs::set_permissions(&executable, fs::Permissions::from_mode(0o755)).unwrap();
    let resources = app.join("Contents/Resources/FinderActions");
    fs::create_dir_all(&resources).unwrap();
    for name in [
        "finder-service.plist",
        "finder-workflow.plist",
        "finder-action.sh",
        "ServicesMenu.strings",
        "ServicesMenu.en.strings",
    ] {
        fs::copy(source.join(name), resources.join(name)).unwrap();
    }
    let helper = fs::read_to_string(source.join("install-finder-actions.sh")).unwrap();
    fs::write(
        resources.join("install-finder-actions.sh"),
        helper.replace("/System/Library/CoreServices/pbs -update", ":"),
    ).unwrap();
    let script = fs::read_to_string(source.join("pkg-postinstall.sh")).unwrap()
        .replace("/Applications/Hx6Zip.app", app.to_str().unwrap());
    let console = fs::read_to_string(source.join("pkg-console-user.sh")).unwrap()
        .replace("console_user=\"$(/usr/bin/stat -f '%Su' /dev/console)\"", "console_user=testuser")
        .replace("uid=\"$(/usr/bin/id -u \"$console_user\")\"", "uid=501")
        .replace(
            "home=\"$(/usr/bin/dscl /Search -read \"/Users/$console_user\" NFSHomeDirectory | /usr/bin/sed -n 's/^NFSHomeDirectory: //p')\"",
            "home=\"$TEST_HOME\"",
        )
        .replace(
            "/bin/launchctl asuser \"$uid\" /usr/bin/sudo -A -u \"$console_user\" \\\n    ",
            "",
        );
    fs::write(temp.path().join("pkg-console-user.sh"), console).unwrap();
    let postinstall = temp.path().join("postinstall");
    fs::write(&postinstall, script).unwrap();
    let home = temp.path().join("home");
    fs::create_dir(&home).unwrap();
    for _ in 0..2 {
        let output = std::process::Command::new("/bin/bash")
            .arg(&postinstall)
            .args(["package", "destination", "/"])
            .env("TEST_HOME", &home)
            .output()
            .unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    }
    let services = home.join("Library/Services");
    assert_eq!(fs::read_dir(&services).unwrap().count(), 9);
    let output = std::process::Command::new("/bin/bash")
        .arg(&postinstall)
        .args(["package", "destination", "/Volumes/other"])
        .env("TEST_HOME", &home)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("startup volume"));

    fs::write(
        app.join("Contents/Info.plist"),
        br#"<?xml version="1.0"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>com.mingruankeji.hx6zip</string></dict></plist>"#,
    ).unwrap();
    let fake_pkgutil = temp.path().join("pkgutil");
    fs::write(&fake_pkgutil, "#!/bin/bash\ncase \"$1\" in --pkgs) echo com.mingruankeji.hx6zip.pkg;; --forget) echo \"$2\" > \"$TEST_RECEIPT_LOG\";; *) exit 1;; esac\n").unwrap();
    fs::set_permissions(&fake_pkgutil, fs::Permissions::from_mode(0o755)).unwrap();
    let uninstaller_resources = temp.path().join("FinderActions");
    fs::create_dir(&uninstaller_resources).unwrap();
    for entry in fs::read_dir(&resources).unwrap() {
        let entry = entry.unwrap();
        fs::copy(entry.path(), uninstaller_resources.join(entry.file_name())).unwrap();
    }
    let process_check = "/usr/bin/grep -Eq '^/Applications/Hx6Zip\\.app/Contents/MacOS/hx6zip([[:space:]]|$)' <<< \"$processes\"";
    let uninstall_source = fs::read_to_string(source.join("pkg-uninstall.sh")).unwrap();
    assert!(uninstall_source.contains(process_check));
    let uninstall = uninstall_source
        .replace("/Applications/Hx6Zip.app", app.to_str().unwrap())
        .replace("/usr/bin/codesign --verify --deep --strict \"$app\"", ":")
        .replace("/usr/sbin/pkgutil", fake_pkgutil.to_str().unwrap())
        .replace(process_check, "false");
    let uninstall_path = temp.path().join("uninstall");
    assert!(!uninstall.contains("app=\"/Applications/Hx6Zip.app\""));
    assert!(uninstall.contains("if false; then"));
    fs::write(&uninstall_path, &uninstall).unwrap();
    let settings = home.join("settings.json");
    fs::write(&settings, b"preserve").unwrap();
    let customized = services.join("Hx6Zip - Split file.workflow/custom");
    fs::write(&customized, b"preserve").unwrap();
    let run_uninstall = || std::process::Command::new("/bin/bash")
        .arg(&uninstall_path)
        .args(["package", "destination", "/"])
        .env("TEST_HOME", &home)
        .env("TEST_RECEIPT_LOG", temp.path().join("forgotten"))
        .output()
        .unwrap();
    fs::write(
        app.join("Contents/Info.plist"),
        br#"<?xml version="1.0"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>other.app</string></dict></plist>"#,
    ).unwrap();
    let wrong_app = run_uninstall();
    assert!(!wrong_app.status.success());
    assert!(app.exists());
    assert_eq!(fs::read_dir(&services).unwrap().count(), 9);
    fs::write(
        app.join("Contents/Info.plist"),
        br#"<?xml version="1.0"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>com.mingruankeji.hx6zip</string></dict></plist>"#,
    ).unwrap();
    fs::write(&uninstall_path, uninstall.replace("if false; then", "if true; then")).unwrap();
    let running = run_uninstall();
    assert!(!running.status.success());
    assert!(String::from_utf8_lossy(&running.stderr).contains("Quit Hx6Zip"));
    assert!(app.exists());
    fs::write(&uninstall_path, &uninstall).unwrap();
    let conflict = run_uninstall();
    assert!(!conflict.status.success());
    assert!(app.exists());
    assert_eq!(fs::read(&customized).unwrap(), b"preserve");
    assert_eq!(fs::read_dir(&services).unwrap().count(), 9);
    fs::remove_file(customized).unwrap();
    let output = run_uninstall();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(!app.exists());
    assert_eq!(fs::read_dir(&services).unwrap().count(), 0);
    assert_eq!(fs::read(settings).unwrap(), b"preserve");
    assert_eq!(fs::read_to_string(temp.path().join("forgotten")).unwrap().trim(), "com.mingruankeji.hx6zip.pkg");
}

#[cfg(target_os = "macos")]
#[test]
fn finder_actions_forward_selections_and_report_invalid_requests() {
    use std::os::unix::{ffi::OsStrExt, fs::PermissionsExt};
    use std::process::Command;

    let temp = TempDir::new().unwrap();
    let root = temp.path();
    let app = root.join("Hx6Zip's 应用.app");
    let executable = app.join("Contents/MacOS/hx6zip");
    fs::create_dir_all(executable.parent().unwrap()).unwrap();
    fs::write(&executable, "").unwrap();
    fs::set_permissions(&executable, fs::Permissions::from_mode(0o755)).unwrap();
    let opener = root.join("fake-open");
    fs::write(
        &opener,
        "#!/bin/bash\nprintf '%s\\0' \"$@\" > \"$TEST_OPEN_LOG\"\n[[ \"${TEST_OPEN_FAIL:-0}\" != 1 ]]\n",
    )
    .unwrap();
    let alert = root.join("fake-alert");
    fs::write(&alert, "#!/bin/bash\nprintf '%s\\n' \"$2\" >&2\n").unwrap();
    for path in [&opener, &alert] {
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let action = root.join("finder-action.sh");
    let script = fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/installer/macos/finder-action.sh"
    ))
    .unwrap();
    fs::write(
        &action,
        script
            .replace("/usr/bin/open", opener.to_str().unwrap())
            .replace("/usr/bin/osascript", alert.to_str().unwrap()),
    )
    .unwrap();
    let first = root.join("资料 one's.txt");
    let second = root.join("two files.txt");
    fs::write(&first, "first").unwrap();
    fs::write(&second, "second").unwrap();

    let log = root.join("open-args");
    for (flag, paths) in [
        ("--create-zip", vec![&first, &second]),
        ("--create-7z", vec![&first, &second]),
        ("--create-each-zip", vec![&first, &second]),
        ("--add-to-archive", vec![&first, &second]),
        ("--extract-here", vec![&first]),
        ("--extract-folder", vec![&first]),
        ("--extract-to", vec![&first]),
        ("--split-file", vec![&first]),
        ("--merge-files", vec![&first, &second]),
    ] {
        let output = Command::new("/bin/bash")
            .arg(&action)
            .arg(&app)
            .arg(flag)
            .args(&paths)
            .env("TEST_OPEN_LOG", &log)
            .output()
            .unwrap();
        assert!(output.status.success(), "{flag}");
        let arguments = fs::read(&log).unwrap();
        let parts: Vec<_> = arguments.split(|byte| *byte == 0).collect();
        let mut expected = vec![
            b"-n".as_slice(),
            b"-a",
            app.as_os_str().as_bytes(),
            b"--args",
            flag.as_bytes(),
        ];
        expected.extend(paths.iter().map(|path| path.as_os_str().as_bytes()));
        expected.push(b"");
        assert_eq!(parts, expected, "{flag}");
    }

    for (flag, paths, message) in [
        ("--extract-here", vec![], "Select at least one"),
        ("--extract-here", vec![&first, &second], "Select exactly one"),
        ("--unknown", vec![&first], "Unknown Finder action"),
    ] {
        let invalid_log = root.join(format!("invalid-{}", message.len()));
        let output = Command::new("/bin/bash")
            .arg(&action)
            .arg(&app)
            .arg(flag)
            .args(paths)
            .env("TEST_OPEN_LOG", &invalid_log)
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains(message));
        assert!(!invalid_log.exists());
    }

    let output = Command::new("/bin/bash")
        .arg(&action)
        .arg(&app)
        .arg("--extract-here")
        .arg(&first)
        .env("TEST_OPEN_LOG", root.join("failed-open"))
        .env("TEST_OPEN_FAIL", "1")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Could not start Hx6Zip"));
}

#[test]
fn tar_variants_browse_extract_and_preserve_selection() {
    let directory = TempDir::new().unwrap();
    for (name, compression) in [
        ("plain.tar", Compression::None),
        ("package.tar.gz", Compression::Gzip),
        ("package.tgz", Compression::Gzip),
        ("package.tar.bz2", Compression::Bzip2),
        ("package.tbz2", Compression::Bzip2),
        ("package.tar.xz", Compression::Xz),
        ("package.txz", Compression::Xz),
        ("package.tar.zst", Compression::Zstd),
        ("package.tzst", Compression::Zstd),
        ("package.tar.br", Compression::Brotli),
        ("package.tbr", Compression::Brotli),
    ] {
        let path = write_archive(&directory, name, &compress(&tar_sample(), compression));
        let info = inspect_archive(&path, None, &JobControl::default()).unwrap();
        assert_eq!(info.entries.len(), 3, "{name}");
        assert_eq!(info.total_size, 16, "{name}");
        direct_drag::check(
            &info,
            &["folder/nested", "sibling.txt"],
            &[("nested/beta.txt", b"beta"), ("sibling.txt", b"sibling")],
            None,
        );
        if name == "package.tar.gz" {
            assert_eq!(
                smart_destination(&info, directory.path()).unwrap(),
                directory.path().join("package")
            );
        }
        let index = info
            .entries
            .iter()
            .find(|entry| entry.name.ends_with("beta.txt"))
            .unwrap()
            .index;
        let output = directory.path().join(format!("{name}-selected"));
        extract(&path, &output, Some(BTreeSet::from([index]))).unwrap();
        assert_eq!(
            fs::read(output.join("folder").join("nested").join("beta.txt")).unwrap(),
            b"beta"
        );
        assert!(!output.join("folder").join("alpha.txt").exists());
        assert!(!output.join("sibling.txt").exists());
        let output = directory.path().join(format!("{name}-all"));
        extract(&path, &output, None).unwrap();
        assert_eq!(fs::read(output.join("sibling.txt")).unwrap(), b"sibling");
    }
}

#[test]
fn standalone_compressed_files_are_viewed_and_extracted() {
    let directory = TempDir::new().unwrap();
    for (extension, compression) in [
        ("gz", Compression::Gzip),
        ("bz2", Compression::Bzip2),
        ("xz", Compression::Xz),
        ("zst", Compression::Zstd),
        ("zstd", Compression::Zstd),
        ("br", Compression::Brotli),
        ("brotli", Compression::Brotli),
    ] {
        let path = write_archive(
            &directory,
            &format!("content.txt.{extension}"),
            &compress(b"compressed contents", compression),
        );
        let info = inspect_archive(&path, None, &JobControl::default()).unwrap();
        assert_eq!(info.entries[0].name, "content.txt");
        assert_eq!(info.entries[0].size, 19);
        direct_drag::check(
            &info,
            &["content.txt"],
            &[("content.txt", b"compressed contents")],
            None,
        );
        let output = directory.path().join(format!("{extension}-output"));
        extract(&path, &output, None).unwrap();
        assert_eq!(
            fs::read(output.join("content.txt")).unwrap(),
            b"compressed contents"
        );
    }
}

#[test]
fn zip_based_formats_browse_and_extract() {
    let directory = TempDir::new().unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    writer
        .start_file(
            "folder/content.txt",
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated),
        )
        .unwrap();
    writer.write_all(b"zip container").unwrap();
    let data = writer.finish().unwrap().into_inner();
    for extension in [
        "zipx", "jar", "odt", "ods", "odp", "odg", "odf", "odb", "sxw", "sxc", "sxi", "sxd",
    ] {
        let path = write_archive(&directory, &format!("document.{extension}"), &data);
        let info = inspect_archive(&path, None, &JobControl::default()).unwrap();
        assert_eq!(info.format, ArchiveKind::Zip);
        assert_eq!(info.entries[0].name, "folder/content.txt");
        let output = directory.path().join(format!("{extension}-output"));
        extract(&path, &output, None).unwrap();
        assert_eq!(
            fs::read(output.join("folder").join("content.txt")).unwrap(),
            b"zip container"
        );
    }
}

#[test]
fn brotli_large_window_is_rejected_before_decoder_allocation() {
    let directory = TempDir::new().unwrap();
    let mut params = brotli::enc::BrotliEncoderParams::default();
    params.quality = 2;
    params.lgwin = 25;
    params.large_window = true;
    let mut compressed = Vec::new();
    brotli::BrotliCompress(
        &mut Cursor::new(b"large-window sample"),
        &mut compressed,
        &params,
    )
    .unwrap();
    assert_eq!(compressed[0] & 0x7f, 0x11);
    let mut decoded = Vec::new();
    brotli::Decompressor::new(compressed.as_slice(), 4096)
        .read_to_end(&mut decoded)
        .unwrap();
    assert_eq!(decoded, b"large-window sample");
    for extension in ["br", "tar.br"] {
        let path = write_archive(&directory, &format!("large.{extension}"), &compressed);
        let error = inspect_archive(&path, None, &JobControl::default()).unwrap_err();
        assert!(format!("{error:#}").contains("大窗口 Brotli"), "{error:#}");
    }
}

#[test]
fn cab_contents_can_be_viewed_and_extracted() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("sample.cab");
    let mut builder = cab::CabinetBuilder::new();
    let folder = builder.add_folder(cab::CompressionType::MsZip);
    folder.add_file("资料/first.txt");
    folder.add_file("other.txt");
    let mut writer = builder.build(fs::File::create(&path).unwrap()).unwrap();
    while let Some(mut file) = writer.next_file().unwrap() {
        let data = if file.file_name().ends_with("first.txt") {
            b"first".as_slice()
        } else {
            b"other".as_slice()
        };
        file.write_all(data).unwrap();
    }
    writer.finish().unwrap();
    let info = inspect_archive(&path, None, &JobControl::default()).unwrap();
    assert_eq!(info.entries.len(), 2);
    assert!(info.entries.iter().any(|entry| entry.name.contains("资料")));
    let output = directory.path().join("cab-output");
    extract(&path, &output, None).unwrap();
    assert_eq!(
        fs::read(output.join("资料").join("first.txt")).unwrap(),
        b"first"
    );
    assert_eq!(fs::read(output.join("other.txt")).unwrap(), b"other");
    direct_drag::check(
        &info,
        &["资料/first.txt", "other.txt"],
        &[("first.txt", b"first"), ("other.txt", b"other")],
        None,
    );
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (0u32.wrapping_sub(crc & 1)));
        }
    }
    !crc
}

fn rar_header(body: &[u8]) -> Vec<u8> {
    let mut header = (crc32(body) as u16).to_le_bytes().to_vec();
    header.extend_from_slice(body);
    header
}

fn rar_sample(second_declared_size: u64) -> Vec<u8> {
    let mut archive = b"Rar!\x1a\x07\x00".to_vec();
    archive.extend(rar_header(&[0x73, 0, 0, 13, 0, 0, 0, 0, 0, 0, 0]));
    for (name, contents, declared_size) in [
        ("folder\\first.txt", b"first".as_slice(), 5),
        ("other.txt", b"other".as_slice(), second_declared_size),
    ] {
        let large = declared_size > u64::from(u32::MAX);
        let flags: u16 = 0x8000 | if large { 0x0100 } else { 0 };
        let mut header = vec![0x74];
        header.extend_from_slice(&flags.to_le_bytes());
        header.extend_from_slice(
            &(32u16 + name.len() as u16 + if large { 8 } else { 0 }).to_le_bytes(),
        );
        header.extend_from_slice(&(contents.len() as u32).to_le_bytes());
        header.extend_from_slice(&(declared_size as u32).to_le_bytes());
        header.push(2);
        header.extend_from_slice(&crc32(contents).to_le_bytes());
        header.extend_from_slice(&0x4a21_0000u32.to_le_bytes());
        header.extend_from_slice(&[20, 0x30]);
        header.extend_from_slice(&(name.len() as u16).to_le_bytes());
        header.extend_from_slice(&0x20u32.to_le_bytes());
        if large {
            header.extend_from_slice(&0u32.to_le_bytes());
            header.extend_from_slice(&((declared_size >> 32) as u32).to_le_bytes());
        }
        header.extend_from_slice(name.as_bytes());
        archive.extend(rar_header(&header));
        archive.extend_from_slice(contents);
    }
    archive.extend(rar_header(&[0x7b, 0, 0, 7, 0]));
    archive
}

#[test]
fn rar4_contents_can_be_viewed_and_selectively_extracted() {
    let directory = TempDir::new().unwrap();
    let path = write_archive(&directory, "sample.rar", &rar_sample(5));
    let info = inspect_archive(&path, None, &JobControl::default()).unwrap();
    assert_eq!(info.entries.len(), 2);
    assert_eq!(info.total_size, 10);
    let first = info
        .entries
        .iter()
        .find(|entry| entry.name.ends_with("first.txt"))
        .unwrap()
        .index;
    let output = directory.path().join("rar-output");
    extract(&path, &output, Some(BTreeSet::from([first]))).unwrap();
    assert_eq!(
        fs::read(output.join("folder").join("first.txt")).unwrap(),
        b"first"
    );
    assert!(!output.join("other.txt").exists());
    direct_drag::check(
        &info,
        &["folder/first.txt", "other.txt"],
        &[("first.txt", b"first"), ("other.txt", b"other")],
        None,
    );
}

#[test]
fn rar4_self_extracting_file_can_be_viewed_and_extracted() {
    let directory = TempDir::new().unwrap();
    let mut data = b"MZ".to_vec();
    data.resize(65533, 0);
    data.extend(rar_sample(5));
    let path = write_archive(&directory, "sample.exe", &data);
    let info = inspect_archive(&path, None, &JobControl::default()).unwrap();
    assert_eq!(info.format, ArchiveKind::Rar);
    let output = directory.path().join("output");
    extract(&path, &output, None).unwrap();
    assert_eq!(
        fs::read(output.join("folder").join("first.txt")).unwrap(),
        b"first"
    );
    assert_eq!(fs::read(output.join("other.txt")).unwrap(), b"other");
    direct_drag::check(
        &info,
        &["folder/first.txt"],
        &[("first.txt", b"first")],
        None,
    );
}

#[test]
fn rar4_selected_extraction_accepts_over_100_gib_declared_size() {
    const DECLARED_SIZE: u64 = 100 * 1024 * 1024 * 1024 + 1;
    let directory = TempDir::new().unwrap();
    // The oversized entry has a short payload so the test does not write 100 GiB.
    let path = write_archive(&directory, "large.rar", &rar_sample(DECLARED_SIZE));
    let info = inspect_archive(&path, None, &JobControl::default()).unwrap();
    assert_eq!(info.entries[1].size, DECLARED_SIZE);
    assert_eq!(info.total_size, DECLARED_SIZE + 5);

    let output = directory.path().join("selected");
    extract(&path, &output, Some(BTreeSet::from([0]))).unwrap();
    assert_eq!(
        fs::read(output.join("folder").join("first.txt")).unwrap(),
        b"first"
    );
    assert!(!output.join("other.txt").exists());

    let output = directory.path().join("incomplete");
    assert!(extract(&path, &output, Some(BTreeSet::from([1]))).is_err());
    assert!(!output.join("other.txt").exists());
}

#[test]
fn unsafe_tar_entries_and_corrupt_streams_are_rejected() {
    let directory = TempDir::new().unwrap();
    for (name, kind) in [
        ("../escape.txt", tar::EntryType::Regular),
        ("link", tar::EntryType::Symlink),
    ] {
        let mut builder = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        header.set_size(0);
        header.set_mode(0o644);
        header.set_mtime(1_600_000_000);
        header.set_entry_type(kind);
        header.as_mut_bytes()[..name.len()].copy_from_slice(name.as_bytes());
        header.set_cksum();
        builder.append(&header, Cursor::new([])).unwrap();
        let path = write_archive(
            &directory,
            &format!("{kind:?}.tar"),
            &builder.into_inner().unwrap(),
        );
        let output = directory.path().join(format!("{kind:?}-output"));
        assert!(extract(&path, &output, None).is_err());
        assert!(!directory.path().join("escape.txt").exists());
    }
    let mut gzip = compress(b"hello", Compression::Gzip);
    gzip.pop();
    let path = write_archive(&directory, "broken.gz", &gzip);
    assert!(inspect_archive(&path, None, &JobControl::default()).is_err());
}

#[test]
fn truncated_compressed_streams_and_tarballs_are_rejected() {
    let directory = TempDir::new().unwrap();
    let mut state = 0x7d13_249au32;
    let data = (0..96 * 1024)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state as u8
        })
        .collect::<Vec<_>>();
    for (extension, compression) in [
        ("gz", Compression::Gzip),
        ("bz2", Compression::Bzip2),
        ("xz", Compression::Xz),
        ("zst", Compression::Zstd),
        ("br", Compression::Brotli),
        ("lz", Compression::Lzip),
        ("lzma", Compression::Lzma),
    ] {
        let stream = compress(&data, compression);
        let path = write_archive(
            &directory,
            &format!("truncated.bin.{extension}"),
            &stream[..stream.len() / 2],
        );
        assert!(
            inspect_archive(&path, None, &JobControl::default()).is_err(),
            "truncated {extension} stream was accepted"
        );

        let mut builder = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        builder
            .append_data(&mut header, "content.bin", data.as_slice())
            .unwrap();
        let tar = compress(&builder.into_inner().unwrap(), compression);
        let path = write_archive(
            &directory,
            &format!("truncated.tar.{extension}"),
            &tar[..tar.len() / 2],
        );
        assert!(
            inspect_archive(&path, None, &JobControl::default()).is_err(),
            "truncated tar.{extension} was accepted"
        );
    }
}

#[test]
fn gzip_and_lzip_checksum_corruption_is_rejected() {
    let directory = TempDir::new().unwrap();
    for (extension, compression, trailer_size) in [
        ("gz", Compression::Gzip, 8),
        ("lz", Compression::Lzip, 20),
    ] {
        let mut stream = compress(b"checksum test", compression);
        let checksum_offset = stream.len() - trailer_size;
        stream[checksum_offset] ^= 0x01;
        let path = write_archive(&directory, &format!("corrupt.{extension}"), &stream);
        assert!(
            inspect_archive(&path, None, &JobControl::default()).is_err(),
            "corrupt {extension} checksum was accepted"
        );
    }

    let mut members = compress(b"first member", Compression::Lzip);
    let mut second = compress(b"second member", Compression::Lzip);
    let checksum_offset = second.len() - 20;
    second[checksum_offset] ^= 0x01;
    members.extend_from_slice(&second);
    let path = write_archive(&directory, "corrupt-later.lz", &members);
    assert!(inspect_archive(&path, None, &JobControl::default()).is_err());
}

#[test]
fn tar_extended_metadata_limit_is_enforced_at_the_boundary() {
    let directory = TempDir::new().unwrap();
    for (size, accepted) in [(1024 * 1024, true), (1024 * 1024 + 1, false)] {
        let prefix = format!("{size} comment=");
        let mut metadata = prefix.into_bytes();
        metadata.resize(size - 1, b'a');
        metadata.push(b'\n');
        let mut builder = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(tar::EntryType::XHeader);
        header.set_size(size as u64);
        header.set_mode(0o644);
        header.set_mtime(1_600_000_000);
        header.set_cksum();
        builder
            .append_data(&mut header, "metadata", metadata.as_slice())
            .unwrap();
        let mut header = tar::Header::new_gnu();
        header.set_size(1);
        header.set_mode(0o644);
        header.set_mtime(1_600_000_000);
        header.set_cksum();
        builder
            .append_data(&mut header, "content.txt", b"x".as_slice())
            .unwrap();
        let path = write_archive(
            &directory,
            &format!("metadata-{size}.pax"),
            &builder.into_inner().unwrap(),
        );
        let result = inspect_archive(&path, None, &JobControl::default());
        if accepted {
            assert_eq!(result.unwrap().entries[0].name, "content.txt");
        } else {
            assert!(format!("{:#}", result.unwrap_err()).contains("元数据超过"));
        }
    }
}

#[cfg(target_os = "macos")]
#[test]
fn system_pax_with_long_unicode_name_is_extractable() {
    use std::{fs::File, process::Command};

    let temp = TempDir::new().unwrap();
    let name = format!("{}.txt", "汉".repeat(40));
    fs::write(temp.path().join(&name), b"pax contents").unwrap();
    let archive = temp.path().join("extended.PAX");
    let result = Command::new("/usr/bin/bsdtar")
        .arg("-cf")
        .arg(&archive)
        .args(["--format", "pax", "-C"])
        .arg(temp.path())
        .arg(&name)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "bsdtar PAX creation failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let mut raw = tar::Archive::new(File::open(&archive).unwrap());
    assert!(
        raw.entries()
            .unwrap()
            .raw(true)
            .any(|entry| entry.unwrap().header().entry_type().is_pax_local_extensions()),
        "sample did not include a PAX extended header"
    );
    let output = temp.path().join("output");
    extract(&archive, &output, None).unwrap();
    assert_eq!(fs::read(output.join(name)).unwrap(), b"pax contents");
}

#[test]
fn pax_extended_path_is_used_for_selective_extraction() {
    let directory = TempDir::new().unwrap();
    let mut builder = tar::Builder::new(Vec::new());
    builder
        .append_pax_extensions([("path", "renamed/数据.txt".as_bytes())])
        .unwrap();
    for (name, contents) in [
        ("placeholder", b"selected".as_slice()),
        ("other.txt", b"other".as_slice()),
    ] {
        let mut header = tar::Header::new_gnu();
        header.set_size(contents.len() as u64);
        header.set_mode(0o644);
        header.set_mtime(1_600_000_000);
        header.set_cksum();
        builder.append_data(&mut header, name, contents).unwrap();
    }
    let archive = write_archive(&directory, "selection.pax", &builder.into_inner().unwrap());
    let info = inspect_archive(&archive, None, &JobControl::default()).unwrap();
    assert_eq!(info.entries[0].name, "renamed/数据.txt");
    let output = directory.path().join("selected");
    extract(&archive, &output, Some(BTreeSet::from([info.entries[0].index]))).unwrap();
    assert_eq!(fs::read(output.join("renamed/数据.txt")).unwrap(), b"selected");
    assert!(!output.join("placeholder").exists());
    assert!(!output.join("other.txt").exists());
}

#[test]
fn pax_extended_paths_and_special_files_are_rejected() {
    let directory = TempDir::new().unwrap();
    for (name, kind) in [
        ("../escape.txt", tar::EntryType::Regular),
        ("/absolute.txt", tar::EntryType::Regular),
        ("link", tar::EntryType::Symlink),
    ] {
        let mut builder = tar::Builder::new(Vec::new());
        builder
            .append_pax_extensions([("path", name.as_bytes())])
            .unwrap();
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(kind);
        header.set_size(0);
        header.set_mode(0o644);
        header.set_mtime(1_600_000_000);
        header.set_cksum();
        builder.append_data(&mut header, "safe", Cursor::new([])).unwrap();
        let archive = write_archive(
            &directory,
            &format!("unsafe-{name:?}-{kind:?}.pax").replace('/', "_"),
            &builder.into_inner().unwrap(),
        );
        let output = directory.path().join("unsafe-output");
        assert!(extract(&archive, &output, None).is_err(), "{name}");
        assert!(!directory.path().join("escape.txt").exists());
    }
}

#[test]
fn zstd_window_limit_is_enforced_at_the_boundary() {
    let directory = TempDir::new().unwrap();
    for (window_descriptor, accepted) in [(0x90, true), (0x98, false)] {
        let frame = [0x28, 0xb5, 0x2f, 0xfd, 0, window_descriptor, 1, 0, 0];
        let path = write_archive(
            &directory,
            &format!("window-{window_descriptor:x}.zst"),
            &frame,
        );
        let result = inspect_archive(&path, None, &JobControl::default());
        if accepted {
            assert_eq!(result.unwrap().entries[0].size, 0);
        } else {
            assert!(
                result.is_err(),
                "Zstandard window above 256 MiB was accepted"
            );
        }
    }
}

#[test]
fn cancelled_new_format_reads_stop_without_creating_output() {
    let directory = TempDir::new().unwrap();
    let path = write_archive(
        &directory,
        "cancel.tar.gz",
        &compress(&tar_sample(), Compression::Gzip),
    );
    let token = CancellationToken::default();
    token.cancel();
    let control = JobControl::new(token, |_| {});
    assert!(inspect_archive(&path, None, &control).is_err());
    assert!(!directory.path().join("output").exists());
}

#[test]
#[ignore = "requires Windows tar.exe and a 7-Zip-compatible tool with Zstandard support"]
fn external_tar_and_compressors_are_interoperable() {
    use std::process::Command;

    fn run(command: &mut Command) {
        let output = command.output().unwrap();
        assert!(
            output.status.success(),
            "external archiver failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    let directory = TempDir::new().unwrap();
    let source = directory.path().join("sources");
    let long_directory = format!("资料-{}", "long".repeat(26));
    fs::create_dir_all(source.join(&long_directory)).unwrap();
    fs::write(
        source.join(&long_directory).join("nested.txt"),
        b"linux tar",
    )
    .unwrap();
    fs::write(source.join("other.txt"), b"other").unwrap();

    let tar = directory.path().join("external.tar");
    run(Command::new("tar.exe")
        .arg("-cf")
        .arg(&tar)
        .arg("-C")
        .arg(&source)
        .arg("."));
    for (compression, extension) in [
        ("gzip", "gz"),
        ("bzip2", "bz2"),
        ("xz", "xz"),
        ("zstd", "zst"),
    ] {
        let path = directory.path().join(format!("external.tar.{extension}"));
        run(Command::new("7z")
            .arg("a")
            .arg(format!("-t{compression}"))
            .arg(&path)
            .arg(&tar));
        let info = inspect_archive(&path, None, &JobControl::default()).unwrap();
        assert!(
            info.entries
                .iter()
                .any(|entry| entry.name.ends_with("nested.txt"))
        );
        let output = directory
            .path()
            .join(format!("{extension}-external-output"));
        extract(&path, &output, None).unwrap();
        assert_eq!(
            fs::read(output.join(&long_directory).join("nested.txt")).unwrap(),
            b"linux tar"
        );
        assert_eq!(fs::read(output.join("other.txt")).unwrap(), b"other");
    }
}
