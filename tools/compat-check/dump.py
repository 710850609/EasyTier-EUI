#!/usr/bin/env python3
"""生成 parity 参考（golden）：用 Python 标准库读配置，输出规范化 JSON。

这是「双跑对照」的 Python 侧：backend 的 app_settings/et_run_info 本质就是 json.load，
config 用 tomlkit（值语义同 tomllib）。这里用标准库复刻值语义，作为 Rust 端的参照。

用法：
    python3 dump.py <fixtures_dir> <out.json>

fixtures_dir 结构：
    setting.json
    et_run.json
    config/*.toml

重新生成 golden（fixtures 变更后）：
    python3 tools/compat-check/dump.py \
        rust/crates/foundation/eui-config/tests/fixtures \
        rust/crates/foundation/eui-config/tests/golden/parity.json
"""
import json
import sys
import tomllib
from pathlib import Path


def main() -> None:
    fixtures = Path(sys.argv[1])
    out = Path(sys.argv[2])

    setting = json.loads((fixtures / "setting.json").read_text(encoding="utf-8"))
    et_run = json.loads((fixtures / "et_run.json").read_text(encoding="utf-8"))

    configs = {}
    cfg_dir = fixtures / "config"
    for p in sorted(cfg_dir.glob("*.toml")):
        with open(p, "rb") as f:
            configs[p.name] = tomllib.load(f)

    result = {"setting": setting, "et_run": et_run, "config": configs}
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(
        json.dumps(result, ensure_ascii=False, indent=2, sort_keys=True),
        encoding="utf-8",
    )
    print(f"wrote {out}")


if __name__ == "__main__":
    main()
