# AGENT.md

面向开发者 / 维护者的技术说明。用户文档见 [README.md](README.md)。

## 仓库结构

```text
.
├─ src/                      Vue 3 前端
│  ├─ App.vue                应用壳、共享状态、扫描/搜索/命令编排
│  ├─ api.ts                 Tauri invoke 封装
│  ├─ types.ts               前后端共享 DTO 类型
│  ├─ components/            顶栏、侧栏、场景、列表、详情、设置、关于、对话框
│  ├─ utils/scenes.ts        场景分组、颜色、标题与详情文本工具
│  ├─ styles.css             Element Plus 主题变量与少量布局样式
│  ├─ main.ts                挂载入口与窗口显示兜底
│  └─ env.d.ts
├─ src-tauri/                Tauri / Rust 后端
│  ├─ src/
│  │  ├─ lib.rs              Tauri Builder、命令注册
│  │  ├─ api.rs              命令实现、DTO、状态、全局索引、备份
│  │  ├─ scan.rs             注册表 / 文件系统扫描、菜单模型、启用禁用、增删改
│  │  ├─ registry.rs         逻辑 HKCR 展开、64/32 位视图、注册表读写
│  │  ├─ scenes.rs           场景定义、选项卡、根路径
│  │  ├─ packaged.rs         Appx/MSIX packaged context menu 识别与 ApplicationId 开关
│  │  ├─ icons.rs            Win32 图标提取 + PNG data URL
│  │  ├─ winutil.rs          资源字符串、环境变量、命令解析、提权、Explorer 工具
│  │  └─ config.rs           设置持久化
│  ├─ Cargo.toml
│  ├─ tauri.conf.json
│  ├─ capabilities/default.json
│  └─ icons/
├─ scripts/tauri-msvc.ps1    MSVC 环境构建辅助脚本
├─ package.json
├─ vite.config.ts
├─ tsconfig.json
├─ index.html
└─ README.md
```

原 C# / WinForms 代码已从仓库移除，当前只有 Rust + Tauri 实现。

## 技术栈

- 后端：Rust stable，Tauri 2.13+，winreg 0.55，windows-sys 0.59，image / base64 / roxmltree / chrono。
- 前端：Vue 3.5，TypeScript 5.9，Vite 8，Element Plus 2.14，`@element-plus/icons-vue`。
- 渲染：Tauri WebView2。
- 目标：Windows 10 / Windows 11 x64。

### 启动与主题

窗口在 `tauri.conf.json` 中以 `visible: false` 创建，主题通过 `getSettings()` 读取并应用后，才由前端调用 `show()`；`index.html` 与 `main.ts` 还提供了首屏背景和 3 秒兜底显示，避免先闪白/闪错主题。切换主题时会同步写入 `localStorage('cmm-theme')`，供下一次首屏同步取用。

## 构建与开发

### 前置条件

- Windows 10/11
- Node.js 20+ 与 pnpm
- Rust stable
- WebView2 Runtime
- 推荐安装 Visual Studio Build Tools（Desktop development with C++）

### 标准命令（项目根目录）

```powershell
pnpm install
pnpm tauri dev
pnpm tauri build
```

### MSVC 辅助脚本

如果只有 Visual Studio Build Tools、没有从 Developer Command Prompt 启动，可使用：

```powershell
pnpm tauri:dev:msvc
pnpm tauri:build:msvc
```

脚本通过 `vswhere` 定位 MSVC，然后调用 `vcvars64.bat` 并执行 `pnpm tauri`。

### GNU 工具链（可选）

```powershell
rustup toolchain install stable-x86_64-pc-windows-gnu
$env:RUSTUP_TOOLCHAIN = 'stable-x86_64-pc-windows-gnu'
$env:PATH = '<MinGW bin>;' + $env:PATH
pnpm tauri build
```

GNU 链接阶段可能出现 `.rsrc merge failure: multiple non-default manifests` 警告，但不影响生成 exe；推荐使用 MSVC 做发行构建。

### 输出

```text
src-tauri/target/release/ContextMenuManagerRS.exe
src-tauri/target/release/bundle/nsis/ContextMenuManagerRS_0.1.0_x64-setup.exe
```

### GitHub Release

工作流：`.github/workflows/release.yml`

- 触发：推送 `v*` tag，或手动运行并填写 tag。
- 构建：`pnpm tauri build --no-bundle`。
- 发布：只上传 `src-tauri/target/release/ContextMenuManagerRS.exe`，自动生成 release notes。
- 不生成或上传 NSIS / MSI 安装包。

## 后端数据流

1. 前端启动时调用 `get_meta`、`get_settings`。
2. 选择场景后调用 `scan_scene(scene, options)`。
3. `scan::scan_scene` 返回 `ScanResult`；`api::scan_impl` 转成 `ItemDto[]` 并保存到 `AppState.items`，供后续命令按 UID 查找。
4. 修改操作（启用/禁用、改名、改命令、改图标、删除、新增）执行后重新扫描当前场景，返回 `CommandResult`（message + scan 数据），前端直接替换列表。
5. 全局搜索首次调用 `search_all` 时构建跨场景索引并缓存在 `AppState.index`；修改、设置变更、扫描选项变更会使索引失效。
6. 图标通过 `resolve_icons(hints)` 批量解析，后端缓存 PNG data URL，前端缓存到 `iconMap`。

## 场景扫描

### HKCR 展开

逻辑 `HKCR\<path>` 会展开为：

1. `HKCU\Software\Classes\<path>`（用户级，优先）
2. `HKLM\SOFTWARE\Classes\<path>`（64 位视图）
3. `HKLM\SOFTWARE\Classes\<path>`，访问时加 `KEY_WOW64_32KEY`（32 位视图）

`scan_32bit` 关闭时跳过 32 位视图。

### 桌面场景

`SceneId::Desktop` 默认同时扫描：

- `DesktopBackground`
- `Directory\Background`（受 `merge_desktop_background` 控制）

用于覆盖 NVIDIA / AMD / Intel 等驱动只注册目录背景菜单的情况。

### Windows 11 新旧菜单分类

`MenuItem.modern`：

- `ItemKind::Packaged` → `true`
- `kind == Shell` 且存在 `ExplorerCommandHandler` → `true`
- `kind == Shell` 且 DelegateExecute / CLSID 在 `HKCR\PackagedCom\ClassIndex\<CLSID>` 中存在 → `true`
- 其余传统 Shell / ShellEx / ShellNew / OpenWith / Rule 等 → `false`

前端使用 `modern`：

- 行标签：`Win11 新版` / `传统`
- 场景筛选器：`全部` / `Win11 新版` / `传统`
- 详情页标签
- 全局搜索同样支持筛选

Windows 版本检测通过 `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\CurrentBuildNumber >= 22000`，结果在 `MetaDto.windows11`。

## Packaged App 菜单

`packaged.rs` 扫描：

- `HKCR\PackagedCom\ClassIndex\<CLSID>\<PackageFullName>`
- `C:\Program Files\WindowsApps\<PackageFullName>\AppxManifest.xml`
- 清单中的 `desktop4:Extension Category="windows.fileExplorerContextMenus"`
- `desktop5:ItemType Type="..."` 与 `desktop5:Verb Clsid="..."`
- COM 服务器：`Package\<PackageFullName>\Class\<CLSID>` 与 `Server\<ServerId>`

识别结果会加入对应场景（如 `Directory\Background` 加入桌面/目录背景/显卡自检）。

显示名回退顺序：

1. 已知 AMD 包名 → `AMD Software: Adrenalin Edition`
2. `VisualElements DisplayName`
3. `Properties DisplayName`
4. `SurrogateServer DisplayName`
5. 应用 exe 文件名
6. 包短名

跳过 `ms-resource:` 资源字符串；图标优先使用包内 `Square44x44Logo`/`StoreLogo` PNG。

### Packaged 菜单启用/禁用

- 读取 `HKLM\SOFTWARE\Classes\PackagedCom\Package\<Package>\Class\<CLSID>\ServerId`
- 目标 Server 键：
  `HKLM\SOFTWARE\Classes\PackagedCom\Package\<Package>\Server\<ServerId>`
- 禁用：写入空字符串到 `ApplicationId`
- 启用：从 `%APPDATA%\ContextMenuManagerRS\packaged_backup.json` 恢复；若无备份，使用清单中的 `<Application Id>` 作为回退
- 需要管理员权限；修改后提示重启资源管理器
- 多个 CLSID 共享同一 Server 时，`ApplicationId` 的开关会影响该 Server 下的菜单

## 图标

`icons.rs` 优先级：

1. `Icon` 注册表值
2. CLSID `DefaultIcon`
3. `file_path`（DLL / EXE / PNG）
4. 命令程序
5. 按 `ItemKind` 回退到 `imageres.dll` 资源

实现：

- `SHDefExtractIconW` 提取 HICON
- `GetIconInfo` + `GetDIBits` 读取像素
- 处理 alpha / AND mask，BGRA → RGBA
- 48px 提取并编码 PNG data URL
- PNG 文件直接通过 `image` crate 解码
- 前端按 `iconKey` 缓存

## 注册表备份

命令：`backup_registry(uid?)`。

- `uid` 存在：导出选中项
- `uid` 为 `null`：导出当前场景所有项

导出目标来自 `MenuItem.sources` / `rules`（而不是 `display_path`），以便正确处理 32 位视图：

- 64 位：`HKLM\SOFTWARE\Classes\...`
- 32 位：同一个键路径 + `reg.exe /reg:32`
- HKCU / HKCR / PackagedCom 也有对应处理

备份目录：

```text
%APPDATA%\ContextMenuManagerRS\backups\<yyyyMMdd_HHmmss>_<scene>\
```

每个键一个 `.reg` 文件，另有 `manifest.txt` 记录文件与键的对应关系。前端完成后可打开备份目录。

## 命令列表

`src-tauri/src/api.rs` 中主要命令：

- `get_meta`, `get_status`, `get_settings`, `save_settings`
- `set_always_on_top`
- `scan_scene`, `search_all`, `resolve_icons`
- `toggle_item`, `delete_item`, `set_name`, `set_command`, `set_icon`
- `add_shell`, `add_shellex`, `add_new`, `add_open_with`
- `open_regedit`, `open_file_location`, `open_regedit_path`
- `open_send_to`, `open_winx`, `open_config_dir`, `open_path`
- `restart_explorer`, `elevate`, `open_url`
- `backup_registry`

## 前端说明

- 单页应用，无 Vue Router；通过 `scene` / `tab` 状态切换页面。
- 列表使用 `el-scrollbar` + 自定义行，保留图标、标签、开关与状态。
- “新增 / 工具”动作位于场景内容区顶部，不再放在详情面板。
- 详情面板只保留选中项操作与信息。
- 设置页使用 Element Plus 卡片与开关；主题切换通过 `html.dark` + Element Plus dark css vars。
- 剪贴板使用 `navigator.clipboard`。
- 窗口置顶通过 Rust 命令调用 `Window::set_always_on_top`。

## 配置

`%APPDATA%\ContextMenuManagerRS\config.ini`：

```ini
dark=1
show_file_path=1
hide_disabled=0
merge_desktop_background=1
scan_32bit=1
hide_sys_store_items=1
confirm_delete=1
always_on_top=0
graphics_only=0
```

打包应用备份：

```text
%APPDATA%\ContextMenuManagerRS\packaged_backup.json
```

## 故障排查

- `link.exe not found`：使用 `pnpm tauri:dev:msvc`，或从 “x64 Native Tools Command Prompt for VS” 运行。
- `failed to spawn ... pwsh.exe: 拒绝访问`（OpenCode 环境）：将 OpenCode shell 指向 `C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe`。
- GNU 链接警告 `.rsrc merge failure`：可忽略；发行版建议 MSVC。
- 打包菜单开关失败：确认以管理员身份运行，且包仍已安装。
- 修改后资源管理器未刷新：使用设置页“重启资源管理器”。
- 图标缺失：多数是处理器没有可用图标资源，回退图标为正常行为。

## 已知限制

- 打包应用菜单通过 `ApplicationId` 控制，可能受应用更新/重新注册影响。
- 部分显卡驱动菜单由驱动自身控制。
- 未逐项复刻上游 C# 项目的所有边缘场景。
- 全量全局搜索索引首次构建需要扫描所有常用场景，可能短暂耗时。

## AI 生成说明

本文件与项目实现均在 AI 辅助下生成/维护。进行注册表删除、权限提升或系统级修改前，请先审查代码并备份注册表。
