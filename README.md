# Lore Desktop (GPUI)

基于 **GPUI**（`gpui-kit` / Zed GPUI 引擎）为 Epic Games [Lore](https://github.com/EpicGames/lore) 打造的桌面版本控制客户端，交互体验类似 Git GUI 工具。

## 功能特性

- **添加本地仓库**：选择已初始化 Lore（包含 `.lore` 目录）的文件夹加入管理列表，支持原生文件夹选择对话框（`xdg-portal`）或手动输入路径；选择子目录时自动向上查找 `.lore` 根目录。仓库列表持久化保存在 `~/.config/lore-ui/state.json`。
- **Clone 远程仓库**：可视化填写 `lore://...` 地址、本地父目录、本地目录名（可留空自动推断）及 `--use-shared-store` 共享存储选项，后台执行并实时显示进度条与日志，完成后自动加入仓库列表并切换过去。
- **更改管理（Stage / Unstage）**：
  - 点击文件行查看右侧统一 Diff 补丁（彩色高亮新增/删除行）。
  - 点击行末 `+` 暂存单文件，点击已暂存区行末 `-` 取消暂存单文件。
  - 支持“全部暂存”（`lore stage --scan .`）、“全部取消暂存”（`lore unstage` 批量）与“放弃修改”（`lore reset <path>`，带二次确认）。
  - 顶部文件筛选框支持按路径过滤。
- **Commit / Push / Sync**：
  - 提交说明多行输入框、Commit 按钮、提交后自动 Push 勾选项。
  - 自动识别本地无远程仓库 `lore commit` 提交成功但后置鉴权阶段返回 111 的特殊情况（已实测并修正）。
  - 顶部提供 **Sync / 拉取**（`lore sync`）、**同步指定版本…**（支持分支名、`branch@number`、hash、`--reset`）与 **Push** 按钮，实时显示领先/落后远端数量（`↑` / `↓`）。
- **分支管理**：
  - 侧边栏列出本地分支并标记当前分支，点击分支名切换分支（若存在未清理的 staged 状态会给出明确错误提示）。
  - 顶部“新建分支”或侧边栏 `+` 弹窗创建新分支，可选择创建后自动切换。
  - 顶部 `main ▾` 下拉框快速切换分支。
- **历史记录（History）**：展示最近 80 条修订版本（编号、短哈希、提交说明、时间、HEAD 标记、分支过滤），点击任意版本查看变更文件列表与文件级 Diff，支持一键 **Sync 到此版本**、复制 Hash。
- **终端日志与任务控制**：底部可展开/收起的日志面板实时显示执行的 `lore` 命令、进度与错误详情；长任务进行中提供“取消任务”按钮（终止后台 `lore` 子进程）。
- **文件监听与本地/远端解耦刷新**：跨平台监听工作区文件变更（`notify`：Windows `ReadDirectoryChangesW` / macOS FSEvents / Linux inotify，自动忽略 `.lore`/`.git` 内部目录与 symlink/junction），防抖约 0.45 秒后用本地离线扫描 `lore status --scan --offline --no-block --check-dirty` 刷新文件列表；远端 ahead/behind 计数用独立的轻量 `lore status --revision-only --no-block`（15 秒超时，30 秒节流）后台更新，不拖慢本地文件显示；8 秒低频兜底轮询覆盖外部切分支/外部提交等纯仓库状态变化，遇锁占用（`--no-block` 退出码 55）自动保留旧状态稍后重试。
- **主题切换**：支持深色/浅色主题切换（点击底部状态栏右侧切换）。

## Windows 版本编译

已内置 Windows 无黑框与图标支持：
- `src/main.rs` 开启 `#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]`，双击 `lore-ui.exe` 不会弹出黑色控制台窗口。
- 所有调用 `lore.exe` 的地方（主命令和 `-V` 版本检测）都加上了 `CREATE_NO_WINDOW`（`0x08000000`）标志（见 `src/lore.rs` 的 `configure_child_command`），运行 `status`、`stage`、`commit`、`push` 等命令时**不会闪出命令行黑框**。
- 图标通过 `build.rs` 编译 `assets/icon.rc` 嵌入 `.exe`（图标资源 ID 为 1，GPUI Windows 后端会自动将其用作窗口与任务栏图标，文件资源管理器中也显示该图标）。

### 在 Windows 本机编译（推荐）

安装 Visual Studio Build Tools（含 C++ 工具链与 Windows 10/11 SDK，自带 `fxc.exe`）和 Rust（MSVC 工具链）：

```powershell
cargo build --release
# 输出: target\release\lore-ui.exe
```

注意：在 Windows 上运行的目标机器需要安装 Epic Games 的 `lore.exe` 并加入 `PATH`（或在应用内“设置”里指定 `lore.exe` 的完整路径，例如 `C:\Program Files\Lore\lore.exe`）。

### 在 Linux 上交叉编译 Windows 版本

项目内置了 `./scripts/build-windows.sh` 和针对 GPUI 交叉编译 bug 的补丁（`vendor/gpui-pre-windows`，已在 `Cargo.toml` 的 `[patch.crates-io]` 中指向它）：

- 自动检测并安装 `x86_64-pc-windows-gnu` target，配置 `mingw-w64` 链接器和 `windres`。
- 自动找到系统里的 Windows SDK（`fxc.exe` 和微软原版 `d3dcompiler_47.dll`），通过 Wine 调用原生 DLL 编译 GPUI 的 HLSL 着色器。

前置依赖：`mingw-w64`、`rustup`、`wine`，以及本机存在一份 Windows 10/11 SDK（脚本会自动在 `~/workspace`、`~/` 和 `/opt` 下搜索 `fxc.exe`）。

```bash
export GPUI_FXC_PATH=/path/to/fxc.exe  # 或 fxc 的 wine wrapper
cargo build --release --target x86_64-pc-windows-gnu
# 输出: target/x86_64-pc-windows-gnu/release/lore-ui.exe (约 19 MB)
```

## 编译与运行

前置要求：

1. 已安装 `lore` CLI 并位于 `PATH` 中（默认使用 `lore`，也可在应用右下角 ⚙ 设置中指定二进制绝对路径）。本项目已在 `lore 0.15.0+2910` 上验证。
2. Linux 桌面环境（X11 或 Wayland），构建依赖参考 GPUI 官方要求（本机需 `libx11`、`libxkbcommon`、`libxcb`、`libssl` 等开发库，以及 `xdg-desktop-portal` 用于目录选择对话框）。

```bash
# 构建 release 版本（已开启 strip + thin LTO，约 36 MB）
cargo build --release

# 可选：用 UPX(LZMA) 压缩可执行文件（压缩后约 9.6 MB）
# upx --best --lzma target/release/lore-ui

# 运行
./target/release/lore-ui

# 开发模式直接运行
cargo run

# 运行单元测试
cargo test
```

### 二进制体积说明

GPUI 的渲染引擎（`wgpu`/`naga`）、文本排版（`cosmic-text`/`swash`）和 `gpui-component` 组件库本身静态链接后体积较大，且 Linux 下会包含两个版本的 `zbus`（桌面通知与 `xdg-portal` 文件对话框各依赖一个主版本）。

本项目已做以下瘦身处理：
- Release profile 开启 `strip = true`、`lto = "thin"`、`codegen-units = 1`（约 36 MB）。
- 不内嵌全部 1830 个 Lucide 图标（`AllAssets` 约占 7 MB），改用 `src/assets.rs` 中的 `AppAssets`：默认图标包 + `assets/icons/` 下项目实际用到的 6 个额外图标。
- 可选运行 `./scripts/build-release.sh` 用系统自带的 `upx --best --lzma` 压缩，单文件可执行程序约 **9.6 MB**（首次冷启动解压耗时几十毫秒，功能完全一致）。如需纯未压缩版本直接 `cargo build --release` 即可。

程序支持常见的桌面缩放（HiDPI）；如使用非标准 GPU 驱动导致 EGL 警告，属于 GPUI 底层图形上下文初始化日志，不影响界面正常渲染。

## 快捷键与交互提示

- 弹窗打开后**自动聚焦输入框**，按 **Enter** 直接提交当前弹窗，按 **Esc** 或点击弹窗外灰色遮罩关闭弹窗。
- 左侧面板文件行：`+` / `-` 只暂存或取消暂存该文件；点击行其他位置预览 Diff。
- 如果切换分支失败并提示 `Unable to switch branch when there is a staged state`，这是 Lore 自身的约束：请先 Commit 或使用“全部取消暂存”清理暂存区。

## 代码结构

- `src/lore.rs`：调用 `lore --json -P --non-interactive` 子进程、流式解析 NDJSON 事件、进度转发、取消控制及仓库/分支/历史/Diff 查询封装。
- `src/model.rs`：领域模型（仓库状态、暂存/未暂存文件归类与父目录聚合去重、历史记录与 `metadata` 事件合并、补丁行分类）及单元测试。
- `src/store.rs`：本地配置文件持久化（`serde`）。
- `src/ui/`：GPUI 界面（侧边栏、更改/Diff、历史详情、底部终端与状态栏、模态弹窗与主窗口状态机）。
