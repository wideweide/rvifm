-- rvifm frecency Neovim 集成（FRE-3；契约 docs/FRECENCY-CONTRACT.md §5）
-- 用法：在 init.vim/init.lua 中 dofile('<本文件路径>')
-- 打开文件后异步记录到 rvifm frecency（file topic）。
-- rvifm 与 Neovim 是两个独立二进制，各自写各自的 redb DB，无去重。

local group = vim.api.nvim_create_augroup("RvifmFrecency", { clear = true })

local function absolute_path(path)
    if not path or path == "" then return "" end
    if path:sub(1, 2) == "~/" then
        return (vim.env.HOME or "") .. path:sub(3)
    elseif path:sub(1, 1) == "/" or path:match("^%a:[/\\]") then
        return path
    end
    return vim.fn.getcwd() .. "/" .. path
end

vim.api.nvim_create_autocmd({ "BufReadPost", "BufNewFile" }, {
    group = group,
    callback = function(ev)
        local path = absolute_path(ev.file)
        if path == "" then return end
        -- 跳过目录与 URI 缓冲区（NvimTree、help、插件缓冲区等）。
        local stat = vim.loop.fs_stat(path)
        if stat and stat.type == "directory" then return end
        if vim.bo[ev.buf].buftype ~= "" then return end
        if path:match("^%a[%w+.-]*://") then return end
        -- 异步记录；jobstart 失败静默（不阻塞 Neovim）。
        pcall(vim.fn.jobstart, { "rvifm", "record", "--topic", "file", path })
    end,
})
