# Hx6Zip

**中文** | [English](#english)

Hx6Zip 是一款面向开发者的跨平台开源桌面压缩软件，支持 Windows、macOS 和 Linux。核心压缩与解压逻辑使用 Rust 实现，界面基于 GPUI Kit；无需安装 7-Zip，也不依赖 7-Zip 动态库或外部 `7z.exe`。现已提供 macOS 通用安装包和 Linux x86_64 AppImage；Linux DEB 已在 Deepin 23.1 上测试，银河麒麟仍需实机验证。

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

- [Windows x64 安装版（MSI）](https://github.com/mingruankeji/hx6zip/releases/download/v0.1.3/Hx6Zip-Setup-0.1.3-x64.msi)
- [Windows x64 便携版（ZIP）](https://github.com/mingruankeji/hx6zip/releases/download/v0.1.3/Hx6Zip-Portable-0.1.3-x64.zip)
- [macOS 通用安装包（PKG）](https://github.com/mingruankeji/hx6zip/releases/download/v0.1.3/Hx6Zip-0.1.3-macos-local.pkg)
- [Linux x86_64（AppImage）](https://github.com/mingruankeji/hx6zip/releases/download/v0.1.3/Hx6Zip-0.1.3-x86_64.AppImage)

macOS 安装包使用临时（ad-hoc）签名且未进行 Apple 公证，首次打开时系统可能显示安全提示。Linux AppImage 已在 Deepin 23.1 测试，银河麒麟仍需实机验证。

Windows 安装版可集成资源管理器传统右键菜单；本次发布的 MSI 未签名，Windows 可能提示“未知发布者”。Windows 11 新版右键菜单集成需要签名，本次安装包不包含该集成。便携版不注册系统菜单。

Windows 右键菜单根据系统显示语言使用简体中文或英文，与应用内保存的语言设置分别生效。

## 主要功能

- **Rust 驱动，轻量独立**：桌面界面使用 GPUI Kit；支持多种常见归档格式，不需要系统安装 7-Zip 或调用其动态库。
- **为开发工作流优化**：创建归档时可按需排除常见缓存目录、`node_modules`、`.git` / `.svn` 版本控制目录，以及因文件共享冲突而无法读取的文件，避免无关文件拖慢项目打包。
- **快速拖出压缩包**：将选中的文件或文件夹拖到文件管理器，在受支持的平台上优先由 Hx6Zip 直接解压到目标位置，避免先完整解压到临时目录再复制；固实压缩格式和特殊目标可能需要更多处理。
- **链接不再悄悄丢失**：扫描到可记录的失效链接等特殊情况时，会在归档中保留说明清单；解压时可按清单尝试恢复受支持的链接，降低项目目录因链接无法还原而缺文件的风险。
- 浏览文件夹和压缩包；创建 ZIP、7z、TAR、GZIP、BZIP2、XZ、Zstandard、Brotli 和 LZIP，查看、解压 ZIP、7z、RAR、CAB、ISO、TAR 及常见压缩流格式。
- 支持读取 LZIP（`.lz`、`.tar.lz`）和 LZMA（`.lzma`、`.tar.lzma`、`.tlz`），以及基于 ZIP 的 WAR、IPA、APK、APPX 和 XPI。LZMA 压缩流目前只支持读取。
- 支持读取以 `.pax` 命名的 PAX 格式 TAR；PAX 扩展元数据和特殊文件仍受 TAR 的安全限制。
- 支持读取 `.cpio` 的 newc（`070701`）和校验和（`070702`）变体，不支持创建、旧 CPIO 变体、拼接归档或直接读取压缩后的 CPIO（如 `.cpgz`）。文件名须为 UTF-8，含终止符最多 4096 字节，条目最多 100,000 个，结束填充最多 16 MiB；暂不解压 CPIO 硬链接、符号链接和特殊文件。
- 创建压缩流时，单个文件直接压缩（例如 `file.txt.gz`）；文件夹或多个文件先生成 TAR，再压缩（例如 `folder.tar.gz`）。这些格式不支持加密；TAR 中间文件保存在目标目录的临时工作文件夹，需要额外磁盘空间，并在任务结束后清理。
- 以 `.tar` 结尾的单文件压缩后会按惯例被当作压缩 TAR 浏览；若文件内容并非 TAR，请使用不以 `.tar` 结尾的输出名称。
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

### macOS 操作演示 / macOS workflow demos

以下录屏约 15 倍速播放；压缩和解压通过 Finder 的 Hx6Zip 操作启动。耗时以录屏中的实际结果为准。

The recordings below are accelerated approximately 15x. Compression and extraction are started using Hx6Zip actions in Finder; the times are the actual results shown in the recordings.

**ZIP 压缩：47 秒 / ZIP compression: 47 seconds**

<p align="center"><img src="assets/demo/macos-zip-compress.gif" width="720" alt="macOS 上使用 Hx6Zip 压缩 ZIP / Compress ZIP with Hx6Zip on macOS"></p>

**ZIP 解压：40 秒 / ZIP extraction: 40 seconds**

<p align="center"><img src="assets/demo/macos-zip-extract.gif" width="720" alt="macOS 上使用 Hx6Zip 解压 ZIP / Extract ZIP with Hx6Zip on macOS"></p>

**7z 压缩：3 分 40 秒 / 7z compression: 3 minutes 40 seconds**

<p align="center"><img src="assets/demo/macos-7z-compress.gif" width="720" alt="macOS 上使用 Hx6Zip 压缩 7z / Compress 7z with Hx6Zip on macOS"></p>

**7z 解压：1 分 30 秒 / 7z extraction: 1 minute 30 seconds**

<p align="center"><img src="assets/demo/macos-7z-extract.gif" width="720" alt="macOS 上使用 Hx6Zip 解压 7z / Extract 7z with Hx6Zip on macOS"></p>

**从 7z 拖出文件：23.7 GB，1 分 3 秒 / Drag 23.7 GB out of a 7z archive: 1 minute 3 seconds**

<p align="center"><img src="assets/demo/macos-archive-drag-out.gif" width="720" alt="macOS 上从 7z 压缩包拖出文件 / Drag files out of a 7z archive on macOS"></p>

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

### macOS：Hx6Zip 与 Keka

以下是 Apple Silicon Mac 录屏中的单次测试，使用同名项目目录；Hx6Zip 显示原始数据为 30.7 GB。压缩包大小统一采用 Finder 显示值；Keka 耗时按录屏文件名记录，约为所列数值。

| 软件 | ZIP 压缩 | ZIP 体积 | ZIP 解压 | 7z 压缩 | 7z 体积 | 7z 解压 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Hx6Zip | 47 秒 | 9.63 GB | 40 秒 | 3 分 40 秒 | 6.72 GB | 1 分 30 秒 |
| Keka | 约 3 分 40 秒 | 9.48 GB | 约 52 秒 | 约 12 分 10 秒 | 3.99 GB | 约 40 秒 |

这不是严格的同参数基准：未验证各次输入文件完全一致，录屏中的压缩设置也不同。Hx6Zip 使用高速完整性模式；Keka 的 7z 设置勾选了固实归档和排除 Mac 资源文件。解压使用的压缩包不同，尤其 7z 包大小不同，因此解压耗时不能视为相同输入的直接对比。结果受数据、设置和硬件影响。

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

需要 Rust 1.93 或更高版本。以下为构建并运行 GUI 的 Windows 示例：

```powershell
cargo build --release
.\target\release\hx6zip.exe
```

构建 Windows 安装包需要 WiX Toolset 6 和项目的 UI 扩展：

```powershell
wix extension add WixToolset.UI.wixext/6.0.2
.\installer\build.ps1
```

### Linux（DEB，AMD64）

在 Debian 兼容的 AMD64 环境中，安装 Rust、构建依赖和 `dpkg-dev` 后运行：

```sh
bash installer/linux/build-deb.sh
sudo apt install ./dist/linux/hx6zip_0.1.3_amd64.deb
```

DEB 包含应用入口和 Deepin 文件管理器右键菜单。已在 Deepin 23.1 的 X11 会话中验证安装、界面、右键 ZIP 压缩和解压；如果菜单未出现，可重新打开文件管理器。卸载使用 `sudo apt remove hx6zip`。

Linux 拖出目前仅支持 X11：支持 XDND Direct Save 的文件管理器会直接解压到目标目录；只接收 `text/uri-list` 的文件管理器会使用临时解压文件，再由文件管理器复制到目标位置，临时文件保留至 Hx6Zip 退出。Peony/麒麟尚未进行实机拖出验证；Wayland 暂不支持。

银河麒麟使用 Peony 3.0、Qt ABI 5.15.2 的环境可另外安装实验性插件：

```sh
sudo apt install ./dist/linux/hx6zip_0.1.3_amd64.deb ./dist/linux/hx6zip-peony_0.1.3_amd64.deb
sudo apt remove hx6zip-peony hx6zip
```

插件需使用 Peony 3.0 开发头文件、Qt 开发工具和 `dpkg-dev` 构建：`bash installer/linux/build-deb-peony.sh`。菜单加载和参数传递已进行接口测试，但尚未在银河麒麟实机测试；其他 Peony/Qt 版本不可假定兼容。此次 Debian 11 构建的主程序需要 glibc 2.30 或更高，实际依赖以 DEB 包为准；其他构建环境生成的包可能要求不同。仅支持 AMD64。

### Linux（AppImage，x86_64）

需要 Linux x86_64 构建环境、Rust 1.93 或更高版本，以及 GPUI Kit 所需的 X11/Wayland、字体和 Vulkan 开发库（包括 `libxkbcommon-x11-dev`）。打包还需要 `linuxdeploy` 和 `appimagetool`，且二者均须在 `PATH` 中。可在较旧的受支持发行版上构建，以提高对较新 glibc 系统的兼容性；glibc 本身及图形驱动不会由 AppImage 捆绑。

```sh
bash installer/linux/build-appimage.sh
```

输出为 `dist/linux/Hx6Zip-<版本>-x86_64.AppImage`。运行前按需添加执行权限：

```sh
chmod +x dist/linux/Hx6Zip-*-x86_64.AppImage
./dist/linux/Hx6Zip-*-x86_64.AppImage
```

Linux 默认使用 Mesa 软件 OpenGL 渲染，可能比硬件加速慢。可在“设置 → 图形参数”中启用硬件加速，重启程序后生效。如果启用后窗口透明或空白，可在其他参数之前添加 `--software-opengl` 临时使用软件渲染，再关闭该选项：

```sh
./dist/linux/Hx6Zip-0.1.3-x86_64.AppImage --software-opengl
```

软件模式禁用 Vulkan 并使用 Mesa 软件 OpenGL；需要系统提供 Mesa 软件渲染驱动。

AppImage 默认便携，不会自动修改系统。可选择为当前用户安装右键菜单和“打开方式”集成（无需 root；会将 AppImage 复制到 `~/.local/opt/hx6zip/`；不显式设置默认应用）：

```sh
./dist/linux/Hx6Zip-0.1.3-x86_64.AppImage --install-desktop-integration
```

集成生成 Deepin 菜单配置、Dolphin 服务菜单及 Nautilus/Caja 的 Scripts 子菜单；Deepin 用户级菜单是否被文件管理器加载取决于其版本，建议使用上述 DEB。该命令还会注册“打开方式”；系统可能据此重新选择默认应用。菜单根据系统区域设置显示简体中文或英语；更改系统语言后重新运行安装命令可刷新菜单标签。

卸载菜单注册和安装的 AppImage：

```sh
~/.local/opt/hx6zip/Hx6Zip.AppImage --uninstall-desktop-integration
```

AppImage 不包含 Peony 插件。运行时需要兼容的 X11 或 Wayland 会话、Vulkan/图形驱动、`xdg-desktop-portal` 服务，以及 AppImage 运行所需的 FUSE 2（缺少 FUSE 时可尝试 `--appimage-extract-and-run`）。AppImage 不保证所有发行版、架构或桌面环境兼容；银河麒麟需按具体版本和硬件验证。目前仅提供 x86_64 打包脚本，ARM64 尚未支持。

### macOS（已完成开发）

macOS 版本开发已完成，可构建双架构应用和本地安装包。已在 Apple Silicon Mac 上验证构建及 ZIP 拖出；ZIP、7z、TAR，以及 TAR+GZIP/BZIP2/XZ/LZIP 已与系统 bsdtar 进行双向互通测试，ZIP 和 7z 也通过了官方 7-Zip 26.06 的互通测试。加密 ZIP 已验证读取、编辑和错误密码处理。自动测试还覆盖普通、固实及加密 RAR5 样本，以及 macOS 生成的 ISO/Joliet 样本、中文路径和符号链接跳过；未列出的格式和场景仍需单独验证。

本开源项目的 macOS 构建不使用 Apple 开发者证书签名，也不进行 Apple 公证。应用使用的是不代表开发者身份的临时（ad-hoc）签名；安装包和卸载包均未签名，macOS 可能阻止打开。

可在安装了 Xcode 命令行工具和 Rust 1.93 或更高版本的 Mac 上尝试构建双架构应用：

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
bash installer/macos/build.sh
open dist/macos/Hx6Zip.app
```

如需用于本机速度测试的安装包，先退出仓库构建目录中的 Hx6Zip，再运行：

```sh
bash installer/macos/package-local.sh
```

输出为 `dist/macos/Hx6Zip-<版本>-macos-local.pkg`，安装到启动磁盘的 `/Applications/Hx6Zip.app` 并需要管理员授权。安装前请退出正在运行的 Hx6Zip。安装时会为当前登录的控制台用户添加 Finder 快速操作；无登录用户或发现不相同的同名操作时会报告失败，不覆盖现有操作。应用采用临时签名，安装包未签名、未公证，可能被 macOS 拦截，仅供本地测试。

同一命令还生成 `dist/macos/Hx6Zip-<版本>-macos-uninstall.pkg`。运行卸载包并授权后，它删除 `/Applications/Hx6Zip.app` 和当前登录用户未修改的 Hx6Zip 快速操作，保留用户配置；其他用户的快速操作不会删除。卸载前请退出应用；同名操作已修改、应用标识不符或签名损坏时会停止。卸载包也未签名、未公证，仅供本地测试。直接将应用移到废纸篓不会清理快速操作。

已在 Mac 上验证读取和解压由官方 7-Zip 生成的 Windows 7z 自解压包，未执行该自解压程序。如需重跑该可选测试，将官方 `7z` 加入 `PATH`，并将 `HX6ZIP_7ZIP_SFX_MODULE` 设为官方 `7zCon.sfx` 的绝对路径：

```sh
HX6ZIP_7ZIP_SFX_MODULE=/path/to/7zCon.sfx cargo test --test sfx_archives real_7zip_sfx_is_read_without_executing_it -- --ignored
```

已在 Mac 上使用独立 Python Brotli 和 Zstandard 编解码器验证单文件及 TAR 的双向互通，覆盖空文件、超过 1 MiB 的二进制内容和中文路径。安装这两个 Python 模块后，可运行：

```sh
HX6ZIP_INTEROP_PYTHON=/path/to/python3 cargo test --test archive_workflows python_brotli_and_zstandard_interoperate_in_both_directions -- --ignored
```

自动测试还覆盖各压缩流及压缩 TAR 的截断错误，以及 GZIP、LZIP 校验和错误；并非所有格式都提供校验和。

已验证系统生成的 PAX 扩展 TAR 可通过 `.pax` 文件名读取中文长文件名；这不代表支持所有 PAX 元数据或特殊文件类型。
已验证 macOS `pax` 生成的 newc 和校验和 CPIO 可浏览及解压，包括中文路径和选择性解压。

还已验证创建和读取各含 100,001 个目录项的 ZIP 和 7z 压缩包。

已验证与 macOS `ditto` 的普通 ZIP 双向互通，包括中文路径和空目录。在 macOS 上，未标记编码的 Unix 来源 ZIP 文件名若是有效 UTF-8，会优先按 UTF-8 解码，以兼容 `ditto`；少数恰好也是有效 UTF-8 的旧式 CP437 名称可能显示不同。

对 `ditto` 打包的自定义扩展属性样本，Hx6Zip 将 `__MACOSX` 中的 AppleDouble 数据作为普通文件解压，不会自动恢复属性；资源分支尚未验证。包含符号链接的 ZIP 可以单独选择普通文件解压，但选择链接或包含链接的目录、以及解压全部内容时仍会报错拒绝。

也可手动安装 Finder“快速操作”（已验证系统服务注册，右键调用尚未验证）：

```sh
bash installer/macos/install-finder-actions.sh "/path/to/Hx6Zip.app"
```

安装后从 Finder 右键的“快速操作”或“服务”中选择 Hx6Zip 操作。移动应用后，先在 `~/Library/Services` 中移除之前安装的 Hx6Zip 操作，再重新安装；脚本不会覆盖不同的同名操作。

快速操作包含简体中文和英文名称资源；用户已确认一台简体中文 Mac 上的菜单显示正常，其他语言的显示仍需验证。旧版已安装的操作需要移除后重新安装才能更新翻译。

应用已声明支持的压缩包文件类型，可供 Finder 的“打开方式”使用，不主动更改现有默认应用。已在一台 Mac 上验证 ZIP 和 7z 的系统注册及原默认程序不变；Finder 实际打开事件仍需验证。多选文件或窗口忙碌时会启动其他 Hx6Zip 实例。

自动测试覆盖窗口创建前排队的打开事件，以及模拟启动程序时各快速操作的参数和错误处理；这不能代替 Finder 界面的实机测试。

从压缩包拖出使用 macOS 文件承诺：拖放完成后才向目标位置解压，支持多选、文件夹和密码提示。目标程序须支持文件承诺；目标已存在时不会覆盖。拖放进行时请保持 Hx6Zip 打开；安全模式可能在目标附近创建临时事务文件。ZIP 文件、空文件夹、取消拖放和 Finder 同名文件处理已在 Apple Silicon Mac 上初步验证。

建议在 Mac 上验证：单文件及多选拖出、文件夹与空文件夹、加密压缩包、取消拖放，以及目标同名时原文件保持不变。

多选 ZIP 普通文件时最多并行处理 4 个文件承诺；文件夹和其他格式按顺序处理，固实压缩包可能需要重复解码。可在 Mac 上运行下列内部吞吐测试，对比相同输入的串行与并行任务（不含 Finder 拖放开销，也不是与 Keka 的对比）：

```sh
cargo test --release --bin hx6zip compare_zip_promise_concurrency -- --ignored --nocapture
```

## English

Hx6Zip is an open-source, cross-platform desktop archive manager for developers, supporting Windows, macOS, and Linux. Its core archive logic is written in Rust, and its UI uses GPUI Kit. It does not require 7-Zip to be installed and does not rely on 7-Zip DLLs or an external `7z.exe`. Universal macOS and x86_64 Linux AppImage installers are available; the Linux DEB has been tested on Deepin 23.1, but not on Kylin. See the [workflow demos](#demos).

Hx6Zip is designed for everyday project archives: optionally skip caches, frontend dependencies, version-control directories, and files locked by other processes. When dragging entries out of an archive, Hx6Zip can extract them directly to the target, reducing temporary-file and copy overhead. Actual performance varies with archive format, data, and hardware.

### Download

Get the Windows x64 builds from [GitHub Releases](https://github.com/mingruankeji/hx6zip/releases):

- [Windows x64 installer (MSI)](https://github.com/mingruankeji/hx6zip/releases/download/v0.1.3/Hx6Zip-Setup-0.1.3-x64.msi)
- [Windows x64 portable version (ZIP)](https://github.com/mingruankeji/hx6zip/releases/download/v0.1.3/Hx6Zip-Portable-0.1.3-x64.zip)
- [Universal macOS installer (PKG)](https://github.com/mingruankeji/hx6zip/releases/download/v0.1.3/Hx6Zip-0.1.3-macos-local.pkg)
- [Linux x86_64 (AppImage)](https://github.com/mingruankeji/hx6zip/releases/download/v0.1.3/Hx6Zip-0.1.3-x86_64.AppImage)

The macOS installer uses an ad-hoc signature and is not notarized by Apple, so macOS may display a security warning on first launch. The Linux AppImage has been tested on Deepin 23.1, but not on Kylin.

The Windows installer integrates with the traditional Explorer context menu. This release's MSI is unsigned, so Windows may display an unknown-publisher warning. Windows 11's modern context-menu integration requires signing and is not included. The portable version does not register system context menus.

Windows context menus use Simplified Chinese or English according to the system display language, independently of the saved in-app language setting.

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

### macOS: Hx6Zip vs. Keka

These are single runs recorded on an Apple Silicon Mac using a project directory with the same name; Hx6Zip reports 30.7 GB of original data. Archive sizes use Finder's displayed values. Keka times are approximate, as recorded in the video filenames.

| Tool | ZIP compression | ZIP size | ZIP extraction | 7z compression | 7z size | 7z extraction |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Hx6Zip | 47 sec | 9.63 GB | 40 sec | 3 min 40 sec | 6.72 GB | 1 min 30 sec |
| Keka | ~3 min 40 sec | 9.48 GB | ~52 sec | ~12 min 10 sec | 3.99 GB | ~40 sec |

This is not a controlled, identical-settings benchmark: the inputs were not verified to be identical and the compression settings differ. Hx6Zip uses high-speed integrity mode; Keka's 7z settings enable solid archives and exclusion of Mac resource files. The tools extract different archives, with notably different 7z sizes, so extraction times are not a direct comparison using identical inputs. Results vary with data, settings, and hardware.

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

Rust 1.93 or later is required. On Windows, build and run the GUI with:

```powershell
cargo build --release
.\target\release\hx6zip.exe
```

Building the Windows installer also requires WiX Toolset 6 and the project's UI extension:

```powershell
wix extension add WixToolset.UI.wixext/6.0.2
.\installer\build.ps1
```

### Linux (DEB, AMD64)

On an AMD64 Debian-compatible build system with Rust, the build dependencies and `dpkg-dev` installed:

```sh
bash installer/linux/build-deb.sh
sudo apt install ./dist/linux/hx6zip_0.1.3_amd64.deb
```

The package provides an application entry and Deepin file-manager actions. Installation, the GUI, and ZIP creation and extraction from the context menu have been tested on Deepin 23.1 with X11. Reopen the file manager if the menu does not appear. Remove the package with `sudo apt remove hx6zip`.

Linux drag-out currently supports X11 only. File managers supporting XDND Direct Save receive direct extraction; managers accepting only `text/uri-list` receive temporary extracted files to copy to the destination. Temporary files are retained until Hx6Zip exits. Peony/Kylin drag-out has not been tested on-device; Wayland is not yet supported.

For Kylin systems using Peony 3.0 and Qt ABI 5.15.2, an experimental plugin can be installed separately:

```sh
sudo apt install ./dist/linux/hx6zip_0.1.3_amd64.deb ./dist/linux/hx6zip-peony_0.1.3_amd64.deb
sudo apt remove hx6zip-peony hx6zip
```

Build the plugin with Peony 3.0 development headers, Qt development tools and `dpkg-dev`: `bash installer/linux/build-deb-peony.sh`. Plugin loading and argument handling have been tested at the interface level, but not on a Kylin installation; other Peony/Qt versions are not assumed compatible. The main binary built on Debian 11 requires glibc 2.30 or later; see the DEB dependencies for exact requirements, which may differ for other builds. AMD64 only.

### Linux (AppImage, x86_64)

Build on Linux x86_64 with Rust 1.93 or later and the X11/Wayland, font, and Vulkan development libraries required by GPUI Kit (including `libxkbcommon-x11-dev`). Packaging also requires `linuxdeploy` and `appimagetool` on `PATH`. Building on an older supported distribution can improve compatibility with newer glibc systems; glibc and graphics drivers are not bundled in the AppImage.

```sh
bash installer/linux/build-appimage.sh
```

The output is `dist/linux/Hx6Zip-<version>-x86_64.AppImage`. Add execute permission if needed, then run it:

```sh
chmod +x dist/linux/Hx6Zip-*-x86_64.AppImage
./dist/linux/Hx6Zip-*-x86_64.AppImage
```

On Linux, Mesa software OpenGL rendering is used by default and may be slower than hardware acceleration. Enable hardware acceleration under Settings → Graphics and restart to apply it. If the window becomes transparent or blank, put `--software-opengl` before other arguments to temporarily use software rendering and turn the setting off:

```sh
./dist/linux/Hx6Zip-0.1.3-x86_64.AppImage --software-opengl
```

Software mode disables Vulkan and requires a Mesa software OpenGL driver.

The AppImage is portable by default and does not modify the system. Optionally install per-user context-menu and “Open With” integration (no root required; this copies the AppImage to `~/.local/opt/hx6zip/` and does not explicitly set a default application):

```sh
./dist/linux/Hx6Zip-0.1.3-x86_64.AppImage --install-desktop-integration
```

This creates Deepin menu configuration, Dolphin service menus, and Nautilus/Caja Scripts submenus. Whether the per-user Deepin menus are loaded depends on the file-manager version; use the DEB above for Deepin. The command also registers an “Open With” option, which may cause the system to select a different default. Menu labels use Simplified Chinese or English according to the system locale; rerun the install command after changing the system language to refresh them.

Remove the menu registrations and installed AppImage with:

```sh
~/.local/opt/hx6zip/Hx6Zip.AppImage --uninstall-desktop-integration
```

The AppImage does not include the Peony plugin. Runtime requires a compatible X11 or Wayland session, Vulkan/graphics drivers, the `xdg-desktop-portal` service for system dialogs, and FUSE 2 for AppImage execution (or use `--appimage-extract-and-run` when FUSE is unavailable). Compatibility is not guaranteed for every distribution, architecture, or desktop environment; Kylin requires testing on the target version and hardware. The current packaging script supports x86_64 only; ARM64 is not yet supported.

### macOS (development complete)

macOS development is complete, and a universal app and local installer can be built. Building and ZIP drag-out have been tested on an Apple Silicon Mac, and ZIP, 7z, and TAR have been tested for interoperability in both directions with the system bsdtar. ZIP and 7z have also passed interoperability tests with official 7-Zip 26.06. Encrypted ZIP reading, editing, and incorrect-password handling have been tested. Automated tests cover normal, solid, and encrypted RAR5 samples, as well as macOS-generated ISO/Joliet samples, including Chinese paths and skipped symbolic links; formats and scenarios not listed here still need separate verification.

This open-source project's macOS builds are not signed with an Apple developer certificate and are not notarized. The app uses an ad-hoc signature, which does not establish a developer identity; the installer and uninstaller packages are unsigned and may be blocked by macOS.

On a Mac with Xcode command line tools and Rust 1.93 or later, a universal app can be built with:

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
bash installer/macos/build.sh
open dist/macos/Hx6Zip.app
```

For a local performance-testing installer, first quit Hx6Zip if it is running
from the build directory, then run:

```sh
bash installer/macos/package-local.sh
```

The output is `dist/macos/Hx6Zip-<version>-macos-local.pkg`, which installs to
`/Applications/Hx6Zip.app` on the startup volume and requires administrator
authorization. Quit Hx6Zip before installing. It installs Finder quick actions
for the logged-in console user; installation fails if no user is logged in or
conflicting actions already exist. The app is ad-hoc signed; the installer is
unsigned and unnotarized and may be blocked by macOS. It is for local testing only.

The same command builds `dist/macos/Hx6Zip-<version>-macos-uninstall.pkg`.
Running it with administrator authorization removes `/Applications/Hx6Zip.app`
and the current console user's unmodified Hx6Zip quick actions, preserving user
settings and other users' actions. Quit the app first; uninstallation stops if
an action was modified or the app has a different identifier or invalid signature.
The uninstaller is also unsigned and unnotarized, for local testing only. Moving
the app to Trash does not remove quick actions.

Reading and extracting a Windows 7z self-extracting archive generated by official 7-Zip has been verified on Mac without executing the archive. To rerun this optional test, put official `7z` on `PATH` and set `HX6ZIP_7ZIP_SFX_MODULE` to the absolute path of the official `7zCon.sfx`:

```sh
HX6ZIP_7ZIP_SFX_MODULE=/path/to/7zCon.sfx cargo test --test sfx_archives real_7zip_sfx_is_read_without_executing_it -- --ignored
```

Creating and reading ZIP and 7z archives containing 100,001 directory entries each has also been verified.

Ordinary ZIP archives have been tested in both directions with macOS `ditto`, including Chinese paths and empty directories. On macOS, unflagged ZIP filenames from Unix systems are interpreted as UTF-8 when valid, for `ditto` compatibility; rare legacy CP437 names that also form valid UTF-8 may display differently.

In a `ditto` sample with a custom extended attribute, Hx6Zip extracts AppleDouble data under `__MACOSX` as ordinary files without restoring the attribute. Resource forks have not been tested. Ordinary files can be selected for extraction from a ZIP containing symbolic links, but selecting a link or its containing directory, or extracting the entire archive, still fails.

To install Finder quick actions manually (service registration has been verified, but invocation from Finder has not):

```sh
bash installer/macos/install-finder-actions.sh "/path/to/Hx6Zip.app"
```

Choose an Hx6Zip action from Finder's **Quick Actions** or **Services** menu. If the app moves, remove the previously installed Hx6Zip workflows from `~/Library/Services` before reinstalling; the installer does not overwrite different workflows with the same names.

Quick actions include Simplified Chinese and English name resources. A user confirmed the menu display on a Simplified Chinese Mac; other languages still need verification. Previously installed workflows must be removed and reinstalled to update the translations.

The app declares supported archive types for Finder's **Open With** without actively changing existing defaults. ZIP and 7z registration and unchanged existing defaults have been verified on one Mac; actual Finder open events still need verification. Multiple selections and requests while a window is busy launch additional Hx6Zip instances.

Automated tests cover open events queued before window creation and quick-action arguments and errors with a mocked launcher; they do not replace testing in Finder itself.

Drag-out uses macOS file promises: selected files and folders are extracted only after the drop, with password prompts when needed. The destination app must support file promises, and existing targets are not overwritten. Keep Hx6Zip open during the operation; safe mode may create temporary transaction files near the destination. ZIP files, empty folders, drag cancellation, and Finder's handling of name collisions have been tested preliminarily on an Apple Silicon Mac.

On a Mac, check single and multiple files, folders and empty folders, encrypted archives, drag cancellation, and preservation of existing targets.

Multiple ZIP files are fulfilled using up to four concurrent promises. Folders and other formats are processed sequentially; solid archives may require repeated decoding. On a Mac, compare serial and parallel internal throughput for the same input with the following command. It excludes Finder drag overhead and is not a comparison with Keka:

```sh
cargo test --release --bin hx6zip compare_zip_promise_concurrency -- --ignored --nocapture
```
