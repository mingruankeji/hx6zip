use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Language {
    Chinese,
    English,
}

impl Language {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Chinese => "简体中文",
            Self::English => "English",
        }
    }

    pub(crate) fn from_code(code: &str) -> Self {
        match code {
            "en" => Self::English,
            "zh" => Self::Chinese,
            _ => Self::system_default(),
        }
    }

    pub(crate) fn from_locale(locale: &str) -> Self {
        let locale = locale
            .split(|character| character == '.' || character == '@')
            .next()
            .unwrap_or(locale)
            .replace('_', "-")
            .to_ascii_lowercase();
        let mut parts = locale.split('-');
        if parts.next() != Some("zh") {
            return Self::English;
        }

        let subtags: Vec<_> = parts.collect();
        if subtags.iter().any(|subtag| *subtag == "hans") {
            return Self::Chinese;
        }
        if subtags.iter().any(|subtag| *subtag == "hant") {
            return Self::English;
        }
        match subtags.first().copied() {
            None | Some("cn" | "sg" | "my") => Self::Chinese,
            _ => Self::English,
        }
    }

    pub(crate) fn system_default() -> Self {
        sys_locale::get_locale()
            .map(|locale| Self::from_locale(&locale))
            .unwrap_or(Self::English)
    }

    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::Chinese => "zh",
            Self::English => "en",
        }
    }
}

impl Default for Language {
    fn default() -> Self {
        Self::system_default()
    }
}

pub(crate) fn text(language: Language, chinese: &'static str) -> &'static str {
    if language == Language::Chinese {
        return chinese;
    }

    english_translation(chinese).unwrap_or(chinese)
}

pub(crate) fn owned_text(language: Language, chinese: String) -> String {
    if language == Language::Chinese {
        return chinese;
    }

    if let Some((code, reason)) = chinese.split_once(' ')
        && code.bytes().all(|byte| byte.is_ascii_digit())
        && let Some(reason) = english_translation(reason)
    {
        return format!("{code} {reason}");
    }

    match chinese.as_str() {
        message if message.starts_with("第 ") => {
            if let Some((index, error)) = message
                .strip_prefix("第 ")
                .and_then(|message| message.split_once(" 个请求头名称无效："))
            {
                return format!("Invalid name for request header {index}: {error}");
            }
            let Some((line, detail)) = message
                .strip_prefix("第 ")
                .and_then(|message| message.split_once(" 行"))
            else {
                return chinese;
            };
            let detail = match detail {
                "环境变量格式错误，应为 名称=值。" => {
                    "environment variable format is invalid; expected name=value."
                }
                "环境变量名称不能为空。" => "environment variable name cannot be empty.",
                "查询参数格式错误，应为 名称=值。" => {
                    "query parameter format is invalid; expected name=value."
                }
                "请求头格式错误，应为 名称: 值。" => {
                    "request header format is invalid; expected name: value."
                }
                "表单字段格式错误，应为 名称=值。" => {
                    "form field format is invalid; expected name=value."
                }
                _ => return chinese,
            };
            format!("Line {line}: {detail}")
        }
        message if message.starts_with("无法打开 API 数据锁：") => {
            format!(
                "Unable to open API data lock: {}",
                &message["无法打开 API 数据锁：".len()..]
            )
        }
        message if message.starts_with("无法锁定 API 数据：") => {
            format!(
                "Unable to lock API data: {}",
                &message["无法锁定 API 数据：".len()..]
            )
        }
        message if message.starts_with("无法打开 API 数据目录：") => {
            format!(
                "Unable to open API data folder: {}",
                &message["无法打开 API 数据目录：".len()..]
            )
        }
        message if message.starts_with("读取已保存请求失败，数据文件格式无效：") =>
        {
            format!(
                "Unable to read saved requests because the data file is invalid: {}",
                &message["读取已保存请求失败，数据文件格式无效：".len()..]
            )
        }
        message if message.starts_with("读取已保存请求失败：") => {
            format!(
                "Unable to read saved requests: {}",
                &message["读取已保存请求失败：".len()..]
            )
        }
        message if message.starts_with("保存请求失败：") => {
            format!(
                "Unable to save requests: {}",
                &message["保存请求失败：".len()..]
            )
        }
        message if message.starts_with("请求数据版本 ") && message.ends_with(" 不受支持。") =>
        {
            format!(
                "Request data version {} is not supported.",
                &message["请求数据版本 ".len()..message.len() - " 不受支持。".len()]
            )
        }
        message if message.starts_with("序列化环境变量失败：") => {
            format!(
                "Unable to serialize environments: {}",
                &message["序列化环境变量失败：".len()..]
            )
        }
        message if message.starts_with("保存环境变量失败：") => {
            format!(
                "Unable to save environments: {}",
                &message["保存环境变量失败：".len()..]
            )
        }
        message if message.starts_with("读取环境变量失败，数据文件格式无效：") => {
            format!(
                "Unable to read environments because the data file is invalid: {}",
                &message["读取环境变量失败，数据文件格式无效：".len()..]
            )
        }
        message if message.starts_with("读取环境变量失败：") => {
            format!(
                "Unable to read environments: {}",
                &message["读取环境变量失败：".len()..]
            )
        }
        message if message.starts_with("创建请求数据目录失败：") => {
            format!(
                "Unable to create API data folder: {}",
                &message["创建请求数据目录失败：".len()..]
            )
        }
        message if message.starts_with("检查请求数据文件失败：") => {
            format!(
                "Unable to inspect API data file: {}",
                &message["检查请求数据文件失败：".len()..]
            )
        }
        message if message.starts_with("检查 API 数据文件失败：") => {
            format!(
                "Unable to inspect API data file: {}",
                &message["检查 API 数据文件失败：".len()..]
            )
        }
        message if message.starts_with("检查旧版 API 数据 ") && message.contains(" 失败：") =>
        {
            let (path, error) = message
                .strip_prefix("检查旧版 API 数据 ")
                .unwrap_or_default()
                .split_once(" 失败：")
                .unwrap_or_default();
            format!("Unable to inspect legacy API data {path}: {error}")
        }
        message if message.starts_with("读取旧版 API 数据 ") && message.contains(" 失败：") =>
        {
            let (path, error) = message
                .strip_prefix("读取旧版 API 数据 ")
                .unwrap_or_default()
                .split_once(" 失败：")
                .unwrap_or_default();
            format!("Unable to read legacy API data {path}: {error}")
        }
        message if message.starts_with("创建 API 数据临时文件失败：") => {
            format!(
                "Unable to create temporary API data file: {}",
                &message["创建 API 数据临时文件失败：".len()..]
            )
        }
        message if message.starts_with("复制旧版 API 数据 ") && message.contains(" 失败：") =>
        {
            let (path, error) = message
                .strip_prefix("复制旧版 API 数据 ")
                .unwrap_or_default()
                .split_once(" 失败：")
                .unwrap_or_default();
            format!("Unable to copy legacy API data {path}: {error}")
        }
        message if message.starts_with("写入 API 数据失败：") => {
            format!(
                "Unable to write API data: {}",
                &message["写入 API 数据失败：".len()..]
            )
        }
        message if message.starts_with("保存迁移后的 API 数据失败：") => {
            format!(
                "Unable to save migrated API data: {}",
                &message["保存迁移后的 API 数据失败：".len()..]
            )
        }
        message if message.starts_with("无效的 HTTP 方法：") => {
            format!(
                "Invalid HTTP method: {}",
                &message["无效的 HTTP 方法：".len()..]
            )
        }
        message if message.starts_with("创建 HTTP 客户端失败：") => {
            format!(
                "Unable to create HTTP client: {}",
                &message["创建 HTTP 客户端失败：".len()..]
            )
        }
        message if message.starts_with("请求地址无效：") => {
            format!(
                "Invalid request URL: {}",
                &message["请求地址无效：".len()..]
            )
        }
        message if message.starts_with("构建请求失败：") => {
            format!(
                "Unable to build request: {}",
                &message["构建请求失败：".len()..]
            )
        }
        message if message.starts_with("请求头 ") && message.contains(" 的值无效：") => {
            let (name, error) = message
                .strip_prefix("请求头 ")
                .unwrap_or_default()
                .split_once(" 的值无效：")
                .unwrap_or_default();
            format!("Invalid value for request header {name}: {error}")
        }
        message if message.starts_with("读取文件 ") && message.contains(" 失败：") => {
            let (path, error) = message
                .strip_prefix("读取文件 ")
                .unwrap_or_default()
                .split_once(" 失败：")
                .unwrap_or_default();
            format!("Unable to read file {path}: {error}")
        }
        message if message.starts_with("连接失败：") => {
            format!("Connection failed: {}", &message["连接失败：".len()..])
        }
        message if message.starts_with("请求发送失败：") => {
            format!(
                "Request failed to send: {}",
                &message["请求发送失败：".len()..]
            )
        }
        message if message.starts_with("读取响应失败：") => {
            format!(
                "Unable to read response: {}",
                &message["读取响应失败：".len()..]
            )
        }
        message if message.starts_with("查询参数名称不能为空") => {
            "Query parameter names cannot be empty.".to_owned()
        }
        message if message.starts_with("请输入请求 URL") => "Enter a request URL.".to_owned(),
        message if message.starts_with("源文件夹不存在") => {
            "The source folder does not exist.".to_owned()
        }
        message if message.starts_with("目标文件夹不存在") => {
            "The destination folder does not exist.".to_owned()
        }
        message if message.starts_with("排序目标请求不存在") => {
            "The request to move does not exist.".to_owned()
        }
        message if message.starts_with("排序目标不在目标文件夹中") => {
            "The request to move is not in the destination folder.".to_owned()
        }
        message if message.starts_with("待删除文件夹不存在") => {
            "The folder to delete no longer exists.".to_owned()
        }
        message if message.starts_with("不能将文件夹移动到自身或它的子文件夹中") => {
            "A folder cannot be moved into itself or one of its subfolders.".to_owned()
        }
        message if message.starts_with("已添加 ") && message.ends_with(" 个源文件或文件夹。") =>
        {
            let count = message
                .strip_prefix("已添加 ")
                .and_then(|message| message.strip_suffix(" 个源文件或文件夹。"))
                .unwrap_or_default();
            format!("Added {count} source items.")
        }
        message if message.starts_with("无法确定当前文件夹：") => {
            format!(
                "Unable to determine current folder: {}",
                &message["无法确定当前文件夹：".len()..]
            )
        }
        message if message.starts_with("无法确定压缩包路径：") => {
            format!(
                "Unable to determine archive path: {}",
                &message["无法确定压缩包路径：".len()..]
            )
        }
        message if message.starts_with("无法确定路径：") => {
            format!(
                "Unable to determine path: {}",
                &message["无法确定路径：".len()..]
            )
        }
        message if message.starts_with("无法启动后台任务：") => {
            format!(
                "Unable to start background task: {}",
                &message["无法启动后台任务：".len()..]
            )
        }
        message if message.starts_with("分割完成：") => {
            format!("Split complete: {}", &message["分割完成：".len()..])
        }
        message if message.starts_with("合并完成：") => {
            format!("Merge complete: {}", &message["合并完成：".len()..])
        }
        message
            if message.starts_with("压缩包已创建，包含 ")
                && message.ends_with(" 个条目。加密文件解压时请在下方输入密码。") =>
        {
            let count = message
                .strip_prefix("压缩包已创建，包含 ")
                .and_then(|rest| rest.strip_suffix(" 个条目。加密文件解压时请在下方输入密码。"))
                .unwrap_or_default();
            format!(
                "Archive created with {count} entries. Enter the password below to extract encrypted files."
            )
        }
        message if message.starts_with("压缩包已打开，包含 ") && message.ends_with(" 个条目。") =>
        {
            let count = message
                .strip_prefix("压缩包已打开，包含 ")
                .and_then(|rest| rest.strip_suffix(" 个条目。"))
                .unwrap_or_default();
            format!("Archive opened with {count} entries.")
        }
        message if message.starts_with("已直接解压到：") => {
            let path = message.strip_prefix("已直接解压到：").unwrap_or_default();
            if let Some(path) = path.strip_suffix("；压缩包未改变。") {
                return format!("Extracted directly to {path}; the archive was not changed.");
            }
            format!(
                "Extracted directly to {path}; Windows did not copy the files again and the archive was not changed."
            )
        }
        message if message.starts_with("解压完成，但无法打开目标文件夹：") => {
            format!(
                "Extraction complete, but unable to open the destination folder: {}",
                &message["解压完成，但无法打开目标文件夹：".len()..]
            )
        }
        message if message.starts_with("压缩完成：") => {
            format!("Compression complete: {}", &message["压缩完成：".len()..])
        }
        message if message.starts_with("解压完成：") => {
            format!("Extraction complete: {}", &message["解压完成：".len()..])
        }
        message if message.starts_with("拖放失败：") => {
            format!("Drag extraction failed: {}", &message["拖放失败：".len()..])
        }
        message if message.starts_with("提示：以下变量未定义：") => {
            format!(
                "Warning: undefined variables: {}",
                &message["提示：以下变量未定义：".len()..]
            )
        }
        message if message.starts_with("无法格式化请求体：") => {
            format!(
                "Unable to format request body: {}",
                &message["无法格式化请求体：".len()..]
            )
        }
        message if message.starts_with("序列化请求失败：") => {
            format!(
                "Unable to serialize request: {}",
                &message["序列化请求失败：".len()..]
            )
        }
        message if message.starts_with("环境“") && message.contains("”已存在。") => {
            let (name, _) = message
                .strip_prefix("环境“")
                .unwrap_or_default()
                .split_once("”已存在。")
                .unwrap_or_default();
            format!("Environment “{name}” already exists.")
        }
        message if message.starts_with("环境“") && message.contains("”：") => {
            let (name, error) = message
                .strip_prefix("环境“")
                .unwrap_or_default()
                .split_once("”：")
                .unwrap_or_default();
            format!("Environment “{name}”: {error}")
        }
        message if message.starts_with("请求数据文件：") => {
            format!("Request data file: {}", &message["请求数据文件：".len()..])
        }
        message if message.starts_with("无法启动文件管理器：") => {
            format!(
                "Unable to start file manager: {}",
                &message["无法启动文件管理器：".len()..]
            )
        }
        message if message.starts_with("“") && message.ends_with("”已经存在。") => {
            let path = message
                .strip_prefix("“")
                .and_then(|message| message.strip_suffix("”已经存在。"))
                .unwrap_or_default();
            format!("“{path}” already exists.")
        }
        message if message.starts_with("通过，实际值：") => {
            format!(
                "Passed; actual value: {}",
                message["通过，实际值：".len()..].replace("（不存在）", "(missing)")
            )
        }
        message if message.starts_with("失败，实际值：") => {
            format!(
                "Failed; actual value: {}",
                message["失败，实际值：".len()..].replace("（不存在）", "(missing)")
            )
        }
        message if message.starts_with("不支持的运算符：") => {
            format!(
                "Unsupported operator: {}",
                &message["不支持的运算符：".len()..]
            )
        }
        message if message.starts_with("请求超时（超过 ") && message.contains(" 毫秒）：") =>
        {
            let (timeout, error) = message
                .strip_prefix("请求超时（超过 ")
                .unwrap_or_default()
                .split_once(" 毫秒）：")
                .unwrap_or_default();
            format!("Request timed out after {timeout} ms: {error}")
        }
        message if message.starts_with("表单字段 ") && message.contains(" 的文件不存在：") =>
        {
            let (name, path) = message
                .strip_prefix("表单字段 ")
                .unwrap_or_default()
                .split_once(" 的文件不存在：")
                .unwrap_or_default();
            format!("File for form field {name} does not exist: {path}")
        }
        message if message.starts_with("目标位置已经存在文件夹“") && message.ends_with("”。") =>
        {
            format!(
                "A folder already exists at the destination: {}",
                &message["目标位置已经存在文件夹“".len()..message.len() - "”。".len()]
            )
        }
        message if message.starts_with("运算符 ") && message.ends_with(" 需要期望值") => {
            let operator = message
                .strip_prefix("运算符 ")
                .and_then(|message| message.strip_suffix(" 需要期望值"))
                .unwrap_or_default();
            format!("Operator {operator} requires an expected value")
        }
        message if message.ends_with(" 或期望值不是数字") => {
            format!(
                "{} or expected value is not a number",
                &message[..message.len() - " 或期望值不是数字".len()]
            )
        }
        message if message.ends_with(" 不存在") => {
            format!(
                "{} does not exist",
                &message[..message.len() - " 不存在".len()]
            )
        }
        message if message.starts_with("不支持的目标：") => {
            format!(
                "Unsupported target: {} (available: res.status, res.responseTime, res.headers.<name>, res.body.<path>)",
                &message["不支持的目标：".len()..]
                    .split("（可用 ")
                    .next()
                    .unwrap_or_default()
            )
        }
        message if message.starts_with("无法解析路径：") => {
            format!(
                "Unable to parse path: {}",
                &message["无法解析路径：".len()..]
            )
        }
        message => english_translation(message).unwrap_or(message).to_owned(),
    }
}

pub(crate) fn api_timeline(language: Language, timeline: String) -> String {
    if language == Language::Chinese {
        return timeline;
    }

    let has_trailing_newline = timeline.ends_with('\n');
    let localized = timeline
        .lines()
        .map(|line| {
            if let Some(status) = line.strip_prefix("< ") {
                format!("< {}", owned_text(language, status.to_owned()))
            } else if let Some(elapsed) = line.strip_prefix("耗时：") {
                format!("Elapsed: {}", elapsed.replace(" 毫秒", " ms"))
            } else if let Some(size) = line.strip_prefix("大小：") {
                format!("Size: {size}")
            } else if let Some(url) = line.strip_prefix("最终地址：") {
                format!("Final URL: {url}")
            } else if let Some(variables) = line.strip_prefix("未解析的变量：") {
                format!("Unresolved variables: {variables}")
            } else {
                line.replace("<二进制>", "<binary>")
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    if has_trailing_newline {
        format!("{localized}\n")
    } else {
        localized
    }
}

fn english_translation(chinese: &str) -> Option<&'static str> {
    Some(match chinese {
        "此电脑" => "This PC",
        "用户文件夹" => "User folder",
        "桌面" => "Desktop",
        "下载" => "Downloads",
        "文档" => "Documents",
        "常用位置" => "Quick access",
        "工作区" => "Workspace",
        "资源管理器" => "File manager",
        "浏览与解压" => "Browse and extract",
        "创建压缩包" => "Create archive",
        "设置" => "Settings",
        "图形参数" => "Graphics",
        "启用 Linux 硬件加速" => "Enable hardware acceleration on Linux",
        "默认使用软件渲染；更改后需重启程序。若开启后窗口空白，请使用 --software-opengl 启动并关闭此选项。" => {
            "Software rendering is the default. Restart to apply changes. If the window is blank after enabling acceleration, start with --software-opengl and disable this option."
        }
        "图形设置已保存，重启程序后生效。" => {
            "Graphics settings saved. Restart the application to apply them."
        }
        "文件" => "File",
        "操作" => "Actions",
        "工具" => "Tools",
        "帮助" => "Help",
        "语言" => "Language",
        "简体中文" => "Simplified Chinese",
        "浏览与解压（原界面）" => "Browse & Extract (classic)",
        "创建压缩包（原界面）" => "Create Archive (classic)",
        "默认应用" => "Default apps",
        "关于 Hx6Zip" => "About Hx6Zip",
        "无法确定当前文件夹" => "Unable to determine current folder",
        "请选择一个普通文件进行分割。" => "Select a regular file to split.",
        "无法确定源文件所在文件夹。" => "Unable to determine the source folder.",
        "请选择分割文件夹和分卷大小。" => {
            "Choose a destination folder and part size."
        }
        "分割文件到" => "Split file to",
        "请先选择要分割的文件。" => "Select a file to split first.",
        "请输入目标文件夹。" => "Enter a destination folder.",
        "请选择分卷大小。" => "Choose a part size.",
        "分卷大小无效。" => "Invalid part size.",
        "正在准备分割…" => "Preparing to split…",
        "正在准备合并…" => "Preparing to merge…",
        "请等待当前任务完成，或先取消任务。" => {
            "Wait for the current task to finish or cancel it first."
        }
        "正在打开压缩包…" => "Opening archive…",
        "正在准备压缩…" => "Preparing to compress…",
        "正在准备逐个压缩…" => "Preparing to create separate archives…",
        "请选择压缩格式和保存位置，密码可留空。" => {
            "Choose an archive format and save location. The password is optional."
        }
        "请选择解压目标文件夹；加密压缩包请先输入密码。" => {
            "Choose an extraction folder. Enter the password first for encrypted archives."
        }
        "无法确定压缩包所在文件夹。" => "Unable to determine the archive folder.",
        "正在准备解压…" => "Preparing to extract…",
        "打开压缩包" => "Open archive",
        "压缩文件" => "Archive files",
        "所有文件（尝试作为压缩包打开）" => "All files (try opening as an archive)",
        "无法打开 Windows 默认应用设置。" => {
            "Unable to open Windows default app settings."
        }
        "请在 Windows 设置中选择 Hx6Zip 作为所需压缩格式的默认应用。" => {
            "In Windows Settings, choose Hx6Zip as the default app for the desired archive formats."
        }
        "已添加" => "Added",
        "添加文件" => "Add files",
        "添加文件夹" => "Add folder",
        "保存压缩包" => "Save archive",
        "保存文件的扩展名必须与选中的格式一致。" => {
            "The file extension must match the selected archive format."
        }
        "选择解压目标文件夹" => "Choose extraction destination",
        "TAR 格式不支持加密，请清除密码后重试。" => {
            "TAR archives do not support encryption. Clear the password and try again."
        }
        "所选格式不支持加密，请清除密码后重试。" => {
            "The selected format does not support encryption. Clear the password and try again."
        }
        "所选格式不支持加密。" => "The selected format does not support encryption.",
        "单文件直接压缩；文件夹或多个文件先打包 TAR。所选格式不支持加密。" => {
            "Single files are compressed directly; folders and multiple files are packed as TAR first. Encryption is not supported."
        }
        "正在打包 TAR" => "Packing TAR",
        "两次输入的密码不一致。" => "The passwords do not match.",
        "请先选择压缩包的保存位置。" => "Choose where to save the archive first.",
        "请先添加需要压缩的文件或文件夹。" => {
            "Add files or folders to compress first."
        }
        "请先选择压缩包。" => "Select an archive first.",
        "请选择解压目标文件夹。" => "Choose an extraction destination.",
        "请先打开一个压缩包。" => "Open an archive first.",
        "请先勾选要解压的文件或文件夹。" => {
            "Select files or folders to extract first."
        }
        "压缩包已创建，但无法重新打开" => "Archive created, but unable to reopen it",
        "请等待当前任务完成后再更改设置。" => {
            "Wait for the current task to finish before changing settings."
        }
        "已取消解压；未写入目标文件。" => {
            "Extraction cancelled; no files were written to the destination."
        }
        "拖放已结束；文件由 Windows 复制到目标文件夹，压缩包未改变。" => {
            "Drag operation finished. Windows copied the files to the destination folder; the archive was not changed."
        }
        "拖放已取消，压缩包未改变。" => {
            "Drag operation cancelled; the archive was not changed."
        }
        "已打开临时副本；外部编辑不会自动写回压缩包。" => {
            "Opened a temporary copy. External edits are not written back to the archive."
        }
        "修改已取消；原压缩包保持不变。" => {
            "Update cancelled; the original archive is unchanged."
        }
        "压缩已取消；未生成压缩包，临时文件已清理。" => {
            "Compression cancelled; no archive was created and temporary files were cleaned up."
        }
        "拖放已取消，压缩包未改变；目标位置可能保留部分文件。" => {
            "Drag operation cancelled; the archive is unchanged, but some files may remain at the destination."
        }
        "解压已取消；当前压缩包的输出已回滚，原有文件已保留。" => {
            "Extraction cancelled. Output from this archive was rolled back and existing files were preserved."
        }
        "解压已取消（高速模式）；已解压的文件会保留，结果可能不完整。" => {
            "Extraction cancelled (Fast mode). Already extracted files remain, so the result may be incomplete."
        }
        "任务已取消；已完成的文件会保留。" => {
            "Task cancelled; completed files remain."
        }
        "忽略项与可继续处理的错误已记录在 Ignored_Items.mmzip。" => {
            "Skipped items and recoverable errors were recorded in Ignored_Items.mmzip."
        }
        "正在提取拖放文件…" => "Extracting files for drag operation…",
        "压缩包已创建，包含 {} 个条目。加密文件解压时请在下方输入密码。" => {
            "Archive created with {} entries. Enter the password below to extract encrypted files."
        }
        "压缩包已打开，包含 {} 个条目。" => "Archive opened with {} entries.",
        "正在取消，请稍候…" => "Cancelling, please wait…",
        "已请求暂停；当前数据块处理完后暂停。" => {
            "Pause requested; the operation will pause after the current data block."
        }
        "正在继续…" => "Resuming…",
        "已切换为" => "Switched to",
        "压缩源文件忽略选项已保存，此后的压缩任务将应用这些设置。" => {
            "Source exclusion settings saved. Future compression tasks will use them."
        }
        "打开" => "Open",
        "打开文件夹" => "Open folder",
        "打开文件夹…" => "Open folder…",
        "打开压缩包…" => "Open archive…",
        "选择…" => "Choose…",
        "选择文件后右键操作" => "Select files and right-click for actions",
        "浏览" => "Browse",
        "前往" => "Go",
        "刷新" => "Refresh",
        "添加" => "Add",
        "添加文件…" => "Add files…",
        "删除" => "Delete",
        "取消" => "Cancel",
        "关闭" => "Close",
        "后台" => "Background",
        "打开主窗口" => "Open main window",
        "继续" => "Resume",
        "暂停" => "Pause",
        "取消任务" => "Cancel task",
        "开始分割" => "Split",
        "分割文件" => "Split file",
        "分卷大小 MB" => "Part size (MB)",
        "1 MB = 1024² 字节；生成 文件名.001、.002…，不压缩、不覆盖已有文件。" => {
            "1 MB = 1024² bytes. Creates filename.001, .002… without compression or overwriting existing files."
        }
        "尚未选择位置" => "No location selected",
        "尚未选择压缩包" => "No archive selected",
        "压缩包" => "Archive",
        "添加到压缩文件" => "Add to archive",
        "解压到" => "Extract to",
        "压缩格式" => "Archive format",
        "7z高压缩" => "7z High Compression",
        "保存位置" => "Save location",
        "目标文件夹" => "Destination folder",
        "密码" => "Password",
        "确认密码" => "Confirm password",
        "密码留空为不加密；ZIP 的文件名仍可见。" => {
            "Leave the password empty for no encryption. ZIP file names remain visible."
        }
        "遇到同名文件时会询问是否全部替换。" => {
            "You will be asked whether to replace files with the same names."
        }
        "开始压缩" => "Compress",
        "开始解压" => "Extract",
        "尚未打开压缩包" => "No archive opened",
        "支持拖入文件，或使用右侧按钮选择" => {
            "Drop an archive here or use the button on the right"
        }
        "打开压缩包后，文件列表会显示在这里" => {
            "Open an archive to see its contents here"
        }
        "没有匹配的文件" => "No matching files",
        "文件夹" => "Folder",
        "清空" => "Clear",
        "类型" => "Type",
        "大小" => "Size",
        "名称" => "Name",
        "压缩后" => "Compressed",
        "修改时间" => "Modified",
        "选择位置" => "Choose location",
        "尚未选择保存位置" => "No save location selected",
        "解压至" => "Extract to",
        "保存至" => "Save to",
        "安全模式" => "Safe mode",
        "高速模式（默认）" => "Fast mode (default)",
        "使用中" => "Active",
        "使用此模式" => "Use this mode",
        "完整性模式" => "Integrity mode",
        "压缩时忽略内容" => "Exclude items when compressing",
        "两种模式的区别" => "Mode comparison",
        "打开设置：安全模式 / 高速模式" => "Open settings: Safe mode / Fast mode",
        "浅色" => "Light",
        "深色" => "Dark",
        "设置默认打开方式" => "Set default apps",
        "解压全部" => "Extract all",
        "解压选中" => "Extract selected",
        "使用密码重新打开" => "Reopen with password",
        "智能文件夹" => "Smart folder",
        "完成后打开" => "Open when finished",
        "全选" => "Select all",
        "全选结果" => "Select all results",
        "清除选择" => "Clear selection",
        "解压所选到…" => "Extract selected to…",
        "文件列表" => "File list",
        "创建 ZIP" => "Create ZIP",
        "创建 7z" => "Create 7z",
        "添加到压缩文件…" => "Add to archive…",
        "解压到当前文件夹" => "Extract here",
        "解压到压缩文件名文件夹" => "Extract to folder named after archive",
        "解压到…" => "Extract to…",
        "压缩每个到单独的压缩包中" => "Compress each item to a separate archive",
        "合并文件" => "Merge files",
        "API 测试工具" => "API tester",
        "正在打开 API 测试工具。" => "Opening API tester.",
        "在 Windows 资源管理器中打开" => "Open in File Explorer",
        "本地磁盘" => "Local drive",
        "输入文件夹路径" => "Enter folder path",
        "搜索当前文件夹" => "Search this folder",
        "用密码重新打开" => "Reopen with password",
        "此格式只读 · 可浏览和拖出解压" => {
            "Read-only format · browse and drag files out to extract"
        }
        "包内拖出解压 · 拖入添加 · Delete 删除" => {
            "Drag files out to extract · drop files in to add · Delete to remove"
        }
        "此文件夹为空，或没有匹配的项目。" => {
            "This folder is empty or no items match."
        }
        "选择" => "Select",
        "后退" => "Back",
        "前进" => "Forward",
        "上一级" => "Up",
        "分割" => "Split",
        "合并" => "Merge",
        "操作窗口" => "operation window",
        "解压所选" => "Extract selected",
        "每个源文件或文件夹所在目录" => "the directory containing each source item",
        "保存至：每个源文件或文件夹所在目录" => {
            "Save to the directory containing each source item"
        }
        "无法确定保存位置" => "Unable to determine save location",
        "Hx6Zip · 分割文件" => "Hx6Zip · Split file",
        "Hx6Zip · 合并文件" => "Hx6Zip · Merge files",
        "Hx6Zip · 逐个压缩为 ZIP" => "Hx6Zip · Create separate ZIP archives",
        "Hx6Zip · 解压" => "Hx6Zip · Extract",
        "自动开始 · 同名文件先确认 · 加密包请在主窗口输入密码" => {
            "Starts automatically · Confirms file conflicts · Enter encrypted archive passwords in the main window"
        }
        "不覆盖已有文件" => "Does not overwrite existing files",
        "自动开始 · 重名加序号 · 不覆盖已有文件" => {
            "Starts automatically · Adds a number to duplicate names · Does not overwrite existing files"
        }
        "秒后自动关闭" => "seconds until close",
        "操作完成倒计时" => "Completion countdown",
        "设置右键操作窗口完成后自动关闭的等待时间（秒）；最小值为 0，0 表示操作完成后立即关闭。" => {
            "Set how many seconds the operation window waits before closing. The minimum is 0; 0 closes it immediately when the operation completes."
        }
        "秒" => "seconds",
        "请输入不小于 0 的整数秒数。" => {
            "Enter a whole number of seconds greater than or equal to 0."
        }
        "操作完成倒计时设置已保存。" => "Completion countdown setting saved.",
        "倒计时设置过大，无法启动自动关闭。" => {
            "The countdown is too large to start automatic closing."
        }
        "轻松管理压缩文件" => "Manage archives with ease",
        "简单 · 安全 · 原生" => "Simple · Safe · Native",
        "支持 ZIP、7z、RAR、CAB 和 TAR 等" => "Supports ZIP, 7z, RAR, CAB, TAR, and more",
        "浏览文件，右键执行压缩和解压" => {
            "Browse files and use the context menu to archive or extract"
        }
        "查看归档内容，安全提取所需文件" => {
            "Browse archive contents and safely extract selected files"
        }
        "将文件和文件夹整理为压缩包" => "Package files and folders into an archive",
        "选择压缩和解压的完整性模式" => {
            "Choose integrity settings for compression and extraction"
        }
        "条目" => "entries",
        "打开一个压缩包后，文件列表会显示在这里" => {
            "Open an archive to see its contents here"
        }
        "TAR 格式不支持加密。" => "TAR archives do not support encryption.",
        "保存到" => "Save to",
        "加密密码" => "Encryption password",
        "允许覆盖已有压缩包" => "Allow overwriting existing archives",
        "添加文件或文件夹，也可以直接拖到窗口中。" => {
            "Add files or folders, or drag them into this window."
        }
        "选择文件" => "Select files",
        "设置压缩包" => "Configure archive",
        "该设置对此后的所有压缩和解压任务生效，包括资源管理器右键菜单发起的任务。" => {
            "This setting applies to all future compression and extraction tasks, including tasks started from the File Explorer context menu."
        }
        "拖到外部程序时，目标由接收程序写入，失败或取消不能保证回滚；重要文件请使用“解压所选到”。" => {
            "When dragging files to another application, that application writes the destination. Rollback cannot be guaranteed if it fails or is cancelled; use “Extract selected to” for important files."
        }
        "适合重要备份：允许失败，但不会留下不完整的结果。" => {
            "For important backups: failures are allowed, but incomplete results are not left behind."
        }
        "压缩完成后完整回读压缩包，并与源文件逐字节比较；全部一致才生成压缩包。" => {
            "After compression, the archive is fully read back and compared byte-for-byte with the source files. The archive is finalized only if everything matches."
        }
        "压缩期间源文件被修改、增加或删除时，放弃本次压缩。" => {
            "Aborts compression if source files are modified, added, or deleted during the operation."
        }
        "解压先写入临时文件夹，全部校验通过后再提交到目标位置。" => {
            "Extracts to a temporary folder first and moves the files to the destination only after all checks pass."
        }
        "任一文件失败或取消时，回滚当前压缩包的全部输出，并恢复被覆盖的原文件。" => {
            "If any file fails or the operation is cancelled, rolls back all output from the archive and restores overwritten files."
        }
        "与 7-Zip 等常见压缩软件的行为一致，速度更快。" => {
            "Behaves like common archive tools such as 7-Zip, with faster performance."
        }
        "压缩完成后不回读、不与源文件比较；失败时仍不会留下半成品压缩包。" => {
            "Does not read the archive back or compare it with source files after compression. Failed operations still do not leave partial archives."
        }
        "解压直接写入目标文件夹，仍会校验格式自带的 CRC 等校验值。" => {
            "Extracts directly to the destination folder and still checks format-provided CRC values."
        }
        "中途失败或取消时，已解压的文件会保留，结果可能不完整。" => {
            "Files already extracted remain if the operation fails or is cancelled; the result may be incomplete."
        }
        "适合日常临时使用；如需确认，可在完成后手动测试或比较。" => {
            "For everyday use. Run a manual test or comparison afterward if you need additional verification."
        }
        "这些选项只影响此后的压缩任务，不会删除或修改源文件。" => {
            "These options apply only to future compression tasks. Source files are not deleted or changed."
        }
        "忽略常见缓存目录" => "Skip common cache directories",
        "跳过包含 CACHEDIR.TAG 标记文件的目录及其内容。" => {
            "Skip directories containing a CACHEDIR.TAG marker and their contents."
        }
        "忽略前端依赖目录" => "Skip frontend dependency directories",
        "跳过名为 node_modules 的目录及其内容。" => {
            "Skip directories named node_modules and their contents."
        }
        "忽略版本控制目录" => "Skip version-control directories",
        "仅跳过名为 .git 或 .svn 的目录及其内容，不忽略 .gitignore 等文件。" => {
            "Skip directories named .git or .svn and their contents, but not files such as .gitignore."
        }
        "忽略被占用的文件" => "Skip files in use",
        "跳过因 Windows 文件共享冲突而无法读取的文件，例如运行中的数据库文件。" => {
            "Skip files that cannot be read due to Windows file-sharing conflicts, such as an active database file."
        }
        "项目" => "Item",
        "压缩后回读压缩包" => "Read archive back after compression",
        "自动，全部解码" => "Yes, fully decode",
        "不进行" => "No",
        "与源文件逐字节比较" => "Compare byte-for-byte with source",
        "进行" => "Yes",
        "压缩期间源文件变化" => "Source files change during compression",
        "检测到则不生成压缩包" => "Do not create the archive",
        "无法发现" => "Not detected",
        "解压中途失败或取消" => "Extraction fails or is cancelled",
        "整个压缩包回滚，恢复被覆盖的文件" => {
            "Roll back the archive and restore overwritten files"
        }
        "已解压的文件保留" => "Keep files already extracted",
        "被覆盖的同名文件" => "Overwritten files",
        "提交成功前保留备份，失败时恢复" => {
            "Keep backups until commit; restore on failure"
        }
        "直接替换" => "Replace directly",
        "速度" => "Speed",
        "较慢（压缩约多一遍读取和解码）" => {
            "Slower (approximately one extra read and decode)"
        }
        "较快" => "Faster",
        "两种模式都无法防止断电、系统崩溃或强制结束进程造成的问题；重要数据请保留多份备份。" => {
            "Neither mode protects against power loss, system crashes, or forced termination. Keep multiple copies of important data."
        }
        "平均速度" => "Average speed",
        "已用时间" => "Elapsed",
        "预计剩余" => "Remaining",
        "压缩前" => "Original",
        "压缩后（当前）" => "Compressed (current)",
        "压缩率" => "Compression ratio",
        "压缩率（约）" => "Compression ratio (approx.)",
        "已读入" => "Read",
        "解压进度" => "Extraction progress",
        "分割进度" => "Split progress",
        "合并进度" => "Merge progress",
        "更新进度" => "Update progress",
        "压缩进度" => "Compression progress",
        "解压完成" => "Extraction complete",
        "分割完成" => "Split complete",
        "合并完成" => "Merge complete",
        "压缩完成" => "Compression complete",
        "数据已读入，正在完成压缩" => "Data read; finalizing archive",
        "已通过格式自带的 CRC 等校验（高速模式，不做额外校验）" => {
            "Format-provided checks such as CRC passed (fast mode; no additional verification)"
        }
        "高速模式：解压时同步校验格式自带的 CRC 等校验值" => {
            "Fast mode: checks format-provided values such as CRC during extraction"
        }
        "高速模式：压缩后不回读校验，可在设置中切换为安全模式" => {
            "Fast mode: does not read the archive back after compression. Switch to Safe mode in Settings for additional checks."
        }
        "校验通过，解压结果已提交" => "Verification passed; extracted files committed",
        "校验通过：压缩包与源文件逐字节一致" => {
            "Verification passed: archive matches source files byte-for-byte"
        }
        "校验通过" => "Verification passed",
        "解压时同步校验 CRC，完成后校验全部解压结果" => {
            "Checks CRC during extraction, then verifies all extracted files"
        }
        "等待压缩完成后回读压缩包并与源文件比较" => {
            "Waiting to read the archive back and compare it with source files"
        }
        "校验未完成" => "Verification incomplete",
        "校验进度" => "Verification progress",
        "所有文件" => "All files",
        "搜索压缩包中的文件" => "Search archive contents",
        "压缩包密码（如需要）" => "Archive password (if required)",
        "留空则不加密" => "Leave blank for no encryption",
        "再次输入密码" => "Re-enter password",
        "输入分割目标文件夹" => "Enter split destination folder",
        "双击浏览文件，右键选择压缩或解压操作。" => {
            "Double-click to browse files; right-click to archive or extract."
        }
        "界面语言已切换，并已保存。" => "Interface language changed and saved.",
        "语言偏好已保存。" => "Language preference saved.",
        "请输入压缩包密码" => "Enter archive password",
        "输入压缩包密码" => "Enter archive password",
        "确定" => "OK",
        "密码不正确，请重新输入。若密码确认无误，压缩包可能已损坏。" => {
            "The password is incorrect. If it is correct, the archive may be damaged."
        }
        "此压缩包已加密，请输入密码后继续。" => {
            "This archive is encrypted. Enter its password to continue."
        }
        "无法显示同名文件确认对话框" => "Unable to display the file conflict dialog",
        "全部替换" => "Replace all",
        "全部替换同名文件？" => "Replace files with the same name?",
        "解压" => "Extract",
        "源文件" => "Source",
        "正在" => "In progress",
        "正在处理，请稍候…" => "Processing, please wait…",
        "暂无" => "None",
        "接口地址" => "Request URL",
        "请求" => "Request",
        "发送" => "Send",
        "发送中…" => "Sending…",
        "搜索请求…" => "Search requests…",
        "请输入接口地址，例如：https://example.com/api" => {
            "Enter a URL, e.g. https://example.com/api"
        }
        "每行一个参数，格式：名称=值\n例如：\npage=1\nkeyword=示例" => {
            "One parameter per line, in name=value format. Example:\npage=1\nkeyword=example"
        }
        "请求头格式：名称: 值\n例如：Content-Type: application/json\nAuthorization: Bearer 令牌" => {
            "Headers, one per line, in name: value format. Example:\nContent-Type: application/json\nAuthorization: Bearer token"
        }
        "{\n  \"名称\": \"示例\"\n}" => "{\n  \"name\": \"example\"\n}",
        "令牌，例如：{{token}}" => "Token, e.g. {{token}}",
        "用户名" => "Username",
        "键名，例如：X-API-Key" => "Key name, e.g. X-API-Key",
        "键值" => "Key value",
        "每行一条断言，格式：目标 运算符 期望值\n例如：\nres.status eq 200\nres.body.data.id exists\nres.responseTime lt 1000" => {
            "One assertion per line, in target operator expected-value format. Example:\nres.status eq 200\nres.body.data.id exists\nres.responseTime lt 1000"
        }
        "每行一个变量，格式：名称=值\n例如：\nbaseUrl=https://api.example.com\ntoken=abc123" => {
            "One variable per line, in name=value format. Example:\nbaseUrl=https://api.example.com\ntoken=abc123"
        }
        "发送请求后，响应内容会显示在这里。" => {
            "The response will appear here after you send a request."
        }
        "API 测试工具已打开，请从任务栏切换到已有窗口。" => {
            "The API tester is already open. Switch to the existing window from the taskbar."
        }
        "Hx6Zip - API 测试工具" => "Hx6Zip - API Tester",
        "未保存请求" => "Unsaved request",
        "本地加载失败" => "Local data could not be loaded",
        "无法确定应用数据目录。" => "Unable to determine the application data folder.",
        "无法确定旧版 API 工具的数据目录。" => {
            "Unable to determine the legacy API data folder."
        }
        "文件夹名称不能为空，不能为“.”或“..”，也不能包含路径分隔符。" => {
            "Folder names cannot be empty, '.' or '..', or contain path separators."
        }
        "目标文件夹不存在。" => "The destination folder does not exist.",
        "源文件夹不存在。" => "The source folder does not exist.",
        "不能将文件夹移动到自身或它的子文件夹中。" => {
            "A folder cannot be moved into itself or one of its subfolders."
        }
        "请求不存在。" => "Request not found.",
        "排序目标请求不存在。" => "The request to move does not exist.",
        "排序目标不在目标文件夹中。" => {
            "The request to move is not in the destination folder."
        }
        "排序目标文件夹不存在或不在目标层级。" => {
            "The destination folder does not exist or is not at the correct level."
        }
        "待删除文件夹不存在，不能删除根目录。" => {
            "The folder to delete no longer exists, or it is the root folder."
        }
        "请求失败" => "Request failed",
        "成功" => "OK",
        "已创建" => "Created",
        "已接受" => "Accepted",
        "无内容" => "No Content",
        "永久重定向" => "Permanent Redirect",
        "临时重定向" => "Temporary Redirect",
        "未修改" => "Not Modified",
        "请求错误" => "Bad Request",
        "未授权" => "Unauthorized",
        "禁止访问" => "Forbidden",
        "未找到" => "Not Found",
        "方法不允许" => "Method Not Allowed",
        "请求超时" => "Request Timeout",
        "冲突" => "Conflict",
        "不支持的媒体类型" => "Unsupported Media Type",
        "无法处理" => "Unprocessable Content",
        "请求过于频繁" => "Too Many Requests",
        "服务器内部错误" => "Internal Server Error",
        "尚未实现" => "Not Implemented",
        "网关错误" => "Bad Gateway",
        "服务不可用" => "Service Unavailable",
        "网关超时" => "Gateway Timeout",
        "未知状态" => "Unknown status",
        "正在发送请求…" => "Sending request…",
        "环境名称不能为空。" => "Environment name cannot be empty.",
        "请求已取消，结果将被忽略。" => {
            "Request cancelled; its result will be ignored."
        }
        "JSON 无效" => "Invalid JSON",
        "名称无效" => "Invalid name",
        "名称重复" => "Duplicate name",
        "环境变量错误" => "Environment variable error",
        "环境保存失败" => "Failed to save environment",
        "本地保存失败" => "Failed to save locally",
        "已取消" => "Cancelled",
        "请求不存在" => "Request not found",
        "未命名请求" => "Untitled request",
        "名称不能为空" => "Name cannot be empty",
        "请输入请求名称后再保存。" => "Enter a request name before saving.",
        "已删除" => "Deleted",
        "最后一个请求已删除，已创建新的空白请求。" => {
            "The last request was deleted. A new blank request was created."
        }
        "已复制" => "Copied",
        "请求定义已复制到剪贴板。" => "Request definition copied to clipboard.",
        "复制失败" => "Copy failed",
        "已生成代码" => "Code generated",
        "cURL 代码已复制到剪贴板。" => "cURL command copied to clipboard.",
        "生成失败" => "Generation failed",
        "请求信息" => "Request information",
        "（未设置）" => "(not set)",
        "无法打开目录" => "Unable to open folder",
        "请求数据目录不可用。" => "Request data folder is unavailable.",
        "已打开目录" => "Folder opened",
        "打开目录失败" => "Failed to open folder",
        "文件夹名称" => "Folder name",
        "文件夹名称无效" => "Invalid folder name",
        "文件夹已存在" => "Folder already exists",
        "新建请求" => "New request",
        "新建子文件夹" => "New subfolder",
        "移动到根目录" => "Move to root",
        "删除文件夹" => "Delete folder",
        "复制" => "Copy",
        "重命名失败" => "Rename failed",
        "文件夹不存在" => "Folder not found",
        "所选文件夹不存在，请重新选择。" => {
            "The selected folder no longer exists. Select another folder."
        }
        "无法移动" => "Unable to move",
        "删除失败" => "Delete failed",
        "保存" => "Save",
        "确认删除此请求？" => "Delete this request?",
        "移动到文件夹" => "Move to folder",
        "根目录" => "Root",
        "克隆" => "Clone",
        "副本 - " => "Copy - ",
        "复制请求内容" => "Copy request definition",
        "重命名" => "Rename",
        "生成 cURL 代码" => "Generate cURL command",
        "创建请求示例" => "Create example request",
        "示例 - " => "Example - ",
        "在文件资源管理器中显示" => "Show in File Explorer",
        "信息" => "Info",
        "重命名文件夹" => "Rename folder",
        "新建文件夹" => "New folder",
        "文件夹 {}" => "Folder {}",
        "没有匹配的请求" => "No matching requests",
        "拖到此处移至根目录" => "Drop here to move to the root folder",
        "在请求的“断言”页添加断言（例如 res.status eq 200），发送后在此查看结果。" => {
            "Add assertions on the request's Assertions tab (e.g. res.status eq 200) to see results here after sending."
        }
        "通过" => "Passed",
        "失败" => "Failed",
        "断言" => "Assertions",
        "响应头" => "Response headers",
        "响应体" => "Response body",
        "时间线" => "Timeline",
        "格式化" => "Format",
        "此请求不发送请求体。" => "This request does not send a body.",
        "每行一个字段：名称=值；上传文件写成 名称=@文件路径；以 # 或 // 开头的行会被忽略。" => {
            "One field per line in name=value format. Upload files as name=@file-path. Lines starting with # or // are ignored."
        }
        "每行一个字段：名称=值；以 # 或 // 开头的行会被忽略。" => {
            "One field per line in name=value format. Lines starting with # or // are ignored."
        }
        "此请求不使用认证。" => "This request does not use authentication.",
        "令牌" => "Token",
        "身份验证" => "Authentication",
        "环境" => "Environment",
        "无环境" => "No environment",
        "当前未选择环境。新建或选择一个环境后即可编辑变量。" => {
            "No environment selected. Create or select one to edit its variables."
        }
        "每行一个请求头：名称: 值；以 # 或 // 开头的行不会发送。" => {
            "One header per line in name: value format. Lines starting with # or // are not sent."
        }
        "超时时间（毫秒）" => "Timeout (ms)",
        "确认删除" => "Confirm delete",
        "请先保存当前请求，再创建示例。" => {
            "Save the current request before creating an example."
        }
        "已创建示例请求。" => "Example request created.",
        "断言结果" => "Assertion results",
        "缺少运算符，格式：目标 运算符 期望值" => {
            "Missing operator. Format: target operator expected-value"
        }
        "路径中存在空字段名" => "Path contains an empty field name",
        "路径中缺少 ]" => "Missing ] in path",
        "数组下标必须是非负整数" => "Array index must be a non-negative integer",
        "将自动添加请求头 Authorization: Bearer <令牌>。" => {
            "Adds the Authorization: Bearer <token> header automatically."
        }
        "键名" => "Key name",
        "添加到" => "Add to",
        "认证字段支持 {{变量}}。若请求头中已手动设置 Authorization，则以请求头为准。" => {
            "Authentication fields support {{variables}}. A manually set Authorization header takes precedence."
        }
        "填 0 表示不限制超时。" => "Set to 0 for no timeout.",
        "自动跟随重定向" => "Follow redirects automatically",
        "验证 SSL/TLS 证书" => "Verify SSL/TLS certificates",
        "新建环境" => "New environment",
        "管理环境" => "Manage environments",
        "确认删除环境“{}”？" => "Delete environment “{}”?",
        "在地址、参数、请求头、请求体、认证、断言中用 {{变量名}} 引用变量。内置变量：{{$timestamp}}、{{$isoTimestamp}}、{{$randomInt}}、{{$guid}}。" => {
            "Use {{variable}} in URLs, parameters, headers, body, authentication, and assertions. Built-ins: {{$timestamp}}, {{$isoTimestamp}}, {{$randomInt}}, {{$guid}}."
        }
        "每行一个变量：名称=值；以 # 或 // 开头的行会被忽略。修改后自动保存。" => {
            "One variable per line in name=value format. Lines starting with # or // are ignored. Changes are saved automatically."
        }
        "格式：目标 运算符 期望值。目标：res.status、res.responseTime、res.headers.名称、res.body、res.body.路径（如 res.body.data[0].id）。运算符：eq neq gt gte lt lte contains notContains startsWith endsWith exists notExists isEmpty isNotEmpty。" => {
            "Format: target operator expected-value. Targets: res.status, res.responseTime, res.headers.name, res.body, res.body.path (e.g. res.body.data[0].id). Operators: eq neq gt gte lt lte contains notContains startsWith endsWith exists notExists isEmpty isNotEmpty."
        }
        "每行一个参数：名称=值，会自动编码并追加到地址；以 # 或 // 开头的行不会发送。" => {
            "One parameter per line in name=value format. Values are encoded and appended to the URL. Lines starting with # or // are not sent."
        }
        "大明哥专用版本 😊" => "Personal edition 😊",
        "本地请求" => "Local requests",
        "文件夹+" => "Folder +",
        "请求+" => "Request +",
        "当前位置：{}" => "Location: {}",
        "请求体" => "Request body",
        "请求头" => "Request headers",
        "认证" => "Authentication",
        "参数" => "Parameters",
        "响应" => "Response",
        "无请求体" => "No body",
        "纯文本" => "Text",
        "表单 URL 编码" => "URL-encoded form",
        "多部分表单" => "Multipart form",
        "无认证" => "No authentication",
        "Bearer 令牌" => "Bearer token",
        "Basic 认证" => "Basic authentication",
        "查询参数" => "Query parameters",
        "请求数据文件：" => "Request data file:",
        "无法启动文件管理器：" => "Unable to start file manager:",
        "名称：" => "Name:",
        "方法：" => "Method:",
        "地址：" => "URL:",
        "创建时间：" => "Created:",
        "更新时间：" => "Updated:",
        "请求 ID：" => "Request ID:",
        "Unix 毫秒" => "Unix milliseconds",
        "格式：目标 运算符 期望值" => "Format: target operator expected-value",
        "环境名称，例如：开发" => "Environment name, e.g. Development",
        "Hx6Zip 错误" => "Hx6Zip Error",
        "添加到压缩包" => "Add to archive",
        "添加到当前压缩包目录" => "Add to current archive folder",
        "替换压缩包中的同名项目" => "Replace items with the same names in the archive",
        "删除压缩包中的项目" => "Delete items from the archive",
        "解压所选项目到" => "Extract selected items to",
        "正在检查待添加项目…" => "Checking items to add…",
        "压缩包目录已更新。拖入添加，拖出解压；Delete 删除所选项目。" => {
            "Archive folder updated. Drop files in to add, drag them out to extract, or press Delete to remove selected items."
        }
        "请等待当前目录加载完成。" => "Wait for the current folder to finish loading.",
        "请先打开压缩包。" => "Open an archive first.",
        "正在删除压缩包中的项目…" => "Deleting items from archive…",
        "请选择要删除的项目。" => "Select items to delete.",
        "正在解压所选项目…" => "Extracting selected items…",
        "正在提取文件的临时副本…" => "Extracting a temporary copy…",
        "拖到 Windows 文件夹后松开鼠标即可解压；Esc 取消。" => {
            "Drag to a Windows folder and release to extract; press Esc to cancel."
        }
        "拖到 Finder 文件夹后松开鼠标即可解压；Esc 取消。" => {
            "Drag to a Finder folder and release to extract; press Esc to cancel."
        }
        "拖到文件夹后松开鼠标即可解压；Esc 取消。" => {
            "Drag to a folder and release to extract; press Esc to cancel."
        }
        "无法获取 macOS 拖放事件，请重试。" => "Unable to start the macOS drag; try again.",
        "拖放解压已完成，压缩包未改变。" => {
            "Drag-out extraction completed; the archive was not changed."
        }
        "拖出已完成；目标文件管理器已接收所选文件。" => {
            "The selected files were handed off to the file manager."
        }
        "当前平台暂不支持向外部文件夹拖放，请使用解压所选。" => {
            "Dragging to external folders is not supported on this platform. Use Extract selected instead."
        }
        "请等待当前任务完成。" => "Wait for the current task to finish.",
        "请先等待当前任务完成。" => "Wait for the current task to finish first.",
        "请输入文件夹路径。" => "Enter a folder path.",
        "请在此电脑中输入完整文件夹路径。" => {
            "Enter a full folder path from This PC."
        }
        "该文件已不在列表中，请刷新后重试。" => {
            "This file is no longer listed. Refresh and try again."
        }
        "请先选择文件或文件夹。" => "Select files or folders first.",
        "请先进入一个磁盘或文件夹。" => "Open a drive or folder first.",
        "请选择一个文件进行分割。" => "Select a file to split.",
        "请选择同名且从 .001 开始的连续分片。" => {
            "Select sequential parts with the same name, starting at .001."
        }
        "请选择一个可尝试解压的文件。" => "Select a file that can be extracted.",
        "已打开操作窗口；完成后可刷新文件列表。" => {
            "Operation window opened. Refresh the file list when it finishes."
        }
        "个项目 · 右键执行压缩或解压操作" => {
            "items · right-click to archive or extract"
        }
        "正在压缩" => "Compressing",
        "正在解压" => "Extracting",
        "正在校验压缩包" => "Verifying archive",
        "正在校验解压结果" => "Verifying extracted files",
        "正在提交解压结果" => "Committing extracted files",
        "启用语言切换后，界面会立即更新。" => {
            "The interface updates immediately when you switch languages."
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_static_and_dynamic_api_messages() {
        assert_eq!(Language::from_code("en"), Language::English);
        assert_eq!(Language::from_code("unknown"), Language::system_default());
        assert_eq!(text(Language::English, "发送"), "Send");
        assert_eq!(
            owned_text(Language::English, "通过，实际值：200".into()),
            "Passed; actual value: 200"
        );
        assert_eq!(
            owned_text(Language::English, "res.status 不存在".into()),
            "res.status does not exist"
        );
    }

    #[test]
    fn detects_simplified_chinese_locales_only() {
        for locale in ["zh_CN.UTF-8", "zh-SG", "zh-Hans-CN", "zh"] {
            assert_eq!(Language::from_locale(locale), Language::Chinese, "{locale}");
        }
        for locale in ["zh_TW", "zh-Hant-HK", "en_US.UTF-8", "fr_FR"] {
            assert_eq!(Language::from_locale(locale), Language::English, "{locale}");
        }
    }

    #[test]
    fn translates_api_status_and_timeline_labels() {
        assert_eq!(
            owned_text(Language::English, "201 已创建".into()),
            "201 Created"
        );
        assert_eq!(
            api_timeline(
                Language::English,
                "< GET https://example.com\n< 201 已创建\n\n耗时：12 毫秒\n大小：1 KB\n最终地址：https://example.com\n"
                    .into()
            ),
            "< GET https://example.com\n< 201 Created\n\nElapsed: 12 ms\nSize: 1 KB\nFinal URL: https://example.com\n"
        );
    }
}
