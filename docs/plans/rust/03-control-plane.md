# 03 — 控制面：HTTP / CGI / Unix-Socket 网关、鉴权、静态与下载

> 对应现有 `backend/http_dispatcher/`（`dispatcher.py`、`http_server.py`、`auth.py`）。Rust 版必须完整复刻其路由、鉴权、静态与下载语义。

## 1. 传输形态

| 形态 | 现有实现 | Rust 落点 | 说明 |
|---|---|---|---|
| TCP HTTP（server） | `http_server.build()` + `ThreadedHTTPServer` | `eui-http` feature `server` | 桌面本地、Linux、OpenWrt、Android 本地 |
| CGI | `dispatcher.http_handle(cgi_module=True)` + `app/ui/index.cgi` | `eui-http` feature `cgi` | 飞牛默认入口（请求级进程，必选） |
| Unix-Socket 网关 | `main_fn.py`（`build_unix` 监听 `app.sock`） | `eui-http` feature `server` 的 unix 监听变体 | 飞牛可选形态（常驻，见 `07-fnos-openwrt.md`） |

- 三种形态共用 `eui-http` 的路由、鉴权、静态、下载与服务层；仅 transport 适配器不同。
- `server`/`cgi` 按 feature 裁剪；Unix socket 监听复用 `server` feature 的监听器抽象。

## 2. base_uri 契约（必须逐字节对齐）

前端构建已固化路径（`frontend/vite.config.js`）：

- `BASE = '/cgi/ThirdParty/EasyTier-EUI/index.cgi'`（可被 `BASE_URI` 环境变量覆盖）
- `API_BASE = BASE + '/api'`
- 生产构建 `base = BASE`

后端解析（对齐 `dispatcher.get_request`）：

- API 路由：`uri_path` 三段且首段为 `api` → `module = actions.{uri_path[1]}`、`function = uri_path[2]`。
- 非 API 路径：回退静态资源（`FRONTEND_PATH` 下按 `resource_uri` 解析，空则 `index.html`），`..` 拒绝。
- `base_uri != '/'` 时先 `replace(base_uri, '')`，不匹配 base_uri 则 302 到 base_uri。

Rust 版要求：
- 路由表显式注册（替代 `importlib + getattr` 动态派发），但**保留 `<module>/<function>` 兼容派发**和参数合并（query + JSON body，query 覆盖/补充）。
- `Request { method, path, query, headers, body, peer_addr, base_uri }`；`Response { status, headers, body/stream }`。
- 每个 target 的 base_uri 必须可配置且默认对齐现有值；不硬编码在业务逻辑里。

## 3. 鉴权（对齐 `auth.py`）

- 访问密码 PBKDF2-HMAC-SHA256（对齐现有 `auth.py`，兼容旧哈希）、常量时间比较、不存明文；后续可"验证旧 + 重新哈希"渐进升级。
- HttpOnly Cookie token（HMAC 签名 `_sign/_verify`），滑动续期 `verify_and_renew`，`Set-Cookie` 下发。
- 鉴权闸门 `_enforce_access`：
  - 未启用密码 → 放行；
  - `login/reset_password` 免令牌；
  - 本机回环 + 未开启本地访问认证 → 放行，但仍拦截跨站（CSRF：Origin/Host + 自定义头校验）；
  - 反代/飞牛网关：识别 `X-Real-IP`/代理标记（`_is_proxy_marker`），按配置决定信任 `X-Forwarded-*`；
  - 下载端点白名单（`DOWNLOAD_ENDPOINTS`）允许 URL 一次性 token（外部下载器无 Cookie）。
- **实现级约束**（CGI/无状态下必须落盘或签名自包含）：
  - 登录限流：`_AttemptGuard` 计数 + `Retry-After` 头（前端已消费 `retryAfter`），CGI 下计数需落盘或签名；
  - 一次性下载 token：`issue_download_token` + 落盘 + `_sweep_download_tokens` 定期清理过期；
  - **仅 HTTPS 才下发 `Secure` Cookie**（`_cookie_secure_flag`）；
  - 本机回环视为本机（`is_local_ip`，仅 `127.0.0.1`/`::1`/`localhost`，**不含局域网**）；回环豁免但 CSRF 仍拦截。
- GUI 内嵌 HTTP 使用随机端口 + 启动时随机 access token（写入 URL/Cookie），避免任意本地网页调用管理 API。

## 4. 路由与错误

- 统一错误 JSON `{ code, data }`，`code != 0` 为错误；HTTP 状态码与 `Retry-After` 等头保留。
- 错误映射（对齐 `dispatcher.http_handle` 的 except 链）：`HttpException`（含 301/302/401/403）、`ImportError→500`、`AttributeError→404`、其他→500 且生产环境不暴露堆栈。
- locale/语言头（`Accept-Language` → 语言）在一个中间件处理；错误消息支持多语言。

## 5. 静态资源与缓存

- 静态路径规范化防目录穿越；压缩包解压防 Zip Slip。
- 缓存策略（对齐现有）：hash 资源（js/css/png/svg/woff2 等）`Cache-Control: public, max-age=31536000, immutable`；`html` `no-cache`。
- 流式写出，不整文件读入内存。

## 6. 下载响应（对齐 `HttpResponse`）

> 注意：这是「响应下载」（服务端把本地文件流式下发）。「主动下载」（后端作为 HTTP 客户端从 GitHub 拉取包）见 `10-implementation-contract.md` §9。

- `Content-Type` 按扩展名映射（html/css/js/json/png/jpg/gif/svg/woff/woff2，缺省 `application/octet-stream`）。
- `Content-Length` 显式；`Content-Disposition` 支持 RFC 5987：ASCII 用 `filename="..."`，含非 ASCII 用 `filename*`。
- 流式 64KB 分块；`BrokenPipe` 静默处理。
- 下载端点需要一次性 token 时由鉴权层放行（见 3）。

## 7. 单实例、TLS 与优雅退出

- 单实例锁：`server.pid` + 进程身份校验（`cmdline` 含 `easytier-eui` 等标记，防 PID 复用误判），对齐 `_acquire_instance_lock` 的 docker/Android/普通三分支。
- HTTPS（自签证书，仅非飞牛）：同端口协议嗅探（TLS ClientHello 首字节 0x16）决定明文或 TLS；明文 301 到 https；证书缺失/生成失败回退纯 HTTP。桌面壳加载前探测实际协议（`_probe_server_https`）。
- 优雅退出：停止接收新连接 → 有界等待 → 关闭；不主动停止独立核心进程。
- 运行时重启 Web 服务（`settings.restart_web`）重建 server 以应用 HTTPS/日志配置。

## 8. 长任务与无状态

- 版本下载/自升级等长任务：请求内同步（受超时限制）或写任务文件交独立 worker，UI 轮询（`data/tasks/*.json`）。
- CGI/无状态：登录 token、下载 token、限流计数、任务状态必须落盘或签名自包含；禁止响应结束后进程仍跑线程。
- 不支持 SSE/WebSocket/长轮询（现有前端即轮询），飞牛网关形态同样以轮询为主。

## 9. 验收

- 同一请求集在 server / cgi / unix-socket 三种 transport 下响应一致（契约测试）。
- base_uri 三段路由、静态回退、下载 disposition、鉴权/限流/一次性 token 全部有回归。
