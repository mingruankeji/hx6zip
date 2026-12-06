use std::{
    io::{self, BufReader, Read},
    time::{Duration, SystemTime},
};

use anyhow::{Context, Result, ensure};

use super::{ArchiveEntry, Cancelled, IO_BUFFER_SIZE, JobControl, MAX_ARCHIVE_ENTRIES};

const HEADER_SIZE: usize = 110;
const MAX_NAME_SIZE: usize = 4096;
const MAX_TRAILING_PADDING: u64 = 16 * 1024 * 1024;

struct EntryReader<'a, R> {
    inner: &'a mut R,
    remaining: u64,
    checksum: u32,
    expected_checksum: Option<u32>,
    control: &'a JobControl,
}

impl<R: Read> Read for EntryReader<'_, R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.control
            .check_cancelled()
            .map_err(|_| io::Error::other(Cancelled))?;
        if self.remaining == 0 || buffer.is_empty() {
            return Ok(0);
        }
        let length = buffer.len().min(self.remaining as usize);
        let count = self.inner.read(&mut buffer[..length])?;
        if count == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "CPIO 文件内容不完整",
            ));
        }
        self.remaining -= count as u64;
        if self.expected_checksum.is_some() {
            self.checksum = buffer[..count].iter().fold(self.checksum, |sum, byte| {
                sum.wrapping_add(u32::from(*byte))
            });
            if self.remaining == 0 && Some(self.checksum) != self.expected_checksum {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "CPIO 校验和不匹配",
                ));
            }
        }
        Ok(count)
    }
}

fn read_padding(reader: &mut impl Read, length: usize) -> Result<()> {
    let mut padding = [0; 3];
    reader
        .read_exact(&mut padding[..length])
        .context("CPIO 对齐数据不完整")?;
    ensure!(
        padding[..length].iter().all(|byte| *byte == 0),
        "CPIO 对齐数据无效"
    );
    Ok(())
}

pub(super) fn read_cpio_entries(
    file: &mut impl Read,
    control: &JobControl,
    mut visit: impl FnMut(&ArchiveEntry, &mut dyn Read) -> Result<()>,
) -> Result<()> {
    let mut reader = BufReader::with_capacity(IO_BUFFER_SIZE, file);
    let mut index = 0usize;
    let mut count = 0usize;
    loop {
        control.check_cancelled()?;
        let mut header = [0u8; HEADER_SIZE];
        reader
            .read_exact(&mut header)
            .context("CPIO 文件头不完整或缺少结束标记")?;
        let checksum_enabled = match &header[..6] {
            b"070701" => false,
            b"070702" => true,
            _ => anyhow::bail!("仅支持 CPIO newc 和 newc 校验和格式"),
        };
        let mut fields = [0u32; 13];
        for (field, bytes) in fields.iter_mut().zip(header[6..].chunks_exact(8)) {
            let text = std::str::from_utf8(bytes).context("CPIO 文件头不是 ASCII")?;
            ensure!(
                bytes.iter().all(u8::is_ascii_hexdigit),
                "CPIO 文件头数值无效"
            );
            *field = u32::from_str_radix(text, 16).context("CPIO 文件头数值无效")?;
        }
        let mode = fields[1];
        let links = fields[4];
        let size = u64::from(fields[6]);
        let name_size = fields[11] as usize;
        let checksum = fields[12];
        ensure!(
            (1..=MAX_NAME_SIZE).contains(&name_size),
            "CPIO 文件名长度无效"
        );
        let mut name = vec![0; name_size];
        reader.read_exact(&mut name).context("CPIO 文件名不完整")?;
        ensure!(
            name.last() == Some(&0) && !name[..name_size - 1].contains(&0),
            "CPIO 文件名无效"
        );
        let name =
            std::str::from_utf8(&name[..name_size - 1]).context("CPIO 文件名不是有效的 UTF-8")?;
        ensure!(!name.is_empty(), "CPIO 文件名为空");
        read_padding(&mut reader, (4 - (HEADER_SIZE + name_size) % 4) % 4)?;
        if name == "TRAILER!!!" {
            ensure!(
                size == 0 && (!checksum_enabled || checksum == 0),
                "CPIO 结束标记无效"
            );
            break;
        }
        count += 1;
        ensure!(count <= MAX_ARCHIVE_ENTRIES, "压缩包条目超过安全限制");
        let file_type = mode & 0o170000;
        let is_directory = file_type == 0o040000;
        let is_root = is_directory
            && !name.starts_with('/')
            && name.split('/').all(|part| part.is_empty() || part == ".");
        ensure!(
            !is_directory || size == 0,
            "CPIO 文件夹包含非空数据：{name}"
        );
        let mut input = EntryReader {
            inner: &mut reader,
            remaining: size,
            checksum: 0,
            expected_checksum: checksum_enabled.then_some(checksum),
            control,
        };
        if checksum_enabled && size == 0 {
            ensure!(checksum == 0, "CPIO 校验和不匹配");
        }
        if !is_root {
            let modified = SystemTime::UNIX_EPOCH
                .checked_add(Duration::from_secs(u64::from(fields[5])))
                .context("CPIO 文件时间超出系统支持的范围")?;
            let entry = ArchiveEntry {
                index,
                name: name.to_owned(),
                size,
                compressed_size: None,
                is_directory,
                is_encrypted: Some(false),
                unsupported_kind: (file_type != 0o100000 && !is_directory)
                    || (file_type == 0o100000 && links > 1),
                is_symbolic_link: file_type == 0o120000,
                modified: Some(modified),
            };
            visit(&entry, &mut input)?;
            index += 1;
        }
        io::copy(&mut input, &mut io::sink()).context("无法验证 CPIO 文件内容")?;
        read_padding(&mut reader, ((4 - size % 4) % 4) as usize)?;
    }
    let mut padding = [0; IO_BUFFER_SIZE];
    let mut total = 0u64;
    loop {
        control.check_cancelled()?;
        let count = reader.read(&mut padding).context("无法读取 CPIO 结尾")?;
        if count == 0 {
            break;
        }
        total += count as u64;
        ensure!(
            total <= MAX_TRAILING_PADDING && padding[..count].iter().all(|byte| *byte == 0),
            "CPIO 结尾无效或过大"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksum_failure_is_reported_before_last_chunk_is_returned() {
        let mut bytes = &b"abcd"[..];
        let control = JobControl::default();
        let mut input = EntryReader {
            inner: &mut bytes,
            remaining: 4,
            checksum: 0,
            expected_checksum: Some(0),
            control: &control,
        };
        let mut buffer = [0; 2];
        assert_eq!(input.read(&mut buffer).unwrap(), 2);
        assert_eq!(
            input.read(&mut buffer).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    }
}
