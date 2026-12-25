import os
import sys
import time

# 以 backend 为 cwd 运行：把 cwd 加入 sys.path，使 utils/actions/et_adapters 可导入
sys.path.insert(0, os.getcwd())

import main_noui  # noqa: E402

port = int(sys.argv[1]) if len(sys.argv) > 1 else 15678
r = main_noui.start_server('127.0.0.1', port)
print(f"READY port={r['port']} pid={os.getpid()}", flush=True)
while True:
    time.sleep(1)
