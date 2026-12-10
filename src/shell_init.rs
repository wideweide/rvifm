//! M38-3：`rvifm init <shell>`——shell 集成初始化脚本（一行接入）。
//! `cd` 后 record（进入目录记录）、快捷键调 pick（Ctrl-T bash/zsh；fish
//! 绑定）。FRE-2：追加 frecency shell 函数（j/ji/J/jc/je/o/M）。
//! init 只输出脚本，不写用户 rc 文件（SPEC OUT_OF_SCOPE）。

/// 生成 shell 集成脚本（`shell` 由 main 分派保证合法）。
pub fn script(shell: &str) -> &'static str {
    match shell {
        "bash" => {
            r#"# rvifm shell 集成（bash）：cd 后记录 + Ctrl-T 调 pick + frecency 函数
# 如 j/J/o/M 与现有 alias 冲突，手动改名。
__rvifm_record() { command rvifm record --topic dir "$PWD" >/dev/null 2>&1; }
[[ $- == *i* ]] && PROMPT_COMMAND="__rvifm_record${PROMPT_COMMAND:+;$PROMPT_COMMAND}"
__rvifm_pick() {
    local sel
    sel=$(command rvifm pick --topic dir "$READLINE_LINE" </dev/tty) && READLINE_LINE="$sel" && READLINE_POINT=${#READLINE_LINE}
}
bind -x '"\C-t": __rvifm_pick'

# --- frecency shell 函数（FRE-2；契约 docs/FRECENCY-CONTRACT.md §4）---
# j：cd 到最优匹配目录；J：输出文件路径；o：unified 交互；M：打 keyword 书签。
j() {
    if [ $# -eq 0 ]; then
        cd "$HOME"
        return $?
    fi
    local sel
    sel=$(command rvifm list --topic dir --query "$*") || return 1
    sel=${sel%%$'\n'*}
    if [ -z "$sel" ]; then
        echo "j: 无匹配目录" >&2
        return 1
    fi
    cd -- "$sel"
}
ji() {
    if [ $# -gt 0 ]; then
        command rvifm list --topic dir --query "$*"
    else
        command rvifm list --topic dir
    fi
}
J() {
    if [ $# -gt 0 ]; then
        command rvifm list --topic file --query "$*"
    else
        command rvifm list --topic file
    fi
}
jc() {
    local sel
    sel=$(J "$@") || return 1
    sel=${sel%%$'\n'*}
    if [ -z "$sel" ]; then
        echo "jc: 未选中文件" >&2
        return 1
    fi
    if command -v wl-copy >/dev/null 2>&1; then
        command wl-copy -p -- "$sel"
    elif command -v xclip >/dev/null 2>&1; then
        printf '%s' "$sel" | command xclip -selection clipboard
    else
        echo "jc: 未找到 wl-copy/xclip" >&2
        return 1
    fi
}
je() {
    local sel
    sel=$(J "$@") || return 1
    sel=${sel%%$'\n'*}
    if [ -z "$sel" ]; then
        echo "je: 未选中文件" >&2
        return 1
    fi
    ${EDITOR:-vi} -- "$sel"
}
o() {
    if [ $# -gt 0 ]; then
        command rvifm list --topic unified --query "$*"
    else
        command rvifm list --topic unified
    fi
}
M() {
    if [ $# -ne 1 ]; then
        echo "用法: M <keyword>" >&2
        return 2
    fi
    command rvifm record --topic dir --keyword "$1" "$PWD"
}
"#
        }
        "zsh" => {
            r#"# rvifm shell 集成（zsh）：cd 后记录 + Ctrl-T 调 pick + frecency 函数
# 如 j/J/o/M 与现有 alias 冲突，手动改名。
__rvifm_record() { command rvifm record --topic dir "$PWD" >/dev/null 2>&1 }
autoload -Uz add-zsh-hook && add-zsh-hook chpwd __rvifm_record
__rvifm_pick() {
    local sel
    sel=$(command rvifm pick --topic dir "$BUFFER" </dev/tty) && BUFFER="$sel" && CURSOR=${#BUFFER}
}
zle -N __rvifm_pick
bindkey '^T' __rvifm_pick

# --- frecency shell 函数（FRE-2；契约 docs/FRECENCY-CONTRACT.md §4）---
j() {
    if [ $# -eq 0 ]; then
        cd "$HOME"
        return $?
    fi
    local sel
    sel=$(command rvifm list --topic dir --query "$*") || return 1
    sel=${sel%%$'\n'*}
    if [ -z "$sel" ]; then
        echo "j: 无匹配目录" >&2
        return 1
    fi
    cd -- "$sel"
}
ji() {
    if [ $# -gt 0 ]; then
        command rvifm list --topic dir --query "$*"
    else
        command rvifm list --topic dir
    fi
}
J() {
    if [ $# -gt 0 ]; then
        command rvifm list --topic file --query "$*"
    else
        command rvifm list --topic file
    fi
}
jc() {
    local sel
    sel=$(J "$@") || return 1
    sel=${sel%%$'\n'*}
    if [ -z "$sel" ]; then
        echo "jc: 未选中文件" >&2
        return 1
    fi
    if command -v wl-copy >/dev/null 2>&1; then
        command wl-copy -p -- "$sel"
    elif command -v xclip >/dev/null 2>&1; then
        printf '%s' "$sel" | command xclip -selection clipboard
    else
        echo "jc: 未找到 wl-copy/xclip" >&2
        return 1
    fi
}
je() {
    local sel
    sel=$(J "$@") || return 1
    sel=${sel%%$'\n'*}
    if [ -z "$sel" ]; then
        echo "je: 未选中文件" >&2
        return 1
    fi
    ${EDITOR:-vi} -- "$sel"
}
o() {
    if [ $# -gt 0 ]; then
        command rvifm list --topic unified --query "$*"
    else
        command rvifm list --topic unified
    fi
}
M() {
    if [ $# -ne 1 ]; then
        echo "用法: M <keyword>" >&2
        return 2
    fi
    command rvifm record --topic dir --keyword "$1" "$PWD"
}
"#
        }
        "fish" => {
            r#"# rvifm shell 集成（fish）：cd 后记录 + Ctrl-T 调 pick + frecency 函数
# 如 j/J/o/M 与现有 alias 冲突，手动改名。
function __rvifm_record --on-variable PWD
    command rvifm record --topic dir "$PWD" >/dev/null 2>&1
end
function __rvifm_pick
    set -l sel (command rvifm pick --topic dir (commandline -b) </dev/tty)
    and commandline -r "$sel"
end
bind \ct __rvifm_pick

# --- frecency shell 函数（FRE-2；契约 docs/FRECENCY-CONTRACT.md §4）---
function j
    if test (count $argv) -eq 0
        cd $HOME
        return
    end
    set -l sel (command rvifm list --topic dir --query "$*")
    if test $status -ne 0; or test -z "$sel"
        echo "j: 无匹配目录" >&2
        return 1
    end
    cd -- (echo "$sel" | command head -n 1)
end
function ji
    if test (count $argv) -gt 0
        command rvifm list --topic dir --query "$*"
    else
        command rvifm list --topic dir
    end
end
function J
    if test (count $argv) -gt 0
        command rvifm list --topic file --query "$*"
    else
        command rvifm list --topic file
    end
end
function jc
    set -l sel (J $argv)
    if test $status -ne 0; or test -z "$sel"
        echo "jc: 未选中文件" >&2
        return 1
    end
    set -l sel (echo "$sel" | command head -n 1)
    if command -v wl-copy >/dev/null 2>&1
        command wl-copy -p -- "$sel"
    else if command -v xclip >/dev/null 2>&1
        printf '%s' "$sel" | command xclip -selection clipboard
    else
        echo "jc: 未找到 wl-copy/xclip" >&2
        return 1
    end
end
function je
    set -l sel (J $argv)
    if test $status -ne 0; or test -z "$sel"
        echo "je: 未选中文件" >&2
        return 1
    end
    set -l sel (echo "$sel" | command head -n 1)
    set -l ed $EDITOR
    if test -z "$ed"
        set ed vi
    end
    $ed -- "$sel"
end
function o
    if test (count $argv) -gt 0
        command rvifm list --topic unified --query "$*"
    else
        command rvifm list --topic unified
    end
end
function M
    if test (count $argv) -ne 1
        echo "用法: M <keyword>" >&2
        return 2
    end
    command rvifm record --topic dir --keyword $argv[1] "$PWD"
end
"#
        }
        "powershell" => {
            r#"# rvifm shell 集成（PowerShell）：cd 后记录 + Ctrl-T 调 pick
function prompt {
    command rvifm record --topic dir "$PWD" 2>$null | Out-Null
    "PS $PWD> "
}
if (Get-Module -ListAvailable PSReadLine) {
    Set-PSReadLineKeyHandler -Chord Ctrl+t -ScriptBlock {
        $sel = command rvifm pick --topic dir 2>$null | Select-Object -First 1
        if ($sel) { [Microsoft.PowerShell.PSConsoleReadLine]::Insert("$sel") }
    }
}
"#
        }
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::script;

    #[test]
    fn init_scripts_keep_cd_record_and_add_frecency_functions() {
        // FRE-2：cd-record + Ctrl-T 保留；j/ji/J/jc/je/o/M 追加。
        for shell in ["bash", "zsh", "fish"] {
            let s = script(shell);
            assert!(s.contains("record --topic dir"), "{shell}: cd-record 保留");
            assert!(s.contains("pick --topic dir"), "{shell}: Ctrl-T pick 保留");
            for fn_name in ["j", "ji", "J", "jc", "je", "o", "M"] {
                let decl = if shell == "fish" {
                    format!("function {fn_name}\n")
                } else {
                    format!("{fn_name}() {{\n")
                };
                assert!(s.contains(&decl), "{shell}: 缺函数 {fn_name}");
            }
            assert!(
                s.contains("list --topic unified"),
                "{shell}: o 走 unified list"
            );
            assert!(
                s.contains("list --topic dir --query"),
                "{shell}: j 走 dir list"
            );
            assert!(
                s.contains("list --topic file --query"),
                "{shell}: J 走 file list"
            );
            assert!(
                s.contains("record --topic dir --keyword"),
                "{shell}: M 走 record keyword"
            );
            assert!(s.contains("alias 冲突"), "{shell}: 冲突警告注释");
        }
    }

    #[test]
    fn init_unknown_shell_is_empty() {
        assert_eq!(script("tcsh"), "");
    }
}
