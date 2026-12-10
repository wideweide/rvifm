#!/usr/bin/env python3
"""LARGE-DIR-3：10k 目录 TUI 首帧可复跑基准（pty，24x80）。

用法：
    python3 scripts/perf_10k.py [--rvifm PATH] [--vifm PATH] [--count 10000] [--samples 5] [--perf-log PATH]

输出两端「路径标记 + 首个条目同时出现」的耗时中位数与原始样本。
按键注入耗时不计入；每次采样前做一次预热以排除冷页缓存影响。
拿不到标记时打印「未测」，不做估算。
"""

import argparse
import fcntl
import os
import pty
import select
import shutil
import statistics
import struct
import sys
import tempfile
import termios
import time

MARKER_DIR = "vq7mark"
MARKER_ENTRY = b"f0000"


def run(binary, cwd, env, samples, timeout_ms=12000):
    values = []
    for _ in range(samples + 1):  # 第一次预热
        pid, fd = pty.fork()
        if pid == 0:
            os.environ.update(env)
            os.chdir(cwd)
            try:
                os.execv(binary, [binary])
            except Exception:
                os._exit(127)
        fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", 24, 80, 0, 0))
        start = time.perf_counter_ns()
        buf = b""
        found = None
        deadline = start + timeout_ms * 1_000_000
        while time.perf_counter_ns() < deadline:
            if select.select([fd], [], [], 0.01)[0]:
                try:
                    data = os.read(fd, 65536)
                except OSError:
                    break
                if not data:
                    break
                buf += data
                if MARKER_DIR.encode() in buf and MARKER_ENTRY in buf:
                    found = (time.perf_counter_ns() - start) / 1e6
                    break
        try:
            os.kill(pid, 9)
        except OSError:
            pass
        os.waitpid(pid, 0)
        os.close(fd)
        values.append(found)
    warmup, measured = values[0], values[1:]
    ok = [v for v in measured if v is not None]
    return warmup, measured, (statistics.median(ok) if ok else None)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--rvifm", default="./target/release/rvifm")
    ap.add_argument("--vifm", default="/usr/local/bin/vifm")
    ap.add_argument("--count", type=int, default=10000)
    ap.add_argument("--samples", type=int, default=5)
    ap.add_argument("--perf-log", default=None)
    args = ap.parse_args()

    env = os.environ.copy()
    for key in ("TMUX", "STY", "NO_COLOR", "EDITOR", "SHELL"):
        env.pop(key, None)
    env["RVIFM_IMAGE_PROTOCOL_QUERY"] = "0"
    home = tempfile.mkdtemp(prefix="perf10k-home-")
    env["HOME"] = home
    os.makedirs(os.path.join(home, ".config", "rvifm"), exist_ok=True)
    with open(os.path.join(home, ".config", "rvifm", "config.toml"), "w") as f:
        f.write("[ui]\nshow_hidden = false\n")
    big = tempfile.mkdtemp(prefix=MARKER_DIR + "-")
    for i in range(args.count):
        open(os.path.join(big, f"f{i:06d}"), "w").close()
    if args.perf_log:
        env["RVIFM_PERF_LOG"] = args.perf_log
        try:
            os.remove(args.perf_log)
        except OSError:
            pass

    try:
        for name, binary in (("vifm", args.vifm), ("rvifm", os.path.abspath(args.rvifm))):
            if not os.path.exists(binary):
                print(f"{name}: 未测（二进制不存在: {binary}）")
                continue
            warm, samples, median = run(binary, big, env, args.samples)
            print(f"{name:6} warmup={round(warm, 1) if warm else '未测'}ms "
                  f"median={round(median, 2) if median else '未测'}ms "
                  f"samples={[round(v, 1) if v else None for v in samples]}")
    finally:
        shutil.rmtree(big, ignore_errors=True)
        shutil.rmtree(home, ignore_errors=True)


if __name__ == "__main__":
    main()
