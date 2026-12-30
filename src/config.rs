//! TOML 配置读取（M5-1）。
//!
//! 配置缺失时使用默认值（不报错退出，ACCEPTANCE §7）；语法错误返回可理解
//! 提示（状态栏展示，不 panic）。基本选项在 M5-2 生效。

use serde::Deserialize;
use std::path::PathBuf;

/// 用户配置。TOML 字段缺省时逐项回退默认值（`#[serde(default)]`）。
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    /// 显示以 `.` 开头的隐藏文件（默认不显示）。
    pub show_hidden: bool,
    /// 目录排在文件之前（默认开）。
    #[serde(default = "default_true")]
    pub sort_dirs_first: bool,
    /// 排序时不区分大小写（默认开）。
    #[serde(default = "default_true")]
    pub ignore_case_sort: bool,
    /// M18-4：界面行为选项（[ui] 表）。
    #[serde(default)]
    pub ui: UiConfig,
    /// M23-4：frecency 选项（[frecency] 表）。
    #[serde(default)]
    pub frecency: FrecencyConfig,
    /// M25-4：归档创建选项（[archive] 表）。
    #[serde(default)]
    pub archive: ArchiveConfig,
    /// M27-3：预览选项（[preview] 表——PDF 图像页数/展示优先级）。
    #[serde(default)]
    pub preview: PreviewConfig,
    /// M70：git 写操作选项（[git] 表）。
    #[serde(default)]
    pub git: GitConfig,
    /// M36-5：传输选项（[transfer] 表——冲突策略）。
    #[serde(default)]
    pub transfer: TransferConfig,
    /// AUDIT-7：[opener] 表——命名 opener 定义（run/block/desc）。
    #[serde(default)]
    pub opener: std::collections::BTreeMap<String, crate::opener::OpenerDef>,
    /// AUDIT-7：[open] 表——打开规则分层（prepend/append/rules）。
    #[serde(default)]
    pub open: crate::opener::OpenLayers,
    /// AUDIT-6：[keymap] 表——键位解析选项（多键序列超时）。
    #[serde(default)]
    pub keymap: KeymapConfig,
    /// FIX-9：Normal 模式自动切换输入法。
    #[serde(default)]
    pub ime: ImeConfig,
    /// M50：命令补全/变量展开选项（[command] 表）。
    #[serde(default)]
    pub command: CommandConfig,
    /// M98-2：[commands] 用户命令注册表（名称 → shell 模板）。
    #[serde(default)]
    pub commands: std::collections::BTreeMap<String, String>,
    /// M98-2：[hooks] 事件钩子（事件名 → shell 模板，stdin 为 JSON）。
    #[serde(default)]
    pub hooks: std::collections::BTreeMap<String, String>,
    /// M98-3：pre 钩子失败是否取消操作（默认 false = 仅记录失败）。
    #[serde(default)]
    pub hook_abort: bool,
    /// M98-2：配置包（相对配置目录的 TOML 片段，按序深合并）。
    #[serde(default)]
    pub packs: Vec<String>,
    /// TUTOR-ANIM：[tutor] 表——向导进度区动画开关。
    #[serde(default)]
    pub tutor: TutorConfig,
}

/// IME-FOCUS-2：`[ime] probe` 的周期探测策略。
#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ImeProbe {
    /// 默认：确认 rvifm 所在终端是焦点窗口时才做后台周期强制。
    #[default]
    Focused,
    /// 旧行为：周期探测总是强制切英文。
    Always,
    /// 关闭周期探测；模式边界切换（进入 Normal / 输入态等）保留。
    Off,
}

/// FIX-9：[ime] 输入法切换选项；默认仅 Linux 开启自动检测。
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ImeConfig {
    pub enabled: bool,
    /// IBus 没有独立 ASCII 状态时使用的英文引擎标识。
    pub ibus_english_engine: String,
    /// IME-FOCUS-2：周期探测策略（默认 `focused`）。
    #[serde(default)]
    pub probe: ImeProbe,
}

impl Default for ImeConfig {
    fn default() -> Self {
        Self {
            enabled: cfg!(target_os = "linux"),
            ibus_english_engine: "xkb:us::eng".to_owned(),
            probe: ImeProbe::Focused,
        }
    }
}

/// M25-4：[archive] 表——归档后校验文件类型（md5 默认 / sha256 / none）。
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ArchiveConfig {
    pub checksum: String,
    /// IDX-3：归档索引缓存开关（默认开；false 时索引仅存内存不落盘）。
    #[serde(default = "default_true")]
    pub index_cache: bool,
    /// IDX-8：浏览目录时后台预热流式归档索引（默认关——避免浏览大目录
    /// 时持续后台 IO；仅首次 VFS 打开 / w 预览触发索引）。
    #[serde(default)]
    pub preindex_on_browse: bool,
}

impl Default for ArchiveConfig {
    fn default() -> Self {
        Self {
            checksum: "md5".to_owned(),
            index_cache: true,
            preindex_on_browse: false,
        }
    }
}

/// TUTOR-ANIM：[tutor] 表——向导进度区动画开关。
/// `animation`：true（默认）= 境界徽章条背景呼吸 + 文字 shimmer；
///              false = 徽章条静态（仍按背景亮度选黑/白前景，无闪烁、零计算）。
/// `animation_tick_ms`：动画帧间隔（默认 100ms；Termux 等慢终端可调至 150–200）。
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct TutorConfig {
    pub animation: bool,
    pub animation_tick_ms: u64,
}

impl Default for TutorConfig {
    fn default() -> Self {
        Self {
            animation: true,
            animation_tick_ms: 100,
        }
    }
}

/// M27-3：[preview] 表——PDF 图像预览配置。
/// `pdf_image_pages`：0=关闭，1=第 1 页（默认），2=前两页（预览区上下排列）。
/// `pdf_prefer_image`：true = 文本提取先行后仍优先展示图像（展示优先级，
/// 探测顺序不跳过文本提取——AGENTS §5.5）；false = 仅文本层不足
/// （NeedsVisual）时走图像。
/// M50：[command] 表——命令补全数据源与变量引号策略。
/// 注意：`[command]` 同时是键位模式表（prepend/append/keymap），本表只用新键名，
/// 解析器会忽略未知键，二者互不冲突。
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct CommandConfig {
    /// 开启时 `%d/%f/%F/%D` 展开值自动加双引号（默认 false，对齐 vifm 裸变量）。
    pub quote_expansion: bool,
    /// 是否读取 shell 历史文件补全外部命令（默认开）。
    pub scan_shell_history: bool,
}

impl Default for CommandConfig {
    fn default() -> Self {
        Self {
            quote_expansion: false,
            scan_shell_history: true,
        }
    }
}

/// M70：git 选项（`[git]` 表）。
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct GitConfig {
    /// 破坏性操作（discard / amend / hunk discard）是否弹确认，默认开。
    pub confirm_destructive: bool,
    /// M82：diff 上下文行数（默认 1，即 -U1）。
    pub diff_context: u32,
    /// M93-6：实验性 hunk 丢弃默认关闭；显式开启后方可用 D 键。
    pub hunk_discard: bool,
}

impl Default for GitConfig {
    fn default() -> Self {
        Self {
            confirm_destructive: true,
            diff_context: 1,
            hunk_discard: false,
        }
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct PreviewConfig {
    pub pdf_image_pages: u32,
    pub pdf_prefer_image: bool,
    /// M48-7：可选外部列目录工具（None = 内置 VFS）。按归档类型自动选择：
    /// zip→`unzip -Z1`、tar→`tar -tf`、7z/rar→`7z l -ba`、deb→`bsdtar -tf`。
    /// 仅用于加速大归档的成员列表预览，不写归档、不经 shell。
    pub archive_external_listing: bool,
    /// M49-3：true（默认）= frecency/`:view` 预览固定右侧；false = 动态对侧。
    pub fixed_side: bool,
    /// M61：超过该字节数的本地文本文件改用 mmap 视口读取（默认 1 MiB）。
    pub virtual_text_threshold: u64,
    /// M76：frecency 面板默认不渲染预览，`w` 显式开启。
    pub frecency_preview: bool,
    /// M85：图片后台预缩放的最长边（默认 1600，贴近本机 vifm 的 1600 上限）。
    pub image_max_side: u32,
    /// M85：启动时是否查询原生图片协议；false 直接用 halfblocks（零等待）。
    /// 任一来源关闭即禁用（配置或环境变量 `RVIFM_IMAGE_PROTOCOL_QUERY=0/false/off`）。
    pub image_protocol_query: bool,
    /// M97：`.md` 走完整 Markdown 渲染；false 回退纯文本近似预览。
    pub markdown_render: bool,
    /// FIX-LONG-LINE-WRAP-1：超长单行默认软换行显示（对齐 vim/viewer）；
    /// false 关闭并回到水平窗口模式。
    #[serde(default = "default_wrap_lines")]
    pub wrap_lines: bool,
    /// M98-2：外部预览 provider（glob → shell 命令，stdout 作为预览行）。
    #[serde(default)]
    pub providers: std::collections::BTreeMap<String, String>,
}

fn default_wrap_lines() -> bool {
    true
}

impl Default for PreviewConfig {
    fn default() -> Self {
        Self {
            pdf_image_pages: 1,
            pdf_prefer_image: true,
            archive_external_listing: true,
            fixed_side: false,
            virtual_text_threshold: 1024 * 1024,
            frecency_preview: false,
            image_max_side: 1600,
            image_protocol_query: true,
            markdown_render: true,
            wrap_lines: true,
            providers: std::collections::BTreeMap::new(),
        }
    }
}

/// M23-4：[frecency] 表——record 忽略模式（命中路径不写入事件）。
/// M23-5：per-topic λ 与容量上限（None = 默认 0.01/0.01/0.005 与 1500）。
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(default)]
pub struct FrecencyConfig {
    /// glob 模式列表（如 `*/.git`、`*/node_modules/*`）；命中静默跳过。
    pub ignore_patterns: Vec<String>,
    /// per-topic 衰减系数。
    pub lambda_dir: Option<f64>,
    pub lambda_file: Option<f64>,
    pub lambda_unified: Option<f64>,
    /// M30-1：cmd topic 衰减速率（缺省 0.01）。
    pub lambda_cmd: Option<f64>,
    /// 容量上限（M23-3 清理阈值）。
    pub max_entries: Option<usize>,
    /// UX-FIX-1218：外部 `rvifm pick`/`list --interactive` 初次打开是否
    /// 显示右侧预览（默认开启；`false` 恢复旧的手动 `w` 开启行为）。
    #[serde(default = "default_true")]
    pub pick_preview: bool,
}

impl Default for FrecencyConfig {
    fn default() -> Self {
        Self {
            ignore_patterns: Vec::new(),
            lambda_dir: None,
            lambda_file: None,
            lambda_unified: None,
            lambda_cmd: None,
            max_entries: None,
            pick_preview: true,
        }
    }
}

/// M18-4：[ui] 表——外部命令/shell 在新终端窗口执行（检测 $TMUX/$STY；
/// 默认开；false = 始终当前 pane）。
/// `attrs_column`（M21-E1）：文件列表显示大小/修改时间列，默认开；
/// 窄终端自动隐藏（文件名优先）。
/// `session_restore`（M25-1）：退出保存/启动恢复会话（tabs），默认开；
/// false = 不读不写。
/// `git_column`（M25-5）：文件列表 git 状态字符列，默认开；非仓库隐藏。
/// `theme`（AUDIT-13；M34-1 默认 `gruvbox-dark`）：opaline 内置主题名或
/// 用户主题文件名；None = 不激活（图标默认 Dark、样式走 16 色回退）。
/// `pane_borders`（M27-2）：true = 旧整框边框外观；false（默认）= vifm
/// 风格布局（无整框、pane 顶部路径行 TopLine/TopLineSel、间隔列分隔线）。
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct UiConfig {
    #[serde(default = "default_true")]
    pub terminal_in_new_window: bool,
    /// M54 ZKEY-4：视口定位 zt/zb 的上下留白（默认 0）。
    pub scrolloff: usize,
    #[serde(default = "default_true")]
    pub attrs_column: bool,
    #[serde(default = "default_true")]
    pub session_restore: bool,
    #[serde(default = "default_true")]
    pub git_column: bool,
    pub theme: Option<String>,
    pub pane_borders: bool,
    /// M45-1d（`[ui] pane_separator`，默认 false）：双 pane 间是否绘制 `│`
    /// 分隔列；false = 不显示（vifm 对齐默认），true = 恢复 M27-2 分隔线。
    pub pane_separator: bool,
    /// M39-6：主区布局（`layout = single|dual|preview-right|preview-bottom`；
    /// None/未知 = dual 缺省）。
    pub layout: Option<String>,
    /// M46-7：`:help` 在 tmux/screen 新窗口打开（默认开）；无复用器或关闭时
    /// 回退应用内不透明帮助覆盖层。
    #[serde(default = "default_true")]
    pub help_in_new_window: bool,
    /// M98-2：外部 statusline 生成器（shell 命令，stdout 为状态栏文本）。
    #[serde(default)]
    pub statusline_cmd: Option<String>,
    /// M99：窄屏阈值（列数），低于此宽度强制单栏；0 = 禁用自动回退。
    /// 缺省（旧配置缺字段）必须回落 80，不能取 u16 的 0 默认值。
    #[serde(default = "default_narrow_threshold")]
    pub narrow_threshold: u16,
    /// M99：窄屏列表密度（filename | detail）。
    #[serde(default = "default_narrow_list_mode")]
    pub narrow_list_mode: String,
    /// M99：关闭 devicons glyph，改用纯文本标记（无 Nerd Font 时）。
    #[serde(default = "default_true")]
    pub icons: bool,
    /// M92-2：懒加载属性——目录首屏只取名称/类型，size/mtime 按可见行补齐。
    #[serde(default = "default_true")]
    pub lazy_attrs: bool,
    /// M126-5：鼠标捕获开关——false 时启动及外部命令恢复后均不启用捕获，
    /// rvifm 不处理鼠标事件，终端原生选择生效。
    #[serde(default = "default_true")]
    pub mouse_capture: bool,
    /// LIST-CURSOR-1/PREVIEW-LOADING：UI 动画开关（spinner/shimmer 等）；false 或
    /// NO_COLOR 时降级为静态提示。
    #[serde(default = "default_true")]
    pub animations: bool,
    /// PREVIEW-DEBOUNCE：光标移动/点击后预览触发防抖（毫秒，默认 100）。
    #[serde(default = "default_preview_debounce_ms")]
    pub preview_debounce_ms: u64,
    /// CMD-EXT-1/IME-ZOOM-1：进入命令模式（`:`）自动切英文、退出恢复原输入法状态。
    /// 默认 true（折中方案）：仅进入边界切一次，命令模式不参与 1s 周期兜底，
    /// 中文用户可在命令模式内自行切中文而不被周期打断。
    /// 复用 `[ime]` 后端；工具不可用静默降级，不阻塞命令模式。显式 false 可关闭。
    #[serde(default = "default_true")]
    pub command_mode_force_ascii: bool,
    /// DOCKER-UI-3（§10.3）：容器列表 `yc` 复制完整 64 位 ID（false=默认短 ID）。
    #[serde(default)]
    pub docker_full_id: bool,
    /// I18N-RT-1：`[ui] language` 界面语言（如 `"zh-CN"` / `"en-US"`）。
    /// `None` = 未显式配置，启动按 `LANG`/`LC_ALL` 推断，推断失败回退 `"zh-CN"`。
    #[serde(default)]
    pub language: Option<String>,
}

/// M39-6：主区布局模式——`[ui] layout`。
/// - Single：单栏（列表全宽；view 模式查看器占全宽）；
/// - Dual（缺省）：双栏（查看器按焦点占对侧，M34-4）；
/// - PreviewRight：view 模式查看器恒在右半；
/// - PreviewBottom：view 模式查看器占下半全宽（列表上半双栏）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LayoutMode {
    #[default]
    Dual,
    Single,
    PreviewRight,
    PreviewBottom,
}

impl LayoutMode {
    /// 解析配置串（非法值回落 dual）。
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "single" => Some(Self::Single),
            "dual" => Some(Self::Dual),
            "preview-right" => Some(Self::PreviewRight),
            "preview-bottom" => Some(Self::PreviewBottom),
            _ => None,
        }
    }

    /// NARROW-LAYOUT：写回 `[ui] layout` 的规范配置串。
    pub fn as_config_str(self) -> &'static str {
        match self {
            Self::Single => "single",
            Self::Dual => "dual",
            Self::PreviewRight => "preview-right",
            Self::PreviewBottom => "preview-bottom",
        }
    }
}

impl UiConfig {
    /// M39-6：布局模式（None/未知回落 Dual）。
    pub fn layout(&self) -> LayoutMode {
        self.layout
            .as_deref()
            .and_then(LayoutMode::parse)
            .unwrap_or_default()
    }

    /// I18N-RT-1：未配置语言时的默认回退值（中文为默认与唯一事实源）。
    pub fn language_or_default(&self) -> &str {
        self.language.as_deref().unwrap_or("zh-CN")
    }
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            terminal_in_new_window: true,
            scrolloff: 0,
            attrs_column: true,
            session_restore: true,
            git_column: true,
            // M34-1：默认主题 gruvbox-dark（视觉等价 vifm gruvbox；显式配置覆盖）。
            theme: Some("gruvbox-dark".to_string()),
            pane_borders: false,
            pane_separator: false,
            layout: None,
            help_in_new_window: true,
            statusline_cmd: None,
            narrow_threshold: 80,
            narrow_list_mode: "filename".to_owned(),
            icons: true,
            lazy_attrs: true,
            mouse_capture: true,
            animations: true,
            preview_debounce_ms: 100,
            command_mode_force_ascii: true,
            docker_full_id: false,
            language: None,
        }
    }
}

/// AUDIT-6：[keymap] 表——多键序列待决超时（毫秒）。超时清空待决 seq，
/// 后续按键按全新序列解析（不被旧前缀吞掉）。
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct KeymapConfig {
    pub seq_timeout_ms: u64,
}

/// M36-5：传输选项（[transfer] 表——冲突策略）。
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct TransferConfig {
    /// 冲突策略：ask（缺省）/overwrite/skip/rename/newer。
    pub conflict_policy: String,
    /// M36-7：粘贴入队（原始设计=true 时多选传输排队顺序执行；
    /// 当前 transfer_queue / transfer_tx / transfer_rx 通道已建但 worker
    /// 未消费——M103 半成品，待后续里程碑补齐。queue=true 当前等同 false，
    /// 所有传输同步直执行）。
    pub queue: bool,
    /// M91-5：单次整文件读入的内存上限（字节），超限拒绝并降级为重试队列项。
    pub max_in_memory_bytes: u64,
}

impl Default for TransferConfig {
    fn default() -> Self {
        Self {
            conflict_policy: "ask".to_owned(),
            queue: false,
            max_in_memory_bytes: 64 * 1024 * 1024,
        }
    }
}

impl Default for KeymapConfig {
    fn default() -> Self {
        Self {
            seq_timeout_ms: 500,
        }
    }
}

// M78-1：内建文本打开规则——删除配置/旧配置缺表时仍让文本走 vim；
// 系统 opener 仍是最终回退（AGENTS §5.5）。
fn default_opener() -> std::collections::BTreeMap<String, crate::opener::OpenerDef> {
    let mut map = std::collections::BTreeMap::new();
    map.insert(
        "edit_text".to_owned(),
        crate::opener::OpenerDef {
            run: "vim %s".to_owned(),
            block: true,
            desc: Some("编辑文本".to_owned()),
        },
    );
    map
}

fn default_open_layers() -> crate::opener::OpenLayers {
    crate::opener::OpenLayers {
        append_rules: vec![crate::opener::OpenRule {
            mime: Some("text/*".to_owned()),
            name: None,
            use_rules: vec!["edit_text".to_owned(), "open".to_owned()],
        }],
        ..crate::opener::OpenLayers::default()
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            show_hidden: false,
            sort_dirs_first: true,
            ignore_case_sort: true,
            ui: UiConfig::default(),
            frecency: FrecencyConfig::default(),
            archive: ArchiveConfig::default(),
            preview: PreviewConfig::default(),
            git: GitConfig::default(),
            transfer: TransferConfig::default(),
            opener: default_opener(),
            open: default_open_layers(),
            keymap: KeymapConfig::default(),
            ime: ImeConfig::default(),
            command: CommandConfig::default(),
            commands: std::collections::BTreeMap::new(),
            hooks: std::collections::BTreeMap::new(),
            hook_abort: false,
            packs: Vec::new(),
            tutor: TutorConfig::default(),
        }
    }
}

/// 用户配置文件路径：Windows `%APPDATA%\rvifm\config.toml`；
/// Unix `$XDG_CONFIG_HOME/rvifm/config.toml`，缺省 `~/.config/rvifm/config.toml`。
pub fn config_path() -> PathBuf {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(|| PathBuf::from("."))
    };
    base.join("rvifm").join("config.toml")
}

/// M46-6：首次启动写入的默认配置与示例模板（随二进制内嵌，零外部依赖）。
pub(crate) const DEFAULT_CONFIG_TEMPLATE: &str = include_str!("../assets/config.default.toml");
const KEYMAP_EXAMPLE_TEMPLATE: &str = include_str!("../assets/keymap.example.toml");
const OPENER_EXAMPLE_TEMPLATE: &str = include_str!("../assets/opener.example.toml");

/// M46-6：在给定配置文件路径所在目录生成默认配置与键位/opener 示例。
///
/// 只写缺失的文件——已存在的 `config.toml` 绝不覆盖（用户修改是事实来源）。
/// 目录不存在则创建；任何 IO 失败静默降级（不影响 TUI 启动）。接受路径参数
/// 以便测试隔离，避免 `cargo test` 污染真实配置目录（AUDIT-14）。
pub fn ensure_default_config_at(config_file: &std::path::Path) {
    let Some(parent) = config_file.parent() else {
        return;
    };
    if std::fs::create_dir_all(parent).is_err() {
        return;
    }
    if !config_file.exists() {
        let _ = std::fs::write(config_file, DEFAULT_CONFIG_TEMPLATE);
    }
    for (name, body) in [
        ("keymap.example.toml", KEYMAP_EXAMPLE_TEMPLATE),
        ("opener.example.toml", OPENER_EXAMPLE_TEMPLATE),
    ] {
        let path = parent.join(name);
        if !path.exists() {
            let _ = std::fs::write(path, body);
        }
    }
}

/// 按平台默认位置生成配置（TUI 启动钩子用；不改变 `load_from` 的测试语义）。
pub fn ensure_default_config() {
    ensure_default_config_at(&config_path());
}

/// 数据目录（frecency 数据库与降级文件）：Windows `%LOCALAPPDATA%\rvifm`；
/// Unix `$XDG_DATA_HOME/rvifm`，缺省 `~/.local/share/rvifm`（M8-3）。
pub fn data_dir() -> PathBuf {
    let base = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share"))
            })
            .unwrap_or_else(|| PathBuf::from("."))
    };
    base.join("rvifm")
}

/// frecency 存储目录（FIX-FRECENCY-DEV-1）：`RVIFM_DATA_DIR` 显式覆盖优先；
/// debug 构建默认隔离到 `rvifm-dev`，release 仍为生产 `rvifm`，避免多实例/多 Agent
/// 并发争用同一个 redb 独占锁（`Database already open. Cannot acquire lock.`）。
pub fn frecency_data_dir() -> PathBuf {
    let override_dir = std::env::var_os("RVIFM_DATA_DIR");
    frecency_data_dir_from(data_dir(), cfg!(debug_assertions), override_dir.as_deref())
}

/// 纯函数便于测试隔离（不读宿主环境变量）。
fn frecency_data_dir_from(
    base: PathBuf,
    debug: bool,
    override_dir: Option<&std::ffi::OsStr>,
) -> PathBuf {
    if let Some(dir) = override_dir.filter(|d| !d.to_string_lossy().is_empty()) {
        return PathBuf::from(dir);
    }
    if debug {
        base.with_file_name("rvifm-dev")
    } else {
        base
    }
}

/// frecency 数据库文件路径（M8-3；开发构建走 `frecency_data_dir()`）。
pub fn frecency_db_path() -> PathBuf {
    frecency_data_dir().join("frecency.redb")
}

/// M19-4：`~/.ssh/config` 路径（远端别名来源）。
pub fn ssh_config_path() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".ssh").join("config")
}

/// M22-2：`~/.ssh/known_hosts` 路径（主机密钥校验）。
pub fn known_hosts_path() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".ssh").join("known_hosts")
}

/// M45-3a：把 toml 多行错误压成单行（状态栏只有一行，多行会只剩首行）。
/// 保留「TOML parse error at line/column」与最后一行具体原因（如
/// `invalid type: string "nvim %s", expected struct OpenerDef`），丢弃
/// `|` 缩进与 `^^^` 指示行。
fn compact_toml_error(raw: &str) -> String {
    let lines: Vec<&str> = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('^') && !l.starts_with('|'))
        .collect();
    match (lines.first(), lines.last()) {
        (Some(first), Some(last)) if first != last => format!("{first}（{last}）"),
        (Some(first), _) => (*first).to_owned(),
        _ => String::new(),
    }
}

/// M45-3a：opener 常见误写提示——`edit_text = "nvim %s"` 字符串形态反序列化
/// 失败（OpenerDef 是表）；给出正确形态与文档指引（首次启动已自动生成带注释
/// 的 config.toml 与示例文件，见 M46-6）。
fn opener_hint(raw: &str) -> Option<&'static str> {
    let lower = raw.to_ascii_lowercase();
    if !(lower.contains("openerdef") || lower.contains("[opener]") || lower.contains("opener")) {
        return None;
    }
    Some(
        "提示：编辑用 [opener] edit_text = { run = \"nvim %s\", block = true }；完整示例见 :help 或 README",
    )
}

/// 从路径加载配置：缺失 → 默认值；读取/解析失败 → 可理解的错误信息。
/// M45-3a：错误信息带文件路径、单行压缩后的具体字段原因，以及修复指引；
/// 解析失败整体回退默认值（不改分层引擎）。
pub fn load_from(path: &std::path::Path) -> Result<Config, String> {
    let parse_err = |e: toml::de::Error| {
        let raw = e.to_string();
        let detail = compact_toml_error(&raw);
        let base = format!("配置解析失败（{}）: {detail}", path.display());
        match opener_hint(&raw) {
            Some(hint) => format!("{base}；{hint}"),
            None => format!("{base}；完整示例见 :help 或 README（已回退默认配置）"),
        }
    };
    let text = match std::fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Config::default()),
        Err(e) => return Err(format!("读取配置失败（{}）: {e}", path.display())),
        Ok(text) => text,
    };
    let cfg: Config = toml::from_str(&text).map_err(parse_err)?;
    if cfg.packs.is_empty() {
        return Ok(cfg);
    }
    let parent = path.parent().unwrap_or_else(|| std::path::Path::new("."));
    let mut value: toml::Value =
        toml::from_str(&text).unwrap_or(toml::Value::Table(Default::default()));
    for pack in &cfg.packs {
        let pack_path = parent.join(pack);
        if let Ok(body) = std::fs::read_to_string(&pack_path)
            && let Ok(pack_value) = toml::from_str::<toml::Value>(&body)
        {
            merge_toml(&mut value, pack_value);
        }
    }
    Ok(value.try_into::<Config>().unwrap_or(cfg))
}

/// 按平台默认位置加载配置（启动入口用）。
pub fn load() -> Result<Config, String> {
    load_from(&config_path())
}

/// NARROW-LAYOUT：将 `zl` 切换后的布局写回用户配置 `[ui] layout`。
/// 只修改/插入 `[ui]` 段的 `layout` 键，保留其它配置与注释；文件缺失时
/// 从内嵌默认模板起步。写盘失败返回错误（调用方保留运行时切换并提示）。
pub fn persist_ui_layout(layout: LayoutMode) -> std::io::Result<()> {
    persist_ui_layout_with_path(layout, &config_path())
}

/// 路径注入版本（测试/生产共用）。
pub(crate) fn persist_ui_layout_with_path(
    layout: LayoutMode,
    path: &std::path::Path,
) -> std::io::Result<()> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => DEFAULT_CONFIG_TEMPLATE.to_owned(),
        Err(e) => return Err(e),
    };
    let updated = set_ui_layout_in_text(&text, layout.as_config_str());
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, updated)
}

/// 纯文本改写：在 `[ui]` 段替换已有活动 `layout = ...`，否则紧跟 `[ui]`
/// 插入；无 `[ui]` 段时追加。保留行尾注释与原有换行风格。
fn set_ui_layout_in_text(text: &str, value: &str) -> String {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text
        .lines()
        .map(|line| line.trim_end_matches('\r').to_owned())
        .collect();
    let ui_start = lines.iter().position(|line| {
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') {
            return false;
        }
        trimmed.split('#').next().unwrap_or("").trim() == "[ui]"
    });
    if let Some(start) = ui_start {
        let end = lines
            .iter()
            .enumerate()
            .skip(start + 1)
            .find(|(_, line)| {
                let trimmed = line.trim_start();
                !trimmed.starts_with('#') && trimmed.starts_with('[')
            })
            .map(|(i, _)| i)
            .unwrap_or(lines.len());
        let active = (start + 1..end).find(|&i| {
            let trimmed = lines[i].trim_start();
            if trimmed.starts_with('#') {
                return false;
            }
            trimmed
                .split_once('=')
                .is_some_and(|(key, _)| key.trim() == "layout")
        });
        if let Some(i) = active {
            let indent: String = lines[i]
                .chars()
                .take_while(|c| *c == ' ' || *c == '\t')
                .collect();
            let comment = lines[i]
                .find('#')
                .map(|pos| format!(" {}", lines[i][pos..].trim_end()))
                .unwrap_or_default();
            lines[i] = format!("{indent}layout = \"{value}\"{comment}");
        } else {
            lines.insert(start + 1, format!("layout = \"{value}\""));
        }
    } else {
        if !lines.is_empty() && !lines.last().is_some_and(String::is_empty) {
            lines.push(String::new());
        }
        lines.push("[ui]".to_owned());
        lines.push(format!("layout = \"{value}\""));
    }
    let mut out = lines.join(newline);
    if !out.ends_with('\n') {
        out.push_str(newline);
    }
    out
}

/// M16 NAV-1：char→keyword 快速映射（config.toml `[quickjump]` 表）。
/// 独立于 `Config` 解析（表可选、缺省为空），不存路径——跳转目标由
/// frecency keyword 检索决定。
pub fn load_quickjump_from(path: &std::path::Path) -> std::collections::BTreeMap<String, String> {
    let mut map = std::collections::BTreeMap::new();
    let Ok(text) = std::fs::read_to_string(path) else {
        return map;
    };
    // toml 1.x：`Value::from_str` 只解析单值；文档解析用 `Table`。
    let value = match text.parse::<toml::Table>() {
        Ok(v) => v,
        Err(_) => return map,
    };
    if let Some(table) = value.get("quickjump").and_then(|v| v.as_table()) {
        for (k, v) in table {
            if let Some(kw) = v.as_str()
                && let Some(ch) = k.chars().next()
                && k.chars().count() == 1
            {
                map.insert(ch.to_string(), kw.to_owned());
            }
        }
    }
    map
}

static QUICKJUMP: std::sync::OnceLock<std::collections::BTreeMap<String, String>> =
    std::sync::OnceLock::new();

/// M10-5 GAP-1：键位分层（prepend/append/replace），绑定已完成
/// TOML → (Key 序列, Action) 的解析；解析失败的条目跳过。
#[derive(Debug, Default, Clone)]
pub struct KeymapLayers {
    pub prepend: Vec<(Vec<crate::keymap::Key>, crate::keymap::Action)>,
    pub append: Vec<(Vec<crate::keymap::Key>, crate::keymap::Action)>,
    pub replace: Option<Vec<(Vec<crate::keymap::Key>, crate::keymap::Action)>>,
    /// M23-11：自定义外部命令模板（run = "cmd:<模板>" 注册；索引 = 数组序号）。
    pub commands: Vec<String>,
    /// M33-1：per-mode 分层（[visual]/[view]/[command]；缺省空 = 未配置
    /// 模式行为不变——消费端回退内建默认）。
    pub visual: ModeLayers,
    pub view: ModeLayers,
    pub command: ModeLayers,
}

/// M33-1：单模式三层（不含自定义命令表——command 模式绑定共用全局表）。
#[derive(Debug, Default, Clone)]
pub struct ModeLayers {
    pub prepend: Vec<(Vec<crate::keymap::Key>, crate::keymap::Action)>,
    pub append: Vec<(Vec<crate::keymap::Key>, crate::keymap::Action)>,
    pub replace: Option<Vec<(Vec<crate::keymap::Key>, crate::keymap::Action)>>,
}

/// 解析一条 `{ on = ..., run = ... }` 键位绑定。
fn parse_binding(
    value: &toml::Value,
    into: &mut Vec<(Vec<crate::keymap::Key>, crate::keymap::Action)>,
    commands: &mut Vec<String>,
) {
    let on = value.get("on");
    let Some(run) = value.get("run").and_then(|v| v.as_str()) else {
        return;
    };
    let keys: Vec<crate::keymap::Key> = match on {
        Some(toml::Value::String(spec)) => match crate::keymap::parse_key(spec) {
            Some(k) => vec![k],
            None => return,
        },
        Some(toml::Value::Array(arr)) => {
            let mut keys = Vec::new();
            for item in arr {
                match item.as_str().and_then(crate::keymap::parse_key) {
                    Some(k) => keys.push(k),
                    None => return, // 任一键解析失败：整条跳过
                }
            }
            keys
        }
        _ => return,
    };
    if keys.is_empty() {
        return;
    }
    // M23-11：run = "cmd:<模板>" → 注册自定义命令（去重）+ RunCommand(索引)。
    if let Some(tpl) = run.strip_prefix("cmd:") {
        let idx = if let Some(pos) = commands.iter().position(|c| c == tpl) {
            pos
        } else {
            commands.push(tpl.to_owned());
            commands.len() - 1
        };
        into.push((keys, crate::keymap::Action::RunCommand(idx as u16)));
        return;
    }
    let Some(action) = crate::keymap::Action::from_name(run) else {
        return; // 未知动作名：跳过（不 panic）
    };
    into.push((keys, action));
}

/// M33-1：解析单模式三层（无 KeymapLayers 依赖——供 [visual]/[view]/
/// [command] 的 ModeLayers 解析复用）。
fn parse_mode_layers_standalone(table: &toml::value::Table) -> ModeLayers {
    let mut out = ModeLayers::default();
    let mut commands = Vec::new();
    if let Some(arr) = table.get("prepend_keymap").and_then(|v| v.as_array()) {
        for item in arr {
            parse_binding(item, &mut out.prepend, &mut commands);
        }
    }
    if let Some(arr) = table.get("append_keymap").and_then(|v| v.as_array()) {
        for item in arr {
            parse_binding(item, &mut out.append, &mut commands);
        }
    }
    if let Some(arr) = table.get("keymap").and_then(|v| v.as_array()) {
        let mut parsed = Vec::new();
        for item in arr {
            parse_binding(item, &mut parsed, &mut commands);
        }
        out.replace = Some(parsed);
    }
    out
}

/// 解析一个模式表（如 `[normal]`）中的三层键位。
fn parse_mode_layers(table: &toml::value::Table, layers: &mut KeymapLayers) {
    let mut replace: Option<Vec<(Vec<crate::keymap::Key>, crate::keymap::Action)>> = None;
    if let Some(arr) = table.get("prepend_keymap").and_then(|v| v.as_array()) {
        for item in arr {
            parse_binding(item, &mut layers.prepend, &mut layers.commands);
        }
    }
    if let Some(arr) = table.get("append_keymap").and_then(|v| v.as_array()) {
        for item in arr {
            parse_binding(item, &mut layers.append, &mut layers.commands);
        }
    }
    if let Some(arr) = table.get("keymap").and_then(|v| v.as_array()) {
        let mut parsed = Vec::new();
        for item in arr {
            parse_binding(item, &mut parsed, &mut layers.commands);
        }
        replace = Some(parsed);
    }
    layers.replace = match (layers.replace.clone(), replace) {
        (None, r) => r,
        (Some(existing), Some(new)) => {
            let mut merged = existing;
            merged.extend(new);
            Some(merged)
        }
        (some, None) => some,
    };
}

/// M10-5 GAP-1：从配置文件解析键位分层（当前支持 `[normal]`；其余模式
/// 表保留解析框架，模式扩展时接入）。
pub fn load_keymap_layers_from(path: &std::path::Path) -> KeymapLayers {
    let mut layers = KeymapLayers::default();
    let Ok(text) = std::fs::read_to_string(path) else {
        return layers;
    };
    let Ok(value) = text.parse::<toml::Table>() else {
        return layers;
    };
    if let Some(mode) = value.get("normal").and_then(|v| v.as_table()) {
        parse_mode_layers(mode, &mut layers);
    }
    // M33-1：[visual]/[view]/[command] 三模式分层（缺省空 = 未配置）。
    for (key, slot) in [
        ("visual", &mut layers.visual),
        ("view", &mut layers.view),
        ("command", &mut layers.command),
    ] {
        if let Some(mode) = value.get(key).and_then(|v| v.as_table()) {
            *slot = parse_mode_layers_standalone(mode);
        }
    }
    layers
}

static KEYMAP_LAYERS: std::sync::OnceLock<KeymapLayers> = std::sync::OnceLock::new();

/// M23-11：自定义外部命令模板（run = "cmd:<模板>" 注册；索引 = 数组序号）。
/// OnceLock 借 init_keymap_layers 一次性写入；handle_key 经 keymap_commands() 读取。
static KEYMAP_COMMANDS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();

/// M23-11：读取自定义命令表（run 循环 / handle_key 消费）。
pub fn keymap_commands() -> Vec<String> {
    KEYMAP_COMMANDS.get().cloned().unwrap_or_default()
}

/// TUI 启动时加载一次（run 入口调用）。
pub fn init_keymap_layers() {
    let layers = load_keymap_layers_from(&config_path());
    let _ = KEYMAP_COMMANDS.set(layers.commands.clone());
    let _ = KEYMAP_LAYERS.set(layers);
}

/// 已加载的键位分层（未初始化时为空 = 纯默认表）。
pub fn keymap_layers() -> KeymapLayers {
    KEYMAP_LAYERS.get().cloned().unwrap_or_default()
}

/// TUI 启动时加载一次（run 入口调用）。
pub fn init_quickjump() {
    let _ = QUICKJUMP.set(load_quickjump_from(&config_path()));
}

/// `'`+字符 的 keyword 别名（未配置返回 None，调用方回退到字符本身）。
pub fn quickjump_alias(c: char) -> Option<String> {
    QUICKJUMP.get().and_then(|m| m.get(&c.to_string()).cloned())
}

/// M98-1：把主题名写回用户配置的 `[ui] theme`（不存在则创建最小配置）。
pub fn set_theme_in_config(name: &str) -> std::io::Result<()> {
    let path = config_path();
    let mut body = std::fs::read_to_string(&path).unwrap_or_default();
    let escaped = name.replace('\\', "\\\\").replace('"', "\\\"");
    let line = format!("theme = \"{escaped}\"");
    let mut found = false;
    let lines: Vec<String> = body
        .lines()
        .map(|l| {
            if l.trim_start().starts_with("theme =") {
                found = true;
                format!(
                    "{}{}",
                    l.chars()
                        .take_while(|c| c.is_whitespace())
                        .collect::<String>(),
                    line
                )
            } else {
                l.to_owned()
            }
        })
        .collect();
    body = lines.join("\n") + "\n";
    if !found {
        body.push_str("\n[ui]\n");
        body.push_str(&line);
        body.push('\n');
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&path, body)
}

/// M98-2：TOML 深合并（包覆盖基础表，新增键追加）。
fn merge_toml(base: &mut toml::Value, pack: toml::Value) {
    let Some(pack_table) = pack.as_table() else {
        *base = pack;
        return;
    };
    let Some(base_table) = base.as_table_mut() else {
        return;
    };
    for (key, value) in pack_table {
        if let Some(existing) = base_table.get_mut(key) {
            merge_toml(existing, value.clone());
        } else {
            base_table.insert(key.clone(), value.clone());
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_preview_debounce_ms() -> u64 {
    100
}

fn default_narrow_threshold() -> u16 {
    80
}

fn default_narrow_list_mode() -> String {
    "filename".to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn i18n_rt_1_language_defaults_to_zh_cn() {
        let parsed: Config = toml::from_str("[ui]\nicons = true\n").unwrap();
        assert_eq!(parsed.ui.language, None);
        assert_eq!(parsed.ui.language_or_default(), "zh-CN");
        assert_eq!(Config::default().ui.language_or_default(), "zh-CN");
    }

    #[test]
    fn i18n_rt_1_language_parses_explicit_value() {
        let parsed: Config = toml::from_str("[ui]\nlanguage = \"en-US\"\n").unwrap();
        assert_eq!(parsed.ui.language.as_deref(), Some("en-US"));
        assert_eq!(parsed.ui.language_or_default(), "en-US");
    }

    #[test]
    fn missing_file_yields_default() {
        let tmp = TempDir::new().unwrap();
        let cfg = load_from(&tmp.path().join("nope.toml")).unwrap();
        assert_eq!(cfg, Config::default());
    }

    #[test]
    fn ime_table_parses_and_defaults_are_stable() {
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join("config.toml");
        std::fs::write(
            &path,
            "[ime]\nenabled = false\nibus_english_engine = \"xkb:gb::eng\"\n",
        )
        .unwrap();
        let cfg = load_from(&path).unwrap();
        assert!(!cfg.ime.enabled);
        assert_eq!(cfg.ime.ibus_english_engine, "xkb:gb::eng");
        assert_eq!(ImeConfig::default().ibus_english_engine, "xkb:us::eng");
        assert_eq!(cfg.ime.probe, ImeProbe::Focused, "缺省取 focused");
        assert_eq!(ImeConfig::default().probe, ImeProbe::Focused);
    }

    #[test]
    fn imefocus2_probe_values_parse() {
        let parse = |text: &str| -> ImeProbe {
            let cfg: Config = toml::from_str(text).unwrap();
            cfg.ime.probe
        };
        assert_eq!(parse("[ime]\nprobe = \"always\"\n"), ImeProbe::Always);
        assert_eq!(parse("[ime]\nprobe = \"off\"\n"), ImeProbe::Off);
        assert_eq!(parse("[ime]\nprobe = \"focused\"\n"), ImeProbe::Focused);
        assert_eq!(parse(""), ImeProbe::Focused);
    }

    #[test]
    fn m503_command_config_parses_with_defaults() {
        let tmp = tempfile::TempDir::new().unwrap();
        let path = tmp.path().join("config.toml");
        std::fs::write(
            &path,
            "[command]\nquote_expansion = true\nscan_shell_history = false\n",
        )
        .unwrap();
        let cfg = load_from(&path).unwrap();
        assert!(cfg.command.quote_expansion);
        assert!(!cfg.command.scan_shell_history);
        let default = Config::default().command;
        assert!(!default.quote_expansion, "默认裸变量");
        assert!(default.scan_shell_history, "默认读取 shell 历史");
    }

    #[test]
    fn m467_help_in_new_window_config_parses() {
        let cfg = Config::default();
        assert!(cfg.ui.help_in_new_window, "默认在复用器新窗口打开帮助");
        let parsed: Config = toml::from_str("[ui]\nhelp_in_new_window = false\n").unwrap();
        assert!(!parsed.ui.help_in_new_window);
    }

    #[test]
    fn opener_and_open_tables_parse() {
        // AUDIT-7：SPEC §4.9 示例形态——[opener] 定义 + [open] 三层规则
        // （`use` 字段 rename、block 默认 false、desc 可选）。
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join("config.toml");
        std::fs::write(
            &path,
            r#"
[opener]
preview_image = { run = "imv %s", desc = "用 imv 打开图片" }
edit_text = { run = "nvim %s", block = true, desc = "用 nvim 编辑" }

[open]
prepend_rules = [
    { mime = "image/*", use = ["preview_image"] },
    { mime = "text/*", use = ["edit_text", "open"] },
]
append_rules = [
    { name = "*.md", use = ["edit_text"] },
]
"#,
        )
        .unwrap();
        let cfg = load_from(&path).unwrap();
        assert_eq!(cfg.opener.len(), 2);
        let edit = &cfg.opener["edit_text"];
        assert_eq!(edit.run, "nvim %s");
        assert!(edit.block, "block 字段生效");
        assert_eq!(edit.desc.as_deref(), Some("用 nvim 编辑"));
        let img = &cfg.opener["preview_image"];
        assert!(!img.block, "block 缺省 false");
        assert_eq!(cfg.open.prepend_rules.len(), 2);
        assert_eq!(cfg.open.append_rules.len(), 1);
        assert!(cfg.open.rules.is_none());
        let r0 = &cfg.open.prepend_rules[0];
        assert_eq!(r0.mime.as_deref(), Some("image/*"));
        assert!(r0.name.is_none());
        assert_eq!(r0.use_rules, vec!["preview_image".to_owned()]);
        let r1 = &cfg.open.prepend_rules[1];
        assert_eq!(
            r1.use_rules,
            vec!["edit_text".to_owned(), "open".to_owned()]
        );
        assert_eq!(cfg.open.append_rules[0].name.as_deref(), Some("*.md"));
    }

    #[test]
    fn opener_missing_tables_default_empty() {
        // AUDIT-7：无 [opener]/[open] → 空定义/空分层（SystemDefault 兜底）。
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join("config.toml");
        std::fs::write(&path, "[ui]\nterminal_in_new_window = false\n").unwrap();
        let cfg = load_from(&path).unwrap();
        assert!(cfg.opener.is_empty());
        assert!(cfg.open.prepend_rules.is_empty());
        assert!(cfg.open.append_rules.is_empty());
        assert!(cfg.open.rules.is_none());
        assert_eq!(
            cfg.ui.theme.as_deref(),
            Some("gruvbox-dark"),
            "未配置主题 → 默认 gruvbox-dark（M34-1）"
        );
    }

    #[test]
    fn ui_theme_option_parses() {
        // AUDIT-13：[ui] theme = "ayu-dark" → Option<String>。
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join("config.toml");
        std::fs::write(&path, "[ui]\ntheme = \"ayu-dark\"\n").unwrap();
        let cfg = load_from(&path).unwrap();
        assert_eq!(cfg.ui.theme.as_deref(), Some("ayu-dark"));
    }

    #[test]
    fn frecency_lambda_cmd_parses_with_default() {
        // M30-1：[frecency] lambda_cmd 可配；缺省 None（frecency 内取 0.01）。
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join("config.toml");
        std::fs::write(&path, "[frecency]\nlambda_cmd = 0.05\n").unwrap();
        let cfg = load_from(&path).unwrap();
        assert_eq!(cfg.frecency.lambda_cmd, Some(0.05));
        let cfg2 = load_from(&tmp.path().join("nope.toml")).unwrap();
        assert_eq!(cfg2.frecency.lambda_cmd, None);
    }

    #[test]
    fn preview_table_parse_and_defaults() {
        // M27-3：[preview] 表解析——pdf_image_pages / pdf_prefer_image；
        // 缺省 1 / false（NeedsVisual 才走图像）。
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join("config.toml");
        std::fs::write(
            &path,
            "[preview]\npdf_image_pages = 2\npdf_prefer_image = true\n",
        )
        .unwrap();
        let cfg = load_from(&path).unwrap();
        assert_eq!(cfg.preview.pdf_image_pages, 2);
        assert!(cfg.preview.pdf_prefer_image);

        let tmp2 = TempDir::new().unwrap();
        let path2 = tmp2.path().join("config.toml");
        std::fs::write(&path2, "[ui]\nterminal_in_new_window = false\n").unwrap();
        let cfg2 = load_from(&path2).unwrap();
        assert_eq!(cfg2.preview, PreviewConfig::default());
        assert_eq!(cfg2.preview.pdf_image_pages, 1);
        assert!(cfg2.preview.pdf_prefer_image, "UX-FIX-1218 默认优先视觉");
    }

    #[test]
    fn m331_visual_view_command_layers_parse() {
        // M33-1：三模式分层解析——prepend/append/replace 独立生效；
        // 未配置模式为空（零行为变化）；未知动作名条目跳过。
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join("config.toml");
        std::fs::write(
            &path,
            r#"
[visual]
prepend_keymap = [
    { on = "d", run = "delete_selected" },
]
append_keymap = [
    { on = "x", run = "unknown_action_xyz" },
]

[view]
keymap = [
    { on = "q", run = "toggle_view" },
]

[command]
prepend_keymap = [
    { on = "C-a", run = "to_top" },
]
"#,
        )
        .unwrap();
        let layers = load_keymap_layers_from(&path);
        assert_eq!(layers.visual.prepend.len(), 1, "visual prepend");
        assert!(matches!(
            layers.visual.prepend[0].1,
            crate::keymap::Action::DeleteSelected
        ));
        assert_eq!(layers.visual.append.len(), 0, "未知动作整条跳过");
        assert!(layers.view.replace.is_some(), "view replace 层");
        assert!(matches!(
            layers.view.replace.as_ref().unwrap()[0].1,
            crate::keymap::Action::ToggleView
        ));
        assert_eq!(layers.command.prepend.len(), 1, "command prepend");

        // 未配置 → 全空（默认 Config 形态）。
        let tmp2 = TempDir::new().unwrap();
        let layers2 = load_keymap_layers_from(&tmp2.path().join("nope.toml"));
        assert!(layers2.visual.prepend.is_empty());
        assert!(layers2.visual.replace.is_none());
        assert!(layers2.command.prepend.is_empty());
    }

    #[test]
    fn keymap_seq_timeout_parses_with_default() {
        // AUDIT-6：[keymap] seq_timeout_ms 可配置；缺省 500。
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join("config.toml");
        std::fs::write(&path, "[keymap]\nseq_timeout_ms = 200\n").unwrap();
        let cfg = load_from(&path).unwrap();
        assert_eq!(cfg.keymap.seq_timeout_ms, 200);
        let cfg2 = load_from(&tmp.path().join("nope.toml")).unwrap();
        assert_eq!(cfg2.keymap.seq_timeout_ms, 500, "缺省 500ms");
    }

    #[test]
    fn keymap_layers_parse_and_skip_invalid() {
        // M10-5 GAP-1：[normal] 三层解析；未知 run/非法键整条跳过。
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join("config.toml");
        std::fs::write(
            &path,
            r#"
[normal]
prepend_keymap = [
  { on = "P", run = "put_move" },
  { on = ["C-o"], run = "histprev" },
  { on = "x", run = "unknown_action" },
  { on = ["bogus!!"], run = "undo" },
]
append_keymap = [
  { on = ["Z", "Z"], run = "delete_permanent" },
]
"#,
        )
        .unwrap();
        let layers = load_keymap_layers_from(&path);
        assert_eq!(layers.prepend.len(), 2, "无效条目跳过");
        assert_eq!(layers.prepend[0].1, crate::keymap::Action::PutMove);
        assert_eq!(layers.prepend[1].1, crate::keymap::Action::HistPrev);
        assert_eq!(layers.append.len(), 1);
        assert!(layers.replace.is_none());
        // 缺文件 → 空。
        assert!(
            load_keymap_layers_from(&tmp.path().join("nope.toml"))
                .prepend
                .is_empty()
        );
    }

    #[test]
    fn quickjump_table_parses_single_char_keys_only() {
        // M16 NAV-1：[quickjump] char→keyword；多字符键忽略。
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join("config.toml");
        std::fs::write(
            &path,
            r#"[quickjump]
d = "dl"
c = "code"
dl = "bad"
"#,
        )
        .unwrap();
        let m = load_quickjump_from(&path);
        assert_eq!(m.get("d").map(String::as_str), Some("dl"));
        assert_eq!(m.get("c").map(String::as_str), Some("code"));
        assert!(!m.contains_key("dl"), "多字符键不进快速层");
        // 缺文件 → 空。
        assert!(load_quickjump_from(&tmp.path().join("nope.toml")).is_empty());
    }

    #[test]
    fn valid_toml_overrides_options() {
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join("config.toml");
        std::fs::write(
            &path,
            "show_hidden = true\nsort_dirs_first = false\nignore_case_sort = true\n",
        )
        .unwrap();
        let cfg = load_from(&path).unwrap();
        assert!(cfg.show_hidden);
        assert!(!cfg.sort_dirs_first);
        assert!(cfg.ignore_case_sort);
    }

    #[test]
    fn partial_toml_falls_back_per_key() {
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join("config.toml");
        std::fs::write(&path, "show_hidden = true\n").unwrap();
        let cfg = load_from(&path).unwrap();
        assert!(cfg.show_hidden);
        assert!(cfg.sort_dirs_first); // 缺省键回退默认
    }

    #[test]
    fn syntax_error_returns_readable_message() {
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join("config.toml");
        std::fs::write(&path, "show_hidden = [[[").unwrap();
        let err = load_from(&path).unwrap_err();
        assert!(err.starts_with("配置解析失败"), "err: {err}");
        // M45-3a：带路径、单行（状态栏一行）、含文档指引。
        assert!(err.contains("config.toml"), "错误应指出配置文件: {err}");
        assert!(!err.contains('\n'), "错误须压成单行: {err}");
        assert!(err.contains(":help"), "错误应给出文档指引: {err}");
    }

    #[test]
    fn m453a_opener_string_form_error_has_hint() {
        // M45-3a 回归：`edit_text = "nvim %s"`（字符串而非表）——错误保留
        // 具体字段（OpenerDef / line 2）并给出正确 TOML 形态指引。
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join("config.toml");
        std::fs::write(&path, "[opener]\nedit_text = \"nvim %s\"\n").unwrap();
        let err = load_from(&path).unwrap_err();
        assert!(
            err.contains("OpenerDef") && err.contains("line 2"),
            "保留具体字段与位置: {err}"
        );
        assert!(
            err.contains("run = \"nvim %s\"") && err.contains("block = true"),
            "给出正确表形态示例: {err}"
        );
        assert!(!err.contains('\n'), "错误须压成单行: {err}");
        // 非 opener 错误不误报 opener 提示。
        std::fs::write(&path, "show_hidden = \"yes\"\n").unwrap();
        let err = load_from(&path).unwrap_err();
        assert!(
            !err.contains("[opener]"),
            "非 opener 错误不应提示 opener: {err}"
        );
    }

    #[test]
    fn m23_11_parse_binding_cmd_prefix() {
        // M23-11：run = "cmd:<模板>" → RunCommand(索引) 注册到 commands 表（去重）。
        let mut layers = KeymapLayers::default();
        let mut prepend = Vec::new();
        let mut table = toml::value::Table::new();
        table.insert(
            "on".to_owned(),
            toml::Value::Array(vec![
                toml::Value::String(",".to_owned()),
                toml::Value::String("g".to_owned()),
            ]),
        );
        table.insert(
            "run".to_owned(),
            toml::Value::String("cmd:lazygit %g".to_owned()),
        );
        parse_binding(
            &toml::Value::Table(table),
            &mut prepend,
            &mut layers.commands,
        );
        assert_eq!(prepend.len(), 1);
        assert!(matches!(prepend[0].1, crate::keymap::Action::RunCommand(0)));
        assert_eq!(layers.commands, vec!["lazygit %g".to_owned()]);
        // 重复模板 → 同索引（去重）。
        let mut table2 = toml::value::Table::new();
        table2.insert("on".to_owned(), toml::Value::String(",x".to_owned()));
        table2.insert(
            "run".to_owned(),
            toml::Value::String("cmd:lazygit %g".to_owned()),
        );
        parse_binding(
            &toml::Value::Table(table2),
            &mut prepend,
            &mut layers.commands,
        );
        assert_eq!(layers.commands.len(), 1, "命令模板去重");
    }

    #[test]
    fn m466_default_config_generation_and_no_overwrite() {
        let tmp = TempDir::new().unwrap();
        let dir = tmp.path().join("rvifm");
        let cfg_file = dir.join("config.toml");
        ensure_default_config_at(&cfg_file);

        assert!(cfg_file.is_file(), "config.toml 已生成");
        assert!(dir.join("keymap.example.toml").is_file());
        assert!(dir.join("opener.example.toml").is_file());
        let text = std::fs::read_to_string(&cfg_file).unwrap();
        assert!(
            text.contains("[ui]") && text.contains('#'),
            "含默认项与注释"
        );
        // 模板必须能被自身解析（防止示例字段漂移阻断启动）。
        assert_eq!(
            toml::from_str::<Config>(&text).unwrap(),
            Config::default(),
            "默认模板应等同于内置默认值"
        );

        // 已存在文件绝不覆盖。
        std::fs::write(&cfg_file, "show_hidden = true\n").unwrap();
        ensure_default_config_at(&cfg_file);
        assert_eq!(
            std::fs::read_to_string(&cfg_file).unwrap(),
            "show_hidden = true\n"
        );
    }

    #[test]
    fn m852_image_preview_defaults_match_vifm_caps() {
        let cfg = Config::default();
        assert_eq!(cfg.preview.image_max_side, 1600);
        assert!(cfg.preview.image_protocol_query);
    }

    /// LARGE-DIR-4：部分 [ui] 配置不应意外关闭懒加载属性。
    #[test]
    fn largedir4_partial_ui_config_keeps_lazy_attrs() {
        let parsed: Config = toml::from_str("[ui]\nshow_hidden = false\n").unwrap();
        assert!(parsed.ui.lazy_attrs, "部分配置应保留 lazy_attrs 默认 true");
    }

    /// FIX-20：旧 `[ui]` 配置缺 M99 新增字段时不得回落为 0/空串。
    #[test]
    fn m99_partial_ui_config_keeps_narrow_defaults() {
        let legacy: Config = toml::from_str("[ui]\nshow_hidden = false\n").unwrap();
        assert_eq!(legacy.ui.narrow_threshold, 80, "缺字段应回落默认 80 列");
        assert_eq!(
            legacy.ui.narrow_list_mode, "filename",
            "缺字段应回落 filename"
        );

        let disabled: Config = toml::from_str("[ui]\nnarrow_threshold = 0\n").unwrap();
        assert_eq!(disabled.ui.narrow_threshold, 0, "显式 0 仍禁用自动单栏");
        assert_eq!(disabled.ui.narrow_list_mode, "filename");

        let detail: Config = toml::from_str("[ui]\nnarrow_list_mode = \"detail\"\n").unwrap();
        assert_eq!(detail.ui.narrow_threshold, 80);
        assert_eq!(detail.ui.narrow_list_mode, "detail");
    }

    /// NARROW-LAYOUT：`zl` 写回 `[ui] layout` 且保留其它配置/注释与换行。
    #[test]
    fn narrow_layout_persist_preserves_config_and_comments() {
        use crate::config::LayoutMode;
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join("rvifm").join("config.toml");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            "[ui]\r\ntheme = \"gruvbox-dark\"\r\n# layout = \"dual\"\r\n\r\n[preview]\r\npdf_image_pages = 1\r\n",
        )
        .unwrap();

        persist_ui_layout_with_path(LayoutMode::Single, &path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("theme = \"gruvbox-dark\""));
        assert!(text.contains("# layout = \"dual\""), "注释应保留");
        assert!(text.contains("layout = \"single\""));
        assert!(text.contains("[preview]"));
        assert!(text.contains("\r\n"), "保留 CRLF 行尾");
        let parsed: Config = toml::from_str(&text).unwrap();
        assert_eq!(parsed.ui.layout.as_deref(), Some("single"));

        // 二次写回替换活动行，不重复插入。
        persist_ui_layout_with_path(LayoutMode::Dual, &path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let active = text
            .lines()
            .filter(|l| !l.trim_start().starts_with('#') && l.trim_start().starts_with("layout"))
            .count();
        assert_eq!(active, 1, "活动 layout 行应只有一个: {text}");
        assert!(text.contains("layout = \"dual\""));
        let parsed: Config = toml::from_str(&text).unwrap();
        assert_eq!(parsed.ui.layout.as_deref(), Some("dual"));

        // 已有活动行带行尾注释时保留注释。
        std::fs::write(&path, "[ui]\nlayout = \"dual\" # 自定义\n[preview]\n").unwrap();
        persist_ui_layout_with_path(LayoutMode::Single, &path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("layout = \"single\" # 自定义"), "{text}");

        // 配置文件缺失时从默认模板起步。
        let new_path = tmp.path().join("fresh").join("config.toml");
        persist_ui_layout_with_path(LayoutMode::Single, &new_path).unwrap();
        let parsed: Config = toml::from_str(&std::fs::read_to_string(&new_path).unwrap()).unwrap();
        assert_eq!(parsed.ui.layout.as_deref(), Some("single"));

        // 无 [ui] 段时追加，保留既有键。
        let no_ui = tmp.path().join("noui.toml");
        std::fs::write(&no_ui, "show_hidden = true\n").unwrap();
        persist_ui_layout_with_path(LayoutMode::Dual, &no_ui).unwrap();
        let parsed: Config = toml::from_str(&std::fs::read_to_string(&no_ui).unwrap()).unwrap();
        assert!(parsed.show_hidden);
        assert_eq!(parsed.ui.layout.as_deref(), Some("dual"));
    }

    #[test]
    fn m1263_mouse_capture_default_true_and_parse_false() {
        assert!(Config::default().ui.mouse_capture);
        let parsed: Config = toml::from_str("[ui]\nmouse_capture = false\n").unwrap();
        assert!(!parsed.ui.mouse_capture, "显式 false 应生效");
        // 模板/旧配置不含该键时回落 true，行为不变。
        let legacy: Config = toml::from_str("[ui]\nicons = true\n").unwrap();
        assert!(legacy.ui.mouse_capture);
    }
}

#[cfg(test)]
mod frecency_dev_dir_tests {
    use super::*;

    #[test]
    fn fix_frecency_dev_1_debug_isolated_and_override_effective() {
        let base = PathBuf::from("/home/user/.local/share/rvifm");
        assert_eq!(
            frecency_data_dir_from(base.clone(), false, None).join("frecency.redb"),
            PathBuf::from("/home/user/.local/share/rvifm/frecency.redb"),
            "release 仍使用生产 frecency 存储"
        );
        assert_eq!(
            frecency_data_dir_from(base.clone(), true, None).join("frecency.redb"),
            PathBuf::from("/home/user/.local/share/rvifm-dev/frecency.redb"),
            "debug 构建隔离到 rvifm-dev，避免生产 redb 独占锁冲突"
        );
        let sandbox = tempfile::TempDir::new().unwrap();
        let override_dir = sandbox.path().as_os_str();
        assert_eq!(
            frecency_data_dir_from(base.clone(), true, Some(override_dir)),
            sandbox.path(),
            "RVIFM_DATA_DIR 显式覆盖生效"
        );
        assert_eq!(
            frecency_data_dir_from(base, false, Some(override_dir)),
            sandbox.path()
        );
        if std::env::var_os("RVIFM_DATA_DIR").is_none() {
            assert!(
                frecency_db_path().ends_with("rvifm-dev/frecency.redb"),
                "debug 测试构建的 frecency_db_path 应隔离: {}",
                frecency_db_path().display()
            );
        }
    }
}
