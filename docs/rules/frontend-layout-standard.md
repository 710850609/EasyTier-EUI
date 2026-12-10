# 前端布局开发规范（移动 Web App Shell）

> 适用范围：`frontend/src` 下所有页面（`views/*.vue`）与布局组件（`components/Layout.vue`、`components/PageToolbar.vue`、`components/BottomNav.vue`）。
> 目标：消除「整页莫名滚动」「工具栏跟着滚出屏幕」「底部导航被内容穿透」「横向溢出撑破页面」这类反复出现的布局 bug。

---

## 一、背景：为什么需要这份规范

节点页曾出现两个现象：

1. 关闭「小屏幕使用卡片列表」切回表格后，表格横向溢出屏幕右侧；
2. 底部导航可以被向上滚动，连顶部工具栏也会一起滚出屏幕。

两个现象是**同一个根因**：**滚动宿主（scroll container）选错了**。

- `Layout.vue` 的 `.content-wrapper` 是全局唯一滚动容器（`overflow-y: auto`）；
- 页面根元素又各自设了高度（`height: 100%` / `calc(100vh - 100px)` / 不设）；
- 内容一旦溢出，撑高的是 `.content-wrapper`，于是**整页一起滚**：
  - `position: sticky` 的工具栏被约束在只有一屏高的页面容器内 → 外层一滚就跟着走；
  - 底部导航是 `position: absolute` 锚在 `.layout` 上，内容滚到它后面 → 视觉上「导航在往上滚」。

结论：**溢出不该靠页面单点硬抗，而应由架构约定「谁负责滚动」。**

---

## 二、核心概念：两种滚动模式

| 模式 | 说明 | 典型页面 |
|---|---|---|
| **文档型（page）** | 页面内容自然堆叠，由**外层** `.content-wrapper` 负责滚动 | Settings、Stun、softwares/*、Empty |
| **应用型（inner）** | 页面像 App 一样有固定工具栏 + 可滚动内容区，**页面自己**是滚动边界，外层只裁剪不滚动 | Nodes、Config、Logs |

> 判断标准：页面顶部是否有**常驻固定**的操作栏/筛选栏？有 → 应用型；没有（整页都是流式内容）→ 文档型。

---

## 三、五条硬规则

### 规则 1：单一高度源

移动端 shell 的高度**只允许**来自 `--app-height`（由 `main.js` 基于 `visualViewport` 实时计算），禁止在页面里写 `100vh`。

- ❌ `height: 100vh`（iOS 地址栏伸缩 / 键盘弹出时 `100vh ≠ 可视高度`）
- ✅ `height: var(--app-height, 100vh)`

桌面端同样统一为 `var(--app-height, 100vh)`，不要桌面 `100vh`、移动 `--app-height` 双源并存。

### 规则 2：全链路 `overflow: hidden` + 每层 `min-height: 0`

flex 子项的 `min-height` 默认是 `auto`（即「不小于内容高度」），**这是「内容撑破布局、整页滚动」的头号元凶**。

从 `.layout` 到页面根元素的**每一层 flex 容器**都必须写：

```css
min-height: 0;
min-width: 0;   /* 横向同理，防止长文本/宽表格撑破 */
```

### 规则 3：任意时刻只有一个滚动容器

同一屏内**不允许**出现两个可滚动祖先。嵌套滚动会导致：

- 滚动链（scroll chaining）：滚到底后继续滚带动父容器；
- `overscroll` 穿透：移动端橡皮筋效果蔓延到整页；
- 固定元素失效。

应用型页面里，**唯一滚动容器是页面内部的 `.xxx-scroller`**。

### 规则 4：固定元素靠布局固定，不靠 `sticky` 补救

工具栏、底部导航这类常驻元素，在应用型页面里应由 `flex-shrink: 0` 参与 flex 布局来「占位固定」。

- ✅ 工具栏：`flex-shrink: 0`，位于滚动容器**之外**
- ❌ 工具栏：`position: sticky; top: 0`（滚动发生在兄弟节点内部时 sticky 根本不触发，属死代码，会误导后人）

### 规则 5：溢出就近裁剪

横向溢出（如表格 `min-width: 800px`）是**合理需求**，不是 bug。要求：

- 由**最近的**滚动容器裁剪（`overflow: auto`），横向滚动条出现在表格容器内；
- 祖先链每层 `min-width: 0`，否则溢出会顶破整页宽度。

---

## 四、Layout 契约：滚动模式显式声明

`Layout` 不猜测页面类型，由页面**显式声明**滚动模式。

### 4.1 Layout 侧

```vue
<div class="content-wrapper" :data-scroll="scrollMode">
```

```css
/* 默认：文档型，外层滚动（现有页面零改动） */
.content-wrapper {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 16px;
}

/* 应用型：外层只做裁剪容器，滚动交给页面内部 */
.content-wrapper[data-scroll="inner"] {
  overflow: hidden;
  display: flex;
  flex-direction: column;
  min-height: 0;
}
```

`scrollMode` 由菜单配置 / 路由 meta 驱动，默认 `'page'`：

```js
// 建议在 config/menu.js 的菜单项上增加 scrollMode 字段
{ key: 'nodes', label: 'menu.nodes', scrollMode: 'inner' }
```

```js
// Layout.vue
const scrollMode = computed(() => {
  const menu = flatMenus.value.find(m => m.key === activeMenu.value)
  return menu?.scrollMode || 'page'
})
```

> **禁止**使用 `:has(.nodes-page)` 这类「按页面名打补丁」的写法。原因：
> 1. 每新增一个应用型页面就要再加一条规则，样式线性累积；
> 2. 特异性/声明顺序脆弱，易与 scoped 样式互相压制；
> 3. **本项目打包进 Android / iOS WebView**，`:has()` 在 Chromium < 105 直接不生效。

### 4.2 页面侧：应用型页面统一骨架

```vue
<template>
  <div class="xxx-page">
    <PageToolbar>...</PageToolbar>        <!-- 固定，不滚动 -->
    <div class="xxx-scroller">            <!-- 唯一滚动容器 -->
      ...
    </div>
  </div>
</template>
```

```css
.xxx-page {
  flex: 1 1 0%;
  min-height: 0;
  min-width: 0;
  overflow: hidden;
  display: flex;
  flex-direction: column;
  padding: 16px;
}

.xxx-scroller {
  flex: 1 1 0%;
  min-height: 0;
  min-width: 0;
  overflow: auto;
  /* 底部导航是悬浮层，留白必须放在滚动内容内部 */
  padding-bottom: calc(64px + var(--safe-area-inset-bottom, 0px) + 8px);
  overscroll-behavior: contain;          /* 禁止滚动链传导到父级 */
  -webkit-overflow-scrolling: touch;
}
```

### 4.3 页面侧：文档型页面

**不要设 `height`，不要设 `overflow`**，自然堆叠即可；仅需补底部留白：

```css
.xxx-page {
  padding: 16px;
  padding-bottom: calc(64px + var(--safe-area-inset-bottom, 0px) + 16px);
  max-width: 800px;   /* 桌面端可选，居中 */
  margin: 0 auto;
}
```

---

## 五、底部导航与安全区规范

`BottomNav` 采用 `position: absolute` + 毛玻璃渐变，内容是「滚到导航后面」的沉浸式设计，**这是有意的视觉设计，不要改成不透明挡板**。

由此派生两条约束：

1. **留白必须由滚动容器内部提供**，不能加在页面外层容器上。
   - 应用型：`.xxx-scroller { padding-bottom: calc(64px + safe) }`
   - 文档型：`.xxx-page { padding-bottom: calc(64px + safe) }`
   - ❌ 加在 `.content-wrapper` 或 `.main-content` 上（滚不到，且影响其它页面）
2. **安全区一律用 `env()` 变量**：`var(--safe-area-inset-bottom, 0px)`，禁止写死像素值。

导航高度基准：`64px`（见 `BottomNav.vue`），修改导航高度时需同步全站 `calc(64px + ...)`。

---

## 六、反模式清单（Code Review 必查）

| # | 反模式 | 后果 | 正确做法 |
|---|---|---|---|
| 1 | 页面写 `height: calc(100vh - 100px)` | 魔法数字，工具栏高度一变就错位 | 用 flex 骨架，不写高度 |
| 2 | 页面根元素 `height: 100%` 但祖先链缺 `min-height: 0` | 内容撑破，整页滚动 | 补全链路 `min-height: 0` |
| 3 | 滚动容器之外用 `position: sticky` 想让工具栏固定 | 永不触发，死代码 | 用 `flex-shrink: 0` 占位 |
| 4 | `:has(.某页面)` 定制全局容器样式 | 规则累积、WebView 兼容风险 | 用 `data-scroll` 契约 |
| 5 | 表格/长文本容器缺 `min-width: 0` | 横向顶破整页 | 祖先链补 `min-width: 0` |
| 6 | 底部留白加在外层容器 | 内容滚不到留白区，末项被遮挡 | 加在滚动容器内部 |
| 7 | 同一屏两个 `overflow: auto` | 滚动链、橡皮筋穿透 | 只保留一个 |
| 8 | 移动端写 `100vh` | iOS 地址栏伸缩错位 | `var(--app-height, 100vh)` |

---

## 七、现有页面清点与改造状态

| 页面 | 根类 | 当前写法 | 目标模式 | 状态 |
|---|---|---|---|---|
| [Nodes.vue](../../frontend/src/views/Nodes.vue) | `.nodes-page` | `flex:1 1 0%; height:100%; overflow:hidden` + `.table-wrapper` 内部滚动 | inner | ✅ 已符合 |
| [Config.vue](../../frontend/src/views/Config.vue) | `.config-page` | `height:100%; overflow:hidden` + `.content-area` 内部滚动 | inner | ✅ 已符合 |
| [Logs.vue](../../frontend/src/views/Logs.vue) | `.logs-page` | ⚠️ `height: calc(100vh - 100px)` | inner | ❌ 待改（去魔法数字） |
| [Settings.vue](../../frontend/src/views/Settings.vue) | `.settings-page` | 不设高度，靠外层滚动；⚠️ 缺底部留白 | page | ⚠️ 待补留白 |
| [Stun.vue](../../frontend/src/views/Stun.vue) | `.stun-page` | 不设高度 + 已有底部留白 | page | ✅ 已符合 |
| softwares/*.vue | `.platform-page` | 不设高度；⚠️ 缺底部留白 | page | ⚠️ 待补留白 |
| [Empty.vue](../../frontend/src/views/Empty.vue) | `.empty-page` | 不设高度 | page | ✅ 已符合 |
| [PageToolbar.vue](../../frontend/src/components/PageToolbar.vue) | `.page-toolbar` | ⚠️ 含 `position: sticky; top: 0` 死代码 | 固定元素 | ⚠️ 待清理 |

---

## 八、自检清单（提交前逐条确认）

**布局骨架**
- [ ] 页面根元素有明确模式（inner 或 page），并在菜单配置中声明 `scrollMode`
- [ ] inner 模式：`flex: 1 1 0%` + `min-height: 0` + `min-width: 0` + `overflow: hidden` + `flex-direction: column`
- [ ] inner 模式：滚动容器为 `flex: 1 1 0%` + `min-height: 0` + `overflow: auto`
- [ ] 全屏内**只有一个**可滚动元素

**固定元素**
- [ ] 工具栏在滚动容器之外，靠 `flex-shrink: 0` 固定
- [ ] 没有用 `position: sticky` 来「假装」固定（除非滚动容器就是它的父级）

**移动端**
- [ ] 无 `100vh`，全部用 `var(--app-height, 100vh)`
- [ ] 安全区全部用 `var(--safe-area-inset-*, 0px)`
- [ ] 底部留白为 `calc(64px + var(--safe-area-inset-bottom, 0px) + 间距)`，且加在滚动容器内部

**溢出**
- [ ] 宽内容（表格/代码块）由最近的滚动容器裁剪，有横向滚动条
- [ ] 祖先链无遗漏 `min-width: 0`
- [ ] 滚动容器带 `overscroll-behavior: contain`

**兼容**
- [ ] 未使用 `:has()` 等可能不被 WebView 支持的选择器做关键布局
- [ ] 在 `max-width: 767px` 断点下验证过（本项目移动端断点为 767px）

---

## 九、断点约定

全站统一使用 **768px** 作为「移动端 / 桌面端」的分界线，且 CSS 必须与 JS 严格互补、不留空档：

```css
/* 移动端：0 ~ 767px */
@media (max-width: 767px) { /* 移动端 */ }

/* 桌面端：768px 及以上 */
@media (min-width: 768px) { /* 桌面端 */ }
```

JS 侧判定必须与之互补：`isMobile = window.innerWidth < 768`。

> **为什么不能用 `max-width: 768px`**
> `max-width: 768px` 会把 768px 这一像素算进移动端，而 JS 的 `< 768` 认为 768px 是桌面端，于是**恰好 768px 宽时 JS 与 CSS 结论相反**。
> `max-width: 767px` + `min-width: 768px` + JS `< 768` 三者才是严丝合缝的互补区间，不存在任何错位像素。
>
> 同理禁止 `min-width: 769px`（会在 768px 留下 1px 空档）。

历史遗留的 `<= 768`（`Settings.vue`）与 `min-width: 769px`（`Nodes.vue`）均已修正为上述标准写法。

---

## 十、迁移记录与顺序

1. ✅ `Layout.vue`：新增 `scrollMode` computed + `data-scroll` 属性 + `[data-scroll="inner"]` 规则；桌面 `100vh` → `var(--app-height, 100vh)`。
2. ✅ `config/menu.js`：为 `nodes`、`config` 增加 `scrollMode: 'inner'`（`logs` 无独立菜单入口，暂不涉及）。
3. ✅ `Nodes.vue`：确认 `.nodes-page` 骨架符合第四节模板。
4. ✅ `Logs.vue`：去掉 `calc(100vh - 100px)`，改用 inner 骨架。
5. ✅ `PageToolbar.vue`：移除 `position: sticky; top: 0`。
6. ✅ `Settings.vue`、`softwares/*.vue`：底部导航留白已补；断点 `480px` → `767px`，未定义变量 `--sab` 已修正。
7. ✅ `App.vue`：`html/body/#app` 增加文档级横向/纵向护栏（`overflow: hidden` + `max-width: 100%` + `overscroll-behavior: none`）。
8. ✅ `SideMenu.vue`、`Config.vue`（代码编辑器全屏弹窗）：`100vh` / `100vw` → `var(--app-height, 100vh)` / `100%`。
9. ✅ `Settings.vue`、`Nodes.vue`：JS 断点 `<= 768` / CSS `min-width: 769px` 统一为 `< 768` / `min-width: 768px`。
10. ⬜ 逐页在真机 / 移动模拟器验证：工具栏固定、导航固定、单滚动条、横向溢出被裁剪。