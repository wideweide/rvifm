//! M38-3：`rvifm init <shell>`——shell 集成初始化脚本（一行接入）。
//! `cd` 后 record（进入目录记录）、快捷键调交互列表（Ctrl-T bash/zsh；fish
//! 绑定）。FRE-2：追加 frecency shell 函数（j/ji/o/M）。
//! FRE-INTEG：对齐独立 frecency 的 cd 兼容与交互选择语义，移除用户明确
//! 不对齐的 J/jc/je（2026-12-17）。
//! init 只输出脚本，不写用户 rc 文件（SPEC OUT_OF_SCOPE）。

/// 生成 shell 集成脚本（`shell` 由 main 分派保证合法）。
pub fn script(shell: &str) -> &'static str {
    match shell {
        "bash" => {
            r#"# rvifm shell 集成（bash）：cd 后记录 + Ctrl-T 交互路径 + frecency 函数
# 如 j/ji/o/M 与现有 alias 冲突，手动改名。
__rvifm_last_pwd=""
__rvifm_record() {
    local changed=0
    [ "$PWD" != "$__rvifm_last_pwd" ] && changed=1
    __rvifm_last_pwd=$PWD
    [ "$changed" = 1 ] || return 0
    case "$PWD" in
        /tmp/*|/run/*|/sys/*|/proc/*) return 0 ;;
    esac
    command rvifm record --topic dir "$PWD" >/dev/null 2>&1
}
[[ $- == *i* ]] && PROMPT_COMMAND="__rvifm_record${PROMPT_COMMAND:+;$PROMPT_COMMAND}"
__rvifm_pick() {
    local sel
    sel=$(command rvifm list --topic dir --interactive --query "$READLINE_LINE") || return
    [ -n "$sel" ] || return
    READLINE_LINE="${sel%%$'\n'*}"
    READLINE_POINT=${#READLINE_LINE}
}
# FIX-SHELL-JR-1：Ctrl-T 已被其它工具（如 fzf）绑定时仅提示并跳过，不静默覆盖。
if bind -p '"\C-t"' 2>/dev/null | grep -q '__rvifm_pick'; then
    :
elif bind -p '"\C-t"' 2>/dev/null | grep -q '"\C-t"'; then
    printf 'rvifm: Ctrl-T 已绑定其它命令，保留原绑定（可用 jr）\n' >&2
else
    bind -x '"\C-t": __rvifm_pick'
fi
__rvifm_emit_path() {
    local path=$1
    case "$path" in
        /*) ;;
        *) path=$(readlink -f -- "$path" 2>/dev/null || printf '%s/%s' "$PWD" "$path") ;;
    esac
    printf '%s\n' "$path"
}

# --- frecency shell 函数（FRE-2/FRE-INTEG；契约 docs/FRECENCY-CONTRACT.md §4）---
# j：cd 到最优匹配目录（-、已存在目录与空参按 cd 兼容）；ji：交互选目录并 cd；
# o：unified 历史（目录 cd / 文件输出路径）；M：给当前目录打 keyword 书签。
j() {
    if [ $# -eq 0 ]; then
        command cd -- "$HOME"
        return $?
    fi
    if [ $# -eq 1 ]; then
        if [ "$1" = "-" ]; then
            command cd -
            return $?
        fi
        if [ -d "$1" ]; then
            command cd -- "$1"
            return $?
        fi
    fi
    local sel
    sel=$(command rvifm list --topic dir --query "$*")
    if [ $? -ne 0 ] || [ -z "$sel" ]; then
        printf 'rvifm: no history match for: %s\n' "$*" >&2
        return 1
    fi
    sel=${sel%%$'\n'*}
    command cd -- "$sel"
}
ji() {
    local sel
    if [ $# -gt 0 ]; then
        sel=$(command rvifm list --topic dir --interactive --query "$*") || return 0
    else
        sel=$(command rvifm list --topic dir --interactive) || return 0
    fi
    sel=${sel%%$'\n'*}
    [ -n "$sel" ] || return 0
    command cd -- "$sel"
}
o() {
    if [ $# -eq 1 ]; then
        if [ -d "$1" ]; then
            command cd -- "$1"
            return $?
        fi
        if [ -f "$1" ]; then
            __rvifm_emit_path "$1"
            return $?
        fi
    fi
    local sel
    if [ $# -gt 0 ]; then
        sel=$(command rvifm list --topic unified --query "$*")
        if [ $? -ne 0 ] || [ -z "$sel" ]; then
            printf 'rvifm: no history match for: %s\n' "$*" >&2
            return 1
        fi
        sel=${sel%%$'\n'*}
    else
        sel=$(command rvifm list --topic unified --interactive) || return 0
        sel=${sel%%$'\n'*}
        [ -n "$sel" ] || return 0
    fi
    if [ -d "$sel" ]; then
        command cd -- "$sel"
    else
        __rvifm_emit_path "$sel"
    fi
}
M() {
    if [ $# -ne 1 ]; then
        echo "用法: M <keyword>" >&2
        return 2
    fi
    command rvifm record --topic dir --keyword "$1" "$PWD"
}

# FIX-SHELL-JR-1：jr（jump to run）——rvifm cmd 交互选历史命令，选中项插入当前输入行。
__rvifm_cmd_widget() {
    local q="${1:-$READLINE_LINE}"
    local sel
    sel=$(command rvifm cmd "$q") || return
    [ -n "$sel" ] || return
    READLINE_LINE="${sel%%$'\n'*}"
    READLINE_POINT=${#READLINE_LINE}
}
jr() {
    local sel
    sel=$(command rvifm cmd "$*") || return
    [ -n "$sel" ] || return
    printf '%s\n' "${sel%%$'\n'*}"
}
bind -x '"\ej": __rvifm_cmd_widget'
if [ "${RVIFM_BIND_CTRL_R:-}" = 1 ]; then
    bind -x '"\C-r": __rvifm_cmd_widget'
fi
"#
        }
        "zsh" => {
            r#"# rvifm shell 集成（zsh）：cd 后记录 + Ctrl-T 交互路径 + frecency 函数
# 如 j/ji/o/M 与现有 alias 冲突，手动改名。
__rvifm_record() {
    case "$PWD" in
        /tmp/*|/run/*|/sys/*|/proc/*) return 0 ;;
    esac
    command rvifm record --topic dir "$PWD" >/dev/null 2>&1
}
autoload -Uz add-zsh-hook && add-zsh-hook chpwd __rvifm_record
__rvifm_pick() {
    local sel
    sel=$(command rvifm list --topic dir --interactive --query "$BUFFER") || return
    [ -n "$sel" ] || return
    BUFFER="${sel%%$'\n'*}"
    CURSOR=${#BUFFER}
}
zle -N __rvifm_pick
# FIX-SHELL-JR-1：Ctrl-T 已被其它工具（如 fzf）绑定时仅提示并跳过。
case "$(bindkey '^T' 2>/dev/null)" in
    *__rvifm_pick*) ;;
    '') bindkey '^T' __rvifm_pick ;;
    *) printf 'rvifm: Ctrl-T 已绑定其它命令，保留原绑定（可用 jr）\n' >&2 ;;
esac
__rvifm_emit_path() {
    local path=$1
    case "$path" in
        /*) ;;
        *) path=$(readlink -f -- "$path" 2>/dev/null || printf '%s/%s' "$PWD" "$path") ;;
    esac
    printf '%s\n' "$path"
}

# --- frecency shell 函数（FRE-2/FRE-INTEG；契约 docs/FRECENCY-CONTRACT.md §4）---
j() {
    if [ $# -eq 0 ]; then
        command cd -- "$HOME"
        return $?
    fi
    if [ $# -eq 1 ]; then
        if [ "$1" = "-" ]; then
            command cd -
            return $?
        fi
        if [ -d "$1" ]; then
            command cd -- "$1"
            return $?
        fi
    fi
    local sel
    sel=$(command rvifm list --topic dir --query "$*")
    if [ $? -ne 0 ] || [ -z "$sel" ]; then
        printf 'rvifm: no history match for: %s\n' "$*" >&2
        return 1
    fi
    sel=${sel%%$'\n'*}
    command cd -- "$sel"
}
ji() {
    local sel
    if [ $# -gt 0 ]; then
        sel=$(command rvifm list --topic dir --interactive --query "$*") || return 0
    else
        sel=$(command rvifm list --topic dir --interactive) || return 0
    fi
    sel=${sel%%$'\n'*}
    [ -n "$sel" ] || return 0
    command cd -- "$sel"
}
o() {
    if [ $# -eq 1 ]; then
        if [ -d "$1" ]; then
            command cd -- "$1"
            return $?
        fi
        if [ -f "$1" ]; then
            __rvifm_emit_path "$1"
            return $?
        fi
    fi
    local sel
    if [ $# -gt 0 ]; then
        sel=$(command rvifm list --topic unified --query "$*")
        if [ $? -ne 0 ] || [ -z "$sel" ]; then
            printf 'rvifm: no history match for: %s\n' "$*" >&2
            return 1
        fi
        sel=${sel%%$'\n'*}
    else
        sel=$(command rvifm list --topic unified --interactive) || return 0
        sel=${sel%%$'\n'*}
        [ -n "$sel" ] || return 0
    fi
    if [ -d "$sel" ]; then
        command cd -- "$sel"
    else
        __rvifm_emit_path "$sel"
    fi
}
M() {
    if [ $# -ne 1 ]; then
        echo "用法: M <keyword>" >&2
        return 2
    fi
    command rvifm record --topic dir --keyword "$1" "$PWD"
}

# FIX-SHELL-JR-1：jr（jump to run）——rvifm cmd 交互选历史命令，选中项插入当前输入行。
__rvifm_cmd_widget() {
    local q="${1:-$BUFFER}"
    local sel
    sel=$(command rvifm cmd "$q") || return
    [ -n "$sel" ] || return
    BUFFER="${sel%%$'\n'*}"
    CURSOR=${#BUFFER}
    zle reset-prompt
}
zle -N __rvifm_cmd_widget
bindkey '^[j' __rvifm_cmd_widget
jr() {
    local sel
    sel=$(command rvifm cmd "$*") || return
    [ -n "$sel" ] || return
    printf '%s\n' "${sel%%$'\n'*}"
}
if [ "${RVIFM_BIND_CTRL_R:-}" = 1 ]; then
    bindkey '^R' __rvifm_cmd_widget
fi
"#
        }
        "fish" => {
            r#"# rvifm shell 集成（fish）：cd 后记录 + Ctrl-T 交互路径 + frecency 函数
# 如 j/ji/o/M 与现有 alias 冲突，手动改名。
function __rvifm_record --on-variable PWD
    if string match -qr '^(/tmp/|/run/|/sys/|/proc/)' -- "$PWD"
        return
    end
    command rvifm record --topic dir "$PWD" >/dev/null 2>&1
end
function __rvifm_pick
    set -l q (commandline -b)
    set -l sel (command rvifm list --topic dir --interactive --query "$q")
    if test $status -eq 0 -a -n "$sel"
        commandline -r -- "$sel[1]"
    end
end
# FIX-SHELL-JR-1：Ctrl-T 已被其它工具（如 fzf）绑定时仅提示并跳过。
function __rvifm_bind_if_free
    set -l current (bind $argv[1] 2>/dev/null)
    if test -n "$current"; and not string match -q '*__rvifm_*' -- "$current"
        echo "rvifm: $argv[3] 已绑定 $current，保留原绑定（可用 jr）" >&2
        return 0
    end
    bind $argv[1] $argv[2]
end
__rvifm_bind_if_free \ct __rvifm_pick 'Ctrl-T'
function __rvifm_emit_path
    set -l path $argv[1]
    if not string match -q '/*' -- "$path"
        set -l abs (readlink -f -- "$path" 2>/dev/null)
        if test -n "$abs"
            set path $abs
        else
            set path "$PWD/$path"
        end
    end
    printf '%s\n' "$path"
end

# --- frecency shell 函数（FRE-2/FRE-INTEG；契约 docs/FRECENCY-CONTRACT.md §4）---
function j
    if test (count $argv) -eq 0
        builtin cd $HOME
        return
    end
    if test (count $argv) -eq 1
        if test "$argv[1]" = "-"
            # fish 的 builtin cd 不识别 `-`；用 fish cd 的上一目录语义。
            cd -
            return
        end
        if test -d "$argv[1]"
            builtin cd -- "$argv[1]"
            return
        end
    end
    set -l q (string join ' ' -- $argv)
    set -l sel (command rvifm list --topic dir --query "$q")
    if test $status -ne 0 -o -z "$sel"
        echo "rvifm: no history match for: $q" >&2
        return 1
    end
    builtin cd -- "$sel[1]"
end
function ji
    set -l q (string join ' ' -- $argv)
    set -l sel
    if test -n "$q"
        set sel (command rvifm list --topic dir --interactive --query "$q")
    else
        set sel (command rvifm list --topic dir --interactive)
    end
    set -l rc $status
    test $rc -eq 0; or return 0
    test -n "$sel"; or return 0
    builtin cd -- "$sel[1]"
end
function o
    if test (count $argv) -eq 1
        if test -d "$argv[1]"
            builtin cd -- "$argv[1]"
            return
        end
        if test -f "$argv[1]"
            __rvifm_emit_path "$argv[1]"
            return
        end
    end
    set -l sel
    if test (count $argv) -gt 0
        set -l q (string join ' ' -- $argv)
        set sel (command rvifm list --topic unified --query "$q")
        if test $status -ne 0 -o -z "$sel"
            echo "rvifm: no history match for: $q" >&2
            return 1
        end
        set sel $sel[1]
    else
        set sel (command rvifm list --topic unified --interactive)
        set -l rc $status
        test $rc -eq 0; or return 0
        test -n "$sel"; or return 0
        set sel $sel[1]
    end
    if test -d "$sel"
        builtin cd -- "$sel"
    else
        __rvifm_emit_path "$sel"
    end
end
function M
    if test (count $argv) -ne 1
        echo "用法: M <keyword>" >&2
        return 2
    end
    command rvifm record --topic dir --keyword $argv[1] "$PWD"
end

# FIX-SHELL-JR-1：jr（jump to run）——rvifm cmd 交互选历史命令，选中项插入当前输入行。
function __rvifm_cmd_widget
    set -l q (string join ' ' -- $argv)
    if test -z "$q"
        set q (commandline -b)
    end
    set -l sel (command rvifm cmd "$q")
    test $status -eq 0; or return
    test -n "$sel"; or return
    commandline -r -- "$sel[1]"
    commandline -f repaint
end
function jr
    __rvifm_cmd_widget $argv
end
if set -q RVIFM_BIND_CTRL_R
    set -l current (bind \cr 2>/dev/null)
    if test -n "$current"; and not string match -q '*__rvifm_*' -- "$current"
        echo "rvifm: Ctrl-R 已绑定 $current，按 RVIFM_BIND_CTRL_R 覆盖" >&2
    end
    bind \cr __rvifm_cmd_widget
end
"#
        }
        "powershell" => {
            r#"# rvifm shell 集成（PowerShell）：cd 后记录 + Ctrl-T 调 list --interactive
function prompt {
    command rvifm record --topic dir "$PWD" 2>$null | Out-Null
    "PS $PWD> "
}
if (Get-Module -ListAvailable PSReadLine) {
    $existing = Get-PSReadLineKeyHandler -Chord Ctrl+t -ErrorAction SilentlyContinue
    if ($existing -and $existing.FunctionDescription -notmatch 'rvifm') {
        Write-Warning 'rvifm: Ctrl-T 已绑定其它命令，保留原绑定（可用 jr）'
    } else {
        Set-PSReadLineKeyHandler -Chord Ctrl+t -ScriptBlock {
            $sel = command rvifm list --topic dir --interactive 2>$null | Select-Object -First 1
            if ($sel) { [Microsoft.PowerShell.PSConsoleReadLine]::Insert("$sel") }
        }
    }
}
# FIX-SHELL-JR-1：jr（jump to run）——rvifm cmd 交互选历史命令，插入当前输入行。
function jr {
    $q = ($args -join ' ')
    $sel = command rvifm cmd $q 2>$null | Select-Object -First 1
    if ($sel) {
        if (Get-Module -ListAvailable PSReadLine) {
            [Microsoft.PowerShell.PSConsoleReadLine]::Insert("$sel")
        } else {
            Write-Output $sel
        }
    }
}
if ($env:RVIFM_BIND_CTRL_R -eq '1' -and (Get-Module -ListAvailable PSReadLine)) {
    Set-PSReadLineKeyHandler -Chord Ctrl+r -ScriptBlock {
        $sel = command rvifm cmd 2>$null | Select-Object -First 1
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
        // FRE-2/FRE-INTEG：cd-record + Ctrl-T 保留；j/ji/o/M 追加；J/jc/je 不提供。
        for shell in ["bash", "zsh", "fish"] {
            let s = script(shell);
            assert!(s.contains("record --topic dir"), "{shell}: cd-record 保留");
            assert!(
                s.contains("list --topic dir --interactive"),
                "{shell}: Ctrl-T/ji 用 list --interactive：{}",
                s.lines()
                    .find(|l| l.contains("--interactive"))
                    .unwrap_or("")
            );
            for fn_name in ["j", "ji", "o", "M"] {
                let decl = if shell == "fish" {
                    format!("function {fn_name}\n")
                } else {
                    format!("{fn_name}() {{\n")
                };
                assert!(s.contains(&decl), "{shell}: 缺函数 {fn_name}");
            }
            for removed in ["J", "jc", "je"] {
                let decl = if shell == "fish" {
                    format!("function {removed}\n")
                } else {
                    format!("{removed}() {{\n")
                };
                assert!(
                    !s.contains(&decl),
                    "{shell}: 不应提供 {removed}（用户裁决不对齐）"
                );
            }
            assert!(s.contains("list --topic unified"), "{shell}: o 走 unified");
            assert!(
                s.contains("list --topic dir --query"),
                "{shell}: j 走 dir list"
            );
            assert!(
                s.contains("record --topic dir --keyword"),
                "{shell}: M 走 record keyword"
            );
            assert!(s.contains("alias 冲突"), "{shell}: 冲突警告注释");
            assert!(
                s.contains("/tmp/*|/run/*|/sys/*|/proc/*")
                    || s.contains("/tmp/|/run/|/sys/|/proc/"),
                "{shell}: 跳过临时目录记录"
            );
        }
        let bash = script("bash");
        assert!(bash.contains("\"$1\" = \"-\""), "bash j 支持 -");
        assert!(bash.contains("[ -d \"$1\" ]"), "bash j/o 支持已存在目录");
        assert!(bash.contains("--interactive"), "bash 交互路径");
        let fish = script("fish");
        assert!(
            fish.contains("string join ' ' -- $argv"),
            "fish 用 $argv 拼接查询"
        );
        assert!(fish.contains("$sel[1]"), "fish 取首行结果");
        let ps = script("powershell");
        assert!(
            ps.contains("record --topic dir"),
            "powershell: cd-record 保留"
        );
        assert!(
            ps.contains("list --topic dir --interactive"),
            "powershell: Ctrl-T 与其它 shell 统一走 list --interactive"
        );
        assert!(
            !ps.contains("rvifm pick"),
            "powershell: 不调用无管道输入的 pick"
        );
    }

    #[test]
    fn init_unknown_shell_is_empty() {
        assert_eq!(script("tcsh"), "");
    }
}

#[cfg(test)]
mod jr_tests {
    use super::script;

    #[test]
    fn fix_shell_jr_1_all_shells_expose_jr_and_guard_bindings() {
        for shell in ["bash", "zsh", "fish", "powershell"] {
            let s = script(shell);
            assert!(s.contains("jr"), "{shell}: 应提供 jr 函数");
            assert!(s.contains("rvifm cmd"), "{shell}: jr 应调用 rvifm cmd");
            assert!(
                s.contains("Ctrl-T") || s.contains("Ctrl+t"),
                "{shell}: Ctrl-T 冲突提示"
            );
            assert!(s.contains("RVIFM_BIND_CTRL_R"), "{shell}: Ctrl-R 显式开关");
        }
        assert!(
            script("fish").contains("commandline -r"),
            "fish jr 插回输入行"
        );
        assert!(script("zsh").contains("BUFFER="), "zsh widget 插回输入行");
        assert!(
            script("bash").contains("READLINE_LINE="),
            "bash widget 插回输入行"
        );
    }
}
