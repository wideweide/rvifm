#!/usr/bin/env python3
"""审计指标：向导条目数、命令覆盖率、测试计数（单一事实源）。

用法：
  python3 scripts/doc_metrics.py          # 人类可读
  python3 scripts/doc_metrics.py --json   # 机器可读（harness_check R16 使用）
"""
import argparse
import glob
import json
import re
from pathlib import Path

root = Path(__file__).resolve().parent.parent

def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--json", action="store_true")
    args = ap.parse_args()

    tutor_files = sorted(glob.glob(str(root / "assets" / "tutor" / "*.toml")))
    tutor_text = "\n".join(Path(f).read_text(encoding="utf-8") for f in tutor_files)
    tutor_items = len(re.findall(r"^\[\[items\]\]", tutor_text, re.M))

    exec_src = (root / "src" / "app" / "exec.rs").read_text(encoding="utf-8")
    commands = sorted(set(re.findall(r'Some\("([a-z][a-z0-9_-]*)"\)', exec_src)))
    covered = [c for c in commands if re.search(r":" + re.escape(c) + r"\b", tutor_text)]
    missing = [c for c in commands if c not in covered]
    pct = round(len(covered) * 100.0 / len(commands), 1) if commands else 0.0

    tests_src = sum(
        p.read_text(encoding="utf-8", errors="replace").count("#[test]")
        for p in (root / "src").rglob("*.rs")
    )
    tests_integration = sum(
        p.read_text(encoding="utf-8", errors="replace").count("#[test]")
        for p in (root / "tests").rglob("*.rs")
    )

    # I18N-2：版本号读 Cargo.toml；英文档基线注释只读头部（英文档不进指标扫描）。
    manifest = (root / "Cargo.toml").read_text(encoding="utf-8")
    vm = re.search(r'^version = "([^"]+)"', manifest, re.M)
    version = vm.group(1) if vm else ""
    en_path = root / "README.en.md"
    en_head = "\n".join(en_path.read_text(encoding="utf-8").splitlines()[:6]) if en_path.exists() else ""
    bm = re.search(r"Translated from README\.md @ ([0-9a-f]+), version ([0-9.]+)", en_head)
    baseline_commit = bm.group(1) if bm else ""
    baseline_version = bm.group(2) if bm else ""

    data = {
        "tutor_modules": len(tutor_files),
        "tutor_items": tutor_items,
        "commands_total": len(commands),
        "commands_covered": len(covered),
        "coverage_pct": pct,
        "missing_commands": missing,
        "tests_src": tests_src,
        "tests_integration": tests_integration,
        "version": version,
        "en_baseline_commit": baseline_commit,
        "en_baseline_version": baseline_version,
    }
    if args.json:
        print(json.dumps(data, ensure_ascii=False, indent=2))
    else:
        print(f"tutor: {data['tutor_modules']} 模块 / {tutor_items} 项")
        print(f"commands: {len(covered)}/{len(commands)} 覆盖（{pct}%），缺: {', '.join(missing) or '无'}")
        print(f"tests: {tests_src} 单元 + {tests_integration} 集成")
        print(f"version: {version or '(缺失)'}")
        print(f"en baseline: {baseline_commit or '(缺失)'} @ {baseline_version or '(缺失)'}")
    return 0

if __name__ == "__main__":
    raise SystemExit(main())
