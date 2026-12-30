//! rvifm 库入口（M40-1）：模块树对二进制与 criterion 基准共用——
//! `benches/` 通过本 lib 导入内部函数做性能基准（冷启动路径/10 万项
//! 加载/自然排序/frecency 重放/1GB 复制吞吐，见 SPEC M40-1）。
//!
//! 模块清单与原 main.rs 的 `mod` 声明一致（lib 化是纯搬移：模块内
//! `crate::` 路径在 lib 根同样成立；二进制 `main.rs` 改为 `use rvifm::`）。

pub mod app;
pub mod archive;
pub mod config;
/// FOCUS-1：tmux / screen 焦点事件检测（只读、带超时，失败降级 Unknown）。
pub mod focus;
pub mod frecency;
pub mod git;
pub mod highlight;
pub mod hooks;
pub mod i18n;
pub mod icons;
pub mod image;
pub mod ime;
pub mod keymap;
pub mod office;
pub mod opener;
pub mod ops;
pub mod pdf;
pub mod perf_log;
pub mod preview;
pub mod privilege;
pub mod shell_history;
pub mod shell_init;
pub mod viewport;
// M19-2/M19-3b 接入导航与后端；本阶段仅 trait 层（测试使用）。
pub mod remote;
// REPLACE：`:replace` 正则替换的纯逻辑层（解析 / 计划 / 应用）。
pub mod replace;
pub mod search;
pub mod session;
pub mod state;
pub mod store;
pub mod tab;
pub mod theme;
pub mod thumbs;
pub mod tutor;

// I18N-RT-1/2：编译期嵌入 locales/ 下 TOML 资源，缺译回退中文。
rust_i18n::i18n!("locales", fallback = "zh-CN");
