//! I18N-AUDIT：locales/ 资源由 rust-i18n proc-macro 在编译期嵌入；
//! 监听整个目录，确保新增或修改语言资源后重新编译即可生效，无需触碰源文件。
fn main() {
    println!("cargo:rerun-if-changed=locales");
}
