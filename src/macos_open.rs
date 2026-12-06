use std::path::PathBuf;

use anyhow::{Context, Result, bail};

pub fn file_paths(urls: &[String]) -> Result<Vec<PathBuf>> {
    urls.iter()
        .map(|value| {
            let url = url::Url::parse(value).context("Finder 传入了无效的文件地址")?;
            if url.scheme() != "file" {
                bail!("Finder 传入的地址不是本地文件");
            }
            url.to_file_path()
                .map_err(|_| anyhow::anyhow!("无法读取 Finder 传入的本地文件路径"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_finder_file_urls_and_rejects_non_file_urls() {
        assert_eq!(
            file_paths(&[
                "file:///tmp/%E8%B5%84%E6%96%99%20a.zip".into(),
                "file:///tmp/other.7z".into(),
            ])
            .unwrap(),
            [
                PathBuf::from("/tmp/资料 a.zip"),
                PathBuf::from("/tmp/other.7z")
            ]
        );
        assert!(file_paths(&["https://example.com/archive.zip".into()]).is_err());
        assert!(file_paths(&["file://remote-host/archive.zip".into()]).is_err());
        assert!(file_paths(&["not a URL".into()]).is_err());
        assert!(file_paths(&["file:///tmp/a.zip".into(), "not a URL".into()]).is_err());
    }
}
