-- rvifm frecency Neovim 集成（FRE-3/FRE-INTEG；契约 docs/FRECENCY-CONTRACT.md §5）
-- 用法：由 integrate/install.sh 安装到 ~/.config/nvim/rvifm-frecency.lua 并在
-- init.lua 写入 marked dofile 行；也可手动 dofile('<绝对路径>')。
-- 打开文件后异步记录到 rvifm frecency（file topic）。
-- 与独立 frecency 对齐：BufReadPre 保留用户输入路径、$PWD 符号链接保留、
-- 最近 5 秒精确路径去重（rvifm recent 只读检查）。

local group = vim.api.nvim_create_augroup("RvifmFrecency", { clear = true })

local function absolute_input_path(path)
    if not path or path == "" then return "" end

    -- Neovim may resolve symlinks in the buffer name before BufReadPost.
    -- Only complete relative paths here; never call :p / fs_realpath, so the
    -- path form typed by the user is preserved.
    if path == "~" then
        return vim.env.HOME or path
    elseif path:sub(1, 2) == "~/" then
        return (vim.env.HOME or "~") .. path:sub(2)
    elseif path:sub(1, 1) == "/" or path:match("^%a:[/\\]")
        or path:match("^[/\\][/\\]") then
        return path
    end

    local cwd = vim.fn.getcwd()
    local pwd = vim.env.PWD
    if pwd and pwd:sub(1, 1) == "/" then
        -- rvifm 可能以相对 %c 启动 Neovim，而进程 cwd 是物理目录、PWD 仍是
        -- 用户符号链接路径；仅当两者指向同一 inode 时信任 PWD。
        local cwd_stat = vim.loop.fs_stat(cwd)
        local pwd_stat = vim.loop.fs_stat(pwd)
        if cwd_stat and pwd_stat and cwd_stat.dev == pwd_stat.dev
            and cwd_stat.ino == pwd_stat.ino then
            cwd = pwd
        end
    end
    local sep = (cwd:sub(-1) == "/" or path:sub(1, 1) == "/") and "" or "/"
    return cwd .. sep .. path
end

-- 打开已有文件：先只读检查 file topic 最近 5 秒是否已有精确路径记录
-- （rvifm TUI 打开文件会先 record_file_open，避免同一导航重复计分）。
local function record_existing_file(path)
    vim.fn.jobstart(
        { "rvifm", "recent", "--topic", "file", "--within", "5", path },
        {
            on_exit = function(_, code)
                if code ~= 0 then
                    pcall(vim.fn.jobstart, { "rvifm", "record", "--topic", "file", path })
                end
            end,
        }
    )
end

-- BufReadPre：ev.file 仍是用户传入的原始路径，先保存（BufReadPost 的
-- buffer name 可能已经解析符号链接）。
vim.api.nvim_create_autocmd("BufReadPre", {
    group = group,
    callback = function(ev)
        vim.b[ev.buf].rvifm_input_path = absolute_input_path(ev.file)
    end,
})

vim.api.nvim_create_autocmd({ "BufReadPost", "BufNewFile" }, {
    group = group,
    callback = function(ev)
        local path
        if ev.event == "BufNewFile" then
            path = absolute_input_path(ev.file)
            vim.b[ev.buf].rvifm_input_path = path
        else
            path = vim.b[ev.buf].rvifm_input_path or absolute_input_path(ev.file)
        end
        if path == "" then return end
        -- 跳过目录、非 file 缓冲区（NvimTree/help/插件）与 URI。
        local stat = vim.loop.fs_stat(path)
        if stat and stat.type == "directory" then return end
        if vim.bo[ev.buf].buftype ~= "" then return end
        if path:match("^%a[%w+.-]*://") then return end
        if ev.event == "BufNewFile" then
            -- 新文件不可能被 vifm 预先记录，直接追加（jobstart 失败静默）。
            pcall(vim.fn.jobstart, { "rvifm", "record", "--topic", "file", path })
        else
            record_existing_file(path)
        end
    end,
})
