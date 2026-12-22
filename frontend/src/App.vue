<template>
  <Layout />
  <AuthLogin />
</template>

<script setup>
import Layout from './components/Layout.vue'
import AuthLogin from './components/AuthLogin.vue'
</script>

<style>
:root {
  --app-height: 100vh;
  --safe-area-inset-top: env(safe-area-inset-top, 0px);
  --fnos-custom-nav-extra-top: 0px;
  --safe-area-inset-bottom: env(safe-area-inset-bottom, 0px);
  --safe-area-inset-right: env(safe-area-inset-right, 0px);
  --safe-area-inset-left: env(safe-area-inset-left, 0px);
  /* 页面级间距节奏：统一各页面顶部留白与卡片间距 */
  --page-gutter: 16px;
  /* 区块之间留出呼吸感；移动端在下方媒体查询中收窄，避免一屏内容过少 */
  --section-gap: 24px;
  /* 无工具栏页面（Settings / Stun / Software）的额外顶部留白：
     内容区自身已提供 --page-gutter，再叠加同等留白后首屏内容距顶 32px，
     与工具栏页面的控件视觉中心（约 50px）接近，切换页面时视线不跳动 */
  --page-top-gap: var(--page-gutter);
  /* 顶部工具栏条带：offset 为内容区到工具栏的距离，height 为工具栏自身高度，
     侧边栏 logo 区高度 = offset + height，保证两条分割线落在同一水平线上 */
  --toolbar-offset: 16px;
  --toolbar-height: 68px;
  /* 侧边栏宽度：展开态 / 折叠图标栏。布局偏移与浮层定位统一引用，避免多处硬编码 */
  --sidebar-width: 200px;
  --sidebar-width-collapsed: 72px;
  /* 全局浮层的左侧避让距离。
     toast 等组件被 teleport 到 <body>，不是 .layout 的后代，
     取不到 .layout 上定义的 --layout-sidebar-offset，因此这里在 :root 上提供一份，
     由 Layout 通过 body 上的类切换（见下方 .layout 规则与 body 规则）。 */
  --global-sidebar-offset: 0px;
  --app-primary: var(--color-primary);
  /* 字体栈：按「平台原生 UI 字体 → 中文系统字体 → 兜底无衬线」顺序排列，
     Windows / macOS / Linux / Android / iOS / HarmonyOS 各自命中本机原生字体，
     避免落到 Arial 再回退导致的中英文混排字重、字宽不一致 */
  --font-sans:
    system-ui,
    -apple-system,
    BlinkMacSystemFont,
    'Segoe UI Variable Text',
    'Segoe UI',
    'PingFang SC',
    'Hiragino Sans GB',
    'HarmonyOS Sans SC',
    'Microsoft YaHei UI',
    'Microsoft YaHei',
    'Noto Sans CJK SC',
    'Noto Sans SC',
    'Source Han Sans SC',
    Roboto,
    'Helvetica Neue',
    Arial,
    sans-serif;
  /* 等宽字体：代码 / IP / 端口 / 版本号等需要定宽对齐的场景 */
  --font-mono:
    ui-monospace,
    'SF Mono',
    'Cascadia Mono',
    'JetBrains Mono',
    Menlo,
    Consolas,
    'Noto Sans Mono CJK SC',
    'DejaVu Sans Mono',
    monospace;
  --button-border-radius: 10px;
  --field-decorator-line-border-radius: 10px;
  --snackbar-border-radius: 10px;
  --color-surface-rgb: 255, 255, 255;
  --color-body-rgb: 244, 245, 248;
  --color-surface-container-rgb: 244, 247, 252;
  --color-on-surface-rgb: 30, 41, 59;
  /* 卡片边界：描边 + 柔光阴影，保证亮色下卡片与画布可辨 */
  --card-border: 1px solid var(--color-outline-variant);
  --card-shadow: 0 1px 2px rgba(15, 23, 42, 0.05), 0 10px 30px -14px rgba(15, 23, 42, 0.12);
  /* 渐变分割线 */
  --divider-gradient: linear-gradient(90deg, transparent, rgba(0,0,0,0.08) 20%, rgba(0,0,0,0.08) 80%, transparent);
  /* 玻璃高光条 */
  --glass-highlight: linear-gradient(90deg, transparent, rgba(255,255,255,0.45), transparent);
  --glass-highlight-vertical: linear-gradient(180deg, transparent, rgba(255,255,255,0.45), transparent);
  /* 「非居中浮层」共用的玻璃内发光环（上亮下暗）：
     侧栏二级弹窗、底部「更多」浮层、配置页工具栏「更多」菜单三处都用这一支。
     抽出来的是配方（一支渐变），不是一个组件——三者 DOM 归属不同（两处是自绘面板，
     一处是 Varlet 的 .var-menu__menu），拆成组件反而要包一层 wrapper 去对位，
     收益只有「少写几行 CSS」；共享 CSS 变量才是真正的单一数据源。 */
  --glass-panel-ring: linear-gradient(
    180deg,
    rgba(255, 255, 255, 0.40) 0%,
    transparent 45%,
    rgba(0, 0, 0, 0.08) 100%
  );
  /* 玻璃模糊（弹出层统一基准：亮色 8px；暗色在各自规则里用 10px） */
  --glass-blur: blur(8px) saturate(125%);
}

html.fnos-custom-nav {
  --fnos-custom-nav-extra-top: 38px;
}

html.dark {
  --color-surface-rgb: 20, 26, 36;
  --color-body-rgb: 14, 16, 23;
  --color-surface-container-rgb: 27, 35, 49;
  --color-on-surface-rgb: 241, 245, 249;
  --card-border: 1px solid rgba(255, 255, 255, 0.07);
  --card-shadow: 0 1px 2px rgba(0, 0, 0, 0.5), 0 12px 32px -14px rgba(0, 0, 0, 0.8);
  --divider-gradient: linear-gradient(90deg, transparent, rgba(255,255,255,0.1) 20%, rgba(255,255,255,0.1) 80%, transparent);
  --glass-highlight: linear-gradient(90deg, transparent, rgba(255,255,255,0.2), transparent);
  --glass-highlight-vertical: linear-gradient(180deg, transparent, rgba(255,255,255,0.2), transparent);
  /* 暗色下的同一支内发光环：亮度收一半，底部改成极淡的白，避免在深底上出现灰边 */
  --glass-panel-ring: linear-gradient(
    180deg,
    rgba(255, 255, 255, 0.18) 0%,
    transparent 50%,
    rgba(255, 255, 255, 0.02) 100%
  );
}

* {
  margin: 0;
  padding: 0;
  box-sizing: border-box;
}

/* 文档级护栏：App Shell 只允许内部容器滚动，禁止整页横/纵向滚动
   html/body/#app 不产生滚动条，任何溢出都由页面内部滚动容器就近裁剪 */
html,
body,
#app {
  width: 100%;
  max-width: 100%;
  height: 100%;
  overflow: hidden;
  overscroll-behavior: none;
}

body {
  font-family: var(--font-sans);
  /* 跨平台渲染一致性：统一灰度抗锯齿 + 优化字形间距与连字 */
  -webkit-font-smoothing: antialiased;
  -moz-osx-font-smoothing: grayscale;
  text-rendering: optimizeLegibility;
  /* 禁止移动端浏览器/WebView 自动放大字号，保证 1px = 1px */
  -webkit-text-size-adjust: 100%;
  text-size-adjust: 100%;
  background: var(--color-body);
  color: var(--color-text);
  transition: background-color 0.3s, color 0.3s;
}

/* ========== 全局滚动条 ==========
   统一策略（各页面不再单独定义，需要常显的用 .scrollbar-always 覆盖）：
   - 宽度统一 8px：既便于鼠标拖拽，又不至于在扁平设计里过于抢眼
   - 静止时 thumb 透明（仍可拖拽），滚动中或 hover 时显示
   - 滚动标记由 main.js 的全局 capture 监听打在 <html> 上，一个监听覆盖所有滚动容器 */
::-webkit-scrollbar {
  width: 8px;
  height: 8px;
}

::-webkit-scrollbar-track {
  background: transparent;
}

/* 默认透明：保留拖拽能力，但视觉上不打扰 */
::-webkit-scrollbar-thumb {
  background: transparent;
  background-clip: padding-box;
  border: 2px solid transparent;
  border-radius: 4px;
}

/* 滚动中 / 悬停时显示 */
html.is-scrolling ::-webkit-scrollbar-thumb,
:hover::-webkit-scrollbar-thumb {
  background: var(--color-outline);
  background-clip: padding-box;
}

/* 直接悬停在 thumb 上时加深，提供操作反馈 */
::-webkit-scrollbar-thumb:hover {
  background: var(--color-on-surface-variant);
  background-clip: padding-box;
}

/* Firefox 等价写法（scrollbar-color 不支持过渡，同样是瞬切） */
* {
  scrollbar-width: thin;
  scrollbar-color: transparent transparent;
}

html.is-scrolling *,
:hover {
  scrollbar-color: var(--color-outline) transparent;
}

/* 需要常显滚动条的场景（代码编辑器、日志查看器）：
   这类内容需要明确的位置指示，不做延迟隐藏。
   用法：给容器加 class="scrollbar-always" */
.scrollbar-always::-webkit-scrollbar-thumb {
  background: var(--color-outline);
  background-clip: padding-box;
}

.scrollbar-always {
  scrollbar-color: var(--color-outline) transparent;
}

/* 移动端：隐藏滚动条
   触屏无 hover，8px 宽度也无法用手指精确拖拽，常驻细条只是视觉噪音；
   惯性滚动已足够提示位置，这与项目里设置页的既有做法一致 */
@media (max-width: 767px) {
  :root {
    /* 小屏信息密度更高，区块间距收回到 16px */
    --section-gap: 16px;
    /* 移动端密度 token：各页面卡片统一引用，避免桌面规格（大内边距/大圆角）直接压到小屏 */
    --mobile-card-pad: 16px;
    --mobile-card-radius: 16px;
    --mobile-row-gap: 12px;
  }

  * {
    scrollbar-width: none;
    -ms-overflow-style: none;
  }

  *::-webkit-scrollbar {
    display: none;
  }
}

/* ========== Toast 样式 ==========
   Toast 已改为自建组件（components/ToastHost.vue），不再使用 Varlet Snackbar。
   相关样式（定位、玻璃质感、语义色、进出场动画）全部内聚在 ToastHost.vue 的 scoped 样式中，
   这里不再保留 .var-snackbar 的覆盖规则，避免出现"改了却不生效"的死代码。 */

/* 全局浮层避让侧栏：由 Layout 在 body 上打标记，供 teleport 到 body 的浮层（toast 等）继承。
   侧栏展开/折叠/移动端三种状态对应不同的左侧偏移。 */
body.sidebar-expanded {
  --global-sidebar-offset: var(--sidebar-width, 200px);
}

body.sidebar-collapsed {
  --global-sidebar-offset: var(--sidebar-width-collapsed, 72px);
}

body.is-mobile-layout {
  --global-sidebar-offset: 0px;
}

/* ========== Varlet 组件全局样式适配 ========== */

/* var-select 下拉框样式适配 */
.var-select__control {
  /*background: var(--color-surface-container) !important;*/
  color: var(--color-on-surface) !important;
}

.var-select__label {
  color: var(--color-on-surface-variant) !important;
}

.var-select__placeholder {
  color: var(--color-on-surface-variant) !important;
}

.var-select__menu {
  /*background: var(--color-surface-container) !important;*/
  background: transparent !important;
  /* 覆盖 Varlet option 的文字颜色变量 */
  --option-text-color: var(--color-on-surface);
  --option-selected-background: var(--color-primary-container);
}

.var-option {
  color: var(--color-on-surface) !important;
}

.var-option--selected {
  background: var(--color-primary-container) !important;
  color: var(--color-on-primary-container) !important;
}

.var-select__empty {
  color: var(--color-on-surface-variant) !important;
}

.var-option:hover {
  background: var(--color-surface-container-high) !important;
}

/* var-select 下拉框 — scroller 透明化，避免和外层 menu 形成双重玻璃边缘 */
html body .var-select__scroller,
html body .var-select__scroller.var-elevation--3 {
  background: transparent !important;
  background-color: transparent !important;
  backdrop-filter: none !important;
  -webkit-backdrop-filter: none !important;
  will-change: auto !important;
  border: none !important;
  border-radius: 12px !important;
  box-shadow: none !important;
  --shadow-key-umbra-opacity: transparent !important;
  --shadow-key-penumbra-opacity: transparent !important;
  --shadow-key-ambient-opacity: transparent !important;
}

html.dark body .var-select__scroller,
html.dark body .var-select__scroller.var-elevation--3 {
  background: transparent !important;
  background-color: transparent !important;
  backdrop-filter: none !important;
  -webkit-backdrop-filter: none !important;
  will-change: auto !important;
  box-shadow: none !important;
  --shadow-key-umbra-opacity: transparent !important;
  --shadow-key-penumbra-opacity: transparent !important;
  --shadow-key-ambient-opacity: transparent !important;
}

/* 关闭毛玻璃效果时，var-select 下拉框使用实色背景 */
html.no-glass body .var-select__scroller,
html.no-glass body .var-select__scroller.var-elevation--3,
html.no-glass.dark body .var-select__scroller,
html.no-glass.dark body .var-select__scroller.var-elevation--3 {
  background: var(--color-surface-container) !important;
  background-color: var(--color-surface-container) !important;
}

/* 下拉选项渐变分割线 */
html body .var-select__scroller .var-option:not(:last-child)::after {
  content: '';
  position: absolute;
  bottom: 0;
  left: 12px;
  right: 12px;
  height: 1px;
  background: var(--divider-gradient);
  pointer-events: none;
}

/* 竖排 var-checkbox 渐变分割线 */
html body .var-checkbox-group--vertical .var-checkbox__wrap {
  position: relative;
}

html body .var-checkbox-group--vertical .var-checkbox__wrap:not(:last-child)::after {
  content: '';
  position: absolute;
  bottom: 0;
  left: 36px;
  right: 12px;
  height: 1px;
  background: var(--divider-gradient);
  pointer-events: none;
}

/* var-input / var-select 输入框文字颜色适配 */
.var-input__input,
.var-input__label {
  color: var(--color-text) !important;
}

.var-input__placeholder {
  color: var(--color-text-disabled) !important;
}

/* 浏览器「记住密码」自动填充后，覆盖 Chrome/Edge 强制的浅色背景与深色文字 */
.var-input__input:-webkit-autofill,
.var-input__input:-webkit-autofill:hover,
.var-input__input:-webkit-autofill:focus,
.var-input__input:-webkit-autofill:active {
  background-color: transparent !important;
  background-image: none !important;
  -webkit-text-fill-color: var(--color-text) !important;
  caret-color: var(--color-text) !important;
  transition: background-color 99999s ease-in-out 0s !important;
}

/* var-tabs 样式适配 */
.var-tabs {
  background: transparent !important;
}

.var-tab {
  color: var(--color-on-surface-variant) !important;
}

.var-tab--active {
  color: var(--color-primary) !important;
}

.var-tabs-indicator {
  background: var(--color-primary) !important;
}

/* var-checkbox 文字颜色适配 */
.var-checkbox__text {
  color: var(--color-on-surface) !important;
}

.var-checkbox--disabled .var-checkbox__text {
  color: var(--color-on-surface-variant) !important;
}

/* var-popup 背景适配 - 磨砂玻璃效果（必须在 var-paper 之前定义） */
/* 通透感主要来自小模糊半径，而非一味降低不透明度：
   blur 从 24px 降到 8px（24px 在 200px 宽面板上采样占 12%，已糊成纯色），
   alpha 0.76 保证压在深色内容上文字仍有 9:1 以上对比度。
   高光加强：顶边 0.7 + 底部微弱反光，比透明度更能体现"玻璃"。 */
.var-popup__content,
.var-popup__content[var-popup-cover] {
  overflow: hidden;
  background: rgba(var(--color-surface-container-rgb, 244, 247, 252), 0.76) !important;
  backdrop-filter: blur(8px) saturate(125%) !important;
  -webkit-backdrop-filter: blur(8px) saturate(125%) !important;
  border: 1px solid var(--color-outline-variant) !important;
  /* 基础环境阴影，方向由各 position 覆盖（见下方「弹出层边缘与阴影按方向统一」） */
  box-shadow:
    0 4px 24px rgba(15, 23, 42, 0.10),
    inset 0 1px 0 rgba(255, 255, 255, 0.7),
    inset 0 -1px 0 rgba(255, 255, 255, 0.15) !important;
}

html.dark .var-popup__content,
html.dark .var-popup__content[var-popup-cover] {
  /* 暗色：画布 #090c12 与容器 #1b2331 差值大，0.68 即可压住亮色内容；
     暗色面板与画布已有亮度差，靠阴影即可，不加边框 */
  background: rgba(var(--color-surface-container-rgb, 27, 35, 49), 0.68) !important;
  backdrop-filter: blur(10px) saturate(130%) !important;
  -webkit-backdrop-filter: blur(10px) saturate(130%) !important;
  border: none !important;
  box-shadow:
    0 8px 40px rgba(0, 0, 0, 0.3),
    inset 0 1px 0 rgba(255, 255, 255, 0.1),
    inset 0 -1px 0 rgba(255, 255, 255, 0.04) !important;
}

/* 毛玻璃入场时序修复
 * Varlet 的 var-fade 作用在 .var-popup 根容器上，容器 opacity < 1 会形成 backdrop root，
 * 子元素的 backdrop-filter 只能采样 root 内部，导致动画期间模糊失效（先清晰文字后突然变玻璃）。
 * 这里让根容器恒为 opacity: 1，把淡入下沉到遮罩层与内容层自身，模糊全程有效。
 */
.var-popup.var-fade-enter-from,
.var-popup.var-fade-leave-to {
  opacity: 1 !important;
}

.var-popup.var-fade-enter-from .var-popup__overlay,
.var-popup.var-fade-leave-to .var-popup__overlay {
  opacity: 0;
}

.var-popup.var-fade-enter-from .var-popup__content,
.var-popup.var-fade-leave-to .var-popup__content {
  opacity: 0;
}

/* 弹窗边缘统一：以「自由边」（朝向屏幕内侧的那条边）为基准。
 * 四个方向使用同一套三层结构，只是方向不同：
 *   1) ::before 环形渐变 —— 自由边亮、贴屏边暗
 *   2) ::after  高光条     —— 自由边中央亮、两端淡出
 *   3) inset 内侧亮边      —— 自由边 2px 实心亮边
 * 这样无论从哪一侧弹出，朝向屏幕内侧的边缘亮度完全一致，不再出现
 * 「底部弹出的顶部高光」比「顶部弹出的底部高光」弱的问题。
 */

/* 高光条（默认朝上，按方向覆盖） */
.var-popup__content::after {
  content: '';
  position: absolute;
  top: 0;
  left: 20%;
  right: 20%;
  height: 1px;
  background: var(--glass-highlight);
  pointer-events: none;
  z-index: 1;
}

/* 安全区适配 */
.var-popup__content.var-popup--left,
.var-popup__content.var-popup--right {
  padding-top: var(--safe-area-inset-top, 0px);
  padding-bottom: var(--safe-area-inset-bottom, 0px);
}
.var-popup__content.var-popup--top {
  padding-top: var(--safe-area-inset-top, 0px);
}

/* ---- bottom：自由边在上 ---- */
.var-popup__content.var-popup--bottom {
  padding-bottom: var(--safe-area-inset-bottom, 0px);
  box-shadow:
    0 4px 24px rgba(0, 0, 0, 0.10),
    inset 0 2px 0 rgba(255, 255, 255, 0.35) !important;
}
html.dark .var-popup__content.var-popup--bottom {
  box-shadow:
    0 8px 40px rgba(0, 0, 0, 0.3),
    inset 0 2px 0 rgba(255, 255, 255, 0.08) !important;
}

/* ---- top：自由边在下 ---- */
.var-popup__content.var-popup--top {
  box-shadow:
    0 4px 24px rgba(0, 0, 0, 0.10),
    inset 0 -2px 0 rgba(255, 255, 255, 0.35) !important;
}
html.dark .var-popup__content.var-popup--top {
  box-shadow:
    0 8px 40px rgba(0, 0, 0, 0.3),
    inset 0 -2px 0 rgba(255, 255, 255, 0.08) !important;
}
.var-popup__content.var-popup--top::after {
  top: auto;
  bottom: 0;
}

/* ---- right：自由边在左 ---- */
.var-popup__content.var-popup--right {
  box-shadow:
    0 4px 24px rgba(0, 0, 0, 0.10),
    inset 2px 0 0 rgba(255, 255, 255, 0.35) !important;
}
html.dark .var-popup__content.var-popup--right {
  box-shadow:
    0 8px 40px rgba(0, 0, 0, 0.3),
    inset 2px 0 0 rgba(255, 255, 255, 0.08) !important;
}
.var-popup__content.var-popup--right::after {
  top: 20%;
  bottom: 20%;
  left: 0;
  right: auto;
  width: 1px;
  height: auto;
  background: var(--glass-highlight-vertical);
}

/* ---- left：自由边在右 ---- */
.var-popup__content.var-popup--left {
  box-shadow:
    0 4px 24px rgba(0, 0, 0, 0.10),
    inset -2px 0 0 rgba(255, 255, 255, 0.35) !important;
}
html.dark .var-popup__content.var-popup--left {
  box-shadow:
    0 8px 40px rgba(0, 0, 0, 0.3),
    inset -2px 0 0 rgba(255, 255, 255, 0.08) !important;
}
.var-popup__content.var-popup--left::after {
  top: 20%;
  bottom: 20%;
  left: auto;
  right: 0;
  width: 1px;
  height: auto;
  background: var(--glass-highlight-vertical);
}

/* ---- 环形渐变：自由边亮、贴屏边暗 ---- */
/* top：自由边在下 → 上暗下亮 */
.var-popup__content.var-popup--top::before {
  background: linear-gradient(
    180deg,
    rgba(0, 0, 0, 0.08) 0%,
    transparent 45%,
    rgba(255, 255, 255, 0.40) 100%
  );
}

/* right：自由边在左 → 左亮右暗 */
.var-popup__content.var-popup--right::before {
  background: linear-gradient(
    90deg,
    rgba(255, 255, 255, 0.40) 0%,
    transparent 45%,
    rgba(0, 0, 0, 0.08) 100%
  );
}

/* left：自由边在右 → 左暗右亮 */
.var-popup__content.var-popup--left::before {
  background: linear-gradient(
    90deg,
    rgba(0, 0, 0, 0.08) 0%,
    transparent 45%,
    rgba(255, 255, 255, 0.40) 100%
  );
}

.var-button {
  box-shadow: 0 2px 6px rgba(0, 0, 0, 0.03);
}

/* variant 模式未选中时去掉灰色外边框 */
.var-switch--variant .var-switch__track {
  border-color: transparent !important;
}

html.dark .var-switch--variant .var-switch__track {
  border-color: transparent !important;
}

/* 弹窗内发光边框 —— 替代生硬 border，让边缘"呼吸" */
.var-popup__content::before {
  content: '';
  position: absolute;
  inset: 0;
  border-radius: inherit;
  padding: 1.5px;
  background: linear-gradient(
    180deg,
    rgba(255, 255, 255, 0.40) 0%,
    transparent 45%,
    rgba(0, 0, 0, 0.08) 100%
  );
  -webkit-mask: linear-gradient(#fff 0 0) content-box, linear-gradient(#fff 0 0);
  -webkit-mask-composite: xor;
  mask-composite: exclude;
  pointer-events: none;
  z-index: 0;
}

html.dark .var-popup__content::before {
  background: linear-gradient(
    180deg,
    rgba(255, 255, 255, 0.18) 0%,
    transparent 50%,
    rgba(255, 255, 255, 0.02) 100%
  );
}

html.dark .var-popup__content.var-popup--top::before {
  background: linear-gradient(
    180deg,
    rgba(255, 255, 255, 0.02) 0%,
    transparent 50%,
    rgba(255, 255, 255, 0.18) 100%
  );
}

html.dark .var-popup__content.var-popup--right::before {
  background: linear-gradient(
    90deg,
    rgba(255, 255, 255, 0.18) 0%,
    transparent 50%,
    rgba(255, 255, 255, 0.02) 100%
  );
}

html.dark .var-popup__content.var-popup--left::before {
  background: linear-gradient(
    90deg,
    rgba(255, 255, 255, 0.02) 0%,
    transparent 50%,
    rgba(255, 255, 255, 0.18) 100%
  );
}

/* var-select 框圆角 */
.var-select__menu {
  border-radius: 12px;
}
/* 移动端：teleport 到 body 的弹窗（如节点页右上角设置面板）
   锚定可见视口高度，避免 fixed 的 inset:0 锚定布局视口导致溢出 */
@media (max-width: 767px) {
  .var-popup {
    position: fixed;
    top: 0;
    bottom: auto;
    height: var(--app-height, 100vh);
  }
}

/* 移动端：底部二级菜单弹窗不 teleport，留在 .layout 内，
   用 absolute 填充已知精确高度（--app-height）的容器，
   与底部导航同机制。选择器更具体，优先于上条全局规则 */
.layout.is-mobile .var-popup {
  position: absolute;
  inset: 0;
  height: auto;
}

/* 底部弹出层圆角 */
.var-popup--bottom {
  border-radius: 20px 20px 0 0 !important;
}

/* 顶部弹出层圆角 */
.var-popup--top {
  border-radius: 0 0 20px 20px !important;
}

/* 左侧弹出层圆角 */
.var-popup--left {
  border-radius: 0 20px 20px 0 !important;
}

/* 右侧弹出层圆角 */
.var-popup--right {
  border-radius: 20px 0 0 20px !important;
}

.var-popup--top .var-popup__content {
  padding-top: var(--safe-area-inset-top, 0px) !important;
}

/* 居中弹出层圆角 */
.var-popup--center {
  border-radius: 20px !important;
  margin: 10px 5px 10px 5px;
}

/* 飞牛 custom 容器：居中弹窗避开状态栏和右上角胶囊菜单 */
html.fnos-custom-nav .var-popup--center {
  margin-top: calc(
    var(--safe-area-inset-top, 0px) + var(--fnos-custom-nav-extra-top, 0px) + 8px
  ) !important;
  margin-bottom: calc(var(--safe-area-inset-bottom, 0px) + 12px) !important;
  max-height: calc(
    var(--app-height, 100vh) -
    var(--safe-area-inset-top, 0px) -
    var(--fnos-custom-nav-extra-top, 0px) -
    var(--safe-area-inset-bottom, 0px) -
    20px
  ) !important;
}

/* var-paper 基础面：实色卡片，默认无玻璃高光条、无内发光边框
 * 玻璃质感仅保留给弹窗类容器（var-popup / var-dialog / var-select），
 * 页面级卡片一律走扁平实阴影，避免视觉焦点被过多玻璃元素分散。
 */
.var-paper {
  /* 卡片面统一使用 surface-container-low（亮色为纯白），与画布拉开层级 */
  background: var(--color-surface-container-low) !important;
  position: relative;
  overflow: hidden;
  border: none;
}

/* 可选 opt-in：需要玻璃质感的 paper 显式加上 .glass-surface 修饰类 */
.var-paper.glass-surface::before {
  content: '';
  position: absolute;
  inset: 0;
  border-radius: inherit;
  padding: 1px;
  background: linear-gradient(
    180deg,
    rgba(255, 255, 255, 0.3) 0%,
    transparent 40%,
    rgba(0, 0, 0, 0.06) 100%
  );
  -webkit-mask: linear-gradient(#fff 0 0) content-box, linear-gradient(#fff 0 0);
  -webkit-mask-composite: xor;
  mask-composite: exclude;
  pointer-events: none;
  z-index: 1;
}

html.dark .var-paper.glass-surface::before {
  background: linear-gradient(
    180deg,
    rgba(255, 255, 255, 0.15) 0%,
    transparent 40%,
    rgba(255, 255, 255, 0.05) 100%
  );
}

.var-paper.glass-surface::after {
  content: '';
  position: absolute;
  top: 0;
  left: 10%;
  right: 10%;
  height: 1.5px;
  background: var(--glass-highlight);
  pointer-events: none;
  z-index: 2;
}

/* popup 内的 paper 保持透明，去掉玻璃效果 */
.var-popup__content .var-result,
.var-popup__content .var-paper {
  background: transparent !important;
  box-shadow: none !important;
}

/* popup 内的表格滚动时防止背景穿透 */
.var-popup__content .var-table thead {
  background: var(--color-surface-container);
}

/* popup 遮罩层 - 中心弹出：径向渐变暗角 */
.var-popup__overlay {
  background: radial-gradient(
    ellipse 70% 55% at 50% 50%,
    rgba(0, 0, 0, 0.25) 0%,
    transparent 70%
  ) !important;
  backdrop-filter: blur(2px) !important;
  -webkit-backdrop-filter: blur(2px) !important;
}

html:not(.dark) .var-popup__overlay {
  background: radial-gradient(
    ellipse 70% 55% at 50% 50%,
    rgba(0, 0, 0, 0.18) 0%,
    transparent 70%
  ) !important;
  backdrop-filter: blur(3px) !important;
  -webkit-backdrop-filter: blur(3px) !important;
}

/* ---- 上下左右弹窗遮罩：四方向统一为平铺暗色 ----
   历史写法每个方向给了不同的渐变（right/left/top 为「贴屏边 0.20 → 70% 透明」，
   bottom 为「15% 透明 → 40% 峰值 0.15 → 底部 0.05」，暗色四向又统一为 0.30→70%）。
   但弹窗尺寸随方向不同（PC 右侧 320px、移动端底部 70vh），同一块毛玻璃
   （亮色 alpha 0.76 / 暗色 0.68）背后被压暗的程度就不同：
     亮色 PC 面板内遮罩 14%~20%（呈现 L* 91.3~92.7）
     亮色移动端底部 遮罩  5%~15%（呈现 L* 92.4~94.5）
   透出的 24% 底噪不同，导致「同一套玻璃在 PC 与移动端看起来底色不一样」。
   现四方向统一使用同一层平铺遮罩：alpha 与方向、尺寸无关，玻璃底色恒定，
   且与「设置 → 外观与触感 → 毛玻璃」开关互不干扰（关闭时走 no-glass 实底色）。
   边缘高光 / 阴影仍按方向变化（见上），负责表现玻璃厚度，不影响底色。 */
.var-popup:has(.var-popup--right) .var-popup__overlay,
.var-popup:has(.var-popup--left) .var-popup__overlay,
.var-popup:has(.var-popup--top) .var-popup__overlay,
.var-popup:has(.var-popup--bottom) .var-popup__overlay {
  /* 暗色：取原 PC 均值 0.253 与移动端均值 0.15 的中间值 */
  background: rgba(0, 0, 0, 0.20) !important;
  backdrop-filter: blur(2px) !important;
  -webkit-backdrop-filter: blur(2px) !important;
}

html:not(.dark) .var-popup:has(.var-popup--right) .var-popup__overlay,
html:not(.dark) .var-popup:has(.var-popup--left) .var-popup__overlay,
html:not(.dark) .var-popup:has(.var-popup--top) .var-popup__overlay,
html:not(.dark) .var-popup:has(.var-popup--bottom) .var-popup__overlay {
  /* 亮色：取原 PC 均值 0.173 与移动端均值 0.105 的中间值 */
  background: rgba(0, 0, 0, 0.14) !important;
}

/* var-cell 样式适配 */
.var-cell {
  color: var(--color-on-surface) !important;
}

.var-cell__description {
  color: var(--color-on-surface-variant) !important;
}

/* var-dialog 遮罩层 - 渐变暗角聚焦 */
.var-dialog__overlay {
  background: radial-gradient(
    ellipse 60% 60% at 50% 50%,
    rgba(0, 0, 0, 0.4) 0%,
    rgba(0, 0, 0, 0.15) 60%,
    transparent 100%
  ) !important;
  backdrop-filter: blur(4px) saturate(120%) !important;
  -webkit-backdrop-filter: blur(4px) saturate(120%) !important;
  transition: opacity 0.3s cubic-bezier(0.16, 1, 0.3, 1) !important;
}

html:not(.dark) .var-dialog__overlay {
  background: radial-gradient(
    ellipse 60% 60% at 50% 50%,
    rgba(0, 0, 0, 0.12) 0%,
    rgba(0, 0, 0, 0.04) 60%,
    transparent 100%
  ) !important;
}

/* var-dialog 弹窗盒子 - 毛玻璃背景 + 玻璃质感 */
/* 关键：dialog box 背景必须透明，让 popup content 的毛玻璃透出来 */
.var-dialog--box,
.var-dialog {
  position: relative !important;
  overflow: hidden !important;
  background: transparent !important;
  border: none !important;
  box-shadow:
    0 8px 32px rgba(0, 0, 0, 0.20),
    0 2px 8px rgba(0, 0, 0, 0.10),
    inset 0 -2px 0 rgba(255, 255, 255, 0.28) !important;
  transition: transform 0.3s cubic-bezier(0.16, 1, 0.3, 1),
              opacity 0.3s cubic-bezier(0.16, 1, 0.3, 1) !important;
  animation: dialog-enter 0.3s cubic-bezier(0.16, 1, 0.3, 1) forwards;
}

html.dark .var-dialog--box,
html.dark .var-dialog {
  background: transparent !important;
  box-shadow:
    0 8px 32px rgba(0, 0, 0, 0.45),
    0 2px 8px rgba(0, 0, 0, 0.2),
    inset 0 -2px 0 rgba(255, 255, 255, 0.08) !important;
}

/* 内发光边框 */
.var-dialog--box::before {
  content: '';
  position: absolute;
  inset: 0;
  border-radius: inherit;
  padding: 1px;
  background: linear-gradient(
    180deg,
    rgba(255, 255, 255, 0.30) 0%,
    transparent 40%,
    rgba(0, 0, 0, 0.10) 100%
  );
  -webkit-mask: linear-gradient(#fff 0 0) content-box, linear-gradient(#fff 0 0);
  -webkit-mask-composite: xor;
  mask-composite: exclude;
  pointer-events: none;
  z-index: 1;
}

html.dark .var-dialog--box::before {
  background: linear-gradient(
    180deg,
    rgba(255, 255, 255, 0.12) 0%,
    transparent 40%,
    rgba(255, 255, 255, 0.04) 100%
  );
}

/* 顶部 + 底部高光条 */
.var-dialog--box::after {
  content: '';
  position: absolute;
  inset: 0;
  background: 
    linear-gradient(90deg, transparent 12%, rgba(255, 255, 255, 0.35) 30%, rgba(255, 255, 255, 0.35) 70%, transparent 88%) 0 0 / 100% 1px no-repeat,
    linear-gradient(90deg, transparent 12%, rgba(255, 255, 255, 0.12) 30%, rgba(255, 255, 255, 0.12) 70%, transparent 88%) 0 100% / 100% 1px no-repeat;
  pointer-events: none;
  z-index: 2;
}

html:not(.dark) .var-dialog--box::after {
  background: 
    linear-gradient(90deg, transparent 12%, rgba(255, 255, 255, 0.55) 30%, rgba(255, 255, 255, 0.55) 70%, transparent 88%) 0 0 / 100% 1px no-repeat,
    linear-gradient(90deg, transparent 12%, rgba(255, 255, 255, 0.30) 30%, rgba(255, 255, 255, 0.30) 70%, transparent 88%) 0 100% / 100% 1px no-repeat;
}

@keyframes dialog-enter {
  from {
    transform: translateY(8px) scale(0.98);
    opacity: 0;
  }
  to {
    transform: translateY(0) scale(1);
    opacity: 1;
  }
}

.toast-content {
  white-space: pre-line;
}

/* ========== 全局毛玻璃面板样式 ========== */

/* 下拉框菜单毛玻璃 */
.var-menu__menu.var--box.var-select__menu {
  background: rgba(var(--color-surface-container-rgb, 244, 247, 252), 0.76) !important;
  backdrop-filter: blur(8px) saturate(125%) !important;
  -webkit-backdrop-filter: blur(8px) saturate(125%) !important;
  border: 1px solid var(--color-outline-variant) !important;
  border-radius: 12px !important;
  box-shadow:
    0 2px 8px rgba(15, 23, 42, 0.08),
    0 8px 24px rgba(15, 23, 42, 0.06),
    inset 0 1px 0 rgba(255, 255, 255, 0.7),
    inset 0 -1px 0 rgba(255, 255, 255, 0.15) !important;
}

html.dark .var-menu__menu.var--box.var-select__menu {
  background: rgba(var(--color-surface-container-rgb, 27, 35, 49), 0.68) !important;
  backdrop-filter: blur(10px) saturate(130%) !important;
  -webkit-backdrop-filter: blur(10px) saturate(130%) !important;
  border: none !important;
  box-shadow:
    0 2px 8px rgba(0, 0, 0, 0.18),
    0 8px 24px rgba(0, 0, 0, 0.14),
    inset 0 1px 0 rgba(255, 255, 255, 0.1),
    inset 0 -1px 0 rgba(255, 255, 255, 0.04) !important;
}

/* var-select 下拉菜单毛玻璃底色 */
.var-menu__menu.var--box:has(.var-select__scroller) {
  background: rgba(var(--color-surface-container-rgb, 244, 247, 252), 0.76) !important;
  background-color: rgba(var(--color-surface-container-rgb, 244, 247, 252), 0.76) !important;
  backdrop-filter: blur(8px) saturate(125%) !important;
  -webkit-backdrop-filter: blur(8px) saturate(125%) !important;
  border: 1px solid var(--color-outline-variant) !important;
  border-radius: 12px !important;
  box-shadow:
    0 2px 4px rgba(15, 23, 42, 0.08),
    0 8px 24px rgba(15, 23, 42, 0.08),
    0 16px 48px rgba(15, 23, 42, 0.06),
    inset 0 1px 0 rgba(255, 255, 255, 0.7),
    inset 0 -1px 0 rgba(255, 255, 255, 0.15) !important;
}

html.dark .var-menu__menu.var--box:has(.var-select__scroller) {
  background: rgba(var(--color-surface-container-rgb, 27, 35, 49), 0.68) !important;
  background-color: rgba(var(--color-surface-container-rgb, 27, 35, 49), 0.68) !important;
  backdrop-filter: blur(10px) saturate(130%) !important;
  -webkit-backdrop-filter: blur(10px) saturate(130%) !important;
  border: none !important;
  box-shadow:
    0 2px 4px rgba(0, 0, 0, 0.12),
    0 8px 24px rgba(0, 0, 0, 0.12),
    0 16px 48px rgba(0, 0, 0, 0.20),
    inset 0 1px 0 rgba(255, 255, 255, 0.1),
    inset 0 -1px 0 rgba(255, 255, 255, 0.04) !important;
}

html.no-glass .var-menu__menu.var--box:has(.var-select__scroller) {
  background: var(--color-surface-container) !important;
  background-color: var(--color-surface-container) !important;
  backdrop-filter: none !important;
  -webkit-backdrop-filter: none !important;
  will-change: auto !important;
  border: none !important;
  border-top: 1px solid var(--color-outline-variant) !important;
  border-bottom: 1px solid var(--color-outline-variant) !important;
  border-radius: 12px !important;
  box-shadow:
    0 2px 4px rgba(0, 0, 0, 0.08),
    0 8px 24px rgba(0, 0, 0, 0.08) !important;
}

html.no-glass.dark .var-menu__menu.var--box:has(.var-select__scroller) {
}

/* var-select 左边缘渐变高光条（暗→亮→暗） */
.var-menu__menu.var--box:has(.var-select__scroller)::before {
  content: '';
  position: absolute;
  top: 0;
  bottom: 0;
  left: 0;
  width: 3px;
  background: linear-gradient(180deg,
    transparent 0%,
    rgba(255, 255, 255, 0.08) 20%,
    rgba(255, 255, 255, 0.5) 50%,
    rgba(255, 255, 255, 0.08) 80%,
    transparent 100%);
  border-radius: 12px 0 0 12px;
  pointer-events: none;
  z-index: 1;
}

/* var-select 右边缘渐变高光条（暗→亮→暗） */
.var-menu__menu.var--box:has(.var-select__scroller)::after {
  content: '';
  position: absolute;
  top: 0;
  bottom: 0;
  right: 0;
  width: 3px;
  background: linear-gradient(180deg,
    transparent 0%,
    rgba(255, 255, 255, 0.08) 20%,
    rgba(255, 255, 255, 0.5) 50%,
    rgba(255, 255, 255, 0.08) 80%,
    transparent 100%);
  border-radius: 0 12px 12px 0;
  pointer-events: none;
  z-index: 1;
}

html.dark .var-menu__menu.var--box:has(.var-select__scroller)::before,
html.dark .var-menu__menu.var--box:has(.var-select__scroller)::after {
  width: 2px;
  background: linear-gradient(180deg,
    transparent 0%,
    rgba(255, 255, 255, 0.06) 20%,
    rgba(255, 255, 255, 0.35) 50%,
    rgba(255, 255, 255, 0.06) 80%,
    transparent 100%);
}

/* 通用 var-menu 毛玻璃（非 select，如配置页「更多」菜单等）
 * 光效与侧栏二级弹窗（.submenu-popup-content）保持同一套「自上而下」的打光：
 *   · 顶边 1px 高光条（::after）
 *   · 1.5px 内发光环，上亮下暗（::before）
 *   · 底部不放任何高光，避免和顶边抢焦点（原先左右各一条 2px 竖高光已移除）
 * 圆角 16px 属于「随尺寸递减」的中间档：侧栏菜单 12px → 下拉菜单 16px → 全局弹窗 20px。
 */
html body .var-menu__menu.var--box:not(:has(.var-select__scroller)),
html body .var-menu__menu.var--box.var-menu--menu-background-color:not(:has(.var-select__scroller)) {
  --menu-background-color: transparent !important;
  background-image: none !important;
  background: rgba(var(--color-surface-container-rgb, 244, 247, 252), 0.76) !important;
  background-color: rgba(var(--color-surface-container-rgb, 244, 247, 252), 0.76) !important;
  backdrop-filter: var(--glass-blur, blur(8px) saturate(125%)) !important;
  -webkit-backdrop-filter: var(--glass-blur, blur(8px) saturate(125%)) !important;
  /* 描边与侧栏二级弹窗取同一变量，保证两块「非居中浮层」边界一致 */
  border: 1px solid var(--color-outline-variant) !important;
  border-radius: 16px !important;
  /* 三层环境阴影保留：下拉菜单没有遮罩压暗，需要比弹窗更强的分离感；
     只保留顶边 inset 高光，底边那 1px 白反光已去掉（光只从上往下打） */
  box-shadow:
    0 2px 4px rgba(15, 23, 42, 0.08),
    0 8px 24px rgba(15, 23, 42, 0.08),
    0 16px 48px rgba(15, 23, 42, 0.06),
    inset 0 1px 0 rgba(255, 255, 255, 0.7) !important;
}

html.dark body .var-menu__menu.var--box:not(:has(.var-select__scroller)),
html.dark body .var-menu__menu.var--box.var-menu--menu-background-color:not(:has(.var-select__scroller)) {
  background: rgba(var(--color-surface-container-rgb, 27, 35, 49), 0.68) !important;
  background-color: rgba(var(--color-surface-container-rgb, 27, 35, 49), 0.68) !important;
  backdrop-filter: blur(10px) saturate(130%) !important;
  -webkit-backdrop-filter: blur(10px) saturate(130%) !important;
  border: none !important;
  box-shadow:
    0 2px 4px rgba(0, 0, 0, 0.12),
    0 8px 24px rgba(0, 0, 0, 0.12),
    0 16px 48px rgba(0, 0, 0, 0.20),
    inset 0 1px 0 rgba(255, 255, 255, 0.1) !important;
}

/* 通用 var-menu 的高光：与侧栏二级弹窗（.submenu-popup-content）同参，光自上而下
 * 原先这里是左右两条 2px 竖向渐变条 + 底边 1px 白线，方向是「从中间往两边亮」，
 * 和侧栏弹层的「上亮下暗」正好相反；两块浮层并排时（配置页右侧菜单 + 左侧侧栏）
 * 亮边方向不一致，会被看成两套不同的玻璃。这里统一成：
 *   · ::after  顶边 1px 高光条，取全局 --glass-highlight（亮 0.45 / 暗 0.20）
 *   · ::before 1.5px 内发光环，上亮下暗（亮 0.40 → -0.08，暗 0.18 → 0.02）
 *   · 底部与左右两侧不再单独打光
 */
html body .var-menu__menu.var--box:not(:has(.var-select__scroller))::after,
html body .var-menu__menu.var--box.var-menu--menu-background-color:not(:has(.var-select__scroller))::after {
  content: '';
  position: absolute;
  top: 0;
  left: 20%;
  right: 20%;
  height: 1px;
  background: var(--glass-highlight);
  pointer-events: none;
  z-index: 1;
}

html body .var-menu__menu.var--box:not(:has(.var-select__scroller))::before,
html body .var-menu__menu.var--box.var-menu--menu-background-color:not(:has(.var-select__scroller))::before {
  content: '';
  position: absolute;
  inset: 0;
  border-radius: inherit;
  padding: 1.5px;
  /* 与侧栏弹层共用同一支渐变（App.vue :root 的 --glass-panel-ring） */
  background: var(--glass-panel-ring);
  -webkit-mask: linear-gradient(#fff 0 0) content-box, linear-gradient(#fff 0 0);
  -webkit-mask-composite: xor;
  mask-composite: exclude;
  pointer-events: none;
  z-index: 0;
}

/* 折叠面板样式 - 移除高光，更柔和 */
.var-collapse {
  background: transparent !important;
}

.var-collapse-item {
  background: rgba(var(--color-surface-container-rgb, 226, 236, 250), 0.08) !important;
  border: none !important;
  box-shadow: none !important;
}

.var-collapse-item__header {
  background: transparent !important;
  box-shadow: none !important;
}

.var-collapse-item__header::before,
.var-collapse-item__header::after {
  display: none !important;
}

.var-collapse-item__content {
  padding: 8px 16px 16px;
  background: transparent !important;
  border-top: none !important;
}

html.dark .var-collapse-item {
  background: rgba(var(--color-surface-container-rgb, 51, 65, 85), 0.1) !important;
}

/* ========== 性能优化：关闭毛玻璃效果 ========== */
html.no-glass *,
html.no-glass *::before,
html.no-glass *::after {
  backdrop-filter: none !important;
  -webkit-backdrop-filter: none !important;
  will-change: auto !important;
}

/* 关闭毛玻璃后，弹窗/下拉框等透明元素改为实色背景 */
html.no-glass .var-popup__content,
html.no-glass .var-popup__content[var-popup-cover] {
  background: var(--color-surface-container) !important;
}

html.no-glass .var-menu__menu.var--box.var-select__menu {
  background: var(--color-surface-container) !important;
  box-shadow: none !important;
}

html.no-glass .var-popup__overlay {
  background: rgba(0, 0, 0, 0.35) !important;
}

html:not(.dark).no-glass .var-popup__overlay {
  background: rgba(0, 0, 0, 0.12) !important;
}

html.no-glass .var-dialog__overlay {
  background: rgba(0, 0, 0, 0.35) !important;
}

html:not(.dark).no-glass .var-dialog__overlay {
  background: rgba(0, 0, 0, 0.12) !important;
}

/* 关闭毛玻璃后，SideMenu 子菜单弹出框使用实色背景 */
html.no-glass .submenu-popup-content {
  background: var(--color-surface-container) !important;
  box-shadow: 0 8px 32px rgba(0, 0, 0, 0.15) !important;
}
html.dark.no-glass .submenu-popup-content {
  box-shadow: 0 8px 32px rgba(0, 0, 0, 0.4) !important;
}

/* 关闭毛玻璃后，底部导航栏保留渐变透明效果，只去掉 blur */
html.no-glass .bottom-nav,
html.no-glass.dark .bottom-nav {
  background: transparent !important;
}

html.no-glass .bottom-nav::before,
html.no-glass.dark .bottom-nav::before {
  background: var(--color-surface) !important;
  backdrop-filter: none !important;
  -webkit-backdrop-filter: none !important;
  -webkit-mask-image: linear-gradient(
    to top,
    rgba(0, 0, 0, 1) 0%,
    rgba(0, 0, 0, 1) 66%,
    rgba(0, 0, 0, 0) 100%
  );
  mask-image: linear-gradient(
    to top,
    rgba(0, 0, 0, 1) 0%,
    rgba(0, 0, 0, 1) 66%,
    rgba(0, 0, 0, 0) 100%
  );
}

/* 关闭毛玻璃后，popover 使用实色背景 */
html.no-glass .var-popover,
html.no-glass .var-popover__content {
  background: var(--color-surface-container) !important;
  backdrop-filter: none !important;
  -webkit-backdrop-filter: none !important;
}

html.no-glass .var-menu__menu.var--box:not(:has(.var-select__scroller)),
html.no-glass .var-menu__menu.var--box.var-menu--menu-background-color:not(:has(.var-select__scroller)) {
  background: var(--color-surface-container) !important;
  background-color: var(--color-surface-container) !important;
  backdrop-filter: none !important;
  -webkit-backdrop-filter: none !important;
  border: 1px solid var(--color-outline-variant) !important;
  /* 与毛玻璃态保持同一圆角档位（16px），否则开关「性能模式」时圆角会跳变 */
  border-radius: 16px !important;
  box-shadow:
    0 2px 4px rgba(0, 0, 0, 0.08),
    0 8px 24px rgba(0, 0, 0, 0.08),
    0 16px 48px rgba(0, 0, 0, 0.05) !important;
}

/* 关闭毛玻璃后，实色背景不再需要玻璃边缘高光 */
html.no-glass .var-menu__menu.var--box:not(:has(.var-select__scroller))::before,
html.no-glass .var-menu__menu.var--box:not(:has(.var-select__scroller))::after,
html.no-glass .var-menu__menu.var--box.var-menu--menu-background-color:not(:has(.var-select__scroller))::before,
html.no-glass .var-menu__menu.var--box.var-menu--menu-background-color:not(:has(.var-select__scroller))::after {
  display: none !important;
}

/* 关闭毛玻璃后，底部导航子菜单使用实色背景 */
html.no-glass .submenu-popup,
html.no-glass.dark .submenu-popup {
  background: var(--color-surface-container) !important;
}
</style>