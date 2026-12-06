use std::{
    collections::BTreeSet,
    fs::{self, File},
    io::{Cursor, Write},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use hx6zip::archive::{
    ArchiveFormat, CancellationToken, Cancelled, CompressedFormat, CreateOptions, ExtractOptions,
    IntegrityMode, JobControl, create_archive, create_archive_auto, extract_archive, extract_conflicts, inspect_archive, named_destination,
    smart_destination,
};
use tempfile::TempDir;
use zip::{ZipWriter, write::SimpleFileOptions};

fn write(path: &Path, contents: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, contents).unwrap();
}

fn create_sample(directory: &TempDir, format: ArchiveFormat, password: Option<&str>) -> PathBuf {
    let source = directory.path().join("资料");
    write(&source.join("alpha.txt"), b"alpha content");
    write(&source.join("nested").join("beta.txt"), b"beta content");
    fs::create_dir_all(source.join("empty")).unwrap();
    let archive = directory
        .path()
        .join(format!("sample.{}", format.extension()));
    create_archive(
        &CreateOptions {
            sources: vec![source],
            destination: archive.clone(),
            format,
            password: password.map(str::to_owned),
            overwrite: false,
        },
        &JobControl::default(),
    )
    .unwrap();
    archive
}

fn extract(
    archive: &Path,
    destination: &Path,
    password: Option<&str>,
    selected: Option<BTreeSet<usize>>,
    overwrite: bool,
) -> anyhow::Result<()> {
    let info = inspect_archive(archive, password, &JobControl::default())?;
    extract_archive(
        &info,
        &ExtractOptions {
            destination: destination.to_path_buf(),
            password: password.map(str::to_owned),
            selected,
            overwrite,
        },
        &JobControl::default(),
    )
}

#[test]
fn compressed_formats_create_streams_and_tarballs_with_safe_verification() {
    let formats = [
        CompressedFormat::Gzip,
        CompressedFormat::Bzip2,
        CompressedFormat::Xz,
        CompressedFormat::Zstd,
        CompressedFormat::Brotli,
        CompressedFormat::Lzip,
    ];
    for compression in formats {
        let directory = TempDir::new().unwrap();
        let format = ArchiveFormat::Compressed(compression);
        let file = directory.path().join("资料.txt");
        let empty = directory.path().join("empty.txt");
        let folder = directory.path().join("folder");
        write(&file, b"single content");
        write(&empty, b"");
        write(&folder.join("nested.txt"), b"nested content");
        fs::create_dir(folder.join("empty")).unwrap();
        let control = JobControl::default().with_integrity(IntegrityMode::Safe);

        for (source, expected) in [(&file, b"single content".as_slice()), (&empty, b"".as_slice())] {
            let archive = create_archive_auto(vec![source.clone()], format, &control).unwrap();
            assert_eq!(
                archive.file_name().unwrap(),
                format!("{}.{}", source.file_name().unwrap().to_string_lossy(), format.extension()).as_str()
            );
            let output = directory.path().join(format!("single-{}", source.file_name().unwrap().to_string_lossy()));
            extract(&archive, &output, None, None, false).unwrap();
            assert_eq!(fs::read(output.join(source.file_name().unwrap())).unwrap(), expected);
        }
        let archive = create_archive_auto(vec![folder.clone()], format, &control).unwrap();
        assert_eq!(
            archive.file_name().unwrap(),
            format!("folder.tar.{}", format.extension()).as_str()
        );
        let output = directory.path().join("folder-output");
        extract(&archive, &output, None, None, false).unwrap();
        assert_eq!(fs::read(output.join("folder/nested.txt")).unwrap(), b"nested content");
        assert!(output.join("folder/empty").is_dir());

        let archive = create_archive_auto(vec![file.clone(), empty.clone()], format, &control).unwrap();
        assert!(archive.file_name().unwrap().to_string_lossy().ends_with(&format!(".tar.{}", format.extension())));
        let output = directory.path().join("multiple-output");
        extract(&archive, &output, None, None, false).unwrap();
        assert_eq!(fs::read(output.join("资料.txt")).unwrap(), b"single content");
        assert_eq!(fs::read(output.join("empty.txt")).unwrap(), b"");

        let duplicate = create_archive_auto(vec![folder], format, &control).unwrap();
        assert_eq!(
            duplicate.file_name().unwrap(),
            format!("folder (1).tar.{}", format.extension()).as_str()
        );
        assert!(inspect_archive(&duplicate, None, &JobControl::default()).is_ok());
    }
}

#[test]
fn compressed_creation_rejects_mismatches_password_and_source_changes() {
    use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
    let directory = TempDir::new().unwrap();
    let file = directory.path().join("source.txt");
    let folder = directory.path().join("folder");
    write(&file, b"original");
    fs::create_dir(&folder).unwrap();
    let format = ArchiveFormat::Compressed(CompressedFormat::Gzip);
    let destination = directory.path().join("result.gz");
    let mut options = CreateOptions {
        sources: vec![file.clone()],
        destination: destination.clone(),
        format,
        password: Some("secret".into()),
        overwrite: false,
    };
    assert!(create_archive(&options, &JobControl::default()).is_err());
    assert!(!destination.exists());
    options.password = None;
    options.sources = vec![folder];
    assert!(create_archive(&options, &JobControl::default()).is_err());
    assert!(!destination.exists());
    options.sources = vec![file.clone()];
    options.destination = directory.path().join("result.tar.gz");
    assert!(create_archive(&options, &JobControl::default()).is_err());
    assert!(!options.destination.exists());

    options.destination = destination.clone();
    write(&destination, b"existing");
    assert!(create_archive(&options, &JobControl::default()).is_err());
    assert_eq!(fs::read(&destination).unwrap(), b"existing");
    options.overwrite = true;
    let changed = Arc::new(AtomicBool::new(false));
    let changed_callback = changed.clone();
    let source = file.clone();
    let control = JobControl::new(CancellationToken::default(), move |progress| {
        if progress.operation == "正在压缩" && !changed_callback.swap(true, Ordering::SeqCst) {
            fs::write(&source, b"changed content").unwrap();
        }
    });
    assert!(create_archive(&options, &control).is_err());
    assert!(changed.load(Ordering::SeqCst));
    assert_eq!(fs::read(&destination).unwrap(), b"existing");

    let token = CancellationToken::default();
    token.cancel();
    assert!(create_archive(&options, &JobControl::new(token, |_| {})).is_err());
    assert_eq!(fs::read(&destination).unwrap(), b"existing");
}

#[test]
fn compressed_single_tar_is_not_wrapped_in_another_tar() {
    use std::io::Read;
    let directory = TempDir::new().unwrap();
    let source = directory.path().join("original.tar");
    let mut tar = tar::Builder::new(Vec::new());
    let mut header = tar::Header::new_gnu();
    header.set_size(7);
    header.set_mode(0o644);
    header.set_cksum();
    tar.append_data(&mut header, "entry.txt", b"payload".as_slice()).unwrap();
    let original = tar.into_inner().unwrap();
    fs::write(&source, &original).unwrap();
    let format = ArchiveFormat::Compressed(CompressedFormat::Gzip);
    let archive = create_archive_auto(vec![source.clone()], format, &JobControl::default()).unwrap();
    assert_eq!(archive.file_name().unwrap(), "original.tar.gz");
    let mut decoded = Vec::new();
    flate2::read::GzDecoder::new(File::open(&archive).unwrap())
        .read_to_end(&mut decoded).unwrap();
    assert_eq!(decoded, original);
    assert_eq!(inspect_archive(&archive, None, &JobControl::default()).unwrap().entries[0].name, "entry.txt");
    let duplicate = create_archive_auto(vec![source], format, &JobControl::default()).unwrap();
    assert_eq!(duplicate.file_name().unwrap(), "original.tar (1).gz");
}

#[test]
fn compressed_tar_preserves_ignored_item_report() {
    let directory = TempDir::new().unwrap();
    let folder = directory.path().join("project");
    write(&folder.join("source.txt"), b"keep");
    write(&folder.join("node_modules/dependency.txt"), b"skip");
    let control = JobControl::default()
        .with_integrity(IntegrityMode::Safe)
        .with_source_filters(hx6zip::archive::SourceFilters {
            ignore_frontend_dependencies: true,
            ..Default::default()
        });
    let archive = create_archive_auto(
        vec![folder],
        ArchiveFormat::Compressed(CompressedFormat::Gzip),
        &control,
    )
    .unwrap();
    let info = inspect_archive(&archive, None, &JobControl::default()).unwrap();
    assert!(info.entries.iter().any(|entry| entry.name == "Ignored_Items.mmzip"));
    assert!(!info.entries.iter().any(|entry| entry.name.contains("node_modules")));
}

#[test]
fn cancelling_compressed_tar_does_not_replace_existing_destination() {
    let directory = TempDir::new().unwrap();
    let folder = directory.path().join("folder");
    write(&folder.join("input.txt"), b"content");
    let destination = directory.path().join("folder.tar.gz");
    write(&destination, b"existing");
    let token = CancellationToken::default();
    let callback_token = token.clone();
    let control = JobControl::new(token, move |progress| {
        if progress.operation == "正在压缩" {
            callback_token.cancel();
        }
    });
    let result = create_archive(
        &CreateOptions {
            sources: vec![folder],
            destination: destination.clone(),
            format: ArchiveFormat::Compressed(CompressedFormat::Gzip),
            password: None,
            overwrite: true,
        },
        &control,
    );
    assert!(result.is_err());
    assert_eq!(fs::read(destination).unwrap(), b"existing");
}

#[cfg(target_os = "macos")]
#[test]
fn system_bsdtar_and_compressed_tarballs_interoperate_in_both_directions() {
    use std::process::Command;
    let mut state = 0x9182_3764u32;
    let payload = (0..256 * 1024 + 19)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state as u8
        })
        .collect::<Vec<_>>();
    for compression in [
        CompressedFormat::Gzip,
        CompressedFormat::Bzip2,
        CompressedFormat::Xz,
        CompressedFormat::Lzip,
    ] {
        let directory = TempDir::new().unwrap();
        let folder = directory.path().join("资料");
        write(&folder.join("跨界.bin"), &payload);
        write(&folder.join("empty.txt"), b"");
        let archive = create_archive_auto(
            vec![folder.clone()],
            ArchiveFormat::Compressed(compression),
            &JobControl::default(),
        )
        .unwrap();
        let output = directory.path().join("output");
        fs::create_dir(&output).unwrap();
        let result = Command::new("/usr/bin/bsdtar")
            .arg("-xf")
            .arg(&archive)
            .arg("-C")
            .arg(&output)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "bsdtar extraction failed for {}: {}",
            compression.extension(),
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(fs::read(output.join("资料/跨界.bin")).unwrap(), payload);
        assert_eq!(fs::read(output.join("资料/empty.txt")).unwrap(), b"");

        let external = directory
            .path()
            .join(format!("external.tar.{}", compression.extension()));
        let result = Command::new("/usr/bin/bsdtar")
            .arg("-acf")
            .arg(&external)
            .arg("-C")
            .arg(directory.path())
            .arg("资料")
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "bsdtar creation failed for {}: {}",
            compression.extension(),
            String::from_utf8_lossy(&result.stderr)
        );
        let output = directory.path().join("external-output");
        extract(&external, &output, None, None, false).unwrap();
        assert_eq!(fs::read(output.join("资料/跨界.bin")).unwrap(), payload);
        assert_eq!(fs::read(output.join("资料/empty.txt")).unwrap(), b"");
    }
}

#[test]
#[ignore = "requires Python with independent brotli and zstandard modules"]
fn python_brotli_and_zstandard_interoperate_in_both_directions() {
    use std::process::Command;

    let python = std::env::var_os("HX6ZIP_INTEROP_PYTHON")
        .expect("set HX6ZIP_INTEROP_PYTHON to a Python with brotli and zstandard installed");
    let script = r#"
import io, pathlib, sys, tarfile
import brotli, zstandard

kind, single, empty, archive, original, generated_single, generated_tar = sys.argv[1:]
if kind == "br":
    decode = brotli.decompress
    encode = brotli.compress
else:
    def decode(data):
        with zstandard.ZstdDecompressor().stream_reader(io.BytesIO(data)) as reader:
            return reader.read()
    encode = zstandard.ZstdCompressor().compress

payload = pathlib.Path(original).read_bytes()
assert decode(pathlib.Path(single).read_bytes()) == payload
assert decode(pathlib.Path(empty).read_bytes()) == b""
with tarfile.open(fileobj=io.BytesIO(decode(pathlib.Path(archive).read_bytes())), mode="r:") as tar:
    assert tar.extractfile("资料-跨界.bin").read() == payload
    assert tar.extractfile("empty.txt").read() == b""

pathlib.Path(generated_single).write_bytes(encode(payload))
buffer = io.BytesIO()
with tarfile.open(fileobj=buffer, mode="w") as tar:
    entry = tarfile.TarInfo("external/跨界.bin")
    entry.size = len(payload)
    tar.addfile(entry, io.BytesIO(payload))
pathlib.Path(generated_tar).write_bytes(encode(buffer.getvalue()))
"#;

    for compression in [CompressedFormat::Brotli, CompressedFormat::Zstd] {
        let directory = TempDir::new().unwrap();
        let first = directory.path().join("资料-跨界.bin");
        let empty = directory.path().join("empty.txt");
        let mut state = 0x1234_5678u32;
        let payload = (0..1_048_579)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                state as u8
            })
            .collect::<Vec<_>>();
        write(&first, &payload);
        write(&empty, b"");
        let format = ArchiveFormat::Compressed(compression);
        let single =
            create_archive_auto(vec![first.clone()], format, &JobControl::default()).unwrap();
        let empty_stream =
            create_archive_auto(vec![empty.clone()], format, &JobControl::default()).unwrap();
        let archive =
            create_archive_auto(vec![first.clone(), empty], format, &JobControl::default()).unwrap();
        let generated_single = directory
            .path()
            .join(format!("external.txt.{}", format.extension()));
        let generated_tar = directory
            .path()
            .join(format!("external.tar.{}", format.extension()));
        let output = Command::new(&python)
            .args(["-c", script, format.extension()])
            .args([
                &single,
                &empty_stream,
                &archive,
                &first,
                &generated_single,
                &generated_tar,
            ])
            .output()
            .expect("failed to start HX6ZIP_INTEROP_PYTHON");
        assert!(
            output.status.success(),
            "independent {} encoder/decoder failed: {}",
            format.extension(),
            String::from_utf8_lossy(&output.stderr)
        );
        let single_output = directory.path().join("external-single-output");
        extract(&generated_single, &single_output, None, None, false).unwrap();
        assert_eq!(
            fs::read(single_output.join("external.txt")).unwrap(),
            payload
        );
        let tar_output = directory.path().join("external-tar-output");
        extract(&generated_tar, &tar_output, None, None, false).unwrap();
        assert_eq!(
            fs::read(tar_output.join("external/跨界.bin")).unwrap(),
            payload
        );
    }
}

#[test]
fn named_extraction_uses_archive_name_even_for_a_single_root() {
    let directory = TempDir::new().unwrap();
    let archive = create_sample(&directory, ArchiveFormat::Zip, None);
    let info = inspect_archive(&archive, None, &JobControl::default()).unwrap();
    let base = directory.path().join("named");
    let destination = named_destination(&info.path, &base).unwrap();
    assert_eq!(destination, base.join("sample"));
    extract(&archive, &destination, None, None, false).unwrap();
    assert_eq!(
        fs::read(destination.join("资料").join("alpha.txt")).unwrap(),
        b"alpha content"
    );
    for (name, stem) in [
        ("mxbgl.zip", "mxbgl"),
        ("资料.7z", "资料"),
        ("data.tar.gz", "data"),
        ("data.TAR.XZ", "data"),
        ("data.tgz", "data"),
        ("data.tar.zip", "data.tar"),
    ] {
        assert_eq!(
            named_destination(Path::new(name), &base).unwrap(),
            base.join(stem)
        );
    }
}

#[test]
fn zip_and_sevenzip_round_trip_unicode_directories_and_empty_folders() {
    for format in [ArchiveFormat::Zip, ArchiveFormat::SevenZip] {
        let directory = TempDir::new().unwrap();
        let archive = create_sample(&directory, format, None);
        let info = inspect_archive(&archive, None, &JobControl::default()).unwrap();
        assert!(
            info.entries
                .iter()
                .any(|entry| entry.name.ends_with("beta.txt"))
        );
        assert!(
            info.entries
                .iter()
                .any(|entry| entry.name.contains("empty"))
        );
        assert_eq!(info.total_size, 25);

        let destination = directory.path().join("output");
        extract(&archive, &destination, None, None, false).unwrap();
        assert_eq!(
            fs::read(destination.join("资料").join("alpha.txt")).unwrap(),
            b"alpha content"
        );
        assert_eq!(
            fs::read(destination.join("资料").join("nested").join("beta.txt")).unwrap(),
            b"beta content"
        );
        assert!(destination.join("资料").join("empty").is_dir());
    }
}

#[cfg(target_os = "macos")]
#[test]
fn macos_sevenzip_directories_are_accessible_to_system_archiver() {
    use std::{os::unix::fs::PermissionsExt, process::Command};

    let temp = TempDir::new().unwrap();
    let source = temp.path().join("资料");
    fs::create_dir_all(source.join("empty")).unwrap();
    fs::set_permissions(&source, fs::Permissions::from_mode(0o700)).unwrap();
    write(&source.join("file.txt"), b"content");
    fs::set_permissions(source.join("file.txt"), fs::Permissions::from_mode(0o600)).unwrap();
    let archive = temp.path().join("test.7z");
    create_archive(
        &CreateOptions {
            sources: vec![source],
            destination: archive.clone(),
            format: ArchiveFormat::SevenZip,
            password: None,
            overwrite: false,
        },
        &JobControl::default(),
    )
    .unwrap();
    let destination = temp.path().join("output");
    fs::create_dir(&destination).unwrap();
    let output = Command::new("/usr/bin/bsdtar")
        .arg("-xf")
        .arg(&archive)
        .arg("-C")
        .arg(&destination)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(fs::read(destination.join("资料/file.txt")).unwrap(), b"content");
    assert!(destination.join("资料/empty").is_dir());
    assert_eq!(fs::metadata(destination.join("资料")).unwrap().permissions().mode() & 0o777, 0o700);
    assert_eq!(fs::metadata(destination.join("资料/file.txt")).unwrap().permissions().mode() & 0o777, 0o600);
}

#[cfg(target_os = "macos")]
#[test]
fn zip_archives_are_interoperable_with_macos_ditto() {
    use hx6zip::archive::{ArchiveEdit, edit_archive};
    use std::process::Command;

    let temp = TempDir::new().unwrap();
    let hx6zip_archive = create_sample(&temp, ArchiveFormat::Zip, None);
    let source = temp.path().join("资料");
    let ditto_archive = temp.path().join("ditto.zip");
    let result = Command::new("/usr/bin/ditto")
        .args(["-c", "-k", "--norsrc", "--keepParent"])
        .arg(&source)
        .arg(&ditto_archive)
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");

    let hx6zip_output = temp.path().join("hx6zip-output");
    extract(&ditto_archive, &hx6zip_output, None, None, false).unwrap();
    let ditto_output = temp.path().join("ditto-output");
    let result = Command::new("/usr/bin/ditto")
        .args(["-x", "-k", "--norsrc"])
        .arg(&hx6zip_archive)
        .arg(&ditto_output)
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");

    for output in [hx6zip_output, ditto_output] {
        assert!(
            output.join("资料/alpha.txt").exists(),
            "missing file in {output:?}; root entries: {:?}",
            fs::read_dir(&output)
                .unwrap()
                .map(|entry| entry.unwrap().file_name())
                .collect::<Vec<_>>()
        );
        assert_eq!(
            fs::read(output.join("资料/alpha.txt")).unwrap(),
            b"alpha content"
        );
        assert_eq!(
            fs::read(output.join("资料/nested/beta.txt")).unwrap(),
            b"beta content"
        );
        assert!(output.join("资料/empty").is_dir());
    }

    let info = inspect_archive(&ditto_archive, None, &JobControl::default()).unwrap();
    edit_archive(
        &info,
        &ArchiveEdit::Delete {
            paths: vec!["资料/nested/beta.txt".to_owned()],
        },
        None,
        &JobControl::default(),
    )
    .unwrap();
    let edited_output = temp.path().join("edited-output");
    let result = Command::new("/usr/bin/ditto")
        .args(["-x", "-k", "--norsrc"])
        .arg(&ditto_archive)
        .arg(&edited_output)
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert_eq!(
        fs::read(edited_output.join("资料/alpha.txt")).unwrap(),
        b"alpha content"
    );
    assert!(!edited_output.join("资料/nested/beta.txt").exists());
}

#[cfg(target_os = "macos")]
#[test]
fn zip_filename_fallback_keeps_cp437_for_non_utf8_and_non_unix_entries() {
    for (system, name_bytes, expected) in [
        (3, [0x82, b'x'], "éx.txt"),
        (0, [0xc3, 0xa9], "├⌐.txt"),
    ] {
        let temp = TempDir::new().unwrap();
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        writer.start_file("é.txt", SimpleFileOptions::default()).unwrap();
        writer.write_all(b"payload").unwrap();
        let mut bytes = writer.finish().unwrap().into_inner();
        let local = bytes.windows(4).position(|w| w == b"PK\x03\x04").unwrap();
        let central = bytes.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
        bytes[local + 7] &= !0x08;
        bytes[central + 9] &= !0x08;
        bytes[central + 5] = system;
        bytes[local + 30..local + 32].copy_from_slice(&name_bytes);
        bytes[central + 46..central + 48].copy_from_slice(&name_bytes);
        let path = temp.path().join("legacy.zip");
        fs::write(&path, bytes).unwrap();
        let info = inspect_archive(&path, None, &JobControl::default()).unwrap();
        assert_eq!(info.entries[0].name, expected);
        let destination = temp.path().join("output");
        extract(&path, &destination, None, None, false).unwrap();
        assert_eq!(fs::read(destination.join(expected)).unwrap(), b"payload");
    }
}

#[test]
fn encrypted_archives_require_the_correct_password_and_keep_existing_files() {
    for format in [ArchiveFormat::Zip, ArchiveFormat::SevenZip] {
        let directory = TempDir::new().unwrap();
        let archive = create_sample(&directory, format, Some("秘密-password"));
        let output = directory.path().join("output");
        write(&output.join("资料").join("alpha.txt"), b"original");

        let bad = extract(&archive, &output, Some("wrong"), None, true);
        assert!(bad.is_err(), "{format:?} accepted an incorrect password");
        assert_eq!(
            fs::read(output.join("资料").join("alpha.txt")).unwrap(),
            b"original"
        );

        extract(&archive, &output, Some("秘密-password"), None, true).unwrap();
        assert_eq!(
            fs::read(output.join("资料").join("alpha.txt")).unwrap(),
            b"alpha content"
        );
    }
}

#[test]
fn selecting_a_directory_extracts_its_contents_but_not_siblings() {
    for format in [ArchiveFormat::Zip, ArchiveFormat::SevenZip] {
        let directory = TempDir::new().unwrap();
        let archive = create_sample(&directory, format, None);
        let info = inspect_archive(&archive, None, &JobControl::default()).unwrap();
        let selected = info
            .entries
            .iter()
            .find(|entry| {
                entry.is_directory && entry.name.trim_end_matches('/').ends_with("nested")
            })
            .unwrap()
            .index;
        let output = directory.path().join("selected");
        extract(
            &archive,
            &output,
            None,
            Some(BTreeSet::from([selected])),
            false,
        )
        .unwrap();
        assert!(
            output
                .join("资料")
                .join("nested")
                .join("beta.txt")
                .is_file()
        );
        assert!(!output.join("资料").join("alpha.txt").exists());
    }
}

#[test]
fn directory_selection_matches_windows_case_insensitively() {
    let directory = TempDir::new().unwrap();
    let archive = directory.path().join("case.zip");
    let mut writer = ZipWriter::new(File::create(&archive).unwrap());
    writer
        .add_directory("Dir/", SimpleFileOptions::default())
        .unwrap();
    writer
        .start_file("dir/child.txt", SimpleFileOptions::default())
        .unwrap();
    writer.write_all(b"child").unwrap();
    writer.finish().unwrap();
    let info = inspect_archive(&archive, None, &JobControl::default()).unwrap();
    let directory_index = info
        .entries
        .iter()
        .find(|entry| entry.is_directory)
        .unwrap()
        .index;
    let output = directory.path().join("case-output");
    extract(
        &archive,
        &output,
        None,
        Some(BTreeSet::from([directory_index])),
        false,
    )
    .unwrap();
    assert_eq!(
        fs::read(output.join("dir").join("child.txt")).unwrap(),
        b"child"
    );
}

fn set_modified(path: &Path, time: SystemTime, directory: bool) {
    let mut options = fs::OpenOptions::new();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.write(true);
        if directory {
            options.custom_flags(0x0200_0000);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = directory;
        options.read(true);
    }
    options
        .open(path)
        .unwrap()
        .set_times(fs::FileTimes::new().set_modified(time))
        .unwrap();
}

#[test]
fn preserves_file_and_directory_modification_times() {
    for format in [ArchiveFormat::Zip, ArchiveFormat::SevenZip] {
        let directory = TempDir::new().unwrap();
        let source = directory.path().join("source");
        let file = source.join("file.txt");
        write(&file, b"timestamped");
        let timestamp = SystemTime::UNIX_EPOCH
            + Duration::from_secs(1_600_000_000)
            + Duration::from_nanos(123_456_700);
        let expected = if cfg!(windows) || format == ArchiveFormat::SevenZip {
            timestamp
        } else {
            SystemTime::UNIX_EPOCH + Duration::from_secs(1_600_000_000)
        };
        set_modified(&file, timestamp, false);
        set_modified(&source, timestamp, true);

        let archive = directory
            .path()
            .join(format!("time.{}", format.extension()));
        create_archive(
            &CreateOptions {
                sources: vec![source],
                destination: archive.clone(),
                format,
                password: None,
                overwrite: false,
            },
            &JobControl::default(),
        )
        .unwrap();
        let info = inspect_archive(&archive, None, &JobControl::default()).unwrap();
        let recorded = info
            .entries
            .iter()
            .find(|entry| entry.name.ends_with("file.txt"))
            .unwrap()
            .modified
            .unwrap();
        assert_eq!(recorded, expected, "{format:?} timestamp in archive");
        let output = directory.path().join("output");
        extract(&archive, &output, None, None, false).unwrap();
        assert_eq!(
            fs::metadata(output.join("source").join("file.txt"))
                .unwrap()
                .modified()
                .unwrap(),
            expected,
            "{format:?} file timestamp"
        );
        assert_eq!(
            fs::metadata(output.join("source"))
                .unwrap()
                .modified()
                .unwrap(),
            expected,
            "{format:?} directory timestamp"
        );
    }
}

#[test]
fn refuses_to_overwrite_unless_explicitly_requested() {
    for format in [ArchiveFormat::Zip, ArchiveFormat::SevenZip] {
        let directory = TempDir::new().unwrap();
        let archive = create_sample(&directory, format, None);
        let output = directory.path().join("output");
        let target = output.join("资料").join("alpha.txt");
        write(&target, b"old value");

        assert!(extract(&archive, &output, None, None, false).is_err());
        assert_eq!(fs::read(&target).unwrap(), b"old value");
        extract(&archive, &output, None, None, true).unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"alpha content");
    }
}

#[test]
fn extraction_conflict_preflight_checks_only_selected_files_without_writing() {
    for format in [ArchiveFormat::Zip, ArchiveFormat::SevenZip] {
        let directory = TempDir::new().unwrap();
        let archive = create_sample(&directory, format, None);
        let info = inspect_archive(&archive, None, &JobControl::default()).unwrap();
        let output = directory.path().join("output");
        let alpha = output.join("资料").join("alpha.txt");
        let beta = output.join("资料").join("nested").join("beta.txt");
        let selected = info
            .entries
            .iter()
            .find(|entry| {
                entry.is_directory && entry.name.trim_end_matches('/').ends_with("nested")
            })
            .unwrap()
            .index;
        let options = ExtractOptions {
            destination: output.clone(),
            password: None,
            selected: Some(BTreeSet::from([selected])),
            overwrite: false,
        };
        assert!(
            extract_conflicts(&info, &options, &JobControl::default())
                .unwrap()
                .is_empty()
        );
        assert!(!output.exists());
        write(&alpha, b"unselected");
        fs::create_dir_all(beta.parent().unwrap()).unwrap();
        assert!(
            extract_conflicts(&info, &options, &JobControl::default())
                .unwrap()
                .is_empty()
        );
        write(&beta, b"existing");
        assert_eq!(
            extract_conflicts(&info, &options, &JobControl::default()).unwrap(),
            vec![beta.clone()]
        );
        assert_eq!(fs::read(&alpha).unwrap(), b"unselected");
        assert_eq!(fs::read(&beta).unwrap(), b"existing");
        assert!(!output.join("资料").join("empty").exists());
        let all_options = ExtractOptions {
            selected: None,
            ..options
        };
        let mut conflicts = extract_conflicts(&info, &all_options, &JobControl::default()).unwrap();
        conflicts.sort();
        let mut expected = vec![alpha, beta];
        expected.sort();
        assert_eq!(conflicts, expected);
    }
}

#[test]
fn extraction_conflict_preflight_rejects_file_directory_collisions() {
    let directory = TempDir::new().unwrap();
    let archive = create_sample(&directory, ArchiveFormat::Zip, None);
    let info = inspect_archive(&archive, None, &JobControl::default()).unwrap();
    let output = directory.path().join("output");
    let sentinel = output.join("资料").join("alpha.txt").join("keep");
    write(&sentinel, b"keep");
    let options = ExtractOptions {
        destination: output,
        password: None,
        selected: None,
        overwrite: false,
    };
    assert!(extract_conflicts(&info, &options, &JobControl::default()).is_err());
    assert_eq!(fs::read(sentinel).unwrap(), b"keep");
}

#[test]
fn extraction_cannot_replace_the_archive_it_is_reading() {
    let directory = TempDir::new().unwrap();
    let archive = directory.path().join("archive.zip");
    malicious_zip(&archive, &["archive.zip"]);
    let original = fs::read(&archive).unwrap();
    let info = inspect_archive(&archive, None, &JobControl::default()).unwrap();
    let options = ExtractOptions {
        destination: directory.path().to_path_buf(),
        password: None,
        selected: None,
        overwrite: false,
    };
    assert!(
        format!(
            "{:#}",
            extract_conflicts(&info, &options, &JobControl::default()).unwrap_err()
        )
        .contains("不能用解压结果覆盖正在读取的压缩包")
    );

    let error = extract(&archive, directory.path(), None, None, true).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("不能用解压结果覆盖正在读取的压缩包")
    );
    assert_eq!(fs::read(&archive).unwrap(), original);
}

fn malicious_zip(path: &Path, names: &[&str]) {
    let mut writer = ZipWriter::new(File::create(path).unwrap());
    for name in names {
        writer
            .start_file(*name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(b"unsafe").unwrap();
    }
    writer.finish().unwrap();
}

#[test]
fn selected_regular_file_can_be_extracted_from_zip_containing_symlinks() {
    let temp = TempDir::new().unwrap();
    let archive = temp.path().join("links.zip");
    let mut writer = ZipWriter::new(File::create(&archive).unwrap());
    writer
        .add_directory("folder/", SimpleFileOptions::default())
        .unwrap();
    writer
        .start_file("folder/file.txt", SimpleFileOptions::default())
        .unwrap();
    writer.write_all(b"safe").unwrap();
    writer
        .add_symlink("folder/link", "../outside", SimpleFileOptions::default())
        .unwrap();
    writer.finish().unwrap();
    let info = inspect_archive(&archive, None, &JobControl::default()).unwrap();
    let index = |name| {
        info.entries
            .iter()
            .find(|entry| entry.name == name)
            .unwrap()
            .index
    };
    let output = temp.path().join("output");

    extract(
        &archive,
        &output,
        None,
        Some(BTreeSet::from([index("folder/file.txt")])),
        false,
    )
    .unwrap();
    assert_eq!(fs::read(output.join("folder/file.txt")).unwrap(), b"safe");
    assert!(!output.join("folder/link").exists());
    for selected in [
        None,
        Some(BTreeSet::from([index("folder/")])),
        Some(BTreeSet::from([index("folder/link")])),
    ] {
        let destination = temp.path().join("rejected");
        let error = extract(&archive, &destination, None, selected, false).unwrap_err();
        assert!(error.to_string().contains("不支持解压符号链接"));
        assert!(!destination.exists());
    }

    let unsafe_archive = temp.path().join("unsafe.zip");
    malicious_zip(&unsafe_archive, &["safe.txt", "../outside.txt"]);
    assert!(
        extract(
            &unsafe_archive,
            &temp.path().join("unsafe-output"),
            None,
            Some(BTreeSet::from([0])),
            false,
        )
        .is_err()
    );
}

#[test]
fn rejects_traversal_absolute_paths_device_names_and_conflicting_paths() {
    for names in [
        vec!["../outside.txt"],
        vec!["folder\\..\\outside.txt"],
        vec!["C:\\outside.txt"],
        vec!["folder/file:stream"],
        vec!["CON.txt"],
        vec!["a.txt", "A.TXT"],
    ] {
        let directory = TempDir::new().unwrap();
        let archive = directory.path().join("unsafe.zip");
        malicious_zip(&archive, &names);
        let output = directory.path().join("output");
        assert!(
            extract(&archive, &output, None, None, true).is_err(),
            "{names:?}"
        );
        assert!(!directory.path().join("outside.txt").exists());
    }
}

#[test]
fn rejects_unsafe_paths_in_sevenzip() {
    let directory = TempDir::new().unwrap();
    let archive = directory.path().join("unsafe.7z");
    let mut writer = sevenz_rust2::ArchiveWriter::create(&archive).unwrap();
    writer
        .push_archive_entry(
            sevenz_rust2::ArchiveEntry::new_file("../outside.txt"),
            Some(Cursor::new(b"unsafe")),
        )
        .unwrap();
    writer.finish().unwrap();
    assert!(extract(&archive, &directory.path().join("output"), None, None, true).is_err());
    assert!(!directory.path().join("outside.txt").exists());
}

#[cfg(windows)]
#[test]
fn follows_a_junction_inside_the_destination() {
    use std::{os::windows::process::CommandExt, process::Command};

    let directory = TempDir::new().unwrap();
    let outside = directory.path().join("outside");
    let output = directory.path().join("output");
    fs::create_dir_all(&outside).unwrap();
    fs::create_dir_all(&output).unwrap();
    let link = output.join("link");
    let result = Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&link)
        .arg(&outside)
        .creation_flags(0x08000000)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );

    let archive = directory.path().join("unsafe.zip");
    malicious_zip(&archive, &["link/escaped.txt"]);
    let info = inspect_archive(&archive, None, &JobControl::default()).unwrap();
    let options = ExtractOptions {
        destination: output.clone(),
        password: None,
        selected: None,
        overwrite: false,
    };
    assert!(
        extract_conflicts(&info, &options, &JobControl::default())
            .unwrap()
            .is_empty()
    );
    extract(&archive, &output, None, None, true).unwrap();
    assert_eq!(fs::read(outside.join("escaped.txt")).unwrap(), b"unsafe");
    fs::remove_dir(&link).unwrap();
}

#[test]
fn cancellation_does_not_replace_an_existing_archive() {
    for format in [ArchiveFormat::Zip, ArchiveFormat::SevenZip] {
        let directory = TempDir::new().unwrap();
        let first = directory.path().join("first.txt");
        let second = directory.path().join("second.txt");
        write(&first, b"first");
        write(&second, b"second");
        let destination = directory
            .path()
            .join(format!("target.{}", format.extension()));
        write(&destination, b"existing archive");
        let cancellation = CancellationToken::default();
        let triggered = cancellation.clone();
        let control = JobControl::new(cancellation, move |progress| {
            if progress.current_file == "second.txt" {
                triggered.cancel();
            }
        });
        let error = create_archive(
            &CreateOptions {
                sources: vec![first, second],
                destination: destination.clone(),
                format,
                password: None,
                overwrite: true,
            },
            &control,
        )
        .unwrap_err();
        assert!(error.downcast_ref::<Cancelled>().is_some(), "{error:#}");
        assert_eq!(fs::read(&destination).unwrap(), b"existing archive");
    }
}

#[test]
fn cancellation_keeps_files_from_previous_successful_extractions() {
    for format in [ArchiveFormat::Zip, ArchiveFormat::SevenZip] {
        let directory = TempDir::new().unwrap();
        let source = directory.path().join("input");
        write(&source.join("a.txt"), b"completed");
        write(&source.join("b.txt"), b"new value");
        let archive = directory
            .path()
            .join(format!("cancel.{}", format.extension()));
        create_archive(
            &CreateOptions {
                sources: vec![source],
                destination: archive.clone(),
                format,
                password: None,
                overwrite: false,
            },
            &JobControl::default(),
        )
        .unwrap();
        let info = inspect_archive(&archive, None, &JobControl::default()).unwrap();
        let output = directory.path().join("output");
        let target = output.join("input").join("b.txt");
        write(&target, b"old value");
        let first = info
            .entries
            .iter()
            .find(|entry| entry.name.ends_with("a.txt"))
            .unwrap()
            .index;
        extract(
            &archive,
            &output,
            None,
            Some(BTreeSet::from([first])),
            false,
        )
        .unwrap();
        let cancellation = CancellationToken::default();
        let triggered = cancellation.clone();
        let control = JobControl::new(cancellation, move |progress| {
            if progress.current_file.ends_with("b.txt") {
                triggered.cancel();
            }
        });
        let error = extract_archive(
            &info,
            &ExtractOptions {
                destination: output.clone(),
                password: None,
                selected: Some(BTreeSet::from([info
                    .entries
                    .iter()
                    .find(|entry| entry.name.ends_with("b.txt"))
                    .unwrap()
                    .index])),
                overwrite: true,
            },
            &control,
        )
        .unwrap_err();
        assert!(error.downcast_ref::<Cancelled>().is_some(), "{error:#}");
        assert_eq!(
            fs::read(output.join("input").join("a.txt")).unwrap(),
            b"completed"
        );
        assert_eq!(fs::read(target).unwrap(), b"old value");
        assert_eq!(fs::read_dir(output.join("input")).unwrap().count(), 2);
    }
}

#[test]
fn archives_can_be_saved_inside_their_source_folder() {
    for format in [ArchiveFormat::Zip, ArchiveFormat::SevenZip] {
        let directory = TempDir::new().unwrap();
        let source = directory.path().join("source");
        write(&source.join("file.txt"), b"data");
        let inside_source = source.join(format!("archive.{}", format.extension()));
        for overwrite in [false, true] {
            create_archive(
                &CreateOptions {
                    sources: vec![source.clone()],
                    destination: inside_source.clone(),
                    format,
                    password: None,
                    overwrite,
                },
                &JobControl::default(),
            )
            .unwrap();
            let info = inspect_archive(&inside_source, None, &JobControl::default()).unwrap();
            let names = info
                .entries
                .iter()
                .map(|entry| entry.name.trim_end_matches('/').to_owned())
                .collect::<BTreeSet<_>>();
            assert_eq!(
                names,
                BTreeSet::from(["source".to_owned(), "source/file.txt".to_owned()]),
                "{format:?}"
            );
        }
    }
}

#[test]
fn an_archive_can_replace_a_selected_source_file() {
    let directory = TempDir::new().unwrap();
    let archive = create_sample(&directory, ArchiveFormat::Zip, None);
    let original = fs::read(&archive).unwrap();
    create_archive(
        &CreateOptions {
            sources: vec![archive.clone()],
            destination: archive.clone(),
            format: ArchiveFormat::Zip,
            password: None,
            overwrite: true,
        },
        &JobControl::default(),
    )
    .unwrap();
    let info = inspect_archive(&archive, None, &JobControl::default()).unwrap();
    assert_eq!(info.entries.len(), 1);
    let output = directory.path().join("output");
    extract(&archive, &output, None, None, false).unwrap();
    assert_eq!(fs::read(output.join("sample.zip")).unwrap(), original);
}

#[test]
fn source_and_archive_changes_are_reported() {
    let directory = TempDir::new().unwrap();
    let archive = create_sample(&directory, ArchiveFormat::Zip, None);
    let info = inspect_archive(&archive, None, &JobControl::default()).unwrap();
    malicious_zip(&archive, &["different.txt"]);
    let error = extract_archive(
        &info,
        &ExtractOptions {
            destination: directory.path().join("out"),
            password: None,
            selected: None,
            overwrite: false,
        },
        &JobControl::default(),
    )
    .unwrap_err();
    assert!(error.to_string().contains("发生了变化"), "{error:#}");
}

#[test]
fn changes_during_creation_do_not_replace_the_destination() {
    for format in [ArchiveFormat::Zip, ArchiveFormat::SevenZip] {
        for remove_directory in [false, true] {
            let directory = TempDir::new().unwrap();
            let source = if remove_directory {
                let path = directory.path().join("source");
                fs::create_dir(&path).unwrap();
                path
            } else {
                let path = directory.path().join("source.txt");
                write(&path, b"before");
                path
            };
            let destination = directory
                .path()
                .join(format!("target.{}", format.extension()));
            write(&destination, b"existing archive");
            let changed = source.clone();
            let control = JobControl::new(CancellationToken::default(), move |_| {
                if remove_directory {
                    fs::remove_dir(&changed).unwrap();
                } else {
                    fs::write(&changed, b"after!").unwrap();
                    set_modified(
                        &changed,
                        SystemTime::UNIX_EPOCH + Duration::from_secs(1_500_000_000),
                        false,
                    );
                }
            });
            let error = create_archive(
                &CreateOptions {
                    sources: vec![source],
                    destination: destination.clone(),
                    format,
                    password: None,
                    overwrite: true,
                },
                &control,
            )
            .unwrap_err();
            assert!(
                error.to_string().contains("变化") || error.to_string().contains("不存在"),
                "{error:#}"
            );
            assert_eq!(fs::read(destination).unwrap(), b"existing archive");
        }
    }
}

#[test]
fn smart_destination_avoids_an_extra_folder_for_a_single_root() {
    let directory = TempDir::new().unwrap();
    let archive = create_sample(&directory, ArchiveFormat::Zip, None);
    let info = inspect_archive(&archive, None, &JobControl::default()).unwrap();
    assert_eq!(
        smart_destination(&info, directory.path()).unwrap(),
        directory.path()
    );

    let report = directory.path().join("report.zip");
    malicious_zip(&report, &["source/file.txt", "Ignored_Items.mmzip"]);
    let info = inspect_archive(&report, None, &JobControl::default()).unwrap();
    assert_eq!(
        smart_destination(&info, directory.path()).unwrap(),
        directory.path()
    );

    let multi = directory.path().join("multi.zip");
    malicious_zip(&multi, &["first.txt", "second.txt", "Ignored_Items.mmzip"]);
    let info = inspect_archive(&multi, None, &JobControl::default()).unwrap();
    assert_eq!(
        smart_destination(&info, directory.path()).unwrap(),
        directory.path().join("multi")
    );
}
