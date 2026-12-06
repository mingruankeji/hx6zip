# Hx6Zip

**中文** | [English](#english)

Hx6Zip 是一款面向开发者的 Windows 桌面压缩软件。核心压缩与解压逻辑使用 Rust 实现，界面基于 GPUI Kit；无需安装 7-Zip，也不依赖 7-Zip 动态库或外部 `7z.exe`。

Hx6Zip 为代码仓库和项目目录提供快速归档方式：可排除缓存、前端依赖、版本控制目录及占用中的文件；从压缩包拖出文件时，优先直接解压到目标位置，减少临时文件和重复复制。性能取决于压缩格式、文件特征和硬件，不同场景的表现会有差异。

<a id="demos"></a>
## 实际操作演示

以下为实际操作录屏的约 15 倍速演示，不代表实际处理耗时。实际性能会受设备、文件特征和设置影响。

These are approximately 15x-accelerated screen recordings, not real-time performance claims. Actual results vary with hardware, data, and settings.

**从压缩包拖出文件 / Drag files out of an archive**

从原始文件共 30.6 GB 的压缩包中拖出 23.6 GB，耗时 1 分 13 秒。Hx6Zip 在此演示中直接写入目标位置，无需经临时目录中转。

Drag 23.6 GB from an archive containing 30.6 GB of original files in 1 minute 13 seconds. In this demo, Hx6Zip writes directly to the destination without staging files in a temporary directory.

<p align="center"><img src="assets/demo/archive-drag-out.gif" width="720" alt="将压缩包中的文件拖到目标文件夹 / Drag files from an archive into a target folder"></p>

## 下载

从 [GitHub Releases](https://github.com/mingruankeji/hx6zip/releases) 下载：

- [Windows x64 安装版（MSI）](https://github.com/mingruankeji/hx6zip/releases/download/v0.1.2/Hx6Zip-Setup-0.1.2-x64.msi)
- [Windows x64 便携版（ZIP）](https://github.com/mingruankeji/hx6zip/releases/download/v0.1.2/Hx6Zip-Portable-0.1.2-x64.zip)

安装版可集成资源管理器右键菜单。当前安装包使用开发证书，Windows 可能提示“未知发布者”或请求管理员权限以信任证书；请仅安装你信任的软件。便携版不注册系统菜单。

## 主要功能

- **Rust 驱动，轻量独立**：桌面界面使用 GPUI Kit；支持多种常见归档格式，不需要系统安装 7-Zip 或调用其动态库。
- **为开发工作流优化**：创建归档时可按需排除常见缓存目录、`node_modules`、`.git` / `.svn` 版本控制目录，以及因文件共享冲突而无法读取的文件，避免无关文件拖慢项目打包。
- **快速拖出压缩包**：将选中的文件或文件夹拖到资源管理器，优先由 Hx6Zip 直接解压到目标位置，避免先完整解压到临时目录再复制；固实压缩格式和特殊目标可能需要更多处理。
- **链接不再悄悄丢失**：扫描到可记录的失效链接等特殊情况时，会在归档中保留说明清单；解压时可按清单尝试恢复受支持的链接，降低项目目录因链接无法还原而缺文件的风险。
- 浏览文件夹和压缩包；创建 ZIP、7z、TAR，查看、解压 ZIP、7z、RAR、CAB、ISO、TAR 及常见压缩流格式。
- 修改 ZIP 和 7z，支持添加、替换和删除内容；可处理加密 ZIP、7z 和 RAR。
- 在压缩包与文件夹之间拖放文件；支持选择性解压、Windows 右键快速压缩和解压。
- 分割文件并合并连续分片。
- 后台运行压缩任务，显示进度和速度，支持暂停与取消。
- 可设置右键操作窗口完成后的自动关闭倒计时（秒）；默认 5 秒，设置为 0 时操作完成后立即关闭。
- 提供高速和安全两种完整性模式。安全模式会在发布压缩结果前进行额外校验，并在受支持的失败或取消场景下回滚文件操作。
- 首次启动会检测系统区域设置：简体中文系统默认中文，其他系统默认 English。可从菜单切换；选择后会保存，不随系统语言自动改变。
- 内置 HTTP API 测试工具。

### 更多操作演示 / More workflow demos

**ZIP 压缩 / Create a ZIP archive**

将 30.6 GB 文件压缩为 ZIP，耗时 1 分 49 秒。

Compress 30.6 GB of files into a ZIP archive in 1 minute 49 seconds.

<p align="center"><img src="assets/demo/zip-compress.gif" width="720" alt="使用 Hx6Zip 创建 ZIP 压缩包 / Create a ZIP archive with Hx6Zip"></p>

**ZIP 解压 / Extract a ZIP archive**

解压包含 30.6 GB 原始文件的 ZIP 压缩包，耗时 2 分 5 秒。

Extract a ZIP archive containing 30.6 GB of original files in 2 minutes 5 seconds.

<p align="center"><img src="assets/demo/zip-extract.gif" width="720" alt="使用 Hx6Zip 解压 ZIP 文件 / Extract a ZIP archive with Hx6Zip"></p>

**排除缓存后压缩 / Create an archive while skipping caches**

启用排除缓存模式，将 30.6 GB 文件压缩为 ZIP，耗时不到 1 秒，压缩包大小为 67 MB。

With caches excluded, compress 30.6 GB of files into a 67 MB ZIP archive in under 1 second.

<p align="center"><img src="assets/demo/zip-skip-cache.gif" width="720" alt="启用忽略缓存模式创建 ZIP 压缩包 / Create a ZIP archive while skipping caches"></p>

## 项目的由来
1、需求：长期以来，没有一款适合程序员使用的压缩软件。需要快速压缩大量的文件，可能有几百个G，其中有一些是缓存，有一些是依赖，还有一些是正在被占用的文件，还有一些是链接。
2、现有压缩软件有很多被人加了广告或者病毒，非常让人反感。
## 项目的性能
测试样本：13.9 GB Rust 项目（含缓存目录）；测试环境：Windows 11。


### 核心性能对比

为便于横向比较，以下数据在同一测试环境下采集，对比对象为 Hx6Zip、360压缩、7-Zip、WinRAR。

#### 压缩速度与体积

倍数以 Hx6Zip 标准模式为基准计算；“排除缓存”模式用于过滤冗余缓存文件。

| 软件 | ZIP 压缩耗时 | 相比 Hx6Zip | ZIP 体积 | 7z 压缩耗时 | 相比 Hx6Zip | 7z 体积 |
| --- | ---: | --- | ---: | ---: | --- | ---: |
| Hx6Zip（标准） | 33 秒 | 基准（1x） | 3.84 GB | 2 分 39 秒 | 基准（1x） | 1.94 GB |
| 360 压缩 | 5 分 9 秒 | 慢 9.4 倍 | 3.77 GB | 18 分 45 秒 | 慢 7.1 倍 | 2.62 GB |
| 7-Zip | 2 分 33 秒 | 慢 4.6 倍 | 3.78 GB | 8 分 21 秒 | 慢 3.2 倍 | 1.39 GB |
| WinRAR | 2 分 30 秒 | 慢 4.5 倍 | 3.83 GB | 不支持 | 不支持 | 不支持 |
| Hx6Zip（排除缓存） | 2 秒 | 快 16.5 倍 | 309 KB | 1 秒 | 快 159.0 倍 | 242 KB |

#### 解压与拖出速度

“拖出解压”指将文件直接拖到目标位置。传统软件可能需要通过临时目录中转，因此拖出耗时会增加。

| 软件 | ZIP 标准解压 | 7z 标准解压 | ZIP 拖出解压 | 7z 拖出解压 | 拖出体验 |
| --- | ---: | ---: | ---: | ---: | --- |
| Hx6Zip（标准） | 50 秒 | 43 秒 | 45 秒 | 59 秒 | 极速响应 |
| 360 压缩 | 1 分 30 秒 | 56 秒 | 1 分 30 秒 | 62 秒 | 稍有延迟 |
| 7-Zip | 1 分 40 秒 | 51 秒 | 5 分钟 | 5 分钟 | 明显卡顿（慢约 5~6 倍） |
| WinRAR | 2 分 11 秒 | 1 分 7 秒 | 5 分 20 秒 | 5 分 20 秒 | 严重卡顿（慢约 5~7 倍） |
| Hx6Zip（排除缓存） | 1 秒 | 1 秒 | 1 秒 | 1 秒 | 瞬间完成 |

### 关键数据洞察

- **拖出解压**：测试中，7-Zip 和 WinRAR 拖出解压分别耗时约 5 分钟以上；Hx6Zip 为 45~59 秒。传统软件可能经过 Temp 目录中转，增加等待时间。
- **排除缓存**：针对包含 `node_modules`、`target`、`.cache` 等目录的代码项目，启用该模式可过滤缓存文件。本次测试中，压缩耗时为 1~2 秒，生成文件为数百 KB。

## 快速开始

1. 启动 Hx6Zip，在主窗口浏览文件，或直接打开压缩包。
2. 选择文件后使用工具栏、右键菜单或拖放执行压缩和解压。
3. 要添加或删除压缩包内的内容，请打开 ZIP 或 7z 后使用“添加”或“删除”。

### 7z 压缩模式

创建压缩包时，主窗口和右键“添加到压缩文件”设置窗口中的“7z”使用快速压缩参数；选择“7z高压缩”则使用原有高压缩参数。右键直接压缩为 7z 也使用快速模式。

快速模式保持原生 Rust，使用较低的匹配搜索深度和最多 32 MiB 的并行分块，相似文件继续采用原有固实压缩策略。两种模式生成的文件均为标准 `.7z`，支持密码和安全校验。压缩速度和文件大小取决于数据；“高速 / 安全”是独立的完整性设置。快速模式是新建 7z 的默认值，选择“7z高压缩”可随时切换；不影响 ZIP、解压和默认归档更新。

### 命令行

Hx6Zip 支持一组常用的 7-Zip 命令字母，但按项目现有模式在 GUI 操作窗口中执行，而不是无界面的控制台程序。Windows 示例：

```powershell
.\target\release\hx6zip.exe a .\project.7z .\project
.\target\release\hx6zip.exe x .\project.7z -o.\output
.\target\release\hx6zip.exe l .\project.7z
.\target\release\hx6zip.exe d .\project.7z docs\old.txt
```

- `a`：创建新的 ZIP、7z 或 TAR；若目标是现有 ZIP/7z，则添加文件，替换同名条目前会要求确认。项目会递归处理所选文件夹。
- `x`：保留压缩包内路径解压；`-o目录` 指定目标文件夹，后续可选参数指定要解压的精确条目路径。未指定 `-o` 时解压到压缩包所在文件夹。
- `l`：在 Hx6Zip 中打开并浏览压缩包。
- `d`：删除 ZIP/7z 中指定的精确条目，执行前会要求确认。

密码按 GUI 的密码提示输入；不支持 `-p` 等命令行密码参数。暂不支持扁平解压 `e`、独立完整性测试 `t`、按时间戳更新 `u`、benchmark、哈希、重命名、格式信息、归档分卷，以及 7-Zip 专属压缩参数。命令选项不兼容时会显示错误，不会静默忽略。

## 安全与限制

- 仅创建 ZIP、7z、TAR；仅修改 ZIP、7z。暂不创建分卷压缩包或自解压文件。
- 高速模式为默认设置。安全模式提供额外校验和失败回滚，但不保证抵御断电、系统崩溃或强制结束进程。
- 外部程序接管的系统拖放由接收程序管理目标文件，不具备与“解压所选到”相同的事务回滚保证。
- 压缩包可能包含恶意内容。解压不可信文件时请谨慎；只有在信任压缩包时才恢复其中记录的特殊链接，因为链接目标可能位于解压目录之外。
- 文件格式自身的校验能力不同；对重要数据建议另行保存校验和并验证备份。

## 构建

需要 Rust 1.93 或更高版本。构建并运行 GUI：

```powershell
cargo build --release
.\target\release\hx6zip.exe
```

构建 Windows 安装包需要 WiX Toolset 6 和项目的 UI 扩展：

```powershell
wix extension add WixToolset.UI.wixext/6.0.2
.\installer\build.ps1
```

### macOS（开发中）

macOS 支持尚未完成，也尚未在 Mac 上验证。当前可在安装了 Xcode 命令行工具和 Rust 1.93 或更高版本的 Mac 上尝试构建双架构应用：

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
bash installer/macos/build.sh
open dist/macos/Hx6Zip.app
```

应用使用临时签名，未经过 Apple 公证，不适合直接发布。可尝试安装 Finder“快速操作”（当前尚未在 Mac 上验证）：

```sh
bash installer/macos/install-finder-actions.sh "/path/to/Hx6Zip.app"
```

安装后从 Finder 右键的“快速操作”或“服务”中选择 Hx6Zip 操作。移动应用后，先在 `~/Library/Services` 中移除之前安装的 Hx6Zip 操作，再重新安装；脚本不会覆盖已有的同名操作。

从压缩包拖出使用 macOS 文件承诺：拖放完成后才向目标位置解压，支持多选、文件夹和密码提示。目标程序须支持文件承诺；目标已存在时不会覆盖。拖放进行时请保持 Hx6Zip 打开；安全模式可能在目标附近创建临时事务文件。该功能尚未在 Mac 上验证。

建议在 Mac 上验证：单文件及多选拖出、文件夹与空文件夹、加密压缩包、取消拖放，以及目标同名时原文件保持不变。

多选 ZIP 普通文件时最多并行处理 4 个文件承诺；文件夹和其他格式按顺序处理，固实压缩包可能需要重复解码。可在 Mac 上运行下列内部吞吐测试，对比相同输入的串行与并行任务（不含 Finder 拖放开销，也不是与 Keka 的对比）：

```sh
cargo test --release --bin hx6zip compare_zip_promise_concurrency -- --ignored --nocapture
```

## English

Hx6Zip is a Windows desktop archive manager designed for developers. Its core archive logic is written in Rust, and its UI uses GPUI Kit. It does not require 7-Zip to be installed and does not rely on 7-Zip DLLs or an external `7z.exe`. See the [four workflow demos](#demos).

Hx6Zip is designed for everyday project archives: optionally skip caches, frontend dependencies, version-control directories, and files locked by other processes. When dragging entries out of an archive, Hx6Zip can extract them directly to the target, reducing temporary-file and copy overhead. Actual performance varies with archive format, data, and hardware.

### Download

Get the Windows x64 builds from [GitHub Releases](https://github.com/mingruankeji/hx6zip/releases):

- [Installer (MSI)](https://github.com/mingruankeji/hx6zip/releases/download/v0.1.2/Hx6Zip-Setup-0.1.2-x64.msi)
- [Portable version (ZIP)](https://github.com/mingruankeji/hx6zip/releases/download/v0.1.2/Hx6Zip-Portable-0.1.2-x64.zip)

The installer integrates with Explorer. The current MSI uses a development certificate, so Windows may show an unknown-publisher warning or request administrator approval to trust the certificate. Install only software you trust. The portable version does not register system context menus.

### Features

- **Developer-friendly filtering:** Optionally exclude common caches, `node_modules`, `.git` / `.svn` directories, and files that cannot be read because they are in use.
- **Fast drag-out:** Selected entries can be extracted directly to the drop target instead of being fully unpacked to a temporary directory and copied again. Solid archives and some targets may require additional work.
- **Link-aware archives:** When supported broken links are encountered, Hx6Zip can record them in an archive manifest and attempt to restore supported links during extraction, helping avoid missing project files.
- **Rust-based and independent:** The UI uses GPUI Kit, and archive operations do not require an installed 7-Zip application, its DLLs, or an external `7z.exe`.
- **Performance-focused:** Parallel processing and small-file optimizations improve common project-archive workflows. Results depend on the format, data, and hardware; no single speed claim applies to every workload.
- Browse files and archives; create ZIP, 7z, and TAR archives; open and extract ZIP, 7z, RAR, CAB, ISO, TAR, and common compressed-stream formats.
- Add, replace, and delete entries in ZIP and 7z archives. Encrypted ZIP, 7z, and RAR archives are supported.
- Drag and drop files between archives and folders, selectively extract entries, and use Explorer context-menu actions for quick compression and extraction.
- Split files and join numbered parts.
- Run background jobs with progress reporting, pause, and cancellation.
- Configure the operation window's auto-close countdown in seconds after a task finishes; defaults to 5 seconds, and 0 closes it immediately when the task completes.
- Choose between high-speed and safe integrity modes. Safe mode performs additional verification and rolls back supported file operations on failure or cancellation.
- On first launch, the GUI uses Simplified Chinese for Simplified Chinese system locales and English otherwise. Switch languages from the menu; the choice is saved and will not follow later system-locale changes.
- Use the built-in HTTP API testing tool.

### Why this project exists

1. There has long been a need for an archive tool tailored to developer workflows: very large project directories, cache-heavy trees, dependency folders, files currently in use, and symbolic links.
2. Many existing archive tools include ads or bundled riskware, which hurts trust and usability.

### Performance

Test sample: a 13.9 GB Rust project (including cache directories). Test environment: Windows 11.

### Core Performance Benchmark

For a like-for-like comparison, the results below were collected in the same test environment across Hx6Zip, 360 Compression, 7-Zip, and WinRAR.

#### Compression speed and output size

Multipliers are calculated against Hx6Zip Standard mode. “Exclude caches” filters redundant cache files.

| Tool | ZIP time | vs. Hx6Zip | ZIP size | 7z time | vs. Hx6Zip | 7z size |
| --- | ---: | --- | ---: | ---: | --- | ---: |
| Hx6Zip (Standard) | 33 sec | Baseline (1x) | 3.84 GB | 2 min 39 sec | Baseline (1x) | 1.94 GB |
| 360 Compression | 5 min 9 sec | 9.4x slower | 3.77 GB | 18 min 45 sec | 7.1x slower | 2.62 GB |
| 7-Zip | 2 min 33 sec | 4.6x slower | 3.78 GB | 8 min 21 sec | 3.2x slower | 1.39 GB |
| WinRAR | 2 min 30 sec | 4.5x slower | 3.83 GB | Not supported | Not supported | Not supported |
| Hx6Zip (Exclude caches) | 2 sec | 16.5x faster | 309 KB | 1 sec | 159.0x faster | 242 KB |

#### Extraction and drag-out speed

“Drag-out extraction” means dragging files directly to the target location. Traditional tools may stage files in a temporary directory, increasing extraction time.

| Tool | ZIP standard extraction | 7z standard extraction | ZIP drag-out extraction | 7z drag-out extraction | Drag-out experience |
| --- | ---: | ---: | ---: | ---: | --- |
| Hx6Zip (Standard) | 50 sec | 43 sec | 45 sec | 59 sec | Fast response |
| 360 Compression | 1 min 30 sec | 56 sec | 1 min 30 sec | 62 sec | Slight delay |
| 7-Zip | 1 min 40 sec | 51 sec | 5 min | 5 min | Noticeable slowdown (~5–6x slower) |
| WinRAR | 2 min 11 sec | 1 min 7 sec | 5 min 20 sec | 5 min 20 sec | Severe slowdown (~5–7x slower) |
| Hx6Zip (Exclude caches) | 1 sec | 1 sec | 1 sec | 1 sec | Instant |

### Key takeaways

- **Drag-out extraction:** In this test, drag-out extraction took about 5 minutes or more with 7-Zip and WinRAR, compared with 45–59 seconds with Hx6Zip. Traditional tools may stage files through a Temp directory, adding wait time.
- **Cache exclusion:** For code projects containing directories such as `node_modules`, `target`, and `.cache`, this mode filters cache files. In this test, compression took 1–2 seconds and produced archives of a few hundred KB.

### Safety notes

When creating an archive, **7z** uses the native Rust fast settings by default. Select **7z high compression** in the main window or Explorer **Add to archive** dialog to use the previous higher-compression settings. Both options produce standard `.7z` files and support passwords and safe verification. The fast mode is also used for direct Explorer 7z compression. Compression speed and archive size depend on the input data.

### Command line

Hx6Zip supports a small set of common 7-Zip command letters, executed through the existing GUI operation window rather than as a headless console tool. Windows examples:

```powershell
.\target\release\hx6zip.exe a .\project.7z .\project
.\target\release\hx6zip.exe x .\project.7z -o.\output
.\target\release\hx6zip.exe l .\project.7z
.\target\release\hx6zip.exe d .\project.7z docs\old.txt
```

- `a`: Create a ZIP, 7z, or TAR archive; when the target is an existing ZIP/7z archive, add files and ask before replacing same-named entries. Selected folders are processed recursively.
- `x`: Extract while preserving paths. Use `-o<folder>` to set the destination and optional exact archive paths to extract selected entries. Without `-o`, extraction goes beside the archive.
- `l`: Open and browse an archive in Hx6Zip.
- `d`: Delete exact entries from ZIP/7z archives, with confirmation.

Enter passwords in the GUI prompt; command-line password switches such as `-p` are not supported. Flat extraction (`e`), standalone integrity testing (`t`), timestamp-based updating (`u`), benchmarking, hashing, renaming, format information, archive volumes, and 7-Zip-specific compression switches are not implemented. Unsupported command options report an error rather than being silently ignored.

Hx6Zip creates ZIP, 7z, and TAR archives, and edits ZIP and 7z archives. It does not currently create split archives or self-extracting archives.

Safe mode does not guarantee recovery from power loss, system crashes, or forced process termination. When another application handles a system drag-and-drop operation, destination files are managed by that application and do not have the same transaction guarantees as **Extract to**.

Treat untrusted archives with caution. Restoring special links recorded in an archive may create links whose targets are outside the extraction directory. Archive formats also differ in their ability to detect corruption; keep separate checksums for important backups.

### Build from source

Rust 1.93 or later is required. Build and run the GUI with:

```powershell
cargo build --release
.\target\release\hx6zip.exe
```

Building the Windows installer also requires WiX Toolset 6 and the project's UI extension:

```powershell
wix extension add WixToolset.UI.wixext/6.0.2
.\installer\build.ps1
```

### macOS (work in progress)

macOS support is incomplete and has not yet been tested on a Mac. On a Mac with Xcode command line tools and Rust 1.93 or later, a universal app can be built with:

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
bash installer/macos/build.sh
open dist/macos/Hx6Zip.app
```

The app is ad-hoc signed and not notarized for distribution. To try the Finder quick actions (not yet verified on a Mac):

```sh
bash installer/macos/install-finder-actions.sh "/path/to/Hx6Zip.app"
```

Choose an Hx6Zip action from Finder's **Quick Actions** or **Services** menu. If the app moves, remove the previously installed Hx6Zip workflows from `~/Library/Services` before reinstalling; the installer does not overwrite existing workflows.

Drag-out uses macOS file promises: selected files and folders are extracted only after the drop, with password prompts when needed. The destination app must support file promises, and existing targets are not overwritten. Keep Hx6Zip open during the operation; safe mode may create temporary transaction files near the destination. This feature has not yet been tested on a Mac.

On a Mac, check single and multiple files, folders and empty folders, encrypted archives, drag cancellation, and preservation of existing targets.

Multiple ZIP files are fulfilled using up to four concurrent promises. Folders and other formats are processed sequentially; solid archives may require repeated decoding. On a Mac, compare serial and parallel internal throughput for the same input with the following command. It excludes Finder drag overhead and is not a comparison with Keka:

```sh
cargo test --release --bin hx6zip compare_zip_promise_concurrency -- --ignored --nocapture
```
