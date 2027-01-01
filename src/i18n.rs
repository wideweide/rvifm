//! I18N-RT / I18N-CMD：TUI 运行时多语言（中文默认与唯一事实源，英文首译，缺译回退中文）。
//!
//! 资源由 `rust-i18n` 编译期嵌入 `locales/<domain>.<locale>.toml`；
//! 语言检测优先级 `locale.toml`（`:lang` 显式选择）> `LC_ALL`/`LANG` > `zh-CN`。
//! 状态栏模式名保持英文大写（STATUSLINE-CONTRACT），不参与翻译。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// `t!` 返回 `Cow<str>`；本模块统一输出拥有所有权的 `String`。
macro_rules! tr {
    ($($arg:tt)*) => {
        rust_i18n::t!($($arg)*).into_owned()
    };
}

/// 缺省、自动模式与缺译回退语言。
pub const DEFAULT_LOCALE: &str = "zh-CN";
pub const AUTO_LOCALE: &str = "auto";

#[derive(Debug, Default, Serialize, Deserialize)]
struct LocaleFile {
    language: Option<String>,
}

/// 测试隔离：`locale.toml` 路径覆写，避免 `cargo test` 写真实配置目录。
#[cfg(test)]
static LOCALE_PATH_OVERRIDE: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

#[cfg(test)]
pub(crate) fn set_locale_path_override(path: Option<PathBuf>) {
    *LOCALE_PATH_OVERRIDE
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = path;
}

/// I18N-CMD：显式语言选择持久化文件（配置目录 `locale.toml`，不写 `config.toml`）。
pub fn locale_path() -> PathBuf {
    #[cfg(test)]
    if let Some(path) = LOCALE_PATH_OVERRIDE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
    {
        return path;
    }
    let cfg = crate::config::config_path();
    match cfg.parent() {
        Some(dir) => dir.join("locale.toml"),
        None => PathBuf::from("locale.toml"),
    }
}

/// 读取并校验持久化语言；文件缺失/损坏/资源不可用 → `None`（自动选择）。
pub fn load_persisted_locale_from(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let file: LocaleFile = toml::from_str(&text).ok()?;
    let raw = file.language?;
    let tag = raw.trim();
    if tag.is_empty() || tag.eq_ignore_ascii_case(AUTO_LOCALE) {
        return None;
    }
    available_locales()
        .into_iter()
        .find(|l| l.eq_ignore_ascii_case(tag))
}

/// 写入显式语言或删除文件以回到自动选择；写前创建父目录，删除不存在视作成功。
pub fn save_persisted_locale_to(path: &Path, choice: Option<&str>) -> std::io::Result<()> {
    if let Some(tag) = choice {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let body = toml::to_string(&LocaleFile {
            language: Some(tag.to_owned()),
        })
        .unwrap_or_default();
        std::fs::write(path, body)
    } else {
        match std::fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
    }
}

/// 解析生效语言标签；`persisted`（`:lang` 显式选择）优先，其次 `LC_ALL`/`LANG`，
/// `C`/`POSIX`/空值视为无匹配并回退 `zh-CN`。`env` 由调用方注入以便测试隔离宿主环境（AGENTS §7）。
pub fn detect_locale<F: Fn(&str) -> Option<String>>(persisted: Option<&str>, env: F) -> String {
    if let Some(lang) = persisted
        && !lang.trim().is_empty()
    {
        return lang.trim().to_owned();
    }
    for key in ["LC_ALL", "LANG"] {
        if let Some(raw) = env(key) {
            let normalized = normalize_locale(&raw);
            if normalized != "C" && normalized != "POSIX" && !normalized.is_empty() {
                return normalized;
            }
        }
    }
    DEFAULT_LOCALE.to_owned()
}

/// `LANG`/`LC_ALL` 值 → rust-i18n 语言标签（`en_US.UTF-8` → `en-US`）。
pub fn normalize_locale(raw: &str) -> String {
    let head = raw.trim().split('.').next().unwrap_or("").trim();
    let tag = head.replace('_', "-");
    if tag.eq_ignore_ascii_case("c") || tag.eq_ignore_ascii_case("posix") {
        return "C".to_owned();
    }
    tag
}

/// I18N-RT-4：当前二进制编译嵌入的可用 locale 列表（由 rust-i18n 生成；
/// 新增语言 = 新增资源文件并重新编译，无需改动源码）。
pub fn available_locales() -> Vec<String> {
    crate::_rust_i18n_available_locales()
        .into_iter()
        .map(std::borrow::Cow::into_owned)
        .collect()
}

/// 启动时设置全局语言并返回生效语言；`env` 注入以便测试隔离宿主环境（AGENTS §7），
/// 未在资源中的语言由 `fallback = "zh-CN"` 回退，且仅通过 `warn` 输出可读诊断。
pub fn init_with_env<E: Fn(&str) -> Option<String>, F: FnMut(&str)>(
    persisted: Option<&str>,
    env: E,
    mut warn: F,
) -> String {
    let locale = detect_locale(persisted, env);
    if !available_locales().iter().any(|l| l == &locale) {
        warn(&format!(
            "rvifm: 未找到语言资源 '{locale}'，界面文案回退中文（zh-CN）"
        ));
    }
    rust_i18n::set_locale(locale.as_str());
    locale
}

/// 宿主语言环境变量读取器；测试构建一律忽略 `LANG`/`LC_ALL` 等宿主变量，
/// 避免 CI runner 的英文 locale 改变默认中文界面与渲染断言（AGENTS §7）。
#[cfg(test)]
fn host_env(_key: &str) -> Option<String> {
    None
}

#[cfg(not(test))]
fn host_env(key: &str) -> Option<String> {
    std::env::var(key).ok()
}

/// TUI 启动入口：读 `locale.toml`，缺失语言资源仅向 stderr 输出一行诊断。
pub fn init() -> String {
    let persisted = load_persisted_locale_from(&locale_path());
    init_with_env(persisted.as_deref(), host_env, |msg| eprintln!("{msg}"))
}

/// `:lang` 参数解析：`None` / `auto` → `Ok(None)`；可用资源标签（忽略大小写）→ 规范标签；
/// 未知语言 → 可读错误（含可用语言列表）。
pub fn parse_lang_arg(arg: Option<&str>) -> Result<Option<String>, String> {
    let Some(trimmed) = arg.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    if trimmed.eq_ignore_ascii_case(AUTO_LOCALE) {
        return Ok(None);
    }
    available_locales()
        .into_iter()
        .find(|l| l.eq_ignore_ascii_case(trimmed))
        .map(Some)
        .ok_or_else(|| lang_unavailable(trimmed))
}

/// 热切换语言并持久化选择（或清除以回到自动选择），返回状态栏反馈文本。
pub fn apply_language_with<E: Fn(&str) -> Option<String>>(
    arg: Option<&str>,
    path: &Path,
    env: E,
) -> Result<String, String> {
    let choice = parse_lang_arg(arg)?;
    let locale = detect_locale(choice.as_deref(), env);
    if let Err(e) = save_persisted_locale_to(path, choice.as_deref()) {
        return Err(lang_save_failed(&e.to_string()));
    }
    rust_i18n::set_locale(locale.as_str());
    Ok(if choice.is_some() {
        lang_switched(&locale)
    } else {
        lang_auto(&locale)
    })
}

/// 生产入口：`apply_language_with` + 默认 `locale.toml` 与宿主环境。
pub fn apply_language(arg: Option<&str>) -> Result<String, String> {
    apply_language_with(arg, &locale_path(), host_env)
}

// I18N-RT-2：最小集 UI 文案入口（中文为源，英文初稿；其余硬编码标 TODO 后续批次迁移）。

pub fn archive_readonly() -> String {
    tr!("error.archive_readonly")
}

pub fn archive_open_failed(err: &str) -> String {
    tr!("error.archive_open_failed", err = err)
}

pub fn index_files_cleared(n: usize) -> String {
    tr!("status.index_files_cleared", n = n)
}

pub fn indexing(pct: u64, members: usize) -> String {
    tr!("status.indexing", pct = pct, members = members)
}

pub fn indexing_members(members: usize) -> String {
    tr!("status.indexing_members", members = members)
}

pub fn confirm_delete_title(n: usize, permanent: bool) -> String {
    if permanent {
        tr!("confirm.delete_permanent_title", n = n)
    } else {
        tr!("confirm.delete_title", n = n)
    }
}

pub fn confirm_footer_confirm() -> String {
    tr!("confirm.footer_confirm")
}

pub fn confirm_footer_cancel() -> String {
    tr!("confirm.footer_cancel")
}

pub fn overwrite_prompt(n: usize) -> String {
    tr!("confirm.overwrite_prompt", n = n)
}

pub fn lang_switched(locale: &str) -> String {
    tr!("status.lang_switched", lang = locale)
}

pub fn lang_auto(locale: &str) -> String {
    tr!("status.lang_auto", lang = locale)
}

pub fn lang_unavailable(locale: &str) -> String {
    tr!(
        "error.lang_unavailable",
        lang = locale,
        available = available_locales().join(" / ")
    )
}

pub fn lang_save_failed(err: &str) -> String {
    tr!("error.lang_save_failed", err = err)
}

pub fn help_title() -> String {
    tr!("help.title")
}

/// 动态键查询（tutor 按稳定 ID 生成键）；缺译回退 `fallback`，不返回裸 key、不 panic。
pub fn tr_or(key: &str, fallback: &str) -> String {
    crate::_rust_i18n_try_translate(&rust_i18n::locale(), key)
        .map(std::borrow::Cow::into_owned)
        .unwrap_or_else(|| fallback.to_owned())
}

/// tutor 引导文案（资源键 `guide.*`，中文源在 `locales/tutor.zh-CN.toml`）。
pub fn tutor_guide(key: &str, fallback: &str) -> String {
    tr_or(&format!("guide.{key}"), fallback)
}

/// 帮助页分组标题本地化；未登记的分组保留中文原文（TODO：全文翻译列入后续批次）。
pub fn help_group_line(chinese_heading: &str) -> String {
    match chinese_heading {
        "== 导航 ==" => tr!("help.group.navigation"),
        "== 搜索与过滤 ==" => tr!("help.group.search_filter"),
        "== marks 与书签 ==" => tr!("help.group.marks"),
        "== 选择、标记与批量 ==" => tr!("help.group.selection"),
        "== 文件操作 ==" => tr!("help.group.file_ops"),
        "== 多标签 ==" => tr!("help.group.tabs"),
        "== 视图 ==" => tr!("help.group.view"),
        "== 远端（SFTP） ==" | "== 远端（SFTP / 手机 adb / MTP） ==" => {
            tr!("help.group.remote")
        }
        "== 鼠标 ==" => tr!("help.group.mouse"),
        "== 历史 ==" => tr!("help.group.history"),
        "== 其他 ==" => tr!("help.group.other"),
        "== 短别名（可选）==" => tr!("help.group.short_alias"),
        _ => chinese_heading.to_owned(),
    }
}

/// 帮助页展示行：首行标题与 12 个分组标题按当前语言渲染，正文其余行暂保留中文。
pub fn help_display_lines() -> Vec<String> {
    crate::app::help_lines()
        .iter()
        .enumerate()
        .map(|(idx, line)| {
            if idx == 0 {
                help_title()
            } else if line.starts_with("== ") && line.ends_with("==") {
                help_group_line(line)
            } else {
                (*line).to_owned()
            }
        })
        .collect()
}

// rust-i18n 全局 locale 是进程级状态；串行化切换以免测试互相污染。
#[cfg(test)]
pub(crate) static LOCALE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn i18n_rt_2_detect_locale_priority_and_env_isolation() {
        let env = |key: &str| match key {
            "LC_ALL" => Some("en_US.UTF-8".to_owned()),
            "LANG" => Some("zh_CN.UTF-8".to_owned()),
            _ => None,
        };
        assert_eq!(detect_locale(None, env), "en-US");
        assert_eq!(detect_locale(Some("zh-CN"), env), "zh-CN");

        let c_locale = |key: &str| match key {
            "LC_ALL" => Some("C".to_owned()),
            "LANG" => Some("POSIX".to_owned()),
            _ => None,
        };
        assert_eq!(detect_locale(Some("en-US"), c_locale), "en-US");
        assert_eq!(detect_locale(None, c_locale), DEFAULT_LOCALE);
    }

    #[test]
    fn i18n_rt_2_zh_and_en_resources_and_fallback() {
        let _guard = LOCALE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let before = rust_i18n::locale().to_string();

        rust_i18n::set_locale("zh-CN");
        assert_eq!(archive_readonly(), "归档视图只读（解压后可修改）");
        assert_eq!(confirm_delete_title(3, false), "⚠ 是否删除选定的 3 个文件");
        assert_eq!(index_files_cleared(5), "已清理 5 个索引文件");
        assert_eq!(indexing(42, 834), "索引中 42% · 成员 834");
        assert_eq!(help_group_line("== 导航 =="), "== 导航 ==");
        assert_eq!(
            help_group_line("== 远端（SFTP / 手机 adb / MTP） =="),
            "== 远端（SFTP / 手机 adb / MTP） =="
        );

        rust_i18n::set_locale("en-US");
        assert_eq!(
            archive_readonly(),
            "Archive view is read-only (extract to modify)"
        );
        assert_eq!(
            confirm_delete_title(3, true),
            "⚠ Permanently delete 3 selected file(s)?"
        );
        assert_eq!(index_files_cleared(5), "Cleared 5 index files");
        assert_eq!(help_group_line("== 导航 =="), "== Navigation ==");
        assert_eq!(
            help_group_line("== 远端（SFTP / 手机 adb / MTP） =="),
            "== Remote (SFTP / Phone adb / MTP) =="
        );
        assert_eq!(
            help_display_lines()[0],
            "rvifm Help (Vim-style File Manager)"
        );

        // 未知语言缺译回退 zh-CN，不返回裸 key、不 panic。
        rust_i18n::set_locale("fr-FR");
        assert_eq!(archive_readonly(), "归档视图只读（解压后可修改）");

        rust_i18n::set_locale(before.as_str());
    }

    #[test]
    fn i18n_rt_3_tutor_localization_keeps_stable_ids_and_falls_back() {
        use crate::tutor::{TutorProgress, localized_modules};
        let _guard = LOCALE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let before = rust_i18n::locale().to_string();

        let zh = localized_modules(crate::tutor::builtin_modules());
        assert_eq!(zh.len(), 14);
        assert_eq!(zh.iter().map(|m| m.items.len()).sum::<usize>(), 154);
        let meta = zh.iter().find(|m| m.id == "tutor_meta").unwrap();
        assert_eq!(meta.name, "向导模式用法 (Tutor Itself)");
        assert_eq!(meta.items[0].id, "tutor_keys");

        rust_i18n::set_locale("en-US");
        let en = localized_modules(crate::tutor::builtin_modules());
        assert_eq!(en.len(), zh.len());
        assert_eq!(
            en.iter().map(|m| m.items.len()).sum::<usize>(),
            zh.iter().map(|m| m.items.len()).sum::<usize>()
        );
        for (a, b) in zh.iter().zip(en.iter()) {
            assert_eq!(a.id, b.id, "模块稳定 ID 不随语言变化");
            assert_eq!(
                a.items.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(),
                b.items.iter().map(|i| i.id.as_str()).collect::<Vec<_>>()
            );
        }
        let meta_en = en.iter().find(|m| m.id == "tutor_meta").unwrap();
        assert_eq!(meta_en.name, "Tutor Mode (Tutor Itself)");
        assert_eq!(meta_en.items[0].id, "tutor_keys");
        assert!(
            meta_en.items[0]
                .prompt
                .starts_with("Important, said three times (1/3):")
        );
        assert_eq!(meta_en.items.len(), 6);
        let mode_names = meta_en
            .items
            .iter()
            .find(|i| i.id == "tutor_mode_names")
            .expect("tutor_meta 应包含 tutor_mode_names");
        assert!(mode_names.prompt.starts_with("Switch between"));
        assert!(mode_names.expected.contains("STATUSLINE-CONTRACT"));
        assert_eq!(
            tutor_guide("dialog_title", "🎓 向导模式 (:tutor)"),
            "🎓 Tutor Mode (:tutor)"
        );
        // I18N-TRANSLATE：en-US 覆盖全部 154 项，不显示裸 key、不残留中文源。
        for (zm, em) in zh.iter().zip(en.iter()) {
            assert_ne!(zm.name, em.name, "模块名未译为英文: {}", zm.id);
            assert_ne!(
                zm.description, em.description,
                "模块说明未译为英文: {}",
                zm.id
            );
            for (zi, ei) in zm.items.iter().zip(em.items.iter()) {
                let prefix = format!("items.{}.{}", zm.id, zi.id);
                assert!(!ei.prompt.contains(&prefix), "裸 key: {prefix}.prompt");
                assert!(!ei.expected.contains(&prefix), "裸 key: {prefix}.expected");
                assert_ne!(zi.prompt, ei.prompt, "prompt 未译为英文: {prefix}");
                assert_ne!(zi.expected, ei.expected, "expected 未译为英文: {prefix}");
            }
        }
        let maint = en.iter().find(|m| m.id == "maintenance").unwrap();
        assert!(!maint.items[0].prompt.contains("items.maintenance"));

        // 进度按稳定 ID 存储，切换语言不影响判定。
        let progress = crate::tutor::merge_session(
            TutorProgress::default(),
            "tutor_meta",
            &[("tutor_keys".to_owned(), true)],
        );
        assert!(
            progress
                .get("tutor_meta")
                .is_some_and(|e| e.mastered.iter().any(|id| id == "tutor_keys"))
        );

        rust_i18n::set_locale(before.as_str());
    }

    #[test]
    fn i18n_rt_4_config_env_and_fallback_resolution() {
        let _guard = LOCALE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let before = rust_i18n::locale().to_string();

        let locales = available_locales();
        assert!(locales.iter().any(|l| l == "zh-CN"));
        assert!(locales.iter().any(|l| l == "en-US"));

        let zh_env = |key: &str| (key == "LANG").then(|| "zh_CN.UTF-8".to_owned());
        assert_eq!(detect_locale(Some("en-US"), zh_env), "en-US");

        let lang_en = |key: &str| (key == "LANG").then(|| "en_US.UTF-8".to_owned());
        assert_eq!(
            init_with_env(None, lang_en, |_| panic!("不应告警")),
            "en-US"
        );
        assert_eq!(
            archive_readonly(),
            "Archive view is read-only (extract to modify)"
        );

        let c_all = |key: &str| match key {
            "LC_ALL" => Some("C.UTF-8".to_owned()),
            "LANG" => Some("en_US.UTF-8".to_owned()),
            _ => None,
        };
        assert_eq!(detect_locale(None, c_all), "en-US");

        let none = |_: &str| None::<String>;
        assert_eq!(detect_locale(None, none), "zh-CN");

        // 不支持的语言：一行诊断 + 文案缺译回退中文，不显示裸 key、不 panic。
        let mut warns = Vec::new();
        let effective = init_with_env(Some("fr-FR"), none, |msg| warns.push(msg.to_owned()));
        assert_eq!(effective, "fr-FR");
        assert_eq!(warns.len(), 1);
        assert!(warns[0].contains("fr-FR") && warns[0].contains("zh-CN"));
        assert_eq!(archive_readonly(), "归档视图只读（解压后可修改）");

        rust_i18n::set_locale(before.as_str());
    }

    #[test]
    fn i18n_cmd_lang_apply_persist_and_auto() {
        use tempfile::TempDir;
        let _guard = LOCALE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let before = rust_i18n::locale().to_string();
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join("rvifm").join("locale.toml");
        let env = |key: &str| match key {
            "LANG" => Some("zh_CN.UTF-8".to_owned()),
            _ => None,
        };

        assert_eq!(parse_lang_arg(None), Ok(None));
        assert_eq!(parse_lang_arg(Some("auto")), Ok(None));
        assert_eq!(parse_lang_arg(Some("en-us")), Ok(Some("en-US".to_owned())));
        assert!(parse_lang_arg(Some("fr-FR")).unwrap_err().contains("en-US"));

        // 显式选择：热切换 + 持久化，新会话 load 生效。
        let msg = apply_language_with(Some("en-US"), &path, env).unwrap();
        assert_eq!(msg, "UI language: en-US");
        assert_eq!(rust_i18n::locale().to_string(), "en-US");
        assert_eq!(load_persisted_locale_from(&path).as_deref(), Some("en-US"));
        assert_eq!(
            init_with_env(load_persisted_locale_from(&path).as_deref(), env, |_| {}),
            "en-US"
        );

        // 无参 / auto：删除持久化文件并回到自动选择。
        let msg = apply_language_with(None, &path, env).unwrap();
        assert_eq!(msg, "界面语言: 自动选择（zh-CN）");
        assert_eq!(rust_i18n::locale().to_string(), "zh-CN");
        assert!(!path.exists());
        assert_eq!(load_persisted_locale_from(&path), None);

        let msg = apply_language_with(Some("auto"), &path, env).unwrap();
        assert!(msg.contains("自动选择"));
        assert!(!path.exists());

        // 未知语言：不改当前语言、不写文件。
        assert!(apply_language_with(Some("xx-XX"), &path, env).is_err());
        assert_eq!(rust_i18n::locale().to_string(), "zh-CN");
        assert!(!path.exists());

        rust_i18n::set_locale(before.as_str());
    }

    #[test]
    fn i18n_test_build_ignores_host_locale_env() {
        assert_eq!(host_env("LANG"), None);
        assert_eq!(host_env("LC_ALL"), None);
        let _guard = LOCALE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let before = rust_i18n::locale().to_string();
        let tmp = tempfile::TempDir::new().unwrap();
        set_locale_path_override(Some(tmp.path().join("locale.toml")));
        assert_eq!(apply_language(None).unwrap(), "界面语言: 自动选择（zh-CN）");
        assert_eq!(rust_i18n::locale().to_string(), DEFAULT_LOCALE);
        set_locale_path_override(None);
        rust_i18n::set_locale(before.as_str());
    }
}
