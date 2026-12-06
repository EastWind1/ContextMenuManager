use serde::{Deserialize, Serialize};

use crate::config::Settings;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tab {
    General,
    Type,
    Rules,
    About,
}

impl Tab {
    pub const ALL: [Tab; 4] = [Tab::General, Tab::Type, Tab::Rules, Tab::About];

    pub fn title(self) -> &'static str {
        match self {
            Tab::General => "常规",
            Tab::Type => "类型",
            Tab::Rules => "规则",
            Tab::About => "关于",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SceneId {
    // General
    File,
    Folder,
    Directory,
    Background,
    Desktop,
    Drive,
    AllObjects,
    Computer,
    RecycleBin,
    Library,
    New,
    SendTo,
    OpenWith,
    WinX,
    // Type
    LnkFile,
    UwpLnk,
    ExeFile,
    CustomExtension,
    PerceivedType,
    DirectoryType,
    UnknownType,
    MenuAnalysis,
    // Rules / tools
    DragDrop,
    CommandStore,
    CustomRegPath,
    DriverCheck,
    // About
    Settings,
    About,
}

#[derive(Clone, Copy, Debug)]
pub struct ShellRoot {
    pub path: &'static str,
    pub label: &'static str,
    /// Set for entries merged from Directory\Background into the Desktop scene.
    pub desktop_merge: bool,
}

impl ShellRoot {
    const fn new(path: &'static str, label: &'static str) -> Self {
        Self {
            path,
            label,
            desktop_merge: false,
        }
    }
    const fn desktop_merge(path: &'static str, label: &'static str) -> Self {
        Self {
            path,
            label,
            desktop_merge: true,
        }
    }
}

impl SceneId {
    pub fn tab(self) -> Tab {
        match self {
            SceneId::File
            | SceneId::Folder
            | SceneId::Directory
            | SceneId::Background
            | SceneId::Desktop
            | SceneId::Drive
            | SceneId::AllObjects
            | SceneId::Computer
            | SceneId::RecycleBin
            | SceneId::Library
            | SceneId::New
            | SceneId::SendTo
            | SceneId::OpenWith
            | SceneId::WinX => Tab::General,
            SceneId::LnkFile
            | SceneId::UwpLnk
            | SceneId::ExeFile
            | SceneId::CustomExtension
            | SceneId::PerceivedType
            | SceneId::DirectoryType
            | SceneId::UnknownType
            | SceneId::MenuAnalysis => Tab::Type,
            SceneId::DragDrop
            | SceneId::CommandStore
            | SceneId::CustomRegPath
            | SceneId::DriverCheck => Tab::Rules,
            SceneId::Settings | SceneId::About => Tab::About,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            SceneId::File => "文件",
            SceneId::Folder => "文件夹",
            SceneId::Directory => "目录",
            SceneId::Background => "目录背景",
            SceneId::Desktop => "桌面背景",
            SceneId::Drive => "磁盘分区",
            SceneId::AllObjects => "所有对象",
            SceneId::Computer => "此电脑",
            SceneId::RecycleBin => "回收站",
            SceneId::Library => "库",
            SceneId::New => "新建",
            SceneId::SendTo => "发送到",
            SceneId::OpenWith => "打开方式",
            SceneId::WinX => "WinX 菜单",
            SceneId::LnkFile => ".lnk 快捷方式",
            SceneId::UwpLnk => "UWP 应用",
            SceneId::ExeFile => ".exe 程序",
            SceneId::CustomExtension => "自定义扩展名",
            SceneId::PerceivedType => "感知类型",
            SceneId::DirectoryType => "目录类型",
            SceneId::UnknownType => "未知格式",
            SceneId::MenuAnalysis => "菜单分析",
            SceneId::DragDrop => "拖放处理",
            SceneId::CommandStore => "公共引用",
            SceneId::CustomRegPath => "自定义注册表路径",
            SceneId::DriverCheck => "显卡菜单自检",
            SceneId::Settings => "程序设置",
            SceneId::About => "关于",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            SceneId::File => "所有文件被右键单击时显示的菜单（HKCR\\*）",
            SceneId::Folder => "文件夹被右键单击时显示的菜单（HKCR\\Folder）",
            SceneId::Directory => "目录被右键单击时显示的菜单（HKCR\\Directory）",
            SceneId::Background => "文件夹空白处右键菜单（HKCR\\Directory\\Background）",
            SceneId::Desktop => {
                "桌面空白处右键菜单（HKCR\\DesktopBackground）。已同时扫描 Directory\\Background、HKCU/HKLM 以及 32/64 位注册表视图，用于修复 NVIDIA / AMD / Intel 显卡驱动菜单缺失问题。"
            }
            SceneId::Drive => "磁盘分区右键菜单（HKCR\\Drive）",
            SceneId::AllObjects => {
                "文件、文件夹和快捷方式共用的右键菜单（HKCR\\AllFilesystemObjects）"
            }
            SceneId::Computer => "“此电脑”图标右键菜单",
            SceneId::RecycleBin => "“回收站”图标右键菜单",
            SceneId::Library => "库及其背景的右键菜单",
            SceneId::New => "资源管理器“新建”子菜单中出现的文件类型",
            SceneId::SendTo => "“发送到”菜单中的快捷方式与规则",
            SceneId::OpenWith => "“打开方式”列表中注册的应用程序",
            SceneId::WinX => "Win+X 快捷菜单中的项目和分组",
            SceneId::LnkFile => "快捷方式文件右键菜单",
            SceneId::UwpLnk => "UWP 应用快捷方式右键菜单",
            SceneId::ExeFile => "可执行程序右键菜单",
            SceneId::CustomExtension => "选择一个扩展名，管理该类型文件的右键菜单",
            SceneId::PerceivedType => "按 Text / Image / Video 等感知类型管理右键菜单",
            SceneId::DirectoryType => "按 Document / Image / Video / Audio 目录类型管理右键菜单",
            SceneId::UnknownType => "没有关联打开方式的文件右键菜单",
            SceneId::MenuAnalysis => "输入文件或目录路径，分析它实际会使用哪些右键菜单",
            SceneId::DragDrop => "文件或文件夹拖放到目标上时使用的 ShellEx 处理器",
            SceneId::CommandStore => "Windows 公共 Shell 命令库（CommandStore\\shell）",
            SceneId::CustomRegPath => "直接输入任意注册表路径，按 Shell / ShellEx 规则浏览",
            SceneId::DriverCheck => {
                "汇总 DesktopBackground 与 Directory\\Background 下的全部 Shell / ShellEx 项（含 32/64 位和已禁用项），用于定位显卡驱动右键菜单。"
            }
            SceneId::Settings => "程序外观、扫描范围和资源管理器设置",
            SceneId::About => "版本信息、功能说明和原项目出处",
        }
    }

    pub fn tab_scenes(tab: Tab) -> &'static [SceneId] {
        match tab {
            Tab::General => &[
                SceneId::File,
                SceneId::Folder,
                SceneId::Directory,
                SceneId::Background,
                SceneId::Desktop,
                SceneId::Drive,
                SceneId::AllObjects,
                SceneId::Computer,
                SceneId::RecycleBin,
                SceneId::Library,
                SceneId::New,
                SceneId::SendTo,
                SceneId::OpenWith,
                SceneId::WinX,
            ],
            Tab::Type => &[
                SceneId::LnkFile,
                SceneId::UwpLnk,
                SceneId::ExeFile,
                SceneId::CustomExtension,
                SceneId::PerceivedType,
                SceneId::DirectoryType,
                SceneId::UnknownType,
                SceneId::MenuAnalysis,
            ],
            Tab::Rules => &[
                SceneId::DragDrop,
                SceneId::CommandStore,
                SceneId::CustomRegPath,
                SceneId::DriverCheck,
            ],
            Tab::About => &[SceneId::Settings, SceneId::About],
        }
    }

    pub fn starts_group(self) -> bool {
        matches!(
            self,
            SceneId::File
                | SceneId::Computer
                | SceneId::New
                | SceneId::LnkFile
                | SceneId::DragDrop
                | SceneId::Settings
        )
    }

    /// Root used when a new Shell item is created from this scene.
    pub fn primary_root(self) -> Option<&'static str> {
        Some(match self {
            SceneId::File => "*",
            SceneId::Folder => "Folder",
            SceneId::Directory => "Directory",
            SceneId::Background => "Directory\\Background",
            SceneId::Desktop => "DesktopBackground",
            SceneId::Drive => "Drive",
            SceneId::AllObjects => "AllFilesystemObjects",
            SceneId::Computer => "CLSID\\{20D04FE0-3AEA-1069-A2D8-08002B30309D}",
            SceneId::RecycleBin => "CLSID\\{645FF040-5081-101B-9F08-00AA002F954E}",
            SceneId::Library => "LibraryFolder",
            SceneId::UwpLnk => "Launcher.ImmersiveApplication",
            SceneId::ExeFile => "SystemFileAssociations\\.exe",
            SceneId::UnknownType => "Unknown",
            SceneId::DriverCheck => "DesktopBackground",
            SceneId::DragDrop
            | SceneId::CommandStore
            | SceneId::CustomRegPath
            | SceneId::LnkFile
            | SceneId::CustomExtension
            | SceneId::PerceivedType
            | SceneId::DirectoryType
            | SceneId::MenuAnalysis
            | SceneId::New
            | SceneId::SendTo
            | SceneId::OpenWith
            | SceneId::WinX
            | SceneId::Settings
            | SceneId::About => return None,
        })
    }

    pub fn uses_shell_ex(self) -> bool {
        !matches!(
            self,
            SceneId::New
                | SceneId::SendTo
                | SceneId::OpenWith
                | SceneId::WinX
                | SceneId::CommandStore
                | SceneId::MenuAnalysis
                | SceneId::Settings
                | SceneId::About
        )
    }

    /// Static `HKCR` scene roots.  Dynamic roots (file associations, custom
    /// paths) are supplied by the scanner.
    pub fn shell_roots(self, settings: &Settings) -> Vec<ShellRoot> {
        match self {
            SceneId::File => vec![ShellRoot::new("*", "文件")],
            SceneId::Folder => vec![ShellRoot::new("Folder", "文件夹")],
            SceneId::Directory => vec![ShellRoot::new("Directory", "目录")],
            SceneId::Background => {
                vec![ShellRoot::new("Directory\\Background", "目录背景")]
            }
            SceneId::Desktop => {
                let mut roots = vec![ShellRoot::new("DesktopBackground", "桌面背景")];
                if settings.merge_desktop_background {
                    roots.push(ShellRoot::desktop_merge(
                        "Directory\\Background",
                        "目录背景（桌面合并）",
                    ));
                }
                roots
            }
            SceneId::Drive => vec![ShellRoot::new("Drive", "磁盘分区")],
            SceneId::AllObjects => vec![ShellRoot::new("AllFilesystemObjects", "所有对象")],
            SceneId::Computer => vec![ShellRoot::new(
                "CLSID\\{20D04FE0-3AEA-1069-A2D8-08002B30309D}",
                "此电脑",
            )],
            SceneId::RecycleBin => vec![ShellRoot::new(
                "CLSID\\{645FF040-5081-101B-9F08-00AA002F954E}",
                "回收站",
            )],
            SceneId::Library => vec![
                ShellRoot::new("LibraryFolder", "库"),
                ShellRoot::new("LibraryFolder\\Background", "库背景"),
                ShellRoot::new("UserLibraryFolder", "用户库"),
            ],
            SceneId::UwpLnk => vec![ShellRoot::new("Launcher.ImmersiveApplication", "UWP 应用")],
            SceneId::ExeFile => vec![ShellRoot::new("SystemFileAssociations\\.exe", "可执行程序")],
            SceneId::UnknownType => vec![ShellRoot::new("Unknown", "未知格式")],
            SceneId::DragDrop => vec![
                ShellRoot::new("Folder", "文件夹拖放"),
                ShellRoot::new("Directory", "目录拖放"),
                ShellRoot::new("Drive", "磁盘拖放"),
                ShellRoot::new("AllFilesystemObjects", "所有对象拖放"),
            ],
            SceneId::DriverCheck => {
                let mut roots = vec![ShellRoot::new("DesktopBackground", "DesktopBackground")];
                roots.push(ShellRoot::desktop_merge(
                    "Directory\\Background",
                    "Directory\\Background",
                ));
                roots
            }
            SceneId::LnkFile
            | SceneId::CustomExtension
            | SceneId::PerceivedType
            | SceneId::DirectoryType
            | SceneId::CommandStore
            | SceneId::CustomRegPath
            | SceneId::MenuAnalysis
            | SceneId::New
            | SceneId::SendTo
            | SceneId::OpenWith
            | SceneId::WinX
            | SceneId::Settings
            | SceneId::About => Vec::new(),
        }
    }
}
