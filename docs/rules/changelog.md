# CHANGELOG 与版本号规则

本文档约定 EasyTier-EUI 的版本号生成规则，以及 `CHANGELOG.md` 的填写和 Release 说明提取方式。

## 版本号规则

最终版本号格式：

```text
预发布：<X.奇数>.<base36_6(EUI_ET_VERSION)>-<分钟时间戳>
稳定版：<X.偶数>.<base36_6(EUI_ET_VERSION)>
```

规则：

- `version.env` 的 `EUI_APP_VERSION` 表示**版本线**，第二段必须是奇数，例如 `4.1`、`4.3`
- `EUI_PRERELEASE=true`：
  - 校验第二段为奇数
  - 追加第 4 段分钟时间戳（沿用旧 `build-info.sh` 的 `(Unix 分钟) % 1000000`，不补零）
  - 版本比较时第 4 段按数字比较
- `EUI_PRERELEASE=false`：
  - 校验输入版本线第二段为奇数
  - 脚本自动把第二段 `+1` 变成偶数
  - 不追加第 4 段
- 同一轮预发布结束后，下一个版本线必须使用更大的奇数，例如 `4.1 -> 稳定版 4.2`，下一轮从 `4.3` 开始

示例：

```text
version.env: EUI_APP_VERSION=4.1, EUI_PRERELEASE=true
  -> 4.1.020702-12345
  -> 4.1.020702-100000

version.env: EUI_APP_VERSION=4.1, EUI_PRERELEASE=false
  -> 4.2.020702

version.env: EUI_APP_VERSION=4.3, EUI_PRERELEASE=true
  -> 4.3.020702-234567

version.env: EUI_APP_VERSION=4.3, EUI_PRERELEASE=false
  -> 4.4.020702
```

## CHANGELOG 结构

`CHANGELOG.md` 顶部第一个 `## ` 标题必须与 `EUI_APP_VERSION` 版本线一致，例如版本线为 `4.1` 时顶部必须是 `## 4.1`。

版本线下面使用 `### YYYY-MM-DD 预发布` 小节记录每轮预发布变更，最新的小节放在最上面：

```markdown
## 4.1

### 2026-01-08 预发布
- 修复：问题 B

### 2026-01-05 预发布
- 新增：功能 A
- 优化：体验 C

### 2026-01-10 稳定版
- 修复：稳定版前的最终问题
```

填写规则：

- 标题日期使用实际发布日期，格式 `YYYY-MM-DD`
- 同一天多次预发布可写 `### 2026-01-05 预发布 1`、`### 2026-01-05 预发布 2`，或带时间
- 每条变更建议使用 `- 新增：`、`- 优化：`、`- 修复：`、`- 变更：`
- 不再使用 `----` 分隔同一版本线内的多个小节
- 稳定版发布前，如还有未进入预发布的最终修复，可在最上面增加 `### YYYY-MM-DD 稳定版` 小节
- 稳定版发布后不再修改旧的版本线内容，下一个版本线另起一个奇数标题，例如 `## 4.3`
- 需要双语时，在同一个 `###` 小节内使用 `#### 中文` / `#### English` 子标题（翻译人工或 AI 辅助维护，CI 不自动翻译）

## Release 说明提取规则

- 预发布构建（`EUI_PRERELEASE=true`）：
  - 校验 `CHANGELOG.md` 顶部标题等于 `EUI_APP_VERSION`
  - 取该版本段内**第一个 `### ` 小节**作为本次 Release 说明
- 稳定版构建（`EUI_PRERELEASE=false`）：
  - `version_info.py` 自动将版本线第二段 `+1` 成偶数
  - 提取 `CHANGELOG.md` 顶部**整个 `## ` 版本段**，包含全部 `###` 小节
  - 因此稳定版 Release 说明会汇总这一轮所有预发布版本变更，并保留每个预发布小节的日期标志

校验失败（标题不一致、缺少小节、说明为空）会直接让构建失败，避免发出没有说明的 Release。

Release body 和 FnDepot `changelog` 使用同一份提取结果；GitHub 自动生成的 release notes 不再使用。
