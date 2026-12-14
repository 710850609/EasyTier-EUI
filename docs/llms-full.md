# 飞牛应用开放平台

Full AI-readable developer documentation snapshot for 飞牛 fnOS.

Canonical index: https://developer.fnnas.com/llms.txt

---

Source: https://developer.fnnas.com/docs/guide

# 欢迎加入飞牛应用开发者平台

　　飞牛 fnOS 是一款年轻而强大的 NAS 操作系统。自2024年8月开放公测以来，截止2025年8月公测一周年之际，系统装机量已经超过 **90万**，APP设备数也已突破 **120万**。

　　我们的目标很简单：把飞牛 fnOS 打造成 **“存储系统界的 Windows”**。

　　我们相信，丰富的应用生态是实现这一目标的关键要素，而优秀的开发者是生态的核心驱动力。我们将以服务好开发者为导向，持续建设开发者平台，从而让更多飞牛用户受益。

---
## 为什么在飞牛 fnOS 上开发应用？

　　我们的用户覆盖家庭与中小企业，围绕娱乐、数据管理、备份协作等需求，存在大量可落地的应用机会。无论是面向大众的产品，还是解决小众但刚需的问题，只要是对用户有价值的应用，我们都欢迎。

　　用户之所以选择 NAS 与飞牛 fnOS，我们认为核心是以下原因，供您参考：

### 1. 数据安全与隐私
- 数据在本地自主管理，避免不必要的外部依赖
- 可控的访问与授权，满足个人与企业的隐私诉求

### 2. 私有本地服务器，场景丰富
- 家庭娱乐中心：支持在不同设备里播放 NAS 中的照片、视频与音乐，包括手机、平板、电脑、TV 等设备
- 本地 AI 与算力：部署智能相册等本地应用，享受 AI 的便利，同时数据不外流
- 备份与同步枢纽：手机与电脑自动/定时备份，并提供版本快照功能，实现历史回溯

### 3. 企业级能力与扩展
- 文件共享与协作：支持多人文件共享和权限精细化管理，实现团队间的高效协作
- 数字化办公：可将 NAS 作为数字化办公的存储容器，不仅容量无限传输极速，同时满足数据安全与合规性
- 定制工作台：通过应用中心和Docker快速部署各种应用服务，为企业运作效率提速

---
## 学习路径

　　通过本文档，你可以系统掌握：

### 1. 开发指南
- 完整流程：从创建、打包到发布
- 核心概念：应用架构与运行机制
- 最佳实践：稳定性、权限与资源管控

### 2. 开发工具
- `fnpack`：应用打包工具
- `appcenter-cli`：应用中心命令行工具
---
## 开始飞牛 fnOS 开发之旅
- 阅读 [快速开始](./quick-started/prerequisites.md) 掌握开发测试流程
- 查看 [开发指南](./core-concepts/framework.md) 理解应用架构
- 学习 [CLI 工具](./cli/fnpack.md) 提升开发效率

---

Source: https://developer.fnnas.com/docs/ai-guide

# AI 辅助开发

使用 AI 编程助手开发飞牛 fnOS 应用时，可以将相关文档作为上下文提供给它，帮助它依据实际接口和应用规范生成代码。

## 复制当前页

每个开发文档和开放 API 页面上方都有“复制给 AI”按钮。点击后会复制当前页的 Markdown 正文、代码示例和来源链接，可直接粘贴到对话中。

## 提供文档索引

把文档索引发给支持读取网页的 AI，按问题查阅开发文档和开放 API。打不开链接时，直接复制相关页面正文即可。

## 提问示例

将下面的模板补充完整后，连同相关文档一起发送给 AI：

```text
我要开发一个飞牛 fnOS 应用。
应用目标：[描述核心功能]
系统版本：[填写实际版本]
运行方式：[原生应用 / Docker 应用]
技术栈：[填写语言和框架]
当前问题：[描述问题及预期结果]

请先从文档索引找到相关规范，再给出实现：
文档索引：[填写本站 llms.txt 的完整链接]

请依据文档中的接口、权限和生命周期规则回答。
不要假设未公开的接口可用；缺少信息时请指出需要确认的内容。
```

AI 生成的代码仍需在测试设备上验证，尤其应检查文件权限、数据清理和生命周期脚本行为。

---

Source: https://developer.fnnas.com/docs/faq

# 常见问题

解答应用开发、权限模型和上架审核中的常见问题。

## platform 填 x86、arm 还是 all？

- `x86`：仅支持 x86_64 设备；不填时默认为 `x86`
- `arm`：仅支持 aarch64（ARM64）设备
- `all`：同时支持 x86_64 和 aarch64 设备

填写 `all` 不会自动让应用兼容两种架构。原生应用需确保编译产物、依赖库及随包工具均支持两种架构，必要时分别提供对应产物，并在运行时选择。Docker 应用需确保使用的镜像支持 `linux/amd64` 和 `linux/arm64`，或按架构选择对应镜像，不能只提供单一架构镜像。

如果同时包含两种架构的产物会导致应用包较大，建议分别打包为 `x86` 和 `arm` 版本，不使用 `all`，减少用户下载和存储开销。

提交前请在对应架构上自行验证可安装、可运行，填写 `all` 时需分别验证两种架构，避免占用审核资源。字段说明见 [Manifest](./core-concepts/manifest.md)。
## 可以用 root 权限跑应用吗？

强烈不建议。root 拥有系统最高权限，如果应用存在漏洞并被入侵，攻击者可能利用该权限读取或篡改用户数据、修改系统配置，甚至控制整台 NAS，扩大安全风险。

应用应以独立的包用户运行，仅授予所需权限。配置 `run-as=root`，或 Web 服务、后台监听进程长期以 root 运行的应用不能上架。

安装准备确需特权时，应将特权操作限制在必要范围，并在对外提供服务前降到包用户运行。配置方式见 [应用权限](./core-concepts/privilege.md)。
## 如何在非 root 权限下使用 GPU 硬件？

GPU 访问通常由设备文件的权限控制，不需要让整个应用以 root 运行。可在 `config/privilege` 中保持包用户运行，并通过 `join-groups` 加入设备所需的用户组，例如：

```json
{
  "defaults": {
    "run-as": "package"
  },
  "join-groups": ["video", "render"]
}
```

`video`、`render` 是常见示例，应根据目标设备的 GPU 设备文件（如 `/dev/dri/renderD128`）所属组和权限，只加入实际需要的组，并确认运行进程已获得对应的附加组。GPU 驱动和应用使用的硬件加速库也须匹配。

Docker 应用还需将所需 GPU 设备提供给容器，并为容器内的非 root 进程配置对应的设备组权限；仅配置宿主机包用户的附加组并不足够。不要通过 `chmod 777` 或特权容器绕过权限问题。

配置说明见 [应用权限](./core-concepts/privilege.md#附加用户组)。
## 为什么建议应用增加鉴权？

NAS 中通常存放着用户的照片、文档等私人数据。如果应用没有登录验证和权限检查，任何能够访问应用地址的人，都可能直接读取数据或执行操作。

当用户通过端口映射、反向代理等方式将应用暴露到公网时，应用还可能被自动化扫描发现。免鉴权的文件接口或管理接口可能导致数据泄露、文件被篡改或删除，甚至被利用来执行危险操作。

因此，应用应验证访问者身份，并检查其是否有权访问对应的数据或功能。确需使用独立端口提供服务时，也应自带鉴权，避免敏感接口免鉴权访问。

## 统一网关是什么？

统一网关是飞牛 fnOS 为应用提供的统一访问入口。用户可以通过 NAS 的访问地址加上应用路径（如 `/app/myapp`）访问应用，无需为应用单独开放端口。

请求到达应用前，系统会先校验用户的 NAS 登录状态，再将请求和用户身份信息转发给应用。应用可以复用系统登录，减少用户重复登录和配置端口的操作，因此建议优先接入。

网关负责校验用户是否已登录；应用仍需检查业务权限，例如用户只能访问自己的文件、管理功能仅对管理员开放。若应用同时保留独立端口，该端口也需要单独保护，避免绕过网关直接访问。

接入方式见 [统一网关](./core-concepts/gateway-registration.md)。

## 应用启动前如何检测端口是否被占用？

在 `manifest` 中通过 `service_port` 声明应用使用的端口。系统默认开启 `checkport=true`，会在启动应用前检查；端口被占用时，应用无法启动。

```ini title="manifest"
service_port=8080
checkport=true
```

飞牛 fnOS `1.2.1200` 及以上支持多个端口和向导变量，例如 `service_port=${wizard_http_port},${wizard_https_port}`。系统会检查全部声明端口，任一端口被占用都会阻止启动；使用时需设置 `os_min_version=1.2.1200`。

Docker 应用由系统管理容器启动，不通过 `cmd/main` 启动服务，因此应正确声明 `service_port` 并保持 `checkport=true`，由系统在启动前检测端口占用。声明的应是 Docker 映射到宿主机的端口，而不是容器内部端口，并与 Compose 配置保持一致。

## 原生应用启动失败时，如何向用户说明原因？

原生应用应在 `cmd/main` 的启动流程中检查服务是否成功启动。发生端口占用、配置错误、依赖缺失或权限不足等问题时，应将明确的失败原因和处理建议写入 `TRIM_TEMP_LOGFILE`，再以非零状态退出，不能只返回“启动失败”或误报启动成功。

例如，确认端口被占用后：

```bash title="cmd/main 中的错误处理片段"
echo "启动失败：端口 8080 已被占用，请更换端口后重试。" > "$TRIM_TEMP_LOGFILE"
exit 1
```

不要仅因后台进程已创建，或启动命令已返回，就判定服务可用。应在合理超时内确认服务就绪。详细诊断信息写入应用日志，用户提示中不要包含密码、令牌等敏感信息。变量说明见 [环境变量](./core-concepts/environment-variables.md#日志和临时文件)。

## 有文件读写接口时要注意什么？

所有接受用户路径的接口，都应在后端校验路径和权限，不能直接将请求参数传给文件读写、下载或删除操作。

针对用户存储空间的接口，建议只接受系统实际存在的 `/vol*` 存储卷下的绝对路径，例如 `/vol1/...`，再限制到应用已获授权、且当前用户有权访问的目录。不能仅用 `startsWith('/vol')` 判断，否则 `/volume-fake/...` 等路径也可能通过。

需要防范的常见绕过包括：

- **`../` 路径穿越：** 如 `/vol1/share/../../etc/passwd`，原始路径有合法前缀，实际却指向卷外。
- **编码绕过：** 如 `%2e%2e%2f` 表示 `../`。校验时应使用与实际文件操作一致的解码结果，避免校验后再次解码；不支持的编码应拒绝。
- **目录前缀伪装：** 授权目录为 `/vol1/share` 时，不能因此放行 `/vol1/share-other`，应按完整目录边界判断。
- **符号链接绕过：** `/vol1/share/link` 可能链接到 `/etc` 或其他用户目录，不能只检查表面路径。

应先规范化路径，再校验实际目标是否位于允许的存储卷和授权目录内。新建文件时，应校验实际父目录和文件名；操作时还要防止目录或符号链接被并发替换。应用拥有文件访问权限，不代表当前用户也有权限，读、写、删除应分别检查。

授权和权限检查方式见 [授权与文件](/api/authorization/overview)。
## 可以用 inode 永久识别文件吗？

不可以。inode 在不同文件系统或 Btrfs 子卷中可能重复，文件删除后也可能被复用。AI 生成代码时，可能将 `st_dev + inode` 直接用于长期记录；但设备号可能在重启后变化，导致文件仍在却被误判为丢失或被替换。

如果需要跨重启识别文件所在的文件系统，请使用文件系统 UUID，Btrfs 还需区分子卷。UUID 不能单独识别文件，也不能替代文件校验和权限检查。

---

Source: https://developer.fnnas.com/docs/update-log

# 更新日志

本文记录开发文档和开放 API 的主要更新。最新更新在最上方。

## 2026-12-03

### 工具更新

- [fnpack](./cli/fnpack.md) 更新至 `V1.3.4`，同步更新各平台下载链接和安装示例。

## 2026-12-02

### 主要变化

- 新增 [AI 辅助开发](./ai-guide.mdx) 页面，说明如何把开发文档和开放 API 提供给 AI 编程助手。
- 新增 [常见问题](./faq.md) 页面，解答运行权限、GPU 访问、统一网关、平台架构和文件安全等常见问题。
- 每个开发文档和开放 API 页面上方新增“复制给 AI”按钮，可复制当前页 Markdown 正文、代码示例和来源链接。
- 移除 `index.cgi` 方案。静态页面和系统域名访问请使用 [统一网关](./core-concepts/gateway-registration.md)。
- [应用入口](./core-concepts/app-entry.md) 补充飞牛 App WebUI 容器配置，可通过 `feature.app` 设置导航栏、状态栏、背景色、屏幕方向和右上角菜单。该能力需要飞牛 App `1.36.0` 及以上版本。
- [Manifest](./core-concepts/manifest.md) 的 `service_port` 支持向导变量和多个端口。需要飞牛 fnOS `1.2.1200` 及以上。
- [环境变量](./core-concepts/environment-variables.md) 补充 `TRIM_SYS_TIMEZONE`。需要飞牛 fnOS `1.2.1200` 及以上。

## 2026-11-19

### 工具更新

- [fnpack](./cli/fnpack.md) 更新至 `V1.3.3`，支持在打包时对应用包进行签名。

## 2026-07-31

本次更新新增开放 API 文档，用于说明应用如何通过前端 JS SDK 和后端 API 接入 fnOS 的开放能力。相关接口当前要求系统版本 `1.2.0401` 及以上，App 版本 `1.34.0` 及以上。

### 主要变化

- 新增开放 API 文档，覆盖调用方式、授权与文件、页面能力和错误码。
- 更新 [`llms.txt`](/llms.txt) 和 [`llms-full.txt`](/llms-full.txt)，补充开放 API 的文档索引和完整内容。

### 开放 API

- 新增 [调用方式](/api/calling) 文档，说明 `api-scope` 声明、前端 JS SDK 安装与初始化、宿主环境和独立浏览器页面的差异、授权跳转回调处理，以及后端 API 的统一请求结构。
- 新增 [授权与文件概览](/api/authorization/overview)，说明应用访问用户文件前为什么需要授权、应用用户 ACL 的作用，以及应用共享授权和用户个人授权的选择方式。
- 新增 [应用共享授权路径](/api/authorization/shared-access)，说明管理员如何通过 `pickSharedFile` 或授权跳转流程为应用配置固定目录授权，并通过后端 API 查询或删除授权目录。
- 新增 [用户个人授权路径](/api/authorization/user-access)，说明当前用户如何通过 `pickUserFile` 授权自己的目录或文件，并说明目录授权可查询、文件授权直接通过返回结果使用。
- 新增 [文件权限检查](/api/authorization/file-acl)，说明后端如何通过 `trim.file.checkUserACL` 判断当前用户对指定路径是否具备读、写或删除权限。
- 新增 [路径转换](/api/authorization/path-convert)，说明后端如何通过 `trim.file.convertPath` 把 `/vol1/...` 这类内部路径转换成适合展示给用户看的路径。
- 新增 [页面路由](/api/page/routing)，说明前端如何打开文件、文件详情、文件管理器、应用设置页和外部 URL。
- 新增 [页面交互](/api/page/ui)，说明前端如何获取平台配置、设置页面标题、设置离开页面提示、关闭当前应用页面，并在 Web 宿主环境中监听主题或语言变化。
- 新增 [错误码](/api/error-codes)，整理 JS SDK 错误码和后端 API 错误码，方便开发者定位权限、参数、认证和系统异常问题。

## 2026-07-05

本次更新优化了文档结构和应用案例，方便开发者更快理解应用开发流程。

### 主要变化

- `fnpack` 更新至 `V1.2.3`。
- 优化部分描述，提升文档整体一致性。

## 2026-05-09

本次更新补充统一网关相关文档，用于说明应用如何复用飞牛 fnOS 访问域名提供服务。

### 主要变化

- 新增统一网关文档，介绍通过 `gatewayPrefix` 和 `gatewaySocket` 注册应用访问路径。
- 补充统一网关的登录态校验说明，以及网关转发给应用的用户信息 Header。
- 补充 WebSocket 接入方式，说明长连接请求如何通过统一网关转发到应用服务。

### 适用场景

统一网关适合需要复用系统访问域名、接入 NAS 登录态、提供 API 或支持 WebSocket 的应用。独立服务访问可以使用端口服务。

## 2025-12-31

本次更新调整了文档组织方式，并补充多架构、环境变量和打包工具相关说明。

### 主要变化

- 增加文档更新日志分类，便于查看不同阶段的文档变化。
- 调整部分文档结构，使阅读顺序更接近应用开发流程。
- 增加 `New`、`Update` 等文档标记，用于提示新增或更新内容。

### 开发概念

- 环境变量文档新增授权目录列表相关说明。
- 应用入口配置支持使用环境变量。
- 应用入口 `protocol` 字段支持为空，由系统根据当前访问方式自适应处理。
- `manifest` 中废弃原 `arch` 字段，改用 `platform` 表示应用支持的架构范围。

### 工具更新

- `fnpack` 更新至 `V1.2.0`。
- 补充打包前校验规则。
- 新增 Linux ARM 版本下载。

## 2025-12-16

本次更新主要优化文档结构、搜索能力和入门示例。

### 主要变化

- 修复暗色主题下首页和 Footer 的显示问题。
- 优化首页一级分类命名，让新开发者可以按顺序阅读，熟悉流程的开发者也能快速定位内容。
- 在页面右上角加入全局搜索，支持文档内容检索。
- 调整 `创建应用` 文档位置，并更新为更容易理解的入门案例。

### 内容更新

- `manifest` 新增应用更新相关说明，并增加 `change_log` 字段。
- `fnpack` 更新至 `V1.0.4`，补充命令说明和注释。
- Docker 应用文档补充注释并优化说明。
- 入门示例调整为 HTML、JavaScript、CSS 静态页面，降低初次阅读门槛。

---

Source: https://developer.fnnas.com/docs/quick-started/prerequisites

# 准备工作

在创建第一个飞牛 fnOS 应用前，你需要准备两个环境：

- 一台用于安装和运行应用的 **飞牛 fnOS 测试设备**
- 一台用于编写代码、创建应用包并连接测试设备的 **开发电脑**

这一页只关注创建和测试第一个应用所需的最小准备。

---

## 1. 准备并检查飞牛 fnOS 测试设备

建议尽量使用专门的测试设备。开发过程中，你可能会频繁安装、卸载、重启和修改应用，因此不建议使用存放重要个人或业务数据的设备作为开发测试机。

:::success 提示
你可以从 [飞牛官网](https://www.fnnas.com/download?key=fnos) 下载最新安装镜像。安装步骤可参考 [飞牛 fnOS 安装指南](https://help.fnnas.com/articles/fnosV1/start/install-os)。
:::

开始应用开发前，请确保测试设备已完成初始化，并且可以通过浏览器访问。

先确认几个必需项：

- **初始化状态**：设备已完成首次初始化流程
- **管理员账号**：可以使用管理员账号登录
- **网络访问**：开发电脑可以访问飞牛 fnOS 设备
- **存储可用性**：设备已有可用于安装应用的存储空间

飞牛 fnOS 支持主流 x86 和 ARM 架构硬件。对于第一个应用，你只需要知道当前用哪台设备测试。等到构建特定架构应用，或应用对资源有更高要求时，再根据目标设备选择构建目标和依赖。

## 2. 准备开发电脑

你可以在自己的电脑上本地开发，然后将打包好的应用安装到飞牛 fnOS 上测试。需要更贴近目标设备环境时，也可以使用远程开发方式。

开发电脑应准备：

- 代码编辑器或 IDE
- 终端环境
- 到飞牛 fnOS 测试设备的网络访问

应用需要的运行时可以按需安装，例如 Node.js、Python、Java、Go 或其他 Linux 兼容工具。

## 3. 准备访问权限

应用测试通常需要飞牛 fnOS 设备的管理员权限。

你可能需要管理员权限来完成：

- 安装和卸载本地应用包
- 使用仅用于测试的安装入口
- 查看日志并排查运行问题

如果是多人协作开发，请提前约定使用哪台测试设备、哪个账号以及哪个存储空间。

## 4. 准备 CLI 工具

飞牛 fnOS 应用开发主要会用到两个工具：

- [fnpack](../cli/fnpack.md)：创建应用项目，并将应用打包为 `.fpk` 文件
- [appcenter-cli](../cli/appcentercli.md)：在飞牛 fnOS 设备上安装本地包、管理应用测试，并处理应用中心相关流程

常见流程是：

1. 在开发电脑上使用 `fnpack` 创建项目并打包应用
2. 将 `.fpk` 包复制或部署到飞牛 fnOS 测试设备
3. 使用 `appcenter-cli` 或应用中心安装并测试应用包

## 检查清单

准备正式提交应用时，还需要申请并激活 <a href="/console">开发者中心</a> 账号，准备 OpenSSL 和支持签名的 fnpack，并完成 [应用签名](./app-signing.md)。本地入门测试可以先使用 `--nosign` 打包；macOS 首次运行受阻时，参照 [允许执行指引](../cli/fnpack.md#macos-首次运行)。

继续之前，请确认：

- 已准备飞牛 fnOS 测试设备
- 设备已完成初始化
- 至少一个存储空间可用
- 你拥有管理员权限
- 开发电脑可以通过网络访问设备
- 已了解 `fnpack` 和 `appcenter-cli`

准备完成后，继续阅读 [创建应用](./create-application.md)。

---

Source: https://developer.fnnas.com/docs/quick-started/create-application

# 创建应用

创建名为 `HelloFnos` 的最小飞牛 fnOS 应用包。该包通过统一网关提供一个静态页面。

---

## 1. 创建项目

```bash
fnpack create HelloFnos
```

本页涉及的关键文件：

- `manifest`：应用包基础信息
- `config/privilege`：运行用户模式
- `app/www`：静态文件
- `app/ui/config`：桌面入口
- `app/server.py`：通过 Unix Socket 提供静态文件
- `cmd/main`：启动和停止应用服务

## 2. 添加静态页面

创建 `app/www/index.html`：

```html title="./app/www/index.html"
<!DOCTYPE html>
<html lang="zh-CN">
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <title>Hello fnOS</title>
  <style>
    body {
      min-height: 100vh;
      display: grid;
      place-items: center;
      margin: 0;
      font-family: system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
      background: #eef6ff;
      color: #1f2937;
    }
    main {
      text-align: center;
    }
    h1 {
      margin-bottom: 12px;
      font-size: 40px;
    }
  </style>
</head>
<body>
  <main>
    <h1>Hello fnOS</h1>
    <p>Hello fnOS 应用正在运行。</p>
  </main>
</body>
</html>
```

## 3. 配置 manifest

编辑 `manifest`：

```ini title="./manifest"
appname="HelloFnos"
version="1.0.0"
display_name="Hello fnOS"
desc="一个最小的飞牛 fnOS 应用。"
maintainer="Your Name"
maintainer_url="https://example.com"
source="thirdparty"
platform="all"
desktop_uidir=ui
install_dep_apps=python312
os_min_version=1.1.3100
ctl_stop=true
```

当前应用可适配不同设备架构，因此 `platform` 设置为 `all`。如果应用包含原生二进制或特定架构依赖，请将 `platform` 设置为支持的架构。

`install_dep_apps=python312` 声明 Python 运行时。`os_min_version=1.1.3100` 是统一网关要求的最低系统版本。`ctl_stop=true` 表示应用有启动、停止和状态检查逻辑。

全部字段请参考 [Manifest](../core-concepts/manifest.md) 和 [运行时环境](../core-concepts/runtime.md)。

## 4. 配置权限

编辑 `config/privilege`：

```json title="./config/privilege"
{
  "defaults": {
    "run-as": "package"
  },
  "username": "hellofnos",
  "groupname": "hellofnos"
}
```

`package` 表示使用 `username` 和 `groupname` 定义的专用应用用户和用户组运行应用。共享文件夹、Docker 项目、外部运行时和其他资源应在 `config/resource` 中声明。

参考 [应用权限](../core-concepts/privilege.md) 和 [应用资源](../core-concepts/resource.md)。

## 5. 配置桌面入口

创建 `app/ui/config`：

```json title="./app/ui/config"
{
  ".url": {
    "HelloFnos.Application": {
      "title": "Hello fnOS",
      "icon": "images/icon_{0}.png",
      "type": "iframe",
      "protocol": "",
      "gatewayPrefix": "/app/HelloFnos",
      "gatewaySocket": "app.sock",
      "url": "/app/HelloFnos",
      "allUsers": true
    }
  }
}
```

添加入口引用的图标文件，例如 `app/ui/images/icon_64.png` 和 `app/ui/images/icon_256.png`。

统一网关入口由 `gatewayPrefix` 和 `gatewaySocket` 决定。`protocol` 和 `port` 不参与统一网关路由。

参考 [应用入口](../core-concepts/app-entry.md) 和 [统一网关](../core-concepts/gateway-registration.md)。

## 6. 添加静态文件服务

创建 `app/server.py`，把网关路径映射到 `www` 目录：

```python title="./app/server.py"
#!/usr/bin/env python3

from http.server import SimpleHTTPRequestHandler
from socketserver import ThreadingMixIn, UnixStreamServer

PREFIX = os.environ.get("GATEWAY_PREFIX", "/app/HelloFnos")
WWW_DIR = os.environ["WWW_DIR"]
SOCKET_PATH = os.environ["SOCKET_PATH"]

class Handler(SimpleHTTPRequestHandler):
    def translate_path(self, path):
        path = path.split("?", 1)[0].split("#", 1)[0]
        if path.startswith(PREFIX):
            path = path[len(PREFIX):] or "/"
        if path.endswith("/"):
            path += "index.html"
        rel = os.path.normpath(path.lstrip("/"))
        if rel.startswith(".."):
            rel = "index.html"
        return os.path.join(WWW_DIR, rel)

class Server(ThreadingMixIn, UnixStreamServer):
    daemon_threads = True

if os.path.exists(SOCKET_PATH):
    os.unlink(SOCKET_PATH)

with Server(SOCKET_PATH, Handler) as httpd:
    os.chmod(SOCKET_PATH, 0o666)
    httpd.serve_forever()
```

服务监听 `app.sock`，只从应用自己的 `www` 目录提供文件。

## 7. 添加启停脚本

创建 `cmd/main`：

```bash title="./cmd/main"
#!/bin/bash

LOG_FILE="${TRIM_PKGVAR}/app.log"
PID_FILE="${TRIM_PKGVAR}/app.pid"

export PATH=/var/apps/python312/target/bin:$PATH

WWW_DIR="${TRIM_APPDEST}/www"
SOCKET_PATH="${TRIM_APPDEST}/app.sock"
GATEWAY_PREFIX="/app/HelloFnos"

log_msg() {
  echo "$(date '+%Y-%m-%d %H:%M:%S') - $1" >> "$LOG_FILE"
}

check_process() {
  local pid="$1"
  kill -0 "$pid" 2>/dev/null
}

status_app() {
  if [ -f "$PID_FILE" ]; then
    local pid
    pid="$(head -n 1 "$PID_FILE" | tr -d '[:space:]')"
    if [ -n "$pid" ] && check_process "$pid"; then
      return 0
    fi
    rm -f "$PID_FILE"
  fi

  return 1
}

start_app() {
  if status_app; then
    return 0
  fi

  log_msg "Starting HelloFnos..."
  WWW_DIR="$WWW_DIR" SOCKET_PATH="$SOCKET_PATH" GATEWAY_PREFIX="$GATEWAY_PREFIX" \
    python3 "${TRIM_APPDEST}/server.py" >> "$LOG_FILE" 2>&1 &
  echo "$!" > "$PID_FILE"
}

stop_app() {
  log_msg "Stopping HelloFnos..."

  if [ ! -f "$PID_FILE" ]; then
    rm -f "$SOCKET_PATH"
    return 0
  fi

  local pid
  pid="$(head -n 1 "$PID_FILE" | tr -d '[:space:]')"

  if [ -z "$pid" ] || ! check_process "$pid"; then
    rm -f "$PID_FILE" "$SOCKET_PATH"
    return 0
  fi

  kill -TERM "$pid" 2>> "$LOG_FILE" || true

  local count=0
  while check_process "$pid" && [ "$count" -lt 10 ]; do
    sleep 1
    count=$((count + 1))
  done

  if check_process "$pid"; then
    kill -KILL "$pid" 2>> "$LOG_FILE" || true
  fi

  rm -f "$PID_FILE" "$SOCKET_PATH"
}

case "$1" in
  start)
    start_app
    ;;
  stop)
    stop_app
    ;;
  status)
    if status_app; then
      exit 0
    fi
    exit 3
    ;;
  *)
    echo "Unknown command: $1" > "$TRIM_TEMP_LOGFILE"
    exit 1
    ;;
esac
```

脚本会启动 Python 服务，并让它监听 `${TRIM_APPDEST}/app.sock`。请使用环境变量定位安装路径，不要硬编码 `/var/apps/...`。

## 8. 打包应用

在项目目录中运行 `fnpack`：

```bash
fnpack build --nosign
```

本例使用支持 `--nosign` 的 fnpack 生成本地调试包。将生成的 `.fpk` 文件安装到飞牛 fnOS 测试设备；正式提交前，请按 [应用签名](./app-signing.md) 配置证书并重新签名打包。

## 下一步

继续阅读 [测试应用](./test-application.md)。

---

Source: https://developer.fnnas.com/docs/quick-started/test-application

# 测试应用

将 `.fpk` 包安装到飞牛 fnOS 测试设备，并验证桌面入口。

---

## 1. 安装应用包

### 通过应用中心安装

适用于本地验证。

打开应用中心，进入手动安装入口，并选择 `HelloFnos.fpk`。

![应用中心手动安装入口](https://static.fnnas.com/appcenter-marketing/20250829100144099.png)

手动安装仅用于本地测试，不应作为公开分发方式。

### 安装时的签名提示

支持签名校验的系统在手动安装时会联网检查签名证书。不同系统版本的界面可能不同，最低支持版本请以对应系统发布说明为准。

| 提示 | 排查方向 |
| --- | --- |
| 未经验证应用安全提示 | 应用包缺少可信签名，例如本地使用 `--nosign` 打包 |
| 安装文件校验失败 | 检查签名证书是否有效、是否已注销，以及证书所有者与应用归属是否一致 |
| 无法校验安装文件 | 检查设备网络及校验服务连接，恢复后重试 |

本地调试时请核对包的来源并按系统提示操作；正式发布应使用有效开发者证书签名的包。证书准备和打包步骤见 [应用签名](./app-signing.md)。本节的提示说明针对应用中心手动安装，不代表 `appcenter-cli` 提供相同的确认交互。

### 使用 appcenter-cli 安装

适用于脚本化安装或 CI 流程。

在飞牛 fnOS 设备上运行：

```bash
appcenter-cli install-fpk HelloFnos.fpk
```

包含安装向导的应用包可指定环境变量文件：

```bash
appcenter-cli install-fpk HelloFnos.fpk --env config.env
```

## 2. 打开应用

从飞牛 fnOS 桌面打开 **Hello fnOS**。

页面应显示：

```text
Hello fnOS 应用正在运行。
```

如果入口无法打开，检查：

- `app/ui/config`：`gatewayPrefix` 和 `url` 应为 `/app/HelloFnos`，`gatewaySocket` 应为 `app.sock`
- `cmd/main`：服务应监听 `${TRIM_APPDEST}/app.sock`
- `app/www/index.html`：目标页面应存在于应用包中

## 3. 开发中重复测试

修改应用包后：

1. 运行 `fnpack build --nosign` 生成本地调试包；验证正式发布包时，配置证书后运行 `fnpack build`
2. 安装新的 `.fpk` 文件
3. 再次打开桌面入口

包含后台服务的应用，还需要检查进程状态、端口和运行日志。可继续阅读 [应用架构](../core-concepts/framework.md)、[Native 应用案例](../examples/native.md) 或 [Docker 应用案例](../examples/docker.md)。

## 下一步

继续阅读 [发布应用](./publish-application.md)。

---

Source: https://developer.fnnas.com/docs/quick-started/app-signing

# 应用签名

正式提交应用前，需要使用当前开发者的有效证书签名 `.fpk`。本地调试可以使用 `fnpack build --nosign`，提交上架时应重新生成签名包。

## 准备工具和账号

准备 OpenSSL、支持 `cert` 和 `build --nosign` 的 [fnpack](../cli/fnpack.md)，并申请、激活 <a href="/console">开发者中心</a> 账号。可用下面的命令确认工具是否支持签名：

```bash
openssl version
fnpack cert --help
fnpack build --help
```

若命令不支持，请先获取支持签名的 fnpack 版本。现有下载链接对应的版本是否支持这些参数，请以该版本的帮助信息为准。

## 1. 生成私钥和 CSR

在用于保存签名材料的独立目录中执行：

```bash
openssl req -new -newkey rsa:2048 -nodes -keyout developer.key -out developer.csr -subj "/CN=fnOS Development/O=fnOS/OU=P1"
```

该命令一次生成 RSA 私钥 `developer.key` 和证书请求 `developer.csr`。`-subj` 已指定请求信息，不会再要求逐项填写；最终证书中的开发者身份由平台签发时写入。

:::warning 私钥只保存在本地

`-nodes` 生成不带口令加密的私钥。请限制文件访问权限并妥善备份，只上传 `developer.csr`，不要上传 `developer.key`，也不要将私钥放进应用项目、代码仓库或 `.fpk` 包。已有签名材料时，请使用新目录，避免覆盖原私钥。

:::

Linux 和 macOS 可以进一步限制私钥权限：

```bash
chmod 600 developer.key
```

## 2. 申请并下载证书

1. 登录开发者中心，进入开发者证书管理页面。
2. 上传 `developer.csr`，由平台签发应用签名证书。
3. 签发成功后下载证书，以下示例使用文件名 `developer.crt`。

一个开发者同时最多拥有一张有效证书。下载的证书不包含私钥，需要与生成 CSR 时使用的私钥配套。

## 3. 导入并检查证书

在签名材料所在目录执行：

```bash
fnpack cert import -key ./developer.key -crt ./developer.crt
fnpack cert status
```

导入时会在本地检查文件、私钥和证书格式、公钥是否匹配，以及证书用途和有效期等。`cert status` 可查看本地证书状态、有效期和文件位置。

:::info 本地检查与平台校验

本地导入不做联网校验。导入成功不代表证书一定未注销，也不代表该证书属于当前上传账号或应用包名的所有者；上传和安装时仍会进行相应校验。

:::

同一私钥对应的新证书可仅更新证书文件：

```bash
fnpack cert import -crt ./developer.crt
```

如果重新签发时生成了新私钥，则需要同时导入新的私钥和证书。

## 4. 签名打包

进入应用项目目录，使用已导入的证书打包：

```bash
fnpack build
```

也可以显式指定签名文件路径：

```bash
fnpack build --key /path/to/developer.key --cert /path/to/developer.crt
```

fnpack 自动生成包内的 `META-INF/signature.json`、`META-INF/checksums.json` 和 `META-INF/developer.crt`，无需手工创建或修改。修改应用内容后，应重新打包签名。

:::warning 本地调试与正式提交

`fnpack build --nosign` 跳过签名，仅用于本地调试。开发者中心不接受缺少可信签名、证书无效或已注销、签名证书不属于当前开发者的应用包。

:::

## 注销与重新签发

私钥泄露或不再使用证书时，可在开发者中心注销证书。注销后，该证书不能用于新版本上架，手动安装时可能无法通过安全校验；已经发布的商店版本不受影响。

重新签发时，请在新目录生成新的私钥和 CSR，不要复用已泄露或已注销证书对应的私钥。下载新证书后，同时导入新私钥和证书，再重新打包。

## 常见问题

| 情况 | 处理方式 |
| --- | --- |
| macOS 提示 fnpack 无法打开，或终端显示 `killed` | 先按 [macOS 首次运行指引](../cli/fnpack.md#macos-首次运行) 检查系统拦截；`killed` 也可能有其他原因 |
| 证书或私钥未配置 | 首次导入时同时指定 `-key` 和 `-crt` |
| 证书与私钥不匹配 | 使用生成该 CSR 的私钥及对应签发证书，不要混用不同批次文件 |
| 证书已过期或已注销 | 在开发者中心处理证书后重新打包，不要继续使用旧包提交 |
| 上传提示签名证书不一致 | 核对登录开发者账号、签名证书和应用归属 |

签名完成后，重新 [测试应用](./test-application.md)，然后继续 [上架应用](./publish-application.md)。

---

Source: https://developer.fnnas.com/docs/quick-started/publish-application

# 上架应用

完成开发、测试和 [应用签名](./app-signing.md) 后，可以通过 <a href="/console">开发者中心</a> 提交应用。首次上架和后续版本更新都需要经过安装包解析、审核和发布。

---

## 1. 准备开发者账号和签名包

首次使用开发者中心时，提交账号申请，审核通过后，通过邮件中的激活链接完成账号激活。

按 [应用签名](./app-signing.md) 配置开发者证书，在应用目录中执行：

```bash
fnpack cert status
fnpack build
```

请测试最终签名包，避免测试后修改内容却未重新打包。

:::warning 提交包的签名要求

上传的应用包需要使用当前开发者的有效证书签名。缺少可信签名、证书无效或已注销、签名证书不属于当前开发者时，安装包处理会失败，不能进入审核。`--nosign` 仅用于本地调试。

:::

## 2. 准备发布材料

大部分应用信息都定义在 `manifest` 中，包括应用名称、描述、版本、维护者、支持的系统版本范围、平台和更新说明。上架前请确保这些字段准确。

准备 `manifest` 之外的发布材料：

- 通过 `fnpack` 生成的最终签名 `.fpk` 包
- 应用图标
- 截图

截图应展示真实应用界面和核心流程，不应使用占位页面或开发阶段的临时设计图。

## 3. 验证最终应用包

不要只依赖一次成功安装。请在计划支持的飞牛 fnOS 版本和硬件架构上测试应用。

重点关注用户实际会遇到的体验：

- 应用可以按预期安装、打开和运行
- 主要流程可以完成，不会出现非预期错误
- 用户创建或导入的数据可以正确保存、读取、更新和删除
- 用户无法访问未授权的数据或操作
- 本地 API、网络端口和后台任务只暴露应用真正需要的能力

如果应用依赖外部服务、数据库、硬件设备或大模型，也需要测试依赖不可用、配置错误或资源不足时的表现。

## 4. 创建应用并上传

首次上架时，在开发者中心创建应用；更新已有应用时，进入对应应用的新版本页面。

上传目标平台的 `.fpk` 后，等待上传和解析完成。一次可提交多个平台的包，也可以只提交一个平台。请核对解析后的平台、版本、应用介绍和系统要求，确保包名与当前应用一致。

解析失败的包不会进入审核队列。根据页面原因处理缺失文件、包名不一致或签名问题，重新打包并上传。不要通过修改签名包内部文件修复问题。

## 5. 提交审核

至少一个平台的安装包解析成功后，补充商店截图、确认开发者展示信息并填写审核说明，再提交审核。

审核说明用于向审核人员解释本次提交，可说明核心功能、验证步骤、依赖条件和更新内容，不作为商店介绍展示。应用介绍和更新说明应在包内准备好。

提交后可在开发者中心查看进度，审核结果也会通过邮件通知。审核期间本次提交内容不可编辑；需要修改时，以当前状态允许的操作为准。审核未通过时，查看原因、完成修改后重新提交，已上架的正式版本不受影响。

## 6. 发布上线及后续更新

:::info 审核通过后仍需发布

审核通过后，版本进入待发布状态，并不代表已经正式上架。准备就绪后，在开发者中心执行“发布上线”，该版本才会面向所有用户开放。

:::

待发布期间如需修改安装包，应撤销版本，修改后重新提交审核。正式发布后更新应用时，重新签名打包并上传新版本，重复上传、审核和发布流程。

## 上架前检查清单

- 使用当前开发者的有效证书签名，未使用 `--nosign`
- 应用包名、平台、版本和系统要求正确
- 最终签名包已完成安装、升级及卸载等测试
- 商店介绍、截图和更新说明与实际功能一致
- 已填写审核说明，并准备好审核通过后的发布安排

## 相关文档

回顾打包和测试文档：

- [创建应用](./create-application.md)
- [测试应用](./test-application.md)
- [Manifest](../core-concepts/manifest.md)
- [应用签名](./app-signing.md)
- [fnpack](../cli/fnpack.md)

---

Source: https://developer.fnnas.com/docs/core-concepts/framework

# 应用框架

飞牛 fnOS 应用包包含元数据、配置文件、生命周期脚本、UI 资源和应用运行文件。

安装后，飞牛 fnOS 会在 `/var/apps/{appname}` 下创建应用目录结构。

## 安装后的目录

```text
/var/apps/{appname}
├── cmd/
│   ├── install_init
│   ├── install_callback
│   ├── main
│   ├── upgrade_init
│   ├── upgrade_callback
│   ├── uninstall_init
│   ├── uninstall_callback
│   ├── config_init
│   └── config_callback
├── config/
│   ├── privilege
│   └── resource
├── manifest
├── ICON.PNG
├── ICON_256.PNG
├── target -> /vol{n}/@appcenter/{appname}
├── etc    -> /vol{n}/@appconf/{appname}
├── var    -> /vol{n}/@appdata/{appname}
├── tmp    -> /vol{n}/@apptemp/{appname}
├── home   -> /vol{n}/@apphome/{appname}
├── meta
├── shares/
└── wizard/
    ├── install
    ├── upgrade
    ├── uninstall
    └── config
```

## 关键目录

- **`target`**：已安装的应用文件和运行资源。
- **`etc`**：应用配置。
- **`var`**：需要在应用重启后保留的运行数据。
- **`tmp`**：临时文件。
- **`home`**：应用用户数据。
- **`shares`**：在 `config/resource` 中声明的共享目录。
- **`cmd`**：生命周期脚本。
- **`wizard`**：安装、升级、卸载或配置时使用的用户表单。

请使用 `TRIM_APPDEST`、`TRIM_PKGETC`、`TRIM_PKGVAR` 等环境变量，不要硬编码路径。参考 [环境变量](./environment-variables.md)。

## 生命周期脚本

飞牛 fnOS 会在安装、启动、更新、配置变更和卸载过程中调用 `cmd/` 下的脚本。

| 脚本 | 作用 |
| --- | --- |
| `install_init` | 安装文件应用前执行。 |
| `install_callback` | 安装文件应用后执行。 |
| `main` | 处理 `start`、`stop` 和 `status`。 |
| `upgrade_init` | 升级前执行。 |
| `upgrade_callback` | 升级后执行。 |
| `uninstall_init` | 卸载前执行。 |
| `uninstall_callback` | 卸载清理后执行。 |
| `config_init` | 配置变更应用前执行。 |
| `config_callback` | 配置变更应用后执行。 |

脚本应尽量具备可重复执行能力。开发和恢复过程中，安装、升级和配置流程都可能被重新执行。

## 安装流程

```mermaid
flowchart LR
  A(install_init)
  B(应用包文件)
  C(install_callback)

  A --> B --> C
```

需要在应用首次启动前完成的检查和初始化，可放在该流程中处理。

## 升级流程

```mermaid
flowchart LR
  A(upgrade_init)
  B(应用新包)
  C(upgrade_callback)

  A --> B --> C
```

升级脚本适合处理数据迁移、配置迁移和兼容性检查。

如果应用正在运行，飞牛 fnOS 可能会在升级前停止应用，并在升级完成后重新启动。

## 卸载流程

```mermaid
flowchart LR
  A(uninstall_init)
  B(移除已安装文件)
  C(uninstall_callback)

  A --> B --> C
```

卸载逻辑应尊重用户数据。如果应用允许用户选择保留或删除数据，可在 `wizard/uninstall` 中收集选择，并在卸载脚本中执行。

## 配置流程

```mermaid
flowchart LR
  A(config_init)
  B(更新配置变量)
  C(config_callback)

  A --> B --> C
```

当用户配置变更需要更新文件、重启服务或通知应用进程时，可使用该流程。

## 运行控制

`cmd/main` 负责处理应用运行状态。

```bash title="cmd/main"
#!/bin/bash

case "$1" in
  start)
    # Start the application service.
    exit 0
    ;;

  stop)
    # Stop the application service.
    exit 0
    ;;

  status)
    # Return 0 when running, 3 when not running.
    exit 0
    ;;

  *)
    exit 1
    ;;
esac
```

退出码：

- `0`：成功，或在 `status` 中表示正在运行。
- `1`：失败。
- `3`：在 `status` 中表示未运行。

静态应用可以在 `manifest` 中设置 `ctl_stop=false`，隐藏运行控制。

## 用户可见错误

生命周期脚本可以在返回失败码前，将清晰的错误信息写入 `TRIM_TEMP_LOGFILE`。

```bash title="cmd/main"
if [ ! -f "$TRIM_PKGETC/config.conf" ]; then
  echo "Missing configuration file." > "$TRIM_TEMP_LOGFILE"
  exit 1
fi
```

这类信息应简短并可执行。它们可能会在安装、启动、升级或配置流程中展示给用户。

---

Source: https://developer.fnnas.com/docs/core-concepts/manifest

# Manifest

`manifest` 文件用于描述应用包。它放在应用包根目录下，没有文件扩展名。

飞牛 fnOS 会使用这个文件识别应用、在应用中心中展示应用、检查兼容性，并准备运行环境。

## 基础信息

- **`appname`**：应用唯一标识。
- **`version`**：应用版本，例如 `1.0.0` 或 `2.1.3-beta`。
- **`display_name`**：显示在应用中心、应用设置和用户界面中的名称。
- **`desc`**：应用描述。必要时可以使用 HTML 内容。
- **`source`**：应用来源。第三方应用使用 `thirdparty`。

## 平台支持

- **`platform`**：应用包支持的硬件架构。
  - `x86`：支持 x86 设备。
  - `arm`：支持 ARM 设备。
  - `all`：同时支持 x86 和 ARM 设备。仅当应用包不包含特定架构二进制时使用。

## 开发者信息

- **`maintainer`**：开发者或团队名称。
- **`maintainer_url`**：开发者网站或联系方式。
- **`distributor`**：发布者名称。如果与开发者不同，可单独填写。
- **`distributor_url`**：发布者网站或联系方式。

## 兼容范围

- **`os_min_version`**：支持的最低飞牛 fnOS 版本。
- **`os_max_version`**：支持的最高飞牛 fnOS 版本。如果应用存在明确的兼容上限，可填写该字段。

请根据实际测试过的版本设置这些字段，不要声明超过应用真实支持能力的范围。

## 运行控制

- **`ctl_stop`**：控制应用中心是否显示启动和停止操作。
  - `true`：显示启动、停止和运行状态。
  - `false`：隐藏这些控制项。

静态页面、配置型应用，或不应由用户手动启动和停止的应用，可使用 `ctl_stop=false`。

## 安装

- **`install_type`**：安装目标。
  - 空值：安装时由用户选择存储位置。
  - `root`：安装到系统分区。

- **`install_dep_apps`**：依赖应用。
  - 多个依赖使用 `:` 分隔。
  - 使用 `>` 声明最低版本，例如 `database>2.2.2:cache`。

## 桌面集成

- **`desktop_uidir`**：相对于应用目录的 UI 目录，默认值为 `ui`。
- **`desktop_applaunchname`**：当应用存在多个入口时，用于指定从应用中心应用卡片打开的入口 ID。该 ID 应与 `{desktop_uidir}/config` 中定义的入口一致。

## 端口

- **`service_port`**：应用服务端口。
- **`checkport`**：控制飞牛 fnOS 是否在启动应用前检查端口，默认值为 `true`。

不监听固定端口的应用可以省略 `service_port`，或在适合的情况下设置 `checkport=false`。

飞牛 fnOS `1.2.1200` 及以上支持在 `service_port` 中填写多个端口，以及使用向导变量。使用这些能力时，请设置 `os_min_version=1.2.1200`。

多个端口用英文逗号分隔。启动前会检查声明的全部端口，任一端口被占用时，应用无法启动。

通过向导让用户填写端口时，可以写成 `${wizard_port}`，系统仍会在启动前做端口检查。

```ini title="manifest"
service_port=${wizard_http_port},${wizard_https_port}
```

## 授权

- **`disable_authorization_path`**：控制应用设置页是否显示授权目录设置。
  - `false`：用户可以配置授权目录。
  - `true`：隐藏授权目录设置。

仅当应用不需要用户选择文件或目录访问权限时，才使用 `true`。

## 更新说明

- **`changelog`**：应用更新时或应用中心更新相关界面中展示的更新说明。

更新说明应保持简洁，并面向用户表达。

## 示例

```ini title="manifest"
appname=HelloFnos
version=1.0.0
display_name=Hello fnOS
desc=一个最小的飞牛 fnOS 应用。
source=thirdparty
platform=all

maintainer=Example Team
maintainer_url=https://example.com

os_min_version=1.2.0

desktop_uidir=ui
desktop_applaunchname=HelloFnos.Application

ctl_stop=false
checkport=false
```

对于服务类应用，还需要声明服务端口，并根据是否允许用户在应用中心中启动和停止应用来设置 `ctl_stop`。

---

Source: https://developer.fnnas.com/docs/core-concepts/environment-variables

# 环境变量

飞牛 fnOS 会向生命周期脚本和应用进程提供环境变量。应用可以用它们定位目录、读取包信息，并获取用户配置。

环境变量主要来自：

- `manifest` 字段
- 安装、配置和升级向导
- 系统运行上下文
- 应用资源和权限设置

## 应用信息

- **`TRIM_APPNAME`**：来自 `manifest.appname` 的应用名称。
- **`TRIM_APPVER`**：当前应用版本。
- **`TRIM_OLD_APPVER`**：升级过程中的旧版本。
- **`TRIM_APP_STATUS`**：当前操作，例如 `INSTALL`、`START`、`UPGRADE`、`UNINSTALL`、`STOP` 或 `CONFIG`。

## 应用路径

- **`TRIM_APPDEST`**：已安装的 `target` 目录。
- **`TRIM_PKGETC`**：应用配置目录。
- **`TRIM_PKGVAR`**：运行时数据目录。
- **`TRIM_PKGTMP`**：临时目录。
- **`TRIM_PKGHOME`**：应用用户数据目录。
- **`TRIM_PKGMETA`**：元数据目录。
- **`TRIM_APPDEST_VOL`**：应用安装所在的存储空间路径。

尽量使用这些变量，而不是在脚本中硬编码路径。

## 用户和权限上下文

- **`TRIM_USERNAME`**：专用应用用户。
- **`TRIM_GROUPNAME`**：专用应用用户组。
- **`TRIM_UID`**：应用用户 ID。
- **`TRIM_GID`**：应用用户组 ID。
- **`TRIM_RUN_USERNAME`**：当前执行脚本的用户。
- **`TRIM_RUN_GROUPNAME`**：当前执行脚本的用户组。
- **`TRIM_RUN_UID`**：当前执行脚本的 UID。
- **`TRIM_RUN_GID`**：当前执行脚本的 GID。

`TRIM_USERNAME` 表示应用用户。`TRIM_RUN_USERNAME` 表示当前脚本的执行用户，在特权操作中可能不同。

## 网络和资源

- **`TRIM_SERVICE_PORT`**：`manifest.service_port` 声明的服务端口。
- **`TRIM_DATA_SHARE_PATHS`**：`config/resource` 声明的数据共享路径，多个路径使用 `:` 分隔。
- **`TRIM_DATA_ACCESSIBLE_PATHS`**：用户授权的可访问路径，多个路径使用 `:` 分隔。

共享数据目录也可以通过 `/var/apps/myapp/share/` 下的软链访问。

使用这些路径读写文件前，应用仍应验证文件权限。

## 开放 API 认证

- **`TRIM_API_TOKEN`**：应用调用开放 API 时使用的认证 token，使用方式参考 [调用方式](/api/calling)

## 日志和临时文件

- **`TRIM_TEMP_LOGFILE`**：生命周期脚本用于输出用户可见错误信息的临时日志文件。
- **`TRIM_TEMP_UPGRADE_FOLDER`**：升级过程临时目录。
- **`TRIM_PKGINST_TEMP_DIR`**：安装时的临时解压目录。
- **`TRIM_TEMP_TPKFILE`**：应用包解压目录。

生命周期脚本失败时，请在以非零状态退出前，将清晰的错误信息写入 `TRIM_TEMP_LOGFILE`。

## 系统上下文

- **`TRIM_SYS_VERSION`**：完整飞牛 fnOS 版本。
- **`TRIM_SYS_VERSION_MAJOR`**：系统主版本。
- **`TRIM_SYS_VERSION_MINOR`**：系统次版本。
- **`TRIM_SYS_VERSION_BUILD`**：构建号。
- **`TRIM_SYS_ARCH`**：系统 CPU 架构。
- **`TRIM_KERNEL_VERSION`**：内核版本。
- **`TRIM_SYS_MACHINE_ID`**：设备唯一标识。
- **`TRIM_SYS_LANGUAGE`**：系统语言。
- **`TRIM_SYS_TIMEZONE`**：系统时区，例如 `Asia/Shanghai`。Docker Compose 中可使用 `${TRIM_SYS_TIMEZONE}`。该变量需要飞牛 fnOS `1.2.1200` 及以上。

系统变量适合用于诊断和兼容性检查。不要让实际行为与 `manifest` 声明的支持范围冲突。

## 向导变量

向导中收集的值会变成环境变量。这些变量不使用 `TRIM_` 前缀。

例如，名为 `db_port` 的向导字段会变成：

```text
db_port
```

向导变量名称应清晰并保持稳定，因为生命周期脚本和应用服务可能会依赖它们。

## 示例

```bash title="cmd/main"
#!/bin/bash

case "$1" in
  start)
    echo "Starting $TRIM_APPNAME $TRIM_APPVER"
    echo "App directory: $TRIM_APPDEST"
    echo "Config directory: $TRIM_PKGETC"
    echo "Data directory: $TRIM_PKGVAR"

    if [ ! -f "$TRIM_PKGETC/config.conf" ]; then
      cp "$TRIM_APPDEST/config.conf.example" "$TRIM_PKGETC/config.conf"
    fi

    cd "$TRIM_APPDEST"
    ./myapp \
      --config "$TRIM_PKGETC/config.conf" \
      --data "$TRIM_PKGVAR" \
      --port "$TRIM_SERVICE_PORT" \
      --log "$TRIM_TEMP_LOGFILE" &
    ;;

  status)
    if pgrep -f "myapp.*$TRIM_SERVICE_PORT" > /dev/null; then
      exit 0
    fi
    exit 3
    ;;

  stop)
    pkill -f "myapp.*$TRIM_SERVICE_PORT"
    ;;

  *)
    echo "Unknown command: $1" > "$TRIM_TEMP_LOGFILE"
    exit 1
    ;;
esac
```

## 建议

- 自定义向导变量不要使用 `TRIM_` 前缀。
- 使用路径变量前，先检查目录是否存在。
- Shell 脚本中引用变量时加引号。
- 将向导值和来自请求的值视为不可信输入。
- 使用 `TRIM_TEMP_LOGFILE` 输出清晰的用户可见错误信息。

---

Source: https://developer.fnnas.com/docs/core-concepts/privilege

# 应用权限

`config/privilege` 定义应用以哪个用户身份运行。应使用能满足应用需求的最小权限。

大多数应用应使用专用包用户运行。

## 包用户

```json title="config/privilege"
{
  "defaults": {
    "run-as": "package"
  },
  "username": "myapp_user",
  "groupname": "myapp_group"
}
```

- **`run-as`**：运行身份。使用 `package` 表示专用应用用户。
- **`username`**：专用用户名。省略时，飞牛 fnOS 会根据 `manifest.appname` 生成。
- **`groupname`**：专用用户组名。省略时，飞牛 fnOS 会根据 `manifest.appname` 生成。
- **`join-groups`**：可选字段，用于添加到应用用户的附加用户组。

使用 `run-as=package` 时，应用进程会以专用应用用户运行。默认情况下，这可以将应用与系统级权限隔离。

## 附加用户组

当应用需要访问由系统用户组权限控制的资源时，可以使用 `join-groups`。

例如，需要访问视频设备、GPU 渲染或硬件加速媒体输出的应用，可能需要通过 `video` 或 `render` 等系统用户组获得对应访问能力。这时可以将 `join-groups` 配置为 `["video", "render"]`。

```json title="config/privilege"
{
  "defaults": {
    "run-as": "package"
  },
  "username": "media_app",
  "groupname": "media_app",
  "join-groups": ["required_system_group"]
}
```

应用仍然以包用户身份运行。`join-groups` 只是将该用户加入指定用户组，以便访问这些用户组允许的资源。

只加入应用确实需要的用户组。每增加一个用户组，应用进程可访问的资源范围都会扩大。

## Root 模式

普通应用运行时不建议使用 Root 模式。以 root 身份运行应用，会放大 Web 处理逻辑、API、后台任务和第三方依赖中的安全风险。

```json title="config/privilege"
{
  "defaults": {
    "run-as": "root"
  },
  "username": "myapp_user",
  "groupname": "myapp_group"
}
```

只有生命周期脚本确实需要执行特权准备任务时，才使用 Root 模式，例如准备系统集成，或访问包用户无法处理的设备。

长期运行并对外提供访问的进程，应尽可能以非 root 用户运行。Root 生命周期脚本可以使用 `runuser` 或同类命令，将服务进程切换到包用户：

```bash title="cmd/main"
runuser -u "$TRIM_USERNAME" -- /var/apps/myapp/target/server/myapp
```

选择 Root 模式前，请先确认是否可以通过资源声明、附加用户组、用户授权或更窄的服务设计来完成同样目标。

## 用户文件访问

应用默认不会获得用户文件的广泛访问权限。需要读取或写入用户数据时，应由用户明确授权目录访问。

目录访问通常有两种方式：

- 用户在应用设置中授权目录。
- 应用在 `config/resource` 中声明共享数据目录。

共享目录配置请参考 [应用资源](./resource.md)。

## 运行用户检查

生命周期脚本可在需要时读取运行用户变量：

```bash title="cmd/main"
#!/bin/bash

echo "Current runtime user: $TRIM_RUN_USERNAME"
echo "Application user: $TRIM_USERNAME"
```

这类检查适合用于诊断。鉴权逻辑应基于明确的应用逻辑和系统提供的访问控制。

## 权限建议

- 默认使用 `run-as=package`。
- 仅在访问特定用户组保护的资源时使用 `join-groups`。
- 避免让长期运行或面向用户访问的进程使用 Root 模式。
- 只有没有更窄方案时才请求 Root 模式，并在启动用户可访问服务前降权。
- 仅在业务流程需要时请求用户文件访问。
- 除非用户授权共享位置，否则应用数据应保存在应用目录内。
- 将文件路径、请求参数和用户 ID 都视为不可信输入。

---

Source: https://developer.fnnas.com/docs/core-concepts/resource

# 应用资源

`config/resource` 用于声明应用需要的系统资源和集成能力。这个文件应只包含应用实际使用的能力。

## 共享数据目录

当应用需要提供可由用户在文件管理器中访问的共享目录时，使用 `data-share`。

```json title="config/resource"
{
  "data-share": {
    "shares": [
      {
        "name": "myapp/documents"
      },
      {
        "name": "myapp/backups"
      }
    ]
  }
}
```

- **`name`**：共享路径名称。
- **`permission`**：可选字段，用于给其他用户或应用配置访问权限。大多数共享目录不需要配置。

安装应用时，飞牛 fnOS 会自动创建声明的共享目录。这些目录使用 Windows ACL 权限模型，而不是 POSIX ACL。系统会自动为应用运行用户授予所需的 ACL 访问权限。

应用可以通过 `TRIM_DATA_SHARE_PATHS` 环境变量获取已创建的共享目录路径，也可以通过 `/var/apps/myapp/share/` 下的软链访问对应目录，例如 `/var/apps/myapp/share/documents`。

适合将用户需要查看、导入、导出或在应用外管理的内容放入共享目录。建议使用应用名称作为统一的顶级目录，例如 `myapp`，再按用途定义子目录，例如 `myapp/documents`、`myapp/backups`。这样用户看到的共享内容更集中，也能减少和其他应用的命名冲突。

只有在其他应用或系统用户需要访问该共享目录时，才需要配置 `permission`：

```json title="config/resource"
{
  "data-share": {
    "shares": [
      {
        "name": "myapp/documents",
        "permission": {
          "rw": ["other_app_user"],
          "ro": ["report_reader"]
        }
      }
    ]
  }
}
```

- **`rw`**：拥有读写权限的用户。
- **`ro`**：拥有只读权限的用户。

## 系统链接

当应用需要将命令、库或配置文件暴露到标准系统位置时，使用 `usr-local-linker`。

```json title="config/resource"
{
  "usr-local-linker": {
    "bin": [
      "bin/myapp-cli"
    ],
    "lib": [
      "lib/mylib.so"
    ],
    "etc": [
      "etc/myapp.conf"
    ]
  }
}
```

- **`bin`**：链接到 `/usr/local/bin/`。
- **`lib`**：链接到 `/usr/local/lib/`。
- **`etc`**：链接到 `/usr/local/etc/`。

只应暴露其他命令或应用确实需要使用的稳定接口。对于可执行文件，应避免使用 `cli`、`server`、`tool` 等通用名称。建议使用带有应用标识的命令名，例如 `myapp-cli`，以减少和系统命令或其他应用的注册冲突。

## Docker 项目

当应用通过 Docker Compose 运行时，使用 `docker-project`。

项目结构：

```text
myapp/
├── app/
│   └── docker/
│       └── docker-compose.yaml
├── manifest
├── cmd/
└── config/
    └── resource
```

资源声明：

```json title="config/resource"
{
  "docker-project": {
    "projects": [
      {
        "name": "myapp-stack",
        "path": "docker"
      }
    ]
  }
}
```

- **`name`**：Docker Compose 项目名称。
- **`path`**：相对于 `app` 目录的路径，该目录应包含 `docker-compose.yaml`。

Docker 项目适合多服务应用、依赖数据库或缓存的应用，以及需要受控运行环境的应用。

## 建议

- 只声明应用实际需要的资源。
- 资源名称应在版本之间保持稳定。
- 不要将内部工具或内部数据目录作为共享资源暴露。
- 用户可见的共享目录应在应用界面或更新说明中说明。

---

Source: https://developer.fnnas.com/docs/core-concepts/app-entry

# 应用入口

应用入口定义用户如何从飞牛 fnOS 打开应用，常用于注册桌面图标和注册文件打开方式。默认情况下，入口配置写在 `app/ui/config` 中。

一个应用可以为不同用户任务提供一个或多个入口。本文使用端口服务作为示例，说明如何注册桌面图标，以及如何注册文件打开方式。统一网关访问请参考 [统一网关](./gateway-registration.md)。

## 入口文件

如果 `manifest` 中使用 `desktop_uidir=ui`，入口配置文件为：

```text
app/ui/config
```

常见结构：

```text
myapp/
├── app/
│   └── ui/
│       ├── config
│       └── images/
│           ├── icon_64.png
│           └── icon_256.png
├── manifest
└── config/
```

入口定义在 `.url` 字段下。入口 ID 应保持稳定，并使用 `appname` 作为前缀，例如 `myapp.main`。

当应用存在多个入口时，可以在 `manifest` 中使用 `desktop_applaunchname` 指定应用中心应用卡片打开的入口。

## 字段

- **`title`**：用户看到的入口名称。
- **`icon`**：相对于 UI 目录的图标路径。可使用 `{0}` 表示不同尺寸的图标，例如 `images/icon_{0}.png`。
- **`type`**：打开方式。
  - `iframe`：在飞牛 fnOS 桌面窗口内打开。
  - `url`：在浏览器标签页或外部 Web 视图中打开。
- **`protocol`**：`http`、`https`，或使用空字符串交给系统自适应处理。
- **`port`**：服务端口。需要使用向导中收集的端口时，可以使用 `${wizard_port}`。
- **`url`**：入口打开的路径。需要使用向导中收集的路径时，可以使用 `${wizard_path}`。
- **`allUsers`**：控制入口是否对所有用户可见。
- **`fileTypes`**：文件入口支持的文件扩展名。
- **`noDisplay`**：在桌面隐藏入口，但保留文件操作入口。
- **`control`**：可选字段，用于定义应用设置中的入口设置行为。
  - `control.accessPerm=editable`：用户可以编辑该设置。
  - `control.accessPerm=readonly`：用户可以查看但不能编辑。
  - `control.accessPerm=hidden`：隐藏该设置。
- **`feature.app`**：飞牛 App 打开该入口时的 WebUI 容器样式。仅飞牛 App `1.36.0` 及以上版本生效。

## 注册桌面图标

下面的示例会注册一个桌面图标，用于在飞牛 fnOS 桌面窗口中打开应用服务：

```json title="app/ui/config"
{
  ".url": {
    "myapp.main": {
      "title": "My App",
      "icon": "images/icon_{0}.png",
      "type": "iframe",
      "protocol": "http",
      "port": "8080",
      "url": "/",
      "allUsers": true
    }
  }
}
```

需要在飞牛 fnOS 桌面窗口内打开应用时，使用 `iframe`。需要完整浏览器能力时，使用 `url`。

## App WebUI 容器

在飞牛 App 中打开应用入口时，可以通过 `feature.app` 配置 WebUI 容器的初始样式，例如导航栏、状态栏、背景色、屏幕方向和右上角菜单项。

该能力仅在飞牛 App `1.36.0` 及以上版本生效。桌面端 Web 宿主，以及更早的 App 版本，会忽略这些字段并继续使用默认容器样式。

<img src="https://static.fnnas.com/images/20261202111926791.jpg" alt="飞牛 App WebUI 容器样式" width="280" />

```json title="app/ui/config"
{
  ".url": {
    "myapp.main": {
      "title": "My App",
      "icon": "images/icon_{0}.png",
      "type": "iframe",
      "protocol": "http",
      "port": "8080",
      "url": "/",
      "allUsers": true,
      "feature": {
        "app": {
          "navigationStyle": "custom",
          "navigationBarTextStyle": "white",
          "navigationBarBackgroundColor": "111111",
          "statusBarStyle": "default",
          "backgroundColor": "111111",
          "pageOrientation": "portrait",
          "desktopMode": "auto",
          "hideCopyLink": true
        }
      }
    }
  }
}
```

`feature.app` 中的字段：

| 字段 | 可选值 | 默认值 | 说明 |
| --- | --- | --- | --- |
| `navigationStyle` | `default` / `custom` | `default` | 导航栏样式。`default` 显示标题和背景色。`custom` 隐藏默认导航栏内容和后退按钮，只保留右上角菜单，适合应用自行绘制页面顶栏。 |
| `navigationBarTextStyle` | `auto` / `black` / `white` | `auto` | 导航栏文字、图标和状态栏前景色。`auto` 跟随 App 主题。`black` 为深色文字。`white` 为浅色文字。 |
| `navigationBarBackgroundColor` | `auto` / `RRGGBB` | `auto` | 导航栏背景色。`auto` 跟随 App 主题。自定义颜色使用 6 位十六进制，例如 `111111`。 |
| `statusBarStyle` | `default` / `hidden` | `default` | 状态栏显示方式。`hidden` 隐藏状态栏。 |
| `backgroundColor` | `auto` / `RRGGBB` | `auto` | 页面容器背景色，用于页面加载前、透明区域和弹性滚动露出的宿主背景。`auto` 跟随 App 主题。 |
| `pageOrientation` | `auto` / `portrait` / `landscape` | `auto` | 手机屏幕方向。`auto` 允许横竖屏自适应。`portrait` 锁定竖屏。`landscape` 锁定横屏。平板固定为自适应。 |
| `desktopMode` | `auto` / `true` / `false` | `auto` | 是否在右上角菜单中提供“请求桌面模式”。`auto` 允许用户切换，默认非桌面模式，并记住上次选择。`true` 固定桌面模式。`false` 固定非桌面模式。后两者都会隐藏该菜单项。 |
| `hideCopyLink` | `true` / `false` | `false` | 是否隐藏右上角菜单中的“复制链接”。`false` 时仍会按原有规则显示，例如 fnid 登录时会隐藏。 |

未声明的字段使用默认值。颜色值不要带 `#` 前缀。

应用使用 `navigationStyle: custom` 自行绘制顶栏时，请确认当前运行在支持该能力的飞牛 App 中。更早的 App 仍会显示原生导航栏。

## 限制仅管理员可见

需要把入口限制为仅管理员可见时，同时设置 `allUsers=false` 和 `control.accessPerm=readonly`。普通用户看不到该入口，管理员可以查看但无法在应用设置中修改可见性。

```json title="app/ui/config"
{
  ".url": {
    "myapp.admin": {
      "title": "Admin Console",
      "icon": "images/admin_{0}.png",
      "type": "iframe",
      "protocol": "http",
      "port": "8080",
      "url": "/admin",
      "allUsers": false,
      "control": {
        "accessPerm": "readonly"
      }
    }
  }
}
```

## 注册文件打开方式

当应用可以从文件管理器右键菜单打开或处理文件时，可以注册文件打开方式。

```json title="app/ui/config"
{
  ".url": {
    "myapp.editor": {
      "title": "Text Editor",
      "icon": "images/editor_{0}.png",
      "type": "iframe",
      "protocol": "http",
      "port": "8080",
      "url": "/edit",
      "allUsers": true,
      "fileTypes": ["txt", "md", "json"],
      "noDisplay": true
    }
  }
}
```

用户通过该入口打开文件时，飞牛 fnOS 会在 URL 后追加 `path` 查询参数。

```text
http://localhost:8080/edit?path=/vol1/Users/admin/Documents/example.txt
```

如果应用同时在 `config/resource` 中声明了 `trim.file.userAccess`，用户从文件管理器通过该入口打开文件时，系统会自动完成对该文件的个人授权，应用可以直接使用返回的路径访问文件。授权声明和后续查询方式见 [用户个人授权路径](/api/authorization/user-access)。

请将文件路径视为用户输入。读取或修改文件前，需要验证访问权限。

## 访问模型

本文使用端口服务作为示例，因为它最适合展示桌面入口和文件入口的基础定义方式。

- **端口服务**：入口打开应用自己的服务端口。这种方式和 NAS 用户登录态无关，适合独立服务。
- **统一网关**：当应用需要复用系统访问域名、支持 WebSocket，或获取网关提供的用户上下文时，参考 [统一网关](./gateway-registration.md)。

## 入口设计

入口应保持克制。每个入口都应该对应一个明确的用户任务。

- 使用清晰、符合预期的名称。
- 入口 ID 使用应用名称作为前缀。
- 仅限管理员使用的应用，建议同时使用 `allUsers=false` 和 `control.accessPerm=readonly`。
- 只声明应用确实支持的文件类型。

---

Source: https://developer.fnnas.com/docs/core-concepts/gateway-registration

# 统一网关

统一网关为应用提供飞牛 fnOS 访问域名下的稳定系统 URL。发送到网关路径的请求会先由飞牛 fnOS 校验，再转发到应用本地 Unix Socket。

当应用需要复用系统访问域名，同时运行长期服务、支持 WebSocket 或提供 API 时，可以使用统一网关。独立服务访问仍然可以使用端口服务。

## 选择访问模型

| 能力 | 端口服务 | 统一网关 |
| --- | --- | --- |
| 简单静态页面 | 支持 | 适合 |
| 常驻服务 | 适合 | 适合 |
| WebSocket | 适合 | 适合 |
| NAS 登录态 | 不接入 | 转发到服务前校验，并提供用户 Header |
| 访问地址 | 应用独立端口 | `/app/{appname}` |
| 常见场景 | 独立服务、不需要系统登录态 | 复用系统域名、API、WebSocket |

当应用需要暴露自己的独立服务端口，且不需要接入 NAS 登录态时，可以使用端口服务。

## 工作方式

1. 应用通过 `gatewayPrefix` 注册公开路径。
2. 应用服务监听 `gatewaySocket` 声明的 Unix Socket。
3. 用户打开网关路径，例如 `/app/myapp`。
4. 飞牛 fnOS 校验用户会话。
5. 飞牛 fnOS 将请求转发到 `/var/apps/myapp/target/app.sock`。
6. 应用在需要用户上下文时读取网关转发的用户 Header。

## 入口配置

在 `app/ui/config` 中声明网关入口：

```json title="app/ui/config"
{
  ".url": {
    "myapp.main": {
      "title": "My App",
      "icon": "images/icon_{0}.png",
      "type": "iframe",
      "protocol": "",
      "gatewayPrefix": "/app/myapp",
      "gatewaySocket": "app.sock",
      "url": "/app/myapp",
      "allUsers": true
    }
  }
}
```

该配置会注册：

```text
/app/myapp
```

请求会转发到：

```text
/var/apps/myapp/target/app.sock
```

统一网关入口由 `gatewayPrefix` 和 `gatewaySocket` 决定。`protocol` 和 `port` 会被忽略，不参与统一网关路由。

## 字段规则

- **`protocol`**：统一网关入口会忽略该字段。
- **`port`**：统一网关入口会忽略该字段。

- **`gatewayPrefix`**
  - 使用 `/app/{appname}` 或 `/app/{appname}/{customPath}`。
  - 路径应在版本之间保持稳定。
  - 使用简单、URL 安全的名称。公开路径中避免使用点号。

- **`gatewaySocket`**
  - 只填写 Socket 文件名，例如 `app.sock`。
  - Socket 文件应放在已安装应用的 `target` 目录下。
  - 脚本中可使用 `${TRIM_APPDEST}` 定位该目录。

## 应用要求

- 应用服务应监听 `gatewaySocket` 声明的 Unix Socket。
- Docker 应用也可以使用统一网关。将 `${TRIM_APPDEST}` 挂载到容器内，并让容器中的服务在该目录下创建对应的 Socket。
- HTTP 和 WebSocket 路由应保持在声明的 `gatewayPrefix` 下。
- 不要信任客户端传入的用户 ID。请使用飞牛 fnOS 转发的网关鉴权 Header。
- 读取文件或执行用户相关操作前，请验证请求路径和输入。

## 会话校验和用户 Header

应用通过统一网关访问时，飞牛 fnOS 会先校验用户会话，再将请求转发给应用。

网关确认用户已登录。应用仍然需要负责自己的业务鉴权规则。

请求通过认证后，网关会通过 Header 转发用户信息：

| Header | 说明 | 示例 |
| --- | --- | --- |
| `X-Trim-Userid` | 当前用户 UID | `1000` |
| `X-Trim-Isadmin` | 当前用户是否为管理员 | `true` 或 `false` |
| `X-Trim-Username` | 当前用户名 | `admin` |

转发到应用的请求示例：

```http title="Forwarded request"
GET /app/myapp/list HTTP/1.1
X-Trim-Userid: 1000
X-Trim-Isadmin: true
X-Trim-Username: admin
```

应用侧使用：

```js title="Node.js"
function getGatewayUser(req) {
  return {
    uid: req.headers["x-trim-userid"],
    isAdmin: req.headers["x-trim-isadmin"] === "true",
    username: req.headers["x-trim-username"]
  };
}
```

这些值可以作为网关提供的可信身份上下文使用，但应用仍需要执行自己的业务鉴权。

## WebSocket

WebSocket 可以复用同一个网关前缀和 Socket。建议将 WebSocket 路由放在稳定的子路径下，例如：

```text
/app/myapp/ws
```

前端示例：

```js title="WebSocket connection"
const wsProtocol = window.location.protocol === "https:" ? "wss:" : "ws:";
const wsUrl = `${wsProtocol}//${window.location.host}/app/myapp/ws`;

const socket = new WebSocket(wsUrl);

socket.onopen = () => {
  socket.send(JSON.stringify({ type: "ping" }));
};

socket.onmessage = (event) => {
  const message = JSON.parse(event.data);
  console.log(message);
};
```

通过网关建立的 WebSocket 连接，也会在连接建立时获得同样的身份上下文。连接建立后，应将连接绑定到 `X-Trim-Userid`。

不要信任 WebSocket 消息中由客户端发送的用户 ID。

## 鉴权和安全

网关校验登录状态，不负责业务权限。应用仍应执行以下规则：

- 用户只能访问自己的数据。
- 管理接口需要管理员身份。
- 高风险操作需要明确的权限检查。
- 文件路径和记录 ID 需要结合当前用户进行校验。

如果应用通过网关提供文件访问，请限制文件访问范围：

- 标准化请求路径。
- 拒绝 `..` 目录穿越。
- 只从预期目录提供文件。
- 不暴露密钥、数据库、配置文件或私有日志。

OAuth 回调等公开回调路径应保持窄而明确。未鉴权路径只开放所需的 HTTP 方法和数据。

---

Source: https://developer.fnnas.com/docs/core-concepts/wizard

# 用户向导

向导用于在安装、升级、卸载或配置时收集用户输入。向导收集到的值会作为环境变量提供给生命周期脚本。

只有当应用确实需要用户提供无法安全自动检测或默认处理的信息时，才使用向导。表单应聚焦于安装、运行或配置应用所必需的值。

## 向导文件

飞牛 fnOS 支持四种向导文件：

- **`wizard/install`**：安装时显示。
- **`wizard/upgrade`**：升级时显示。
- **`wizard/uninstall`**：卸载时显示。
- **`wizard/config`**：安装后从应用设置中显示。用户可以继续修改应用配置，提交后的值会继续作为环境变量提供给应用使用。

## 基本结构

每个向导文件都是一个由步骤组成的 JSON 数组。

- **`stepTitle`**：步骤标题。
- **`items`**：该步骤中显示的表单项。
- **`field`**：字段名。收集到的值会成为同名环境变量。

```json title="wizard/install"
[
  {
    "stepTitle": "Setup",
    "items": [
      {
        "type": "text",
        "field": "wizard_username",
        "label": "Username",
        "initValue": "admin",
        "rules": [
          {
            "required": true,
            "message": "Enter a username"
          }
        ]
      }
    ]
  }
]
```

字段 `wizard_username` 会变成名为 `wizard_username` 的环境变量。

## 字段类型

| 类型 | 用途 |
| --- | --- |
| `text` | 短文本、端口、路径、用户名等普通值 |
| `password` | 不应明文显示的密钥或令牌 |
| `radio` | 少量互斥选项 |
| `checkbox` | 多选项 |
| `select` | 较长的互斥选项列表 |
| `switch` | 布尔风格选项 |
| `tips` | 只读提示文本 |

带选项字段示例：

```json
{
  "type": "select",
  "field": "wizard_database_type",
  "label": "Database",
  "initValue": "sqlite",
  "options": [
    {
      "label": "SQLite",
      "value": "sqlite"
    },
    {
      "label": "PostgreSQL",
      "value": "postgresql"
    }
  ]
}
```

提示文本示例：

```json
{
  "type": "tips",
  "helpText": "Review the configuration before continuing."
}
```

## 校验规则

通过 `rules` 数组添加校验规则。

```json
{
  "type": "text",
  "field": "wizard_port",
  "label": "Service port",
  "rules": [
    {
      "required": true,
      "message": "Enter a port"
    },
    {
      "pattern": "^[0-9]+$",
      "message": "Use numbers only"
    }
  ]
}
```

常见规则：

- **`required`**：必填。
- **`min`** 和 **`max`**：长度或数值范围。
- **`len`**：固定长度。
- **`pattern`**：正则表达式。

## 使用向导值

向导值会作为环境变量提供给生命周期脚本。可以用于生成配置文件、选择安装模式、设置端口或路径，以及控制可选功能。

```bash title="cmd/install_callback"
#!/bin/bash

echo "Database type: $wizard_database_type"
echo "Service port: $wizard_port"
```

脚本中应将向导值按字符串处理，并在使用前再次校验。

## 字段命名

- 使用稳定的字段名。修改字段名会改变环境变量名。
- 自定义字段建议使用 `wizard_` 前缀，例如 `wizard_port`。
- 自定义向导字段不要使用 `TRIM_` 前缀。该前缀保留给系统变量。
- 尽量兼容已发布版本使用过的字段名。

## 设计建议

- 只询问应用安装、运行或配置所需的值。
- 尽可能提供合理默认值。
- 使用简短标签和清晰的校验信息。
- 密钥类输入使用 `password`。
- 不要将密钥写入日志。
- 在生命周期脚本中使用前，再次校验输入值。

---

Source: https://developer.fnnas.com/docs/core-concepts/dependency

# 应用依赖

当应用依赖其他应用时，在 `manifest` 中使用 `install_dep_apps`。

```ini title="manifest"
install_dep_apps=database:cache
```

## 依赖顺序

声明多个依赖时，飞牛 fnOS 会从右到左安装和启用依赖。

例如，`cache` 需要先于 `database` 准备完成时，可以这样声明：

```ini title="manifest"
install_dep_apps=database:cache
```

依赖顺序应明确声明。嵌套依赖不会为当前应用递归解析。

## 版本要求

使用 `>` 声明依赖所需的最低版本：

```ini title="manifest"
install_dep_apps=database>2.2.2:cache
```

只有应用依赖某个版本引入的特定行为时，才声明版本要求。

## 嵌套依赖

依赖检查不递归。如果应用同时需要 `database` 和 `cache`，即使其中一个也依赖另一个，也应在当前应用中直接声明二者。

```ini title="manifest"
install_dep_apps=database:cache
```

## 建议

- 只声明应用直接需要的依赖。
- 在版本迭代中保持依赖名称稳定。
- 在干净设备上测试安装，确认依赖链可用。
- 依赖缺失或不可用时，显示清晰的用户可见错误信息。

---

Source: https://developer.fnnas.com/docs/core-concepts/middleware

# 中间件服务

应用可以使用 Redis、MinIO 或 RabbitMQ 等中间件服务。请在 `manifest` 中通过 `install_dep_apps` 声明所需服务。

## Redis

```ini title="manifest"
install_dep_apps=redis
```

Python 示例：

```python

pool = redis.ConnectionPool(
    host="127.0.0.1",
    port=6379,
    db=1,
    decode_responses=True,
    max_connections=10,
)

client = redis.Redis(connection_pool=pool)
client.lpush("my_list", "item1", "item2")
items = client.lrange("my_list", 0, -1)
print(items)
```

建议使用独立数据库编号或 key 前缀，避免与其他应用冲突。

## MinIO

```ini title="manifest"
install_dep_apps=minio
```

Python 示例：

```python
from minio import Minio

client = Minio(
    endpoint="127.0.0.1:9000",
    access_key="your_access_key",
    secret_key="your_secret_key",
    secure=False,
)

bucket_name = "my-bucket"

if not client.bucket_exists(bucket_name):
    client.make_bucket(bucket_name)
```

请安全保存访问密钥，不要在应用包中硬编码生产凭据。

## RabbitMQ

```ini title="manifest"
install_dep_apps=rabbitmq
```

Python 示例：

```python

credentials = pika.PlainCredentials("guest", "guest")
connection = pika.BlockingConnection(
    pika.ConnectionParameters(
        host="127.0.0.1",
        port=5672,
        virtual_host="/",
        credentials=credentials,
    )
)

channel = connection.channel()
channel.queue_declare(queue="my_queue", durable=True)
channel.basic_publish(exchange="", routing_key="my_queue", body=b"hello")
connection.close()
```

请使用应用专属的队列、交换机和路由键。

## 建议

- 只声明应用实际需要的中间件服务。
- 在干净的飞牛 fnOS 设备上测试安装。
- 服务不可用时，显示清晰的用户可见错误信息。
- 不要将凭据提交到源码仓库或打包模板中。
- 为数据库、桶、队列和 key 使用命名空间。

---

Source: https://developer.fnnas.com/docs/core-concepts/runtime

# 运行时环境

应用可以使用 Python、Node.js 或 Java 等打包运行时环境。请在 `manifest` 中通过 `install_dep_apps` 声明所需的运行时包。

## Python

```ini title="manifest"
install_dep_apps=python312
```

运行 Python 命令前，先将运行时路径加入 `PATH`：

```bash
export PATH=/var/apps/python312/target/bin:$PATH

python3 -m venv .venv
source .venv/bin/activate
pip install -r requirements.txt
```

## Node.js

```ini title="manifest"
install_dep_apps=nodejs_v22
```

```bash
export PATH=/var/apps/nodejs_v22/target/bin:$PATH

node -v
npm -v
```

## Java

```ini title="manifest"
install_dep_apps=java-21-openjdk
```

```bash
export PATH=/var/apps/java-21-openjdk/target/bin:$PATH

java --version
```

## 建议

- 声明应用实际使用的运行时包。
- 在生命周期脚本中调用运行时命令前，将运行时 `bin` 目录加入 `PATH`。
- 将应用自身依赖保存在应用目录或专用虚拟环境中。
- 在干净的飞牛 fnOS 设备上测试应用包，确认运行时依赖可以正确安装。

---

Source: https://developer.fnnas.com/docs/core-concepts/icon

# 图标

应用包需要提供包图标，应用入口也可以单独配置入口图标。包图标用于应用中心、安装包识别等场景；入口图标用于桌面图标、文件打开方式等用户入口。

## 包图标

应用包根目录需要包含两个图标文件：

- `ICON.PNG`：64 x 64 px
- `ICON_256.PNG`：256 x 256 px

示例结构：

```text
myapp/
├── ICON.PNG
├── ICON_256.PNG
├── app/
├── config/
├── cmd/
└── manifest
```

## 设计要求

- 格式：PNG 或 JPG
- 色彩空间：sRGB
- 文件大小：不超过 1024 KB
- 画布：完整正方形图片
- 圆角：图标视觉主体应使用圆角矩形风格。不要使用直角满铺的方形主体；圆角、留白和阴影应尽量与系统图标保持一致。

两个尺寸应使用一致的视觉识别。图标在 64 x 64 px 下仍需要清晰可辨，重要内容不要贴近画布边缘，也不要依赖过细的文字或装饰细节。

可以参考系统图标的圆角、留白和层次关系：

![系统设置图标示例](/img/icon-example-system-settings.png)

## 应用入口图标

应用入口可以引用 UI 目录下的图标，用于注册桌面图标或注册文件打开方式。推荐将入口图标放在 `app/ui/images/` 下：

```text
myapp/
└── app/
    └── ui/
        ├── config
        └── images/
            ├── icon_64.png
            └── icon_256.png
```

在 `app/ui/config` 中通过 `icon` 字段引用：

```json title="app/ui/config"
{
  ".url": {
    "myapp.main": {
      "title": "My App",
      "icon": "images/icon_{0}.png",
      "type": "iframe",
      "protocol": "http",
      "port": "8080",
      "url": "/",
      "allUsers": true
    }
  }
}
```

飞牛 fnOS 会将 `{0}` 替换为所需的图标尺寸，例如 `icon_64.png` 或 `icon_256.png`。

入口配置的更多规则可参考 [应用入口](./app-entry.md)。

## 检查清单

打包前建议确认：

- 根目录包含 `ICON.PNG` 和 `ICON_256.PNG`。
- 图标文件大小不超过 1024 KB。
- 64 px 图标仍能看清主体。
- 图标主体是圆角矩形风格，而不是直角方块铺满画布。
- 如果入口配置了 `images/icon_{0}.png`，对应的 `icon_64.png` 和 `icon_256.png` 都已放入 UI 目录。

---

Source: https://developer.fnnas.com/docs/examples/native

# Native 应用案例

Native 应用是在飞牛 fnOS 上运行的进程。它可以提供 Web UI、后台服务、CLI 工具，或这些能力的组合。

这一页从零创建一个 Notepad 示例应用，并将它打包成可以安装运行的 `.fpk` 文件。示例应用包含一个 Node.js 后端服务和一个 React 前端页面，用户可以在页面中编辑笔记，笔记内容会保存到飞牛 fnOS 创建的数据目录中。

本案例使用：

- 项目目录：`notepad-demo`
- 应用包名：`notepad`
- 访问方式：统一网关 `/app/notepad`
- 网关 Socket：`app.sock`
- 运行时依赖：`nodejs_v22`

## 创建源码目录

先创建项目目录：

```bash
mkdir -p notepad-demo/backend notepad-demo/frontend/src notepad-demo/scripts
cd notepad-demo
```

目录结构如下：

```text
notepad-demo/
├── backend/
├── frontend/
│   └── src/
└── scripts/
```

## 根目录配置

根目录使用 npm workspace 管理前后端项目：

```json title="notepad-demo/package.json"
{
  "name": "notepad-demo",
  "version": "1.0.0",
  "private": true,
  "workspaces": [
    "frontend",
    "backend"
  ],
  "scripts": {
    "dev:frontend": "npm --workspace frontend run start",
    "dev:backend": "npm --workspace backend run start",
    "build:frontend": "npm --workspace frontend run build",
    "serve:dist": "cross-env FRONTEND_DIST=../frontend/dist npm --workspace backend run start",
    "start": "npm run build:frontend && npm run serve:dist",
    "build": "node scripts/build-combined.js"
  },
  "devDependencies": {
    "cross-env": "^7.0.3"
  }
}
```

## 后端服务

后端提供两个接口：

- `GET /api/note`：读取笔记内容。
- `POST /api/note`：保存笔记内容。

创建后端依赖文件：

```json title="notepad-demo/backend/package.json"
{
  "name": "notepad-backend",
  "version": "1.0.0",
  "private": true,
  "main": "server.js",
  "type": "commonjs",
  "scripts": {
    "start": "node server.js"
  },
  "dependencies": {
    "express": "^4.19.2"
  }
}
```

创建后端服务：

```js title="notepad-demo/backend/server.js"
const express = require("express");
const fs = require("fs");
const path = require("path");

const app = express();
const PORT = process.env.PORT || 5001;
const SOCKET_PATH = process.env.SOCKET_PATH || "";
const GATEWAY_PREFIX = process.env.GATEWAY_PREFIX || "/app/notepad";
const DATA_DIR = process.env.DATA_DIR || path.join(__dirname, "data");

app.use(express.json({ limit: "1mb" }));
app.use(express.urlencoded({ extended: true }));

fs.mkdirSync(DATA_DIR, { recursive: true });

const router = express.Router();

function getUserId(req) {
  return req.headers["x-trim-userid"] || "local";
}

function getNoteFile(req) {
  const userId = String(getUserId(req)).replace(/[^a-zA-Z0-9_-]/g, "_");
  return path.join(DATA_DIR, `note-${userId}.txt`);
}

router.get("/api/note", (req, res) => {
  try {
    const noteFile = getNoteFile(req);
    let content = "";
    let updatedAt = null;

    if (fs.existsSync(noteFile)) {
      content = fs.readFileSync(noteFile, "utf8");
      updatedAt = fs.statSync(noteFile).mtime;
    }

    res.json({ content, updatedAt, userId: getUserId(req) });
  } catch (error) {
    res.status(500).json({ error: "Failed to read note" });
  }
});

router.post("/api/note", (req, res) => {
  try {
    const noteFile = getNoteFile(req);
    const content = typeof req.body.content === "string" ? req.body.content : "";

    if (content.length > 1_000_000) {
      return res.status(413).json({ error: "Content too large" });
    }

    fs.writeFileSync(noteFile, content, "utf8");
    res.json({ ok: true, savedAt: fs.statSync(noteFile).mtime });
  } catch (error) {
    res.status(500).json({ error: "Failed to write note" });
  }
});

app.use("/", router);
app.use(GATEWAY_PREFIX, router);

const FRONTEND_DIST = process.env.FRONTEND_DIST;
const LOCAL_PUBLIC = path.join(__dirname, "public");
const STATIC_DIR = FRONTEND_DIST && fs.existsSync(FRONTEND_DIST)
  ? FRONTEND_DIST
  : (fs.existsSync(path.join(LOCAL_PUBLIC, "index.html")) ? LOCAL_PUBLIC : null);

if (STATIC_DIR) {
  app.use(GATEWAY_PREFIX, express.static(STATIC_DIR));
  app.get(`${GATEWAY_PREFIX}/*`, (req, res) => {
    res.sendFile(path.join(STATIC_DIR, "index.html"));
  });

  app.use(express.static(STATIC_DIR));
  app.get("*", (req, res) => {
    res.sendFile(path.join(STATIC_DIR, "index.html"));
  });
}

if (SOCKET_PATH) {
  fs.rmSync(SOCKET_PATH, { force: true });
  app.listen(SOCKET_PATH, () => {
    console.log(`notepad server running on ${SOCKET_PATH}`);
  });
} else {
  app.listen(PORT, () => {
    console.log(`notepad server running at http://localhost:${PORT}`);
  });
}
```

这里使用两个环境变量：

- `PORT`：本地开发时使用的服务端口。
- `SOCKET_PATH`：安装到飞牛 fnOS 后使用的 Unix Socket 路径。
- `GATEWAY_PREFIX`：统一网关访问前缀，本案例使用 `/app/notepad`。
- `DATA_DIR`：笔记保存目录。安装到飞牛 fnOS 后，指向 `data-share` 创建的数据目录。

统一网关会在请求转发时带上 `X-Trim-Userid`。示例使用该 Header 为不同用户保存不同的笔记文件。本地开发时没有这个 Header，会使用 `local` 作为用户标识。

## 前端页面

前端通过相对路径调用后端接口。这样本地运行和安装到飞牛 fnOS 后都不需要写死域名。

创建前端依赖文件：

```json title="notepad-demo/frontend/package.json"
{
  "name": "notepad-frontend",
  "version": "1.0.0",
  "private": true,
  "type": "module",
  "scripts": {
    "start": "vite",
    "build": "vite build",
    "preview": "vite preview"
  },
  "dependencies": {
    "react": "^18.3.1",
    "react-dom": "^18.3.1"
  },
  "devDependencies": {
    "@vitejs/plugin-react": "^4.3.1",
    "vite": "^5.4.0"
  }
}
```

创建 Vite 配置：

```js title="notepad-demo/frontend/vite.config.mjs"

export default defineConfig({
  base: "/app/notepad/",
  plugins: [react()],
  server: {
    port: 5173,
    proxy: {
      "/app/notepad": "http://localhost:5001"
    }
  }
});
```

创建 HTML 入口：

```html title="notepad-demo/frontend/index.html"
<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>Notepad</title>
  </head>
  <body>
    <div id="root"></div>
    <script type="module" src="/src/main.jsx"></script>
  </body>
</html>
```

创建前端页面：

```jsx title="notepad-demo/frontend/src/main.jsx"

function App() {
  const [content, setContent] = useState("");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    async function loadNote() {
      try {
        const res = await fetch("/app/notepad/api/note");
        if (!res.ok) throw new Error("Failed to load");
        const data = await res.json();
        setContent(data.content || "");
      } catch (err) {
        setError(err.message || "Failed to load");
      }
    }

    loadNote();
  }, []);

  async function saveNote() {
    try {
      setSaving(true);
      const res = await fetch("/app/notepad/api/note", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ content })
      });

      if (!res.ok) throw new Error("Failed to save");
      setError("");
    } catch (err) {
      setError(err.message || "Failed to save");
    } finally {
      setSaving(false);
    }
  }

  return (
    <main style={{ maxWidth: 720, margin: "40px auto", fontFamily: "sans-serif" }}>
      <h1>Notepad</h1>
      <textarea
        value={content}
        onChange={(event) => setContent(event.target.value)}
        rows={12}
        style={{ width: "100%", boxSizing: "border-box" }}
      />
      <div style={{ marginTop: 12 }}>
        <button onClick={saveNote} disabled={saving}>
          {saving ? "Saving..." : "Save"}
        </button>
      </div>
      {error ? <p style={{ color: "crimson" }}>{error}</p> : null}
    </main>
  );
}

createRoot(document.getElementById("root")).render();
```

## 本地运行

安装依赖：

```bash
npm install --workspaces
```

启动本地预览：

```bash
npm run start
```

访问：

```text
http://localhost:5001/app/notepad
```

如果本地页面可以打开，并且能保存和重新读取笔记，再继续应用打包。本地开发时，前端构建路径和接口路径也使用 `/app/notepad`，用于提前模拟统一网关下的访问路径。

## 创建应用打包目录

在 `notepad-demo/` 目录下创建飞牛 fnOS 应用包目录：

```bash
fnpack create notepad
```

创建后目录结构如下：

```text
notepad-demo/
├── backend/
├── frontend/
├── scripts/
├── notepad/
│   ├── app/
│   ├── cmd/
│   ├── config/
│   │   ├── privilege
│   │   └── resource
│   ├── wizard/
│   ├── manifest
│   ├── LICENSE
│   ├── ICON.PNG
│   └── ICON_256.PNG
├── package-lock.json
└── package.json
```

`notepad/` 是应用包目录。后续运行文件、入口配置、权限和资源声明都放在这个目录中。

## 编辑 manifest

将 `notepad/manifest` 改为：

```ini title="notepad-demo/notepad/manifest"
appname=notepad
version=0.0.1
desc=A simple notepad
display_name=Notepad
maintainer=someone
distributor=someone
platform=all
desktop_uidir=ui
desktop_applaunchname=notepad.main
source=thirdparty
install_dep_apps=nodejs_v22
os_min_version=1.1.3100
ctl_stop=true
```

字段说明：

- `appname=notepad` 是应用包名。
- `platform=all` 表示当前包不包含平台相关二进制，能适配不同架构。
- `desktop_uidir=ui` 表示入口配置位于 `app/ui/`。
- `desktop_applaunchname=notepad.main` 表示应用卡片打开 `notepad.main` 入口。
- `install_dep_apps=nodejs_v22` 表示应用依赖 Node.js 运行时。
- `os_min_version=1.1.3100` 表示应用使用统一网关，国内版需要声明最低系统版本。
- 统一网关通过 Socket 转发请求，因此这里不需要声明 `service_port`。
- `ctl_stop=true` 表示应用有启动、停止和状态检查逻辑。

更多字段可参考 [Manifest](../core-concepts/manifest.md)。

## 编辑权限

将 `notepad/config/privilege` 改为：

```json title="notepad-demo/notepad/config/privilege"
{
  "defaults": {
    "run-as": "package"
  },
  "username": "notepad",
  "groupname": "notepad"
}
```

这样应用进程会以 `notepad` 用户运行，降低应用异常或漏洞带来的系统风险。更多说明可参考 [应用权限](../core-concepts/privilege.md)。

## 声明数据目录

Notepad 需要保存用户笔记。将 `notepad/config/resource` 改为：

```json title="notepad-demo/notepad/config/resource"
{
  "data-share": {
    "shares": [
      {
        "name": "notepad/notes"
      }
    ]
  }
}
```

安装时，系统会创建该目录，并为应用运行用户授予访问权限。应用运行时可通过 `TRIM_DATA_SHARE_PATHS` 读取系统创建的数据目录，也可以通过 `/var/apps/notepad/share/notes` 软链访问这个目录。

一般情况下不需要写 `permission`。只有需要授权其他应用访问该目录时，再声明额外的访问权限。更多说明可参考 [应用资源](../core-concepts/resource.md)。

## 编辑启停脚本

将 `notepad/cmd/main` 改为：

```bash title="notepad-demo/notepad/cmd/main"
#!/bin/bash

LOG_FILE="${TRIM_PKGVAR}/app.log"
PID_FILE="${TRIM_PKGVAR}/app.pid"

export PATH=/var/apps/nodejs_v22/target/bin:$PATH

APP_DIR="${TRIM_APPDEST}/server"
DATA_DIR="${TRIM_DATA_SHARE_PATHS%%:*}"
GATEWAY_PREFIX="/app/notepad"
SOCKET_PATH="${TRIM_APPDEST}/app.sock"

log_msg() {
  echo "$(date '+%Y-%m-%d %H:%M:%S') - $1" >> "$LOG_FILE"
}

check_process() {
  local pid="$1"
  kill -0 "$pid" 2>/dev/null
}

status_app() {
  if [ -f "$PID_FILE" ]; then
    local pid
    pid="$(head -n 1 "$PID_FILE" | tr -d '[:space:]')"
    if [ -n "$pid" ] && check_process "$pid"; then
      return 0
    fi
    rm -f "$PID_FILE"
  fi

  return 1
}

start_app() {
  if status_app; then
    return 0
  fi

  log_msg "Starting Notepad..."
  cd "$APP_DIR" || exit 1
  DATA_DIR="$DATA_DIR" GATEWAY_PREFIX="$GATEWAY_PREFIX" SOCKET_PATH="$SOCKET_PATH" node server.js >> "$LOG_FILE" 2>&1 &
  echo "$!" > "$PID_FILE"
}

stop_app() {
  log_msg "Stopping Notepad..."

  if [ ! -f "$PID_FILE" ]; then
    return 0
  fi

  local pid
  pid="$(head -n 1 "$PID_FILE" | tr -d '[:space:]')"

  if [ -z "$pid" ] || ! check_process "$pid"; then
    rm -f "$PID_FILE"
    return 0
  fi

  kill -TERM "$pid" 2>> "$LOG_FILE" || true

  local count=0
  while check_process "$pid" && [ "$count" -lt 10 ]; do
    sleep 1
    count=$((count + 1))
  done

  if check_process "$pid"; then
    kill -KILL "$pid" 2>> "$LOG_FILE" || true
  fi

  rm -f "$PID_FILE"
  rm -f "$SOCKET_PATH"
}

case "$1" in
  start)
    start_app
    ;;
  stop)
    stop_app
    ;;
  status)
    if status_app; then
      exit 0
    fi
    exit 3
    ;;
  *)
    echo "Unknown command: $1" > "$TRIM_TEMP_LOGFILE"
    exit 1
    ;;
esac
```

这个脚本会：

- 将 Node.js 运行时加入 `PATH`。
- 从 `TRIM_DATA_SHARE_PATHS` 获取笔记保存目录。
- 将服务监听到 `${TRIM_APPDEST}/app.sock`。
- 启动 `server.js`，并写入 PID 文件。
- 停止时先发送 `TERM`，超时后再发送 `KILL`。

脚本中使用的环境变量可参考 [环境变量](../core-concepts/environment-variables.md)。

## 配置桌面入口

将 `notepad/app/ui/config` 改为：

```json title="notepad-demo/notepad/app/ui/config"
{
  ".url": {
    "notepad.main": {
     "title": "Notepad",
     "icon": "images/icon_{0}.png",
     "type": "iframe",
      "protocol": "",
      "gatewayPrefix": "/app/notepad",
      "gatewaySocket": "app.sock",
      "url": "/app/notepad",
      "allUsers": true
    }
  }
}
```

注意：

- 入口 ID 使用 `notepad` 作为前缀，并与 `manifest` 中的 `desktop_applaunchname` 保持一致。
- `icon` 使用 `{0}` 占位时，系统会按尺寸选择 `icon_64.png`、`icon_256.png` 等文件。
- `gatewaySocket=app.sock` 对应生命周期脚本中创建的 `${TRIM_APPDEST}/app.sock`。
- `protocol` 和 `port` 不参与统一网关路由。
- 通过统一网关访问时，飞牛 fnOS 会先校验 NAS 登录态，再把用户信息通过 Header 转发给应用。

入口配置的更多规则可参考 [应用入口](../core-concepts/app-entry.md)。

## 构建并生成 FPK

创建构建脚本：

```js title="notepad-demo/scripts/build-combined.js"
const fs = require("fs");
const path = require("path");
const { execSync } = require("child_process");

const root = path.join(__dirname, "..");
const frontendDir = path.join(root, "frontend");
const backendDir = path.join(root, "backend");
const outDir = path.join(root, "dist");
const packDir = path.join(root, "notepad");
const packServerDir = path.join(packDir, "app", "server");

function run(command, cwd = process.cwd()) {
  execSync(command, { stdio: "inherit", cwd });
}

function emptyDir(dir) {
  if (fs.existsSync(dir)) {
    fs.rmSync(dir, { recursive: true, force: true });
  }
  fs.mkdirSync(dir, { recursive: true });
}

run("npm run build", frontendDir);

emptyDir(outDir);
fs.cpSync(backendDir, outDir, {
  recursive: true,
  filter: (src) => !src.endsWith("node_modules")
});

fs.mkdirSync(path.join(outDir, "public"), { recursive: true });
fs.cpSync(path.join(frontendDir, "dist"), path.join(outDir, "public"), {
  recursive: true
});

const backendPkg = JSON.parse(
  fs.readFileSync(path.join(backendDir, "package.json"), "utf8")
);

fs.writeFileSync(
  path.join(outDir, "package.json"),
  JSON.stringify({
    name: "notepad-combined",
    version: backendPkg.version || "1.0.0",
    private: true,
    main: "server.js",
    type: backendPkg.type || "commonjs",
    scripts: {
      start: "node server.js"
    },
    dependencies: backendPkg.dependencies || {}
  }, null, 2)
);

run("npm install --omit=dev", outDir);

emptyDir(packServerDir);
fs.cpSync(outDir, packServerDir, { recursive: true });

run(`fnpack build --nosign --directory ${packDir}`);
```

此脚本使用支持 `--nosign` 的 fnpack 生成本地调试包。正式发布时，请按 [应用签名](../quick-started/app-signing.md) 配置证书，并移除打包命令中的 `--nosign`。

执行构建：

```bash
npm run build
```

成功后会生成：

```text
notepad.fpk
```

## 安装测试

将 `notepad.fpk` 安装到飞牛 fnOS 测试设备后，检查以下内容：

- 应用是否能正常安装。
- 应用卡片是否能打开 Notepad 页面。
- 不同用户输入笔记后，是否只看到自己的内容。
- 应用是否能启动、停止，并正确返回运行状态。
- 笔记内容是否写入声明的数据目录。
- 日志是否写入 `TRIM_PKGVAR` 下的日志文件。

如果以上检查都通过，就得到了一个可以运行的 Native 应用包。

---

Source: https://developer.fnnas.com/docs/examples/docker

# Docker 应用案例

当应用已经容器化，或更适合以一个或多个容器交付并由 Docker Compose 管理时，可以使用 Docker 应用模板。

这一页从零创建一个 `hello-docker` 示例应用，并将它打包成可以安装运行的 `.fpk` 文件。示例应用使用 `nginx:alpine` 启动一个 Web 页面，用户可以从飞牛 fnOS 桌面入口打开它。

本案例使用：

- 应用包名：`hello-docker`
- Docker 镜像：`nginx:alpine`
- 服务端口：`8080`
- 访问方式：端口入口

如果应用只是一个简单的 Node.js、Python、Go 或二进制服务，也可以参考 [Native 应用案例](./native.md)。

## 创建 Docker 应用项目

创建应用包目录：

```bash
fnpack create hello-docker --template docker
cd hello-docker
```

生成后的目录大致如下：

```text
hello-docker/
├── app/
│   ├── docker/
│   │   └── docker-compose.yaml
│   └── ui/
│       ├── config
│       └── images/
├── cmd/
│   └── main
├── config/
│   ├── privilege
│   └── resource
├── wizard/
├── manifest
├── ICON.PNG
└── ICON_256.PNG
```

其中：

- `app/docker/docker-compose.yaml` 存放 Docker Compose 编排文件。
- `config/resource` 声明 Docker 项目资源。
- `cmd/main` 负责返回应用运行状态。
- `app/ui/config` 用于注册桌面图标或其他入口。

## 编辑 manifest

将 `manifest` 改为：

```ini title="hello-docker/manifest"
appname=hello-docker
version=1.0.0
display_name=Hello Docker
desc=A minimal Docker application.
source=thirdparty
platform=all
maintainer=Example Team
distributor=Example Team
desktop_uidir=ui
desktop_applaunchname=hello-docker.main
service_port=8080
checkport=true
ctl_stop=true
```

说明：

- `platform=all` 适用于不包含平台相关二进制的应用包。镜像本身仍需要支持目标设备架构。
- `service_port=8080` 表示应用在宿主机上使用的访问端口。
- `desktop_applaunchname=hello-docker.main` 指向应用卡片打开的入口 ID。
- `ctl_stop=true` 表示应用中心显示启动、停止和运行状态。

更多字段可参考 [Manifest](../core-concepts/manifest.md)。

## 准备页面文件

创建一个要由 nginx 提供的页面：

```bash
mkdir -p app/docker/html
```

写入页面文件：

```html title="hello-docker/app/docker/html/index.html"
<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>Hello Docker</title>
    <style>
      body {
        margin: 0;
        font-family: sans-serif;
        display: grid;
        min-height: 100vh;
        place-items: center;
        background: #f5f7fb;
        color: #1f2937;
      }
      main {
        text-align: center;
      }
    </style>
  </head>
  <body>
    <main>
      <h1>Hello Docker</h1>
      <p>This page is served by nginx inside a Docker container.</p>
    </main>
  </body>
</html>
```

## 编写 Docker Compose

将 `app/docker/docker-compose.yaml` 改为：

```yaml title="hello-docker/app/docker/docker-compose.yaml"
services:
  web:
    image: nginx:alpine
    container_name: hello-docker-web
    restart: unless-stopped
    ports:
      - "${TRIM_SERVICE_PORT}:80"
    volumes:
      - "${TRIM_APPDEST}/docker/html:/usr/share/nginx/html:ro"
```

这个 Compose 文件会：

- 使用 `nginx:alpine` 启动 Web 服务。
- 将容器端口 `80` 映射到 `manifest.service_port` 声明的端口。
- 将应用包中的 `app/docker/html` 目录挂载到 nginx 的网页目录。

Compose 文件可以使用飞牛 fnOS 提供的环境变量。常用变量包括：

- `TRIM_SERVICE_PORT`：`manifest.service_port` 声明的服务端口。
- `TRIM_APPDEST`：应用安装后的目标目录。
- `TRIM_PKGVAR`：应用运行时数据目录。
- `TRIM_DATA_SHARE_PATHS`：`config/resource` 声明的数据共享路径。
- `TRIM_SYS_TIMEZONE`：系统时区。

更多变量可参考 [环境变量](../core-concepts/environment-variables.md)。

:::tip 镜像架构
如果应用要同时支持 x86 和 ARM 设备，请确认使用的镜像支持对应架构。应用包可以声明 `platform=all`，但镜像不支持目标架构时，容器仍然无法启动。
:::

## 声明 Docker 项目资源

将 `config/resource` 改为：

```json title="hello-docker/config/resource"
{
  "docker-project": {
    "projects": [
      {
        "name": "hello-docker",
        "path": "docker"
      }
    ]
  }
}
```

字段说明：

- `docker-project.projects[].name`：Docker Compose 项目名称，应保持稳定。
- `docker-project.projects[].path`：相对于 `app/` 目录的路径。这里指向 `app/docker/`。

如果应用需要让用户在文件管理器中访问数据，再额外声明 `data-share`。更多资源声明可参考 [应用资源](../core-concepts/resource.md)。

## 权限配置

Docker 应用通常由容器承载主要进程，`config/privilege` 不用于指定容器内进程身份。这里保留默认的 package 配置，主要用于保持包结构完整，也便于后续应用形态调整或补充本地脚本。

将 `config/privilege` 改为：

```json title="hello-docker/config/privilege"
{
  "defaults": {
    "run-as": "package"
  },
  "username": "hello-docker",
  "groupname": "hello-docker"
}
```

如果应用额外包含本地脚本或原生进程，再根据实际需要调整权限配置。更多说明可参考 [应用权限](../core-concepts/privilege.md)。

## 运行状态检查

Docker 应用的启动和停止由飞牛 fnOS 根据 Docker 项目资源处理。`cmd/main` 中的 `start` 和 `stop` 通常不需要额外操作，但 `status` 仍需要准确判断应用是否正在运行。

将 `cmd/main` 改为：

```bash title="hello-docker/cmd/main"
#!/bin/bash

CONTAINER_NAME="hello-docker-web"

is_running() {
  docker inspect "$CONTAINER_NAME" 2>/dev/null | grep -q '"Status": "running"'
}

case "$1" in
  start)
    exit 0
    ;;
  stop)
    exit 0
    ;;
  status)
    if is_running; then
      exit 0
    fi
    exit 3
    ;;
  *)
    echo "Unknown command: $1" > "$TRIM_TEMP_LOGFILE"
    exit 1
    ;;
esac
```

选择状态检查容器时，建议使用最能代表应用可用性的容器。这个示例只有一个容器，所以直接检查 `hello-docker-web`。

## 配置桌面入口

将 `app/ui/config` 改为：

```json title="hello-docker/app/ui/config"
{
  ".url": {
    "hello-docker.main": {
      "title": "Hello Docker",
      "icon": "images/icon_{0}.png",
      "type": "iframe",
      "protocol": "http",
      "port": "8080",
      "url": "/",
      "allUsers": true
    }
  }
}
```

注意：

- 入口 ID 使用 `hello-docker` 作为前缀，并与 `manifest` 中的 `desktop_applaunchname` 保持一致。
- `port` 应与 `manifest.service_port` 和 Compose 端口映射保持一致。
- 入口配置的更多规则可参考 [应用入口](../core-concepts/app-entry.md)。

## 打包和验证

在应用包目录执行：

```bash
fnpack build --nosign
```

此处使用支持 `--nosign` 的 fnpack 生成本地调试包。正式发布前，请完成 [应用签名](../quick-started/app-signing.md)，再使用 `fnpack build` 重新打包。

成功后会生成：

```text
hello-docker.fpk
```

将 `hello-docker.fpk` 安装到飞牛 fnOS 测试设备后，检查以下内容：

- 应用是否能正常安装。
- Docker 镜像是否能拉取。
- 容器是否按预期启动和停止。
- `cmd/main status` 是否能正确返回运行状态。
- 应用卡片是否能打开 Hello Docker 页面。
- 目标设备架构是否被镜像支持。

**可选：改用统一网关**

Docker 应用也可以使用统一网关，而不是直接暴露宿主机端口。做法是将应用安装目录 `${TRIM_APPDEST}` 挂载到容器内，让容器中的服务在该目录下创建 Unix Socket。

入口配置中使用 `gatewayPrefix` 和 `gatewaySocket`：

```json title="hello-docker/app/ui/config"
{
  ".url": {
    "hello-docker.main": {
      "title": "Hello Docker",
      "icon": "images/icon_{0}.png",
      "type": "iframe",
      "protocol": "",
      "gatewayPrefix": "/app/hello-docker",
      "gatewaySocket": "app.sock",
      "url": "/app/hello-docker",
      "allUsers": true
    }
  }
}
```

Compose 中将 `${TRIM_APPDEST}` 挂载到容器内，并把 Socket 路径传给服务：

```yaml title="hello-docker/app/docker/docker-compose.yaml"
services:
  web:
    image: my-app:latest
    container_name: hello-docker-web
    restart: unless-stopped
    volumes:
      - "${TRIM_APPDEST}:/app/target:rw"
    environment:
      GATEWAY_SOCKET: /app/target/app.sock
```

容器内的 Web 服务需要监听 `/app/target/app.sock`。宿主机上对应的 Socket 路径为：

```text
/var/apps/hello-docker/target/app.sock
```

统一网关会把 `/app/hello-docker` 下的请求转发到这个 Socket。`protocol` 和 `port` 不参与统一网关路由。

如果应用只通过统一网关提供访问入口，可以不依赖 `manifest.service_port` 和端口入口；如果应用同时提供独立端口访问和统一网关访问，则需要分别维护端口映射和网关 Socket。

更多规则可参考 [统一网关](../core-concepts/gateway-registration.md)。

**排查要点**

- 入口打不开：检查 `manifest.service_port`、`docker-compose.yaml` 中映射到宿主机的端口，以及 `app/ui/config` 中入口的 `port` 是否一致。
- 状态一直显示未运行：确认 `cmd/main` 中的 `CONTAINER_NAME` 与 Compose 文件中的 `container_name` 一致。没有写 `container_name` 时，Docker Compose 会生成项目相关的容器名称，脚本中需要按实际名称检查。
- 镜像无法启动：确认目标设备可以拉取镜像，并确认镜像支持设备架构。`nginx:alpine` 是多架构镜像，适合作为入门示例；实际应用镜像也需要做同样检查。

---

Source: https://developer.fnnas.com/docs/cli/appcentercli

# appcenter-cli

`appcenter-cli` 是飞牛 fnOS 设备上的应用中心命令行工具，适合本地调试、重复安装测试和自动化流程。普通手动测试建议优先通过应用中心界面完成。

## 安装 FPK 包

```bash
appcenter-cli install-fpk myapp.fpk
```

如果应用包含安装向导，可以通过环境变量文件传入配置：

```bash
appcenter-cli install-fpk myapp.fpk --env config.env
```

环境变量文件示例：

```ini title="config.env"
wizard_admin_username=admin
wizard_database_type=sqlite
wizard_app_port=8080
wizard_agree_terms=true
```

包含账号、密码、Token 等敏感信息的环境变量文件，不应提交到代码仓库。

## 从本地目录安装

开发过程中，如果应用项目已经位于飞牛 fnOS 测试设备上，可以直接从项目目录安装：

```bash
cd /path/to/myapp
appcenter-cli install-local
```

该命令会完成本地打包和安装，适合快速验证当前开发版本。

## 默认安装位置

查看当前默认安装位置：

```bash
appcenter-cli default-volume
```

设置默认安装位置：

```bash
appcenter-cli default-volume 1
```

## 应用管理

查看已安装应用：

```bash
appcenter-cli list
```

启动应用：

```bash
appcenter-cli start myapp
```

停止应用：

```bash
appcenter-cli stop myapp
```

## 使用建议

- 手动安装和交互式测试优先使用应用中心界面。
- 需要重复安装、脚本化测试或 CI 流程时，再使用 `appcenter-cli`。
- 测试包含向导的应用时，提前准备环境变量文件。
- 发布前建议在干净的飞牛 fnOS 测试设备上安装 `.fpk` 并完成验证。

---

Source: https://developer.fnnas.com/docs/cli/fnpack

# fnpack

`fnpack` 用于创建飞牛 fnOS 应用项目，并将应用打包为可安装的 `.fpk` 文件。开发者可以在本地开发机使用，也可以在飞牛 fnOS 设备上使用。

## 下载

根据开发机系统下载对应版本：

- **Windows x86**: [fnpack-1.3.4-windows-amd64](https://static2.fnnas.com/fnpack/fnpack-1.3.4-windows-amd64)
- **Linux x86**: [fnpack-1.3.4-linux-amd64](https://static2.fnnas.com/fnpack/fnpack-1.3.4-linux-amd64)
- **Linux ARM**: [fnpack-1.3.4-linux-arm](https://static2.fnnas.com/fnpack/fnpack-1.3.4-linux-arm)
- **macOS Intel**: [fnpack-1.3.4-darwin-amd64](https://static2.fnnas.com/fnpack/fnpack-1.3.4-darwin-amd64)
- **macOS Apple Silicon**: [fnpack-1.3.4-darwin-arm64](https://static2.fnnas.com/fnpack/fnpack-1.3.4-darwin-arm64)

Linux 或 macOS 可安装到系统路径：

```bash
chmod +x fnpack-1.3.4-linux-amd64
sudo mv fnpack-1.3.4-linux-amd64 /usr/local/bin/fnpack
fnpack --help
```

## macOS 首次运行

下载对应芯片架构的 fnpack 后，先赋予执行权限。假设文件已重命名为 `fnpack`，在文件所在目录执行：

```bash
chmod +x ./fnpack
./fnpack --help
```

如果 macOS 提示无法验证 fnpack 是否包含恶意软件，或终端显示 `killed` 并出现系统拦截弹窗，可按以下步骤允许该文件运行：

1. 确认文件来自本页官方链接，然后关闭提示窗口。
2. 打开苹果菜单 → **系统设置（System Settings）→ 隐私与安全性（Privacy & Security）**。
3. 向下找到“fnpack 已被阻止”的提示，点击 **仍要打开／允许仍然打开（Open Anyway / Allow Anyway）**。
4. 按系统提示认证并确认打开，再回到终端重新运行 `./fnpack --help` 或之前的命令。

如果没有出现该选项，可先重新运行一次 fnpack，再查看此设置页。按钮名称可能随 macOS 版本和界面语言不同而变化。

`chmod +x` 解决文件执行权限问题，系统设置中的允许操作解决 macOS 对该下载文件的拦截，两者作用不同。这与 fnOS 应用包签名也是两套独立机制。只为确认来源可信的 fnpack 文件设置例外，无需关闭系统整体安全检查。参考 [Apple 官方说明](https://support.apple.com/en-us/102445)。

## 创建项目

创建普通应用项目：

```bash
fnpack create <appname>
```

创建不包含桌面入口的服务类项目：

```bash
fnpack create <appname> --without-ui true
```

创建 Docker 应用项目：

```bash
fnpack create <appname> --template docker
```

创建不包含桌面入口的 Docker 服务类项目：

```bash
fnpack create <appname> --template docker --without-ui true
```

Docker 模板会生成 `docker-compose.yaml`、基础资源声明和生命周期脚本框架。打包前需要根据应用实际运行方式检查并调整这些文件。

## 项目结构

```text
myapp/
├── app/
│   ├── ui/
│   │   ├── config
│   │   └── images/
│   └── docker/
│       └── docker-compose.yaml
├── cmd/
│   ├── main
│   ├── install_init
│   ├── install_callback
│   ├── upgrade_init
│   ├── upgrade_callback
│   ├── uninstall_init
│   ├── uninstall_callback
│   ├── config_init
│   └── config_callback
├── config/
│   ├── privilege
│   └── resource
├── wizard/
├── manifest
├── ICON.PNG
└── ICON_256.PNG
```

## 打包项目

支持签名的 fnpack 默认使用开发者私钥和证书进行打包。正式发布前，请先完成 [应用签名](../quick-started/app-signing.md)。使用 `fnpack cert --help` 和 `fnpack build --help` 确认当前工具支持相关命令；旧版本不一定支持。

在应用目录中执行：

```bash
cd myapp
fnpack build
```

指定其他目录进行打包：

```bash
fnpack build --directory <path>
```

指定私钥和证书：

```bash
fnpack build --key ./developer.key --cert ./developer.crt
```

仅用于本地调试的无签名包：

```bash
fnpack build --nosign
```

`--nosign` 生成的包不能提交上架。

## 开发者证书

首次导入私钥和证书：

```bash
fnpack cert import -key ./developer.key -crt ./developer.crt
```

同一私钥仅更新证书，以及查看本地状态：

```bash
fnpack cert import -crt ./developer.crt
fnpack cert status
```

证书导入仅做本地校验。证书申请、私钥保管、注销及重新签发步骤见 [应用签名](../quick-started/app-signing.md)。

## 打包检查

`fnpack` 会在生成 `.fpk` 前检查必要文件和基础格式。

| 路径 | 类型 | 要求 |
| --- | --- | --- |
| `manifest` | 文件 | 存在，并包含必要字段 |
| `config/privilege` | 文件 | 存在，并使用合法 JSON |
| `config/resource` | 文件 | 存在，并使用合法 JSON |
| `ICON.PNG` | 文件 | 存在 |
| `ICON_256.PNG` | 文件 | 存在 |
| `app/` | 目录 | 存在 |
| `cmd/` | 目录 | 存在 |
| `wizard/` | 目录 | 存在 |
| `app/{desktop_uidir}/` | 目录 | 声明 `desktop_uidir` 时必须存在 |

## 使用建议

- 将打包目录放在应用源码附近，便于版本管理和自动化构建。
- 在发布构建脚本中加入 `fnpack build`。
- 发布前在飞牛 fnOS 测试设备上安装生成的 `.fpk` 并完成基础验证。

---

Source: https://developer.fnnas.com/api/overview

# 概述

开放 API 用于让第三方应用更自然地接入 fnOS。应用可以在自己的页面里完成文件授权、打开系统页面、读取界面语言和主题，也可以在后端查询授权结果、检查文件权限和转换路径。

:::info

这是系统能力开放的第一期内容，当前重点放在文件授权、页面路由、界面状态和后端查询等基础能力上。后续我们会继续探索更多系统能力的开放，让应用可以在保持安全边界的前提下，更深入地和 fnOS 协同。

:::

这套能力的目标不是绕过系统权限，而是在应用体验和系统安全之间取得平衡：

- **提升应用交互体验**：用户不必频繁离开应用页面去系统设置中手动授权，可以在当前应用流程里完成目录或文件选择。
- **保持权限边界清晰**：应用访问用户文件前仍需要用户或管理员明确授权；拿到授权路径后，也不能绕过当前用户的文件权限。
- **支持多用户使用场景**：应用可以结合统一网关识别当前使用用户，再按用户查询授权目录或检查文件权限，为不同用户提供不同内容。
- **复用系统页面能力**：应用可以打开文件、文件管理器、文件详情、应用设置或外部链接，减少重复实现系统已有功能。
- **适配宿主界面状态**：应用可以读取当前语言、主题和系统版本，并在 Web 宿主环境中监听语言或主题变化，让界面更贴近系统体验。

你可以用这些能力完成下面几类工作：

- 让管理员为应用授权一个固定目录。
- 让当前用户在应用内选择并授权自己的目录或文件。
- 在后端查询授权结果，并按用户检查文件权限。
- 在应用页面中打开文件、文件管理器、应用设置或外部链接。
- 读取宿主界面语言、主题；在 Web 宿主环境中监听语言或主题变化。

## 阅读顺序

1. 先阅读 [调用方式](./calling.md)，完成 `api-scope`、JS SDK 和后端 API 的基础接入。
2. 如果应用要访问文件或目录，阅读 [授权与文件概览](./authorization/overview.md)，选择应用共享授权或用户个人授权。
3. 如果应用需要打开宿主页面，阅读 [页面路由](./page/routing.md)。
4. 如果应用页面需要跟随宿主语言或主题，阅读 [页面交互](./page/ui.md)；如果应用后端需要读取系统语言或系统版本，阅读 [平台配置](./platform-config.md)。
5. 接口失败时，按 [错误码](./error-codes.md) 判断处理方式。

---

Source: https://developer.fnnas.com/api/calling

# 调用方式

应用接入开放能力时，会用到两类接口：

- 前端 JS SDK：在应用页面中调用，用于打开授权页面、文件管理器、应用设置，也可以读取平台配置、监听主题和语言变化。
- 后端 API：在应用服务端调用，用于查询授权路径、检查文件权限或读取平台配置。

先完成本页的基础配置，再按要接入的功能调用对应接口。

## API Scope 定义

应用调用开放能力前，需要在应用包中声明会用到的 Scope。系统会根据这里的声明判断应用是否可以申请或调用对应能力。

常用权限声明与接口 Scope 对应关系如下：

| 能力 | 需要声明的 Scope | 说明 |
| --- | --- | --- |
| 应用共享授权管理 | `trim.file.sharedAccess` | 让管理员为应用授权目录，并查询或删除这些授权目录 |
| 用户授权管理 | `trim.file.userAccess` | 让当前用户选择并授权自己的目录或文件，并查询或删除授权结果 |
| 文件权限检查 | `trim.file.userAcl` | 检查某个用户对指定路径是否可读、可写或可删除 |
| 路径转换 | `trim.file.path` | 把 `/vol1/...` 这类内部路径转换成适合展示给用户看的路径 |
| 平台配置读取 | `trim.system.getPlatformConfig` | 在后端读取系统语言和系统版本 |

:::warning

只声明应用确实会用到的 Scope，不要无脑写满所有 Scope。声明 Scope 只是接入前提，实际可访问的目录或文件仍然取决于用户授权、管理员设置和 token 校验。

:::

在应用包的 `config/resource` 中声明：

```json
{
  "api-scope": [
    "trim.file.userAccess",
    "trim.file.userAcl",
  ]
}
```

## 前端 JS SDK

前端 JS SDK 运行在应用页面里。需要用户操作的能力，例如选择文件、授权目录、打开文件详情，优先使用 JS SDK。

:::warning

如果应用需要调用 JS SDK，必须在 `manifest` 中声明：

```ini
micro_app=true
```

未声明 `micro_app=true` 时，应用页面不会按微应用环境加载，JS SDK 相关能力可能无法初始化。

:::

SDK 包地址：[https://www.npmjs.com/package/@trimjs/web-app](https://www.npmjs.com/package/@trimjs/web-app)

安装：

```bash
npm install @trimjs/web-app
```

示例：

```js

const sdk = new TrimApp();
const config = await sdk.getPlatformConfig();
```

每个方法的参数和返回值见对应功能页。

### 区分运行环境

有些方法依赖宿主注入能力。调用前可以用下面两个属性判断当前页面的运行环境：

| 属性 | 类型 | 说明 |
| --- | --- | --- |
| `isWeb` | boolean | 当前运行时是否为 Web 环境。移动端 App 内嵌页面通常为 `false` |
| `isStandaloneWeb` | boolean | 当前页面是否是独立浏览器页面。如果为 `true`，页面没有运行在宿主环境中 |

文件选择和授权能力需要用户参与，按 `isStandaloneWeb` 选择入口：

- `isStandaloneWeb` 为 `false`：页面运行在宿主环境中，直接调用 `pickSharedFile`、`pickUserFile` 等方法。
- `isStandaloneWeb` 为 `true`：页面运行在独立浏览器中，调用 `openAppAuth` 打开授权页面，并通过 `redirectUri` 接收结果。

:::tip

路由授权建议结合统一网关使用。统一网关可以保证应用页面、授权页面和 `redirectUri` 回调页处在同一域名下，便于回调页解析结果、通知原应用页面，并完成 `postMessage` 的同源校验。

:::

读取平台配置、设置标题等普通页面能力不需要走授权入口。

:::warning

如果要监听主题或语言变化，`$on` 只支持 Web 宿主环境，也就是 `sdk.isWeb === true` 且 `sdk.isStandaloneWeb === false`。移动端 App 内嵌页面和独立浏览器页面不支持 `$on`。

:::

`createAuthState()` 表示应用自己生成并保存的业务 `state`，回调页需要用它确认授权结果来自本次请求。

![](https://static.fnnas.com/images/20260730154807801.png)
![](https://static.fnnas.com/images/20260730165138220.png)

```js
const authState = createAuthState();

if (sdk.isStandaloneWeb) {
  await sdk.openAppAuth('pickUserFile', {
    appName: 'your-app',
    directory: true,
    redirectUri: '/app/your-app/callback.html',
    state: authState,
  }, {
    target: '_blank',
    features: 'width=750,height=630',
  });
} else {
  await sdk.pickUserFile({
    directory: true,
  });
}
```

### 处理授权回调

使用 `openAppAuth` 时，建议默认用 `target: '_blank'` 打开系统授权页面。这样授权过程不会打断原应用页面，授权完成后，系统会跳转到调用时传入的 `redirectUri`，并把授权结果带回这个回调页。

为了让回调更稳定，建议通过统一网关访问应用，并把 `redirectUri` 设置为同域路径，例如 `/app/your-app/callback.html`。这样原应用页面和回调页是同源页面，回调页才能安全地用 `window.opener.postMessage` 通知原页面。

回调页需要完成两件事：

1. 用 `parseAppAuthCallback` 解析当前 URL 中的授权结果。
2. 校验 `state` 后，通知原应用页面刷新授权路径，并关闭当前窗口。

回调页示例：

```js

const sdk = new TrimApp();
const result = sdk.parseAppAuthCallback(window.location.href);

// 建议在这里校验 result 中的 state，确认结果来自本次授权请求。

if (window.opener && !window.opener.closed) {
  window.opener.postMessage({
    type: 'your-app:auth-result',
    result,
  }, window.location.origin);
}

window.close();
```

原页面监听回调结果：

```js
window.addEventListener('message', (event) => {
  if (event.origin !== window.location.origin) {
    return;
  }

  if (event.data?.type !== 'your-app:auth-result') {
    return;
  }

  refreshAccessiblePaths();
});
```

部分浏览器环境不支持稳定的子窗口能力，例如移动端或平板浏览器中，`_blank` 可能被打开为新标签页、新窗口、分屏窗口或宿主自定义页面。此时 `window.opener` 可能不存在，回调页无法通知原页面，`window.close()` 也不一定能关闭当前窗口。

因此，原应用页面建议保留“刷新授权状态”按钮。即使回调页没有通知到原页面，用户回到原页面后也可以手动重新查询授权路径。

```js
document.querySelector('#refresh-auth').addEventListener('click', () => {
  refreshAccessiblePaths();
});
```

如果希望授权完成后一定回到当前页面，也可以使用 `target: '_self'`。这种方式会跳转原应用页面，但回调链路更稳定：

```js
const authState = createAuthState();

if (sdk.isStandaloneWeb) {
  await sdk.openAppAuth('pickUserFile', {
    appName: 'your-app',
    directory: true,
    redirectUri: '/app/your-app/callback.html',
    state: authState,
  }, {
    target: '_self',
  });
}
```

无论使用 `_blank` 还是 `_self`，都应由用户点击按钮触发 `openAppAuth`。如果在页面加载、定时器或异步回调里自动打开授权页，浏览器可能会拦截新窗口。

## 后端 API

后端 API 统一使用 `POST /api/v1/trimapp` 调用，并且需要应用服务端通过 Unix Socket `/var/run/trim_open_gateway_apiscope.socket` 访问这个 HTTP 接口。请求体中的 `req` 决定要调用哪个能力。

:::warning

后端 API 只能由应用服务端通过 Unix Socket 调用。不要在前端浏览器中直接调用后端 API，也不要把 token 暴露给前端。

:::

```http
POST /api/v1/trimapp
Unix Socket: /var/run/trim_open_gateway_apiscope.socket
Content-Type: application/json
Authorization: Bearer <token>
```

调用示例：

```bash
curl --unix-socket /var/run/trim_open_gateway_apiscope.socket \
  -X POST http://localhost/api/v1/trimapp \
  -H 'Content-Type: application/json' \
  -H 'Authorization: Bearer <token>' \
  -d '{"reqId":"1","req":"trim.system.getPlatformConfig","appName":"your-app","data":{}}'
```

### 请求结构

```json
{
  "reqId": "string",
  "req": "trim.system.getPlatformConfig",
  "appName": "string",
  "data": {}
}
```

| 字段 | 类型 | 必填 | 说明 |
| --- | --- | --- | --- |
| `reqId` | string | 否 | 请求 ID，响应会原样返回 |
| `req` | string | 是 | 要调用的后端能力标识，例如读取平台配置时写 `trim.system.getPlatformConfig` |
| `appName` | string | 是 | 应用名 |
| `data` | object | 否 | 具体接口参数 |

### 响应结构

常见错误码和处理建议见 [错误码](./error-codes.md)。

```json
{
  "reqId": "string",
  "code": 0,
  "msg": "",
  "data": {}
}
```

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `reqId` | string | 对应请求中的 `reqId` |
| `code` | number | 业务码，`0` 表示成功 |
| `msg` | string | 错误消息或状态消息 |
| `data` | any | 具体接口响应数据 |

后端读取 fnOS 系统语言和系统版本的接口见 [平台配置](./platform-config.md)。

### 接口调用认证

所有后端 API 都需要传入有效 token。

token 由系统在调用应用脚本时自动注入，例如启动 `cmd/main` 等后端脚本时，系统会把当前可用 token 写入环境变量 `TRIM_API_TOKEN`。应用不需要自己申请或生成 token。

后端进程从环境变量 `TRIM_API_TOKEN` 读取该 token，并放到 `Authorization` 请求头中：

```js
const token = process.env.TRIM_API_TOKEN;
```

:::warning

`TRIM_API_TOKEN` 可能会在应用重新注册、重新安装或运行环境变化后更新。应用每次调用时都应从当前进程环境变量读取，不要把它持久化到数据库、文件或应用配置中，也不要写进前端代码或静态文件。

:::

接口调用认证通过 `Authorization: Bearer <token>` 完成。请求体中不需要额外传入认证字段。

应用调用后端 API 时，应使用系统为当前应用签发的 token：

```http
Authorization: Bearer <token>
```

完整示例：

```js
const token = process.env.TRIM_API_TOKEN;

const result = await request({
  socketPath: '/var/run/trim_open_gateway_apiscope.socket',
  path: '/api/v1/trimapp',
  method: 'POST',
  headers: {
    'Content-Type': 'application/json',
    Authorization: `Bearer ${token}`,
  },
  body: {
    reqId: String(Date.now()),
    req: 'trim.system.getPlatformConfig',
    appName: 'your-app',
    data: {},
  },
});
```

## 本页要点

- 应用包只声明实际需要的 `api-scope`，不要无脑写满。
- 调用 JS SDK 前，`manifest` 需要声明 `micro_app=true`。
- `isStandaloneWeb` 为 `true` 时，文件选择和授权类能力走 `openAppAuth` 路由授权。
- 路由授权建议结合统一网关使用，保证应用页面和回调页同域。
- 后端 API 的具体 `req` 和 `data` 见对应功能页；读取平台配置见 [平台配置](./platform-config.md)。
- 后端 API 使用系统调用应用脚本时注入的 `TRIM_API_TOKEN`，每次调用时从环境变量读取，不要持久化或暴露给前端。

---

Source: https://developer.fnnas.com/api/platform-config

# 平台配置

应用可以读取宿主当前的语言、主题、系统版本和格式配置，用于初始化页面文案、适配浅色或暗黑模式，或让后端根据系统语言和版本返回不同内容。

:::tip

前端页面初始化时，优先调用 JS SDK 的 `getPlatformConfig`。只有后端渲染、后端接口返回内容或后端逻辑需要判断系统语言、版本时，才需要调用后端 API `trim.system.getPlatformConfig`。

:::

前端 JS SDK 和后端 API 的通用请求方式见 [调用方式](./calling.md)。

## API 清单

| 接口 | 类型 | Scope | 系统版本要求 | App 版本要求 |
| --- | --- | --- | --- | --- |
| `getPlatformConfig` | 前端 JS SDK | 无 | `1.2.0401` | `1.34.0` |
| `trim.system.getPlatformConfig` | 后端 API | `trim.system.getPlatformConfig` | `1.2.0401` | `1.34.0` |

## 前端 JS SDK

页面初始化时，可以调用 `getPlatformConfig` 获取当前界面语言、主题、系统版本和时间格式等配置。

方法：

```ts
getPlatformConfig(): Promise<PlatformConfig>
```

示例：

```js
const config = await sdk.getPlatformConfig();

applyLanguage(config.language);
applyTheme(config.theme);
```

返回示例：

```json
{
  "theme": "light",
  "language": "zh-CN",
  "systemLanguage": "zh-CN",
  "systemVersion": "1.2.0301",
  "format": {
    "date": "YYYY-MM-DD",
    "time": "24h"
  }
}
```

返回类型：

```ts
interface PlatformConfig {
  theme: 'dark' | 'light';
  language: string;
  systemLanguage?: string;
  appVersion?: string;
  systemVersion: string;
  format: {
    date?: string;
    time?: string;
  };
}
```

字段说明：

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `theme` | `'dark' \| 'light'` | 当前宿主主题，`dark` 表示暗黑模式，`light` 表示浅色模式 |
| `language` | string | 当前宿主界面语言 |
| `systemLanguage` | string | 当前宿主系统语言，可能为空 |
| `appVersion` | string | 当前宿主 APP 版本，可能为空 |
| `systemVersion` | string | 当前宿主系统版本 |
| `format.date` | string | 当前日期格式，可能为空 |
| `format.time` | string | 当前时间格式，可能为空 |

## 后端 API

应用后端如果需要根据 fnOS 的系统语言或系统版本决定返回内容，可以调用 `trim.system.getPlatformConfig`。

API 方法：

```text
trim.system.getPlatformConfig
```

请求：

```json
{
  "reqId": "1",
  "req": "trim.system.getPlatformConfig",
  "appName": "your-app",
  "data": {}
}
```

| 字段 | 类型 | 必填 | 说明 |
| --- | --- | --- | --- |
| `reqId` | string | 否 | 请求 ID，响应会原样返回 |
| `req` | string | 是 | 固定为 `trim.system.getPlatformConfig` |
| `appName` | string | 是 | 当前应用名 |
| `data` | object | 否 | 固定传空对象 |

成功响应：

```json
{
  "reqId": "1785488957867",
  "code": 0,
  "msg": "",
  "data": {
    "systemLanguage": "zh-CN",
    "systemVersion": "1.2.0401"
  }
}
```

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `systemLanguage` | string | 当前 fnOS 系统语言，固定式 zh-CN |
| `systemVersion` | string | 当前 fnOS 系统版本 |

调用示例：

```bash
curl --unix-socket /var/run/trim_open_gateway_apiscope.socket \
  -X POST http://localhost/api/v1/trimapp \
  -H 'Content-Type: application/json' \
  -H 'Authorization: Bearer <token>' \
  -d '{"reqId":"1","req":"trim.system.getPlatformConfig","appName":"your-app","data":{}}'
```

## 本页要点

- 使用本接口前，在 `config/resource` 中声明 `trim.system.getPlatformConfig`。
- 前端页面初始化时，优先用 `getPlatformConfig` 读取语言、主题、系统版本和格式配置。
- 后端 `trim.system.getPlatformConfig` 只返回系统语言和系统版本。
- 后端 API 只能由应用服务端通过 Unix Socket 调用，不要暴露 token 给前端。

---

Source: https://developer.fnnas.com/api/authorization/overview

# 授权与文件概览

:::warning

应用访问用户存储空间中的文件夹或文件前，需要先获得授权。由于应用服务通常以独立的应用用户运行，不是以当前登录用户运行，系统需要把对应路径的 ACL 权限授予这个应用用户后，应用才能实际访问目标路径。

:::

没有接入授权接口时，应用通常只能引导用户进入应用设置，再由用户手动添加授权目录。接入后，应用可以在自己的页面里直接打开文件夹选择框或文件选择框，让用户完成选择和确认，并直接拿到本次授权结果。

```mermaid
flowchart LR
  A("应用需要访问文件夹或文件")
  B("引导用户进入应用设置手动授权")
  C("调用 JSSDK 弹出文件选择器")
  D("用户选择并提交")
  E("系统写入应用用户 ACL")
  F("返回授权路径")

  A --> B
  A --> C --> D --> E --> F
```

:::note

选择器调用会直接返回本次授权结果。后端查询授权结果主要用于页面刷新、服务重启后重新同步授权状态，或在后端业务中读取当前应用已有的授权路径。

:::

:::warning

拿到授权路径和应用用户 ACL 权限，不代表可以绕过当前使用用户的系统权限。应用仍然需要按当前用户的文件权限决定是否展示、读取、写入或删除内容。

:::

前端 JS SDK 和后端 API 的通用请求方式见 [调用方式](../calling.md)。

## 选择授权方式

按应用的使用方式选择授权入口：

```mermaid
flowchart TD
  A("应用需要访问授权路径")
  B{"是否需要按使用用户区分内容"}
  C("管理员配置固定目录")
  D("应用共享授权路径")
  E("当前用户选择目录或文件")
  F("用户个人授权路径")

  A --> B
  B -- 不需要 --> C --> D
  B -- 需要 --> E --> F
```

- 不按使用用户区分内容：阅读 [应用共享授权路径](./shared-access.md)。
- 按使用用户提供不同内容：阅读 [用户个人授权路径](./user-access.md)。

前端 JS SDK 用于打开选择或授权界面。后端 API 用于查询授权结果、删除授权路径，以及检查文件权限。

## 相关文件能力

拿到授权路径后，常见还会用到两类文件能力：

```mermaid
flowchart LR
  A("已获得授权路径")
  B("准备返回文件列表")
  C("检查当前用户文件权限")
  D("决定是否展示、读取、写入或删除")
  E("准备在页面展示路径")
  F("转换内部路径")
  G("展示用户能理解的路径")

  A --> B --> C --> D
  A --> E --> F --> G
```

- 返回文件列表前，判断当前用户是否有权访问某个路径：阅读 [文件权限检查](./file-acl.md)。
- 在页面上展示路径，把 `/vol1/...` 转成用户能理解的路径：阅读 [路径转换](./path-convert.md)。

## 本页要点

- 应用服务以独立应用用户运行，访问用户文件前需要系统授予应用用户 ACL。
- 选择器调用会直接返回本次授权结果。
- 后端查询授权结果主要用于刷新、服务重启后同步，或后端业务读取已有授权路径。
- 拿到授权路径不代表绕过当前使用用户的系统权限，返回内容前仍建议检查用户权限。

---

Source: https://developer.fnnas.com/api/authorization/shared-access

# 应用共享授权路径

如果你的应用只需要访问一批固定目录，并且不需要按使用用户区分内容，可以让管理员为应用授权目录。授权完成后，应用后端可以查询这些目录，并基于这些目录提供服务。

![](https://static.fnnas.com/images/20260730181611204.png)

没有接入授权接口时，管理员需要进入应用设置手动添加授权目录。接入后，应用可以在自己的页面中调用 `pickSharedFile` 打开目录选择框，让管理员直接完成目录授权。

:::warning

应用共享授权由管理员操作。普通用户调用 `pickSharedFile` 或 `authorizeSharedFile` 会失败：宿主内直调通常返回 `code: 1` 和 `msg: "仅管理员可进行此操作"`；授权路由回调通常返回 `status: "error"` 和 `error: "access_denied"`。

:::

:::note

该能力只支持目录授权。如果需要让当前用户选择或授权某个文件，请使用 [用户个人授权路径](./user-access.md)。

:::

## API 清单

前端 JS SDK 和后端 API 的通用请求方式见 [调用方式](../calling.md)。

| 接口 | 类型 | Scope | 系统版本要求 | App 版本要求 |
| --- | --- | --- | --- | --- |
| `pickSharedFile` | 前端 JS SDK | `trim.file.sharedAccess` | `1.2.0401` | `1.34.0` |
| `authorizeSharedFile` | 前端 JS SDK | `trim.file.sharedAccess` | `1.2.0401` | `1.34.0` |
| `trim.file.getSharedAccessibleFolders` | 后端 API | `trim.file.sharedAccess` | `1.2.0401` | `1.34.0` |
| `trim.file.delSharedAccessibleFolder` | 后端 API | `trim.file.sharedAccess` | `1.2.0401` | `1.34.0` |

## 向管理员申请授权

在应用页面中调用 `pickSharedFile`，可以打开目录选择器，让管理员选择要授权给应用的目录。

![](https://static.fnnas.com/images/20260730154807801.png)

接口类型：前端 JS SDK

```ts
pickSharedFile(
  params?: SharedFilePickerParams,
): Promise<AppBridgeResponse<string[]> | undefined>
```

请求参数：

| 字段 | 类型 | 必填 | 说明 |
| --- | --- | --- | --- |
| `params` | `SharedFilePickerParams` | 否 | 目录选择器参数 |

响应参数：

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `code` | number | 业务码，`0` 表示成功 |
| `msg` | string | 错误消息或状态消息 |
| `data` | string[] | 管理员授权给当前应用的目录路径 |

示例：

```js
const result = await sdk.pickSharedFile({
  title: '选择授权目录',
  okText: '确认授权',
  sidebarGroup: ['myFiles', 'otherShare', 'favorites'],
});

if (result?.data?.length) {
  await refreshSharedAccessibleFolders();
}
```

如果 `sdk.isStandaloneWeb` 为 `true`，可以使用 `openAppAuth` 打开授权页面：

```js
const authState = createAuthState();

if (sdk.isStandaloneWeb) {
  await sdk.openAppAuth('pickSharedFile', {
    appName: 'your-app',
    sidebarGroup: ['myFiles', 'otherShare', 'favorites'],
    redirectUri: '/app/your-app/callback.html',
    state: authState,
  }, {
    target: '_blank',
    features: 'width=750,height=630',
  });
}
```

授权完成后，应用后端调用 `trim.file.getSharedAccessibleFolders` 查询当前应用可访问的目录。

如果当前用户不是管理员，宿主内直调会失败：

```json
{
  "code": 1,
  "msg": "仅管理员可进行此操作",
  "data": []
}
```

授权路由回调会返回：

```json
{
  "status": "error",
  "error": "access_denied",
  "method": "pickSharedFile",
  "appName": "your-app",
  "state": "your-business-state"
}
```

## 按已知目录重新申请授权

如果应用已经知道要访问哪个目录，但该目录尚未授权，或授权被移除，可以调用 `authorizeSharedFile` 让管理员重新确认。

![](https://static.fnnas.com/images/20260730165705652.png)

接口类型：前端 JS SDK

```ts
authorizeSharedFile(path: string): Promise<AppBridgeResponse<string[]> | undefined>
```

请求参数：

| 字段 | 类型 | 必填 | 说明 |
| --- | --- | --- | --- |
| `path` | string | 是 | 要申请授权的目录路径 |

响应参数：

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `code` | number | 业务码，`0` 表示成功 |
| `msg` | string | 错误消息或状态消息 |
| `data` | string[] | 管理员授权给当前应用的目录路径 |

示例：

```js
const result = await sdk.authorizeSharedFile('/vol1/1000/data/shared');

if (result?.data?.length) {
  await refreshSharedAccessibleFolders();
}
```

如果 `sdk.isStandaloneWeb` 为 `true`，可以使用 `openAppAuth` 打开授权页面：

```js
const authState = createAuthState();

if (sdk.isStandaloneWeb) {
  await sdk.openAppAuth('authorizeSharedFile', {
    appName: 'your-app',
    path: '/vol1/1000/data/shared',
    redirectUri: '/app/your-app/callback.html',
    state: authState,
  }, {
    target: '_blank',
    features: 'width=750,height=630',
  });
}
```

如果使用 `openAppAuth`，需要在 `redirectUri` 对应页面处理授权回调，通用写法见 [处理授权回调](../calling.md#处理授权回调)。

如果当前用户不是管理员，宿主内直调会失败：

```json
{
  "code": 1,
  "msg": "仅管理员可进行此操作",
  "data": []
}
```

授权路由回调会返回：

```json
{
  "status": "error",
  "error": "access_denied",
  "method": "authorizeSharedFile",
  "appName": "your-app",
  "state": "your-business-state"
}
```

## 查询共享授权路径

接口类型：后端 API

```text
trim.file.getSharedAccessibleFolders
```

请求：

```json
{
  "reqId": "string",
  "req": "trim.file.getSharedAccessibleFolders",
  "appName": "string",
  "data": {}
}
```

请求字段：无。应用名通过顶层 `appName` 传入，见 [调用方式](../calling.md#后端-api)。

成功响应：

```json
{
  "reqId": "string",
  "code": 0,
  "msg": "",
  "data": {
    "paths": [
      "/vol1/1000/data"
    ]
  }
}
```

## 删除共享授权路径

接口类型：后端 API

```text
trim.file.delSharedAccessibleFolder
```

请求：

```json
{
  "reqId": "string",
  "req": "trim.file.delSharedAccessibleFolder",
  "appName": "string",
  "data": {
    "path": "/vol1/1000/data"
  }
}
```

请求字段：

| 字段 | 类型 | 必填 | 说明 |
| --- | --- | --- | --- |
| `path` | string | 是 | 要删除的应用共享目录授权路径 |

成功响应：

```json
{
  "reqId": "string",
  "code": 0,
  "msg": "",
  "data": {
    "suc": true
  }
}
```

## JS SDK 类型定义

```ts
interface SharedFilePickerParams {
  title?: string;
  okText?: string;
  sidebarGroup?: SidebarGroup[];
  creatable?: boolean;
  disabledPaths?: string[];
}

type SidebarGroup =
  | 'myFiles'
  | 'otherShare'
  | 'external'
  | 'remote'
  | 'favorites'
  | 'team';

type AppBridgeResponse<T> = {
  code: number;
  msg: string;
  data: T;
};
```

`SharedFilePickerParams` 字段：

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `title` | string | 选择器标题 |
| `okText` | string | 确认按钮文案 |
| `sidebarGroup` | SidebarGroup[] | 控制选择器左侧可见分组和展示顺序，例如 `['myFiles', 'otherShare', 'favorites']` |
| `creatable` | boolean | 宿主支持时，是否允许在选择器中创建文件夹 |
| `disabledPaths` | string[] | 不允许选择的路径 |

`SidebarGroup` 枚举：

| 值 | 含义 |
| --- | --- |
| `myFiles` | 我的文件 |
| `otherShare` | 他人共享 |
| `external` | 外接存储 |
| `remote` | 远程挂载 |
| `favorites` | 我的收藏 |
| `team` | 团队空间 |

`AppBridgeResponse` 字段：

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `code` | number | 业务码，`0` 表示成功 |
| `msg` | string | 错误消息或状态消息 |
| `data` | T | 具体方法返回的数据 |

## 本页要点

- 应用共享授权由管理员操作，普通用户调用会失败。
- 该能力只支持目录授权，不支持文件授权。
- 宿主内直调失败时可能返回 `code: 1` 和 `msg: "仅管理员可进行此操作"`。
- 授权路由失败时可能返回 `status: "error"` 和 `error: "access_denied"`。
- 后端用 `trim.file.getSharedAccessibleFolders` 查询管理员授权给应用的目录。

---

Source: https://developer.fnnas.com/api/authorization/user-access

# 用户个人授权路径

如果你的应用要按使用用户提供不同内容，可以让当前用户在应用内选择并授权自己的目录或文件。目录授权完成后，应用后端可以按用户查询授权目录；文件授权会直接返回已授权的文件路径。

:::tip

用户个人授权路径建议结合统一网关使用。应用通过统一网关识别当前使用用户，再用该用户的 `uid` 查询或管理目录授权路径；文件授权结果以选择器返回的文件路径为准。

:::

如果应用只需要访问管理员配置的一批固定目录，请使用 [应用共享授权路径](./shared-access.md)。

## API 清单

前端 JS SDK 和后端 API 的通用请求方式见 [调用方式](../calling.md)。

| 接口 | 类型 | Scope | 系统版本要求 | App 版本要求 |
| --- | --- | --- | --- | --- |
| `pickUserFile` | 前端 JS SDK | `trim.file.userAccess` | `1.2.0401` | `1.34.0` |
| `authorizeUserFile` | 前端 JS SDK | `trim.file.userAccess` | `1.2.0401` | `1.34.0` |
| `trim.file.getUserAccessibleFolders` | 后端 API | `trim.file.userAccess` | `1.2.0401` | `1.34.0` |
| `trim.file.delUserAccessibleFolder` | 后端 API | `trim.file.userAccess` | `1.2.0401` | `1.34.0` |

## 向当前用户申请目录授权

当应用需要读取当前用户某个目录下的内容时，调用 `pickUserFile` 并设置 `directory: true`。用户选择目录后，系统会自动把该目录授权给当前应用。

![](https://static.fnnas.com/images/20260730165830385.png)

:::note

目录授权只支持单选。即使传入 `multiple`，也会按单个目录选择处理。

:::

接口类型：前端 JS SDK

```ts
pickUserFile(params?: FilePickerParams): Promise<AppBridgeResponse<string[]> | undefined>
```

请求参数：

| 字段 | 类型 | 必填 | 说明 |
| --- | --- | --- | --- |
| `params` | `FilePickerParams` | 否 | 文件选择器参数。申请目录授权时设置 `directory: true` |

响应参数：

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `code` | number | 业务码，`0` 表示成功 |
| `msg` | string | 错误消息或状态消息 |
| `data` | string[] | 当前用户授权给应用的目录路径 |

示例：

```js
const result = await sdk.pickUserFile({
  directory: true,
  title: '选择授权目录',
  okText: '确认授权',
  sidebarGroup: ['myFiles', 'otherShare', 'favorites'],
});

if (result?.data?.length) {
  useAuthorizedFolders(result.data);
  await refreshUserAccessibleFolders();
}
```

如果 `sdk.isStandaloneWeb` 为 `true`，可以使用 `openAppAuth` 打开授权页面：

```js
const authState = createAuthState();

if (sdk.isStandaloneWeb) {
  await sdk.openAppAuth('pickUserFile', {
    appName: 'your-app',
    directory: true,
    sidebarGroup: ['myFiles', 'otherShare', 'favorites'],
    redirectUri: '/app/your-app/callback.html',
    state: authState,
  }, {
    target: '_blank',
    features: 'width=750,height=630',
  });
}
```

目录授权完成后，本次选择器调用会直接返回已授权目录。应用后端也可以调用 `trim.file.getUserAccessibleFolders` 查询当前用户授权给应用的目录路径。

## 向当前用户申请文件授权

当应用只需要读取当前用户明确选择的文件时，调用 `pickUserFile` 并设置 `directory: false`。用户选择文件后，系统会自动把这些文件授权给当前应用。

![](https://static.fnnas.com/images/20260730170037000.png)

接口类型：前端 JS SDK

申请文件授权时，可以通过 `accept` 限制可选择的文件扩展名。响应中的 `data` 是用户授权给应用的文件路径。

示例：

```js
const result = await sdk.pickUserFile({
  directory: false,
  title: '选择授权文件',
  okText: '确认授权',
  sidebarGroup: ['myFiles', 'otherShare', 'favorites'],
});

if (result?.data?.length) {
  useAuthorizedFiles(result.data);
}
```

限制文件扩展名：

```js
const result = await sdk.pickUserFile({
  directory: false,
  accept: ['.jpeg', '.png'],
  sidebarGroup: ['myFiles'],
});
```

如果 `sdk.isStandaloneWeb` 为 `true`，也可以使用 `openAppAuth` 打开授权页面：

```js
const authState = createAuthState();

if (sdk.isStandaloneWeb) {
  await sdk.openAppAuth('pickUserFile', {
    appName: 'your-app',
    directory: false,
    accept: ['.jpeg', '.png'],
    sidebarGroup: ['myFiles'],
    redirectUri: '/app/your-app/callback.html',
    state: authState,
  }, {
    target: '_blank',
    features: 'width=750,height=630',
  });
}
```

:::warning

文件授权不会写入可通过 `trim.file.getUserAccessibleFolders` 查询的目录列表。调用成功后，直接使用 `pickUserFile` 或授权回调返回的文件路径。

:::

## 按已知路径重新申请授权

如果应用已经知道要访问哪个用户目录或文件，但当前用户尚未授权，或授权已被移除，可以调用 `authorizeUserFile` 让用户重新确认。

![](https://static.fnnas.com/images/20260730170118534.png)

接口类型：前端 JS SDK

```ts
authorizeUserFile(path: string): Promise<AppBridgeResponse<string[]> | undefined>
```

请求参数：

| 字段 | 类型 | 必填 | 说明 |
| --- | --- | --- | --- |
| `path` | string | 是 | 要申请授权的用户目录或文件路径 |

响应参数：

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `code` | number | 业务码，`0` 表示成功 |
| `msg` | string | 错误消息或状态消息 |
| `data` | string[] | 当前用户授权给应用的路径 |

示例：

```js
const result = await sdk.authorizeUserFile('/vol1/home/user/photos');

if (result?.data?.length) {
  useAuthorizedPaths(result.data);
}
```

如果 `sdk.isStandaloneWeb` 为 `true`，可以使用 `openAppAuth` 打开授权页面：

```js
const authState = createAuthState();

if (sdk.isStandaloneWeb) {
  await sdk.openAppAuth('authorizeUserFile', {
    appName: 'your-app',
    path: '/vol1/home/user/photos',
    redirectUri: '/app/your-app/callback.html',
    state: authState,
  }, {
    target: '_blank',
    features: 'width=750,height=630',
  });
}
```

如果使用 `openAppAuth`，需要在 `redirectUri` 对应页面处理授权回调，通用写法见 [处理授权回调](../calling.md#处理授权回调)。

如果重新申请的是文件路径，调用成功后直接使用返回的文件路径。如果重新申请的是目录路径，后续也可以通过 `trim.file.getUserAccessibleFolders` 同步目录授权列表。

## 查询当前用户的已授权目录

接口类型：后端 API

调用该接口前，应用应先通过统一网关确认当前使用用户，并使用该用户的 `uid` 作为查询条件。

:::warning

该接口只返回当前用户授权给应用的目录路径，不返回文件授权结果。

:::

```text
trim.file.getUserAccessibleFolders
```

请求：

```json
{
  "reqId": "string",
  "req": "trim.file.getUserAccessibleFolders",
  "appName": "string",
  "data": {
    "uid": 1000
  }
}
```

请求字段：

| 字段 | 类型 | 必填 | 说明 |
| --- | --- | --- | --- |
| `uid` | number | 是 | 用户 UID |

成功响应：

```json
{
  "reqId": "string",
  "code": 0,
  "msg": "",
  "data": {
    "paths": [
      "/vol1/home/user"
    ]
  }
}
```

## 删除用户授权目录

接口类型：后端 API

```text
trim.file.delUserAccessibleFolder
```

请求：

```json
{
  "reqId": "string",
  "req": "trim.file.delUserAccessibleFolder",
  "appName": "string",
  "data": {
    "uid": 1000,
    "path": "/vol1/home/user"
  }
}
```

请求字段：

| 字段 | 类型 | 必填 | 说明 |
| --- | --- | --- | --- |
| `uid` | number | 是 | 用户 UID |
| `path` | string | 是 | 要删除的用户授权目录路径 |

成功响应：

```json
{
  "reqId": "string",
  "code": 0,
  "msg": "",
  "data": {
    "suc": true
  }
}
```

## JS SDK 类型定义

```ts
interface FilePickerParams {
  multiple?: boolean;
  directory?: boolean;
  accept?: string[];
  sidebarGroup?: SidebarGroup[];
  title?: string;
  okText?: string;
  creatable?: boolean;
  disabledPaths?: string[];
}

type SidebarGroup =
  | 'myFiles'
  | 'otherShare'
  | 'external'
  | 'remote'
  | 'favorites'
  | 'team';

type AppBridgeResponse<T> = {
  code: number;
  msg: string;
  data: T;
};
```

`FilePickerParams` 字段：

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `multiple` | boolean | 是否允许多选文件 |
| `directory` | boolean | 是否选择目录 |
| `accept` | string[] | 支持的文件扩展名，例如 `.png` |
| `sidebarGroup` | SidebarGroup[] | 控制选择器左侧可见分组和展示顺序，例如 `['myFiles', 'otherShare', 'favorites']` |
| `title` | string | 选择器标题 |
| `okText` | string | 确认按钮文案 |
| `creatable` | boolean | 宿主支持时，是否允许在选择器中创建文件夹 |
| `disabledPaths` | string[] | 不允许选择的路径 |

`SidebarGroup` 枚举：

| 值 | 含义 |
| --- | --- |
| `myFiles` | 我的文件 |
| `otherShare` | 他人共享 |
| `external` | 外接存储 |
| `remote` | 远程挂载 |
| `favorites` | 我的收藏 |
| `team` | 团队空间 |

`AppBridgeResponse` 字段：

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `code` | number | 业务码，`0` 表示成功 |
| `msg` | string | 错误消息或状态消息 |
| `data` | T | 具体方法返回的数据 |

## 本页要点

- 用户个人授权路径建议结合统一网关使用，用当前使用用户的 `uid` 查询和管理目录授权路径。
- 文档推荐使用 `pickUserFile`，它会在用户选择目录或文件后自动完成授权。
- 目录授权只支持单选，目录授权结果可通过 `trim.file.getUserAccessibleFolders` 查询。
- 文件授权不会通过 `trim.file.getUserAccessibleFolders` 查询；调用成功后直接使用返回的文件路径。
- 如果应用只需要管理员配置的一批固定目录，使用应用共享授权路径。

---

Source: https://developer.fnnas.com/api/authorization/file-acl

# 文件权限检查

:::warning

应用拿到授权目录或文件后，不要直接把内容提供给所有用户。授权会让应用用户具备访问目标路径的 ACL 权限；返回文件列表、预览内容或执行写入操作前，还需要用当前使用用户的 `uid` 检查目标路径权限。

:::

## API 清单

前端 JS SDK 和后端 API 的通用请求方式见 [调用方式](../calling.md)。

| 接口 | 类型 | Scope | 系统版本要求 | App 版本要求 |
| --- | --- | --- | --- | --- |
| `trim.file.checkUserACL` | 后端 API | `trim.file.userAcl` | `1.2.0401` | `1.34.0` |

## 使用步骤

1. 先通过 [应用共享授权路径](./shared-access.md) 或 [用户个人授权路径](./user-access.md) 获取应用可访问的目录。
2. 后端准备返回内容前，调用 `trim.file.checkUserACL` 检查当前用户对目标路径的权限。
3. 只返回 `readable: true` 的内容；涉及写入或删除时，再检查 `writable` 或 `deletable`。

## API 方法

```text
trim.file.checkUserACL
```

## 请求

```json
{
  "reqId": "string",
  "req": "trim.file.checkUserACL",
  "appName": "string",
  "data": {
    "uid": 1000,
    "path": "/vol1/1000/data/test.txt"
  }
}
```

需要一次检查多个路径时，`path` 可以传数组：

```json
{
  "reqId": "string",
  "req": "trim.file.checkUserACL",
  "appName": "string",
  "data": {
    "uid": 1000,
    "path": [
      "/vol1/1000/data/test.txt",
      "/vol1/1000/data/demo"
    ]
  }
}
```

请求字段：

| 字段 | 类型 | 必填 | 说明 |
| --- | --- | --- | --- |
| `uid` | number | 是 | 要检查权限的用户 UID |
| `path` | string/string[] | 是 | 要检查的文件或目录路径，不能为空 |

## 成功响应

```json
{
  "reqId": "string",
  "code": 0,
  "msg": "",
  "data": [
    {
      "path": "/vol1/1000/data/test.txt",
      "readable": true,
      "writable": false,
      "deletable": false
    }
  ]
}
```

响应字段：

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `path` | string | 被检查路径 |
| `readable` | boolean | 当前用户是否可读 |
| `writable` | boolean | 当前用户是否可写 |
| `deletable` | boolean | 当前用户是否可删除 |

:::note

如果路径不存在，或应用无权读取路径状态，该路径会返回默认权限结果：`readable`、`writable`、`deletable` 均为 `false`。

:::

## 本页要点

- 文件权限检查用于判断当前使用用户是否能访问某个路径，不用于授权应用。
- 返回文件列表、预览、写入或删除前，建议按当前用户 `uid` 检查权限。
- `path` 可以传单个路径，也可以传路径数组。
- 路径不存在或应用无权读取路径状态时，会返回 `readable/writable/deletable` 均为 `false`。

---

Source: https://developer.fnnas.com/api/authorization/path-convert

# 路径转换

:::tip

应用页面不要直接展示 `/vol1/...` 这类内部路径。调用 `trim.file.convertPath` 可以把内部路径转换成用户更容易理解的展示路径。

:::

例如，传入内部路径：

```text
/vol1/1000/photo
```

可以得到：

```text
存储空间1/admin 的文件/photo
```

## API 清单

前端 JS SDK 和后端 API 的通用请求方式见 [调用方式](../calling.md)。

| 接口 | 类型 | Scope | 系统版本要求 | App 版本要求 |
| --- | --- | --- | --- | --- |
| `trim.file.convertPath` | 后端 API | `trim.file.path` | `1.2.0401` | `1.34.0` |

## API 方法

```text
trim.file.convertPath
```

## 请求

```json
{
  "reqId": "string",
  "req": "trim.file.convertPath",
  "appName": "string",
  "data": {
    "path": [
      "/vol1/1000/photo",
      "/vol1/1000/demo.pdf"
    ],
    "language": "zh-CN"
  }
}
```

请求字段：

| 字段 | 类型 | 必填 | 说明 |
| --- | --- | --- | --- |
| `path` | string/string[] | 是 | 要转换的原始路径。可以传单个路径，也可以传路径数组 |
| `language` | string | 是 | 展示语言，例如 `zh-CN`、`en-US` |

:::warning

`language` 必须传入。应用应按当前界面语言传值，避免用户看到不一致的路径展示文案。

:::

## 成功响应

```json
{
  "reqId": "string",
  "code": 0,
  "msg": "",
  "data": {
    "status": 0,
    "result": [
      {
        "path": "/vol1/1000/photo",
        "semanticPath": "存储空间1/admin 的文件/photo"
      },
      {
        "path": "/vol1/1000/demo.pdf",
        "semanticPath": "存储空间1/admin 的文件/demo.pdf"
      }
    ]
  }
}
```

响应字段：

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `status` | number | 转换状态，`0` 表示成功 |
| `result` | object[] | 转换结果列表 |
| `result[].path` | string | 原始路径 |
| `result[].semanticPath` | string | 转换后的语义化路径 |

## 本页要点

- 页面展示路径时，不建议直接显示 `/vol1/...` 内部路径。
- `trim.file.convertPath` 用于把内部路径转换成用户能理解的语义化路径。
- `path` 支持单个路径或路径数组。
- `language` 必须传入，用于决定返回路径的展示语言。

---

Source: https://developer.fnnas.com/api/page/routing

# 页面路由

应用可以通过 JS SDK 打开宿主系统页面或外部地址，例如打开文件、查看文件详情、进入文件管理器、打开应用设置页或跳转 URL。

:::warning

打开文件、文件管理器或文件详情前，应用应确保目标路径来自授权范围，并按需要检查当前用户权限。页面路由只负责打开页面，不会替应用完成文件授权或权限判断。

:::

## API 清单

这些方法都在前端调用。JS SDK 的通用使用方式见 [调用方式](../calling.md)。

| 接口 | 类型 | Scope | 系统版本要求 | App 版本要求 |
| --- | --- | --- | --- | --- |
| `openFile` | 前端 JS SDK | 无 | `1.2.0401` | `1.34.0` |
| `showFileDetails` | 前端 JS SDK | 无 | `1.2.0401` | `1.34.0` |
| `openFileManager` | 前端 JS SDK | 无 | `1.2.0401` | `1.34.0` |
| `openAppSetting` | 前端 JS SDK | 无 | `1.2.0401` | `1.34.0` |
| `openURL` | 前端 JS SDK | 无 | `1.2.0401` | `1.34.0` |

## 打开文件

调用 `openFile` 可以让宿主系统打开指定文件，具体打开方式与文件管理中的一致。

![](https://static.fnnas.com/images/20260730170231818.png)

方法：

```ts
openFile(path: string): Promise<void | null>
```

示例：

```js
await sdk.openFile('/vol1/1000/demo.pdf');
```

## 查看文件详情

调用 `showFileDetails` 可以打开文件详情页。用户可以在详情页查看文件元数据，也可以查看或调整权限。

![](https://static.fnnas.com/images/20260730170158209.png)

方法：

```ts
showFileDetails(paths: string[], options?: object): Promise<void | null>
```

示例：

```js
await sdk.showFileDetails(['/vol1/1000/photos/1.jpg']);
```

## 打开文件管理器

调用 `openFileManager` 可以打开文件管理器，并定位到指定路径。

![](https://static.fnnas.com/images/20260730170336958.png)

方法：

```ts
openFileManager(path: string): Promise<void | null>
```

示例：

```js
await sdk.openFileManager('/vol1/1000');
```

## 打开应用设置页

调用 `openAppSetting` 可以打开当前应用的设置页。

![](https://static.fnnas.com/images/20260730170413941.png)

方法：

```ts
openAppSetting(): Promise<void | null>
```

示例：

```js
await sdk.openAppSetting();
```

## 打开 URL

调用 `openURL` 可以打开外部地址。在 Web 宿主中，它遵循浏览器 `window.open` 的行为；在移动 WebView 宿主中，它会使用系统浏览器打开 URL。

:::note

`openURL` 在不同宿主中的表现可能不同。需要保持返回路径或刷新状态时，应用应自行设计回到原页面后的处理逻辑。

:::

方法：

```ts
openURL(url: string, target?: string, features?: string): Promise<void | null>
```

示例：

```js
await sdk.openURL('https://example.com', '_blank');
```

## 本页要点

- 页面路由能力都在前端 JS SDK 中调用。
- 打开文件、文件管理器或文件详情前，应用应确保目标路径来自授权范围，并按需要检查当前用户权限。
- `showFileDetails` 可用于查看文件元数据，也可进入权限调整入口。
- `openURL` 在不同宿主中的表现可能不同，Web 宿主遵循 `window.open`，移动 WebView 宿主通常会打开系统浏览器。

---

Source: https://developer.fnnas.com/api/page/ui

# 页面交互

应用可以通过 JS SDK 更新页面标题、设置离开提示、关闭当前页面，也可以让页面跟随宿主语言、主题变化。

页面初始化时读取语言、主题和系统版本，见 [平台配置](../platform-config.md)。`$on` 监听主题或语言变化时，只支持 Web 宿主环境，不支持移动端 App 内嵌页面，也不支持独立浏览器页面。

:::warning

`$on` 只支持 Web 宿主环境，也就是 `sdk.isWeb === true` 且 `sdk.isStandaloneWeb === false`。移动端 App 内嵌页面和独立浏览器页面不要展示依赖 `$on` 的调试入口或功能入口。

:::

## API 清单

这些方法都在前端调用。JS SDK 的通用使用方式见 [调用方式](../calling.md)。

| 接口 | 类型 | Scope | 系统版本要求 | App 版本要求 |
| --- | --- | --- | --- | --- |
| `setTitle` | 前端 JS SDK | 无 | `1.2.0401` | `1.34.0` |
| `$on('os/theme')` | 前端 JS SDK | 无 | `1.2.0401` | `1.34.0` |
| `$on('os/language')` | 前端 JS SDK | 无 | `1.2.0401` | `1.34.0` |
| `setExitPageTips` | 前端 JS SDK | 无 | `1.2.0401` | `1.34.0` |
| `close` | 前端 JS SDK | 无 | `1.2.0401` | `1.34.0` |

## 设置页面标题

应用需要根据当前页面内容更新窗口标题时，可以调用 `setTitle`。

方法：

```ts
setTitle(title: string): Promise<void | null>
```

示例：

```js
await sdk.setTitle('任务详情');
```

## 监听主题变化

如果应用需要在用户切换浅色模式或暗黑模式后立即更新界面，可以监听 `os/theme`。

页面初始化时，先通过 [getPlatformConfig](../platform-config.md#前端-js-sdk) 获取当前主题；如果当前页面运行在 Web 宿主环境中，再监听后续主题变化。

`$on` 只支持 Web 宿主环境。移动端 App 内嵌页面和独立浏览器页面不支持该事件监听。

方法：

```ts
$on(event: 'os/theme', callback: (theme: 'dark' | 'light') => void): Promise<void>
```

完整示例：

```js
const config = await sdk.getPlatformConfig();

applyTheme(config.theme);

if (sdk.isWeb === true && sdk.isStandaloneWeb === false) {
  await sdk.$on('os/theme', (theme) => {
    applyTheme(theme);
  });
}

function applyTheme(theme) {
  document.documentElement.dataset.theme = theme;
}
```

## 监听界面语言变化

如果应用需要在用户切换界面语言后立即更新文案，可以监听 `os/language`。

页面初始化时，先通过 [getPlatformConfig](../platform-config.md#前端-js-sdk) 获取当前界面语言；如果当前页面运行在 Web 宿主环境中，再监听后续语言变化。

`$on` 只支持 Web 宿主环境。移动端 App 内嵌页面和独立浏览器页面不支持该事件监听。

方法：

```ts
$on(event: 'os/language', callback: (language: string) => void): Promise<void>
```

完整示例：

```js
const config = await sdk.getPlatformConfig();

applyLanguage(config.language);

if (sdk.isWeb === true && sdk.isStandaloneWeb === false) {
  await sdk.$on('os/language', (language) => {
    applyLanguage(language);
  });
}

function applyLanguage(language) {
  document.documentElement.lang = language;
}
```

## 关闭当前应用页面

调用 `close` 可以关闭当前应用页面。

方法：

```ts
close(): Promise<void | null>
```

示例：

```js
await sdk.close();
```

## 设置离开页面提示

当页面存在未保存内容时，可以调用 `setExitPageTips` 设置离开确认提示。保存完成后，再调用不带参数的 `setExitPageTips()` 清除提示。

![](https://static.fnnas.com/images/20260731152631165.png)

方法：

```ts
setExitPageTips(params?: { title?: string; content?: string }): Promise<void | null>
```

设置离开提示：

```js
await sdk.setExitPageTips({
  title: 'Leave this page?',
  content: 'Unsaved changes may be lost.',
});
```

清除离开提示：

```js
await sdk.setExitPageTips();
```

## 本页要点

- 页面交互能力都在前端 JS SDK 中调用。
- 初始化时读取当前语言、主题和系统版本，见 [平台配置](../platform-config.md)。
- `$on('os/theme')` 和 `$on('os/language')` 只支持 Web 宿主环境。
- 有未保存内容时用 `setExitPageTips` 设置离开提示，保存后调用不带参数的 `setExitPageTips()` 清除提示。
- `close` 关闭的是当前应用页面。

---

Source: https://developer.fnnas.com/api/error-codes

# 错误码

开放能力可能返回两类错误码：

- JSSDK 错误码：前端 JS SDK 调用宿主能力时返回的业务结果。
- API 错误码：后端 API 调用时返回的 HTTP 状态码、`code` 和 `msg`。

:::note

`code` 为 `0` 表示调用成功；非 `0` 表示本次调用失败。后端 API 还需要同时看 HTTP 状态码。

:::

## JSSDK 错误码

JSSDK 方法通常返回 `code`、`msg` 和 `data`。如果 `code` 不是 `0`，按下表处理。

| code | 含义 | 处理建议 |
| --- | --- | --- |
| `0` | 调用成功 | 不需要处理 |
| `1000000` | 服务或内部异常 | 服务状态异常，建议刷新状态后再试 |
| `1000001` | 登录或认证失败 | 重新登录或重新完成认证 |
| `1000002` | 管理员权限或 API Scope 不足 | 检查 API Scope 是否正确声明 |
| `1000030` | 请求不合法，或当前路径不支持该操作 | 检查请求参数、路径类型和当前能力状态 |
| `1000300` | 未找到已安装应用 | 确认应用已安装且运行中 |
| `1000701` | 路径不存在 | 提示用户重新选择一个存在的路径 |
| `1003103` | 应用权限校验失败 | 尝试重新安装应用 |
| `1003201` | 管理员已关闭该应用的普通用户授权能力 | 提示仅管理员可进行此操作 |

:::warning

普通用户调用应用共享授权入口时，宿主内直调可能返回 `code: 1` 和 `msg: "仅管理员可进行此操作"`；授权路由回调可能返回 `status: "error"` 和 `error: "access_denied"`。这两种情况都表示当前用户没有权限执行该授权操作。

:::

## API 错误码

后端 API 调用失败时，优先检查 HTTP 状态码、响应体中的 `code` 和 `msg`。

| HTTP 状态码 | code | msg | 常见原因和处理建议 |
| --- | --- | --- | --- |
| `200` 或 `400` | `200001` | `Invalid Params` | 业务参数不合法，检查 JSON 格式、字段类型是否符合接口要求 |
| `401` | `200004` | `Unauthorized` | 检查应用后端是否拿到了有效 token |
| `403` | `200003` | `Forbidden` | 检查应用包是否声明了对应 API Scope，并确认 token 已包含该 Scope |
| `404` | `200005` | `Not Found` | 检查 `req` 是否写错、接口是否已注册，或当前系统版本是否提供该能力 |
| `200` 或 `500` | `200006` | `Internal Error` | 具体业务模块内部错误 |

## 本页要点

- `code` 为 `0` 表示成功，非 `0` 表示失败。
- 前端 JS SDK 失败先看 JSSDK 错误码；后端 API 失败先看 HTTP 状态码、`code` 和 `msg`。
- 普通用户调用应用共享授权入口时，可能返回 `code: 1` 或 `access_denied`。
- `Forbidden` 优先检查 API Scope 和 token；`Not Found` 优先检查 `req` 和系统版本。
