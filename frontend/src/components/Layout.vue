<template>
  <div class="layout" :class="{ 'dark': isDark, 'menu-collapsed': isMenuCollapsed, 'is-mobile': isMobile, 'has-submenu-title': isMobile && subMenuLabel }">
      <div v-if="isMobile" class="fnos-custom-header" aria-hidden="true">
        <span class="fnos-custom-brand">{{ t('settings.about.appName') }}</span>
        <span v-if="currentPageLabel" class="fnos-custom-page">{{ currentPageLabel }}</span>
      </div>
      <side-menu
        v-if="!isMobile"
        :active="activeMenu"
        v-model:collapsed="isMenuCollapsed"
        @update:active="handleMenuChange"
      />

      <main class="main-content" :class="{ 'has-bottom-nav': isMobile }">
        <div class="content-wrapper" :data-scroll="scrollMode" :class="{ 'has-submenu-title': isMobile && subMenuLabel }">
          <div v-if="isMobile && subMenuLabel" class="mobile-submenu-title">
            <h2>{{ subMenuLabel }}</h2>
          </div>
          <component :is="currentComponent" />
        </div>
      </main>

      <bottom-nav
        v-if="isMobile"
        :active="activeMenu"
        @update:active="handleMenuChange"
      />

      <!-- 全局任务中心：下载/安装/更新进度跨页可见，不受当前页面卸载影响 -->
      <task-center />

      <!--
        更新提醒已改为菜单「设置」右侧的红点微标（见 SideMenu / BottomNav），
        这里不再渲染底部横条。UpdateNotifyBar 组件保留，供后续其它通知复用。
      -->
    </div>
</template>

<script setup>
import SideMenu from './SideMenu.vue'
import BottomNav from './BottomNav.vue'
import TaskCenter from './TaskCenter.vue'
import { checkUpdates, startUpdateNotifyPolling, stopUpdateNotifyPolling } from '../composables/useUpdateNotify.js'
import { componentMap, filteredMenuTree, setCurrentPlatform } from '../config/menu.js'
import { isDark } from '../config/theme.js'
import { VCONSOLE_ENABLED_KEY, SIDEBAR_COLLAPSED_KEY } from '../config/storage-keys.js'
import { useI18n } from 'vue-i18n'
import toast from './toast.js'
import api from '../utils/api.js'

const { t } = useI18n()

// 动态导入 Empty 组件，避免与 menu.js 中的动态导入冲突
const Empty = defineAsyncComponent(() => import('../views/Empty.vue'))

const isMobile = ref(window.innerWidth < 768)
const activeMenu = ref('nodes')

// 首次渲染前就确定折叠状态：避免先按展开态绘制、挂载后再收起造成首屏抖动。
// 用户已手动设置过则以其为准，否则平板上默认折叠为图标栏。
const SIDEBAR_AUTO_COLLAPSE_WIDTH = 1024
const readInitialCollapsed = () => {
  try {
    const saved = localStorage.getItem(SIDEBAR_COLLAPSED_KEY)
    if (saved !== null) return saved === 'true'
  } catch (e) {
    // 读取失败时按视口宽度决定
  }
  return window.innerWidth < SIDEBAR_AUTO_COLLAPSE_WIDTH
}
const isMenuCollapsed = ref(readInitialCollapsed())
const quickSetupOpen = ref(false)

// 折叠状态只在这里持久化，SideMenu 仅通过 v-model 上报，保持单一数据源
watch(isMenuCollapsed, (val) => {
  try {
    localStorage.setItem(SIDEBAR_COLLAPSED_KEY, String(val))
  } catch (e) {
    // 隐私模式等场景写缓存失败，忽略即可
  }
})

/**
 * 把布局状态同步到 <body> 上的类。
 * toast 等浮层被 teleport 到 body，不在 .layout 子树内，
 * 拿不到 .layout 上定义的 --layout-sidebar-offset，
 * 因此通过 body 类把侧栏宽度暴露成 --global-sidebar-offset 供全局浮层使用。
 */
const syncBodyLayoutClass = () => {
  const body = document.body
  if (!body) return
  body.classList.toggle('is-mobile-layout', isMobile.value)
  body.classList.toggle('sidebar-expanded', !isMobile.value && !isMenuCollapsed.value)
  body.classList.toggle('sidebar-collapsed', !isMobile.value && isMenuCollapsed.value)
}

watch([isMobile, isMenuCollapsed], syncBodyLayoutClass)

const handleMenuChange = (key) => {
  activeMenu.value = key
}

// 提供主题状态给子组件
provide('isDark', isDark)
// 提供当前菜单状态给子组件
provide('activeMenu', readonly(activeMenu))
provide('setActiveMenu', handleMenuChange)
provide('quickSetupOpen', quickSetupOpen)

// 仓库统计信息（下载量 + Stars），由 SideMenu / Settings 消费
const repoStats = reactive({ stars: null, totalDownload: null })
// 应用 release 信息（稳定版/预发布版），供设置页等直接复用，避免重复请求 GitHub
const releaseInfo = ref({})
// 基础版本信息（构建版本 / 内核版本），供设置页首屏直接复用
const versionInfo = reactive({ buildVersion: '', etVersion: '' })
const repoStatsLoading = ref(false)
let repoStatsLoaded = false
let repoStatsRetryTimer = null
let repoStatsRetryCount = 0
const REPO_STATS_RETRY_DELAYS = [3000, 8000, 20000]

const loadRepoStats = async (force = false) => {
  if (repoStatsLoading.value || (repoStatsLoaded && !force)) return
  repoStatsLoading.value = true
  try {
    // 合并请求：同时获取平台信息、仓库统计与更新提醒所需字段，避免重复调用 sys_info
    const { data } = await api.settings.getSysInfo({
      keys: 'platform,repo_stars,release_info,build_version,et_version,update_notify_kernel,update_notify_app_level',
    })
    if (data) {
      if (data.platform) {
        setCurrentPlatform(data.platform)
      }
      if (data.build_version) versionInfo.buildVersion = data.build_version
      if (data.et_version) versionInfo.etVersion = data.et_version
      const stars = data.repo_stars?.stars
      if (typeof stars === 'number') repoStats.stars = stars
      const totalDownload = data.release_info?.total_download
      if (typeof totalDownload === 'number') repoStats.totalDownload = totalDownload
      if (data.release_info && (data.release_info.latest_release?.version || data.release_info.latest_prerelease?.version)) {
        releaseInfo.value = data.release_info
      }
      const hasData = (repoStats.stars ?? 0) > 0 || (repoStats.totalDownload ?? 0) > 0
      const releaseMissing = !data.release_info?.latest_release?.version && !data.release_info?.latest_prerelease?.version
      if (hasData && !releaseMissing) {
        repoStatsLoaded = true
        repoStatsRetryCount = 0
        clearTimeout(repoStatsRetryTimer)
        repoStatsRetryTimer = null
      } else if (!repoStatsRetryTimer && repoStatsRetryCount < REPO_STATS_RETRY_DELAYS.length) {
        // 首次启动后端无缓存时会先返回空值并后台拉取，短延迟后重试一次
        const delay = REPO_STATS_RETRY_DELAYS[repoStatsRetryCount]
        repoStatsRetryCount++
        repoStatsRetryTimer = setTimeout(() => {
          repoStatsRetryTimer = null
          loadRepoStats(true)
        }, delay)
      }
      // 复用本次 sys_info 结果检查更新提醒（不重复请求）
      checkUpdates({ retry: false, scope: 'all', sysInfo: data })
    }
  } catch (e) {
    console.error('获取仓库统计信息失败:', e)
  } finally {
    repoStatsLoading.value = false
  }
}

provide('repoStats', readonly(repoStats))
provide('releaseInfo', readonly(releaseInfo))
provide('versionInfo', readonly(versionInfo))
provide('loadRepoStats', loadRepoStats)

// 缓存已创建的异步组件，避免重复调用 defineAsyncComponent
const asyncComponentCache = {}

const currentComponent = computed(() => {
  const component = componentMap[activeMenu.value]
  if (!component) {
    return Empty
  }
  // 如果是函数（延迟加载），用 defineAsyncComponent 包装
  if (typeof component === 'function') {
    if (!asyncComponentCache[activeMenu.value]) {
      asyncComponentCache[activeMenu.value] = defineAsyncComponent(() => component())
    }
    return asyncComponentCache[activeMenu.value]
  }
  // 核心页面同步组件直接使用
  return component
})

// 扁平化菜单树，用于按 key 查找菜单项
const flattenMenu = (items) => {
  const result = []
  items.forEach(item => {
    result.push(item)
    if (item.children) {
      result.push(...flattenMenu(item.children))
    }
  })
  return result
}
const flatMenus = computed(() => flattenMenu(filteredMenuTree.value))

const topLevelKeys = computed(() => new Set(filteredMenuTree.value.map(m => m.key)))

// 滚动模式：应用型页面由页面内部滚动（inner），其余走外层文档流（page）
const scrollMode = computed(() => {
  const menu = flatMenus.value.find(m => m.key === activeMenu.value)
  return menu?.scrollMode === 'inner' ? 'inner' : 'page'
})

// 移动端二级菜单标题（仅二级菜单时显示）
const subMenuLabel = computed(() => {
  if (topLevelKeys.value.has(activeMenu.value)) return ''
  const menu = flatMenus.value.find(m => m.key === activeMenu.value)
  return menu ? t(menu.label) : ''
})

const currentPageLabel = computed(() => {
  if (subMenuLabel.value) return subMenuLabel.value
  const menu = flatMenus.value.find(m => m.key === activeMenu.value)
  return menu ? t(menu.label) : ''
})

// 从 localStorage 加载 VConsole（动态导入）
const loadVConsole = async () => {
  const vconsoleEnabled = localStorage.getItem(VCONSOLE_ENABLED_KEY)
  if (vconsoleEnabled !== 'true') return

  try {
    const VConsole = await import('vconsole')
    new VConsole.default()
  } catch (error) {
    console.error('加载 VConsole 失败:', error)
    localStorage.setItem(VCONSOLE_ENABLED_KEY, 'false')
    toast.error(t('settings.vconsoleFailed') + '\n' + error.message)
  }
}

const handleResize = () => {
  isMobile.value = window.innerWidth < 768
}

// 防抖：停止调整 150ms 后才执行，避免频繁计算
let resizeTimer;
const handleResizeDebounced = () => {
  clearTimeout(resizeTimer);
  resizeTimer = setTimeout(() => {
    handleResize();
  }, 150);
}

onMounted(() => {
  window.addEventListener('resize', handleResizeDebounced)
  handleResize()
  loadVConsole()
  // 仓库统计信息 + 平台信息 + 更新提醒：统一走一次 sys_info，异步加载不阻塞首屏
  loadRepoStats()
  // 启动定时拉取更新提醒（默认 30 分钟一次 + 切回前台补检），红点据此亮起
  startUpdateNotifyPolling()
  // 同步布局状态到 body，供 teleport 到 body 的浮层（toast 等）避让侧栏
  syncBodyLayoutClass()
})

onUnmounted(() => {
  window.removeEventListener('resize', handleResizeDebounced)
  clearTimeout(resizeTimer)
  clearTimeout(repoStatsRetryTimer)
  stopUpdateNotifyPolling()
  // 清理 body 上的布局标记，避免残留影响其它页面
  document.body?.classList.remove('is-mobile-layout', 'sidebar-expanded', 'sidebar-collapsed')
})
</script>

<style scoped>
.layout {
  display: flex;
  height: var(--app-height, 100vh);
  /* 与 SideMenu 同理：--app-height 滞后时用 100dvh 封顶，避免主内容区越过屏幕底部 */
  max-height: 100dvh;
  background: var(--color-body);
  min-width: 0;
  overflow: hidden;
  padding: calc(var(--safe-area-inset-top, 0px) + var(--fnos-custom-nav-extra-top, 0px)) var(--safe-area-inset-right, 0px) var(--safe-area-inset-bottom, 0px) var(--safe-area-inset-left, 0px);
  /* 侧栏占位宽度：给底部通知条等全局浮层引用，避免盖住侧栏底部入口 */
  --layout-sidebar-offset: var(--sidebar-width, 200px);
}

.layout.menu-collapsed {
  --layout-sidebar-offset: var(--sidebar-width-collapsed, 72px);
}

.layout.is-mobile {
  --layout-sidebar-offset: 0px;
}

/* 顶部状态栏渐变遮罩：只盖住页面内容（含 sticky 标题），
   z-index 必须低于弹窗遮罩（Varlet popup/overlay）和全屏扫码层，
   否则弹窗弹出时状态栏条带不会被一起压暗/模糊，亮色模式下会出现一条生硬的亮带 */
.layout::before {
  content: '';
  position: fixed;
  top: 0;
  left: 0;
  right: 0;
  height: calc(var(--safe-area-inset-top, 0px) + var(--fnos-custom-nav-extra-top, 0px));
  background: linear-gradient(to bottom, var(--color-body) 60%, transparent 100%);
  pointer-events: none;
  z-index: 50;
}

.layout.has-submenu-title::before {
  background: var(--color-body);
}

.main-content {
  flex: 1;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  min-width: 0;
  min-height: 0;
  margin-left: var(--sidebar-width, 200px);
  transition: margin-left 0.3s ease;
}

.menu-collapsed .main-content {
  margin-left: var(--sidebar-width-collapsed, 72px);
}

.main-content.has-bottom-nav {
  /* padding-bottom 移到 .content-wrapper 内部，让内容能滚到导航栏后面 */
}

.content-wrapper {
  flex: 1;
  min-width: 0;
  min-height: 0;
  overflow-x: hidden;
  overflow-y: auto;
  padding: 16px;
}

/* 移动端样式 - 使用类名控制 */
.layout.is-mobile {
  flex-direction: column;
  height: var(--app-height, 100vh);
  padding: 0;
  /* 作为底部导航/弹出层的定位基准，使它们锚定在真实可见视口内 */
  position: relative;
}

.layout.is-mobile .main-content {
  width: 100%;
  margin-left: 0;
}

/* 飞牛 App custom 容器：在顶部预留带左侧显示品牌与当前页面名，与右上角胶囊菜单对齐 */
.fnos-custom-header {
  display: none;
}

.fnos-custom-brand {
  flex-shrink: 0;
  font-size: 17px;
  font-weight: 600;
  color: var(--color-on-surface);
  letter-spacing: 0.2px;
}

.fnos-custom-page {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 13px;
  color: var(--color-text-secondary);
}

.fnos-custom-page::before {
  content: '·';
  margin-right: 6px;
  color: var(--color-text-disabled);
}

.mobile-submenu-title {
  position: sticky;
  top: 0;
  z-index: 10;
  padding: 16px;
  padding-top: calc(var(--safe-area-inset-top, 0px) + var(--fnos-custom-nav-extra-top, 0px) + 16px);
  text-align: center;
  background: linear-gradient(to bottom, var(--color-body) 0%, var(--color-body) 65%, transparent 100%);
}

.mobile-submenu-title h2 {
  margin: 0;
  color: var(--color-on-surface);
}

.layout.is-mobile .content-wrapper {
  overflow-x: hidden;
  overflow-y: auto;
  padding: 0;
  padding-top: calc(var(--safe-area-inset-top, 0px) + var(--fnos-custom-nav-extra-top, 0px));
  flex: 1;
  min-width: 0;
  min-height: 0;
}

/* 应用型页面（Nodes / Config）：外层只做裁剪容器，滚动交给页面内部，
   避免工具栏与底部导航被内容撑高后一起滚出屏幕 */
.content-wrapper[data-scroll="inner"] {
  overflow: hidden;
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
}

.layout.is-mobile .content-wrapper[data-scroll="inner"] {
  overflow: hidden;
}

.layout.is-mobile .content-wrapper.has-submenu-title {
  padding-top: 0;
}
</style>

<style>
/* 不能写在 scoped 的 :global() 里：Vue 会把后续选择器错误编译到 html 上，
   导致 html 变成 flex/absolute/pointer-events:none，整个页面布局和点击失效 */
html.fnos-custom-nav .layout.is-mobile .fnos-custom-header {
  display: flex;
  align-items: center;
  gap: 6px;
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  height: calc(var(--safe-area-inset-top, 0px) + var(--fnos-custom-nav-extra-top, 0px));
  padding: var(--safe-area-inset-top, 0px) 120px 0 16px;
  box-sizing: border-box;
  pointer-events: none;
  z-index: 60;
  line-height: 1;
}

/* 顶栏毛玻璃背景：顶部不透明，向下渐隐，避免滚动文字透出 */
html.fnos-custom-nav .layout.is-mobile .fnos-custom-header::before {
  content: '';
  position: absolute;
  inset: 0 0 -20px 0;
  z-index: -1;
  background: rgba(var(--color-body-rgb, 244, 245, 248), 0.80);
  backdrop-filter: blur(24px) saturate(160%);
  -webkit-backdrop-filter: blur(24px) saturate(160%);
  -webkit-mask-image: linear-gradient(
    to bottom,
    rgba(0, 0, 0, 1) 0%,
    rgba(0, 0, 0, 1) 70%,
    rgba(0, 0, 0, 0.82) 80%,
    rgba(0, 0, 0, 0.5) 89%,
    rgba(0, 0, 0, 0.18) 95%,
    rgba(0, 0, 0, 0) 100%
  );
  mask-image: linear-gradient(
    to bottom,
    rgba(0, 0, 0, 1) 0%,
    rgba(0, 0, 0, 1) 70%,
    rgba(0, 0, 0, 0.82) 80%,
    rgba(0, 0, 0, 0.5) 89%,
    rgba(0, 0, 0, 0.18) 95%,
    rgba(0, 0, 0, 0) 100%
  );
  pointer-events: none;
}

/* custom 模式下关闭原来的半透明渐变遮罩，改由顶栏自身处理 */
html.fnos-custom-nav .layout.is-mobile::before {
  display: none;
}

/* 二级页面 sticky 标题在自定义顶栏下方也使用毛玻璃渐隐背景 */
html.fnos-custom-nav .layout.is-mobile .mobile-submenu-title {
  background: transparent;
  isolation: isolate;
}

html.fnos-custom-nav .layout.is-mobile .mobile-submenu-title::before {
  content: '';
  position: absolute;
  inset: 0 0 -18px 0;
  z-index: -1;
  background: rgba(var(--color-body-rgb, 244, 245, 248), 0.80);
  backdrop-filter: blur(24px) saturate(160%);
  -webkit-backdrop-filter: blur(24px) saturate(160%);
  -webkit-mask-image: linear-gradient(
    to bottom,
    rgba(0, 0, 0, 1) 0%,
    rgba(0, 0, 0, 1) 78%,
    rgba(0, 0, 0, 0.82) 86%,
    rgba(0, 0, 0, 0.5) 93%,
    rgba(0, 0, 0, 0.18) 97%,
    rgba(0, 0, 0, 0) 100%
  );
  mask-image: linear-gradient(
    to bottom,
    rgba(0, 0, 0, 1) 0%,
    rgba(0, 0, 0, 1) 78%,
    rgba(0, 0, 0, 0.82) 86%,
    rgba(0, 0, 0, 0.5) 93%,
    rgba(0, 0, 0, 0.18) 97%,
    rgba(0, 0, 0, 0) 100%
  );
  pointer-events: none;
}

/* 关闭毛玻璃效果时去掉 blur，改为从页面底色到透明的渐变 */
html.fnos-custom-nav.no-glass .layout.is-mobile .fnos-custom-header::before,
html.fnos-custom-nav.no-glass .layout.is-mobile .mobile-submenu-title::before {
  backdrop-filter: none;
  -webkit-backdrop-filter: none;
  -webkit-mask-image: none;
  mask-image: none;
  z-index: -1;
}

html.fnos-custom-nav.no-glass .layout.is-mobile .fnos-custom-header::before {
  inset: 0 0 -20px 0;
  background: linear-gradient(
    to bottom,
    rgba(var(--color-body-rgb, 244, 245, 248), 1) 0%,
    rgba(var(--color-body-rgb, 244, 245, 248), 1) 70%,
    rgba(var(--color-body-rgb, 244, 245, 248), 0.82) 80%,
    rgba(var(--color-body-rgb, 244, 245, 248), 0.5) 89%,
    rgba(var(--color-body-rgb, 244, 245, 248), 0.18) 95%,
    rgba(var(--color-body-rgb, 244, 245, 248), 0) 100%
  );
}

html.fnos-custom-nav.no-glass .layout.is-mobile .mobile-submenu-title::before {
  inset: 0 0 -18px 0;
  background: linear-gradient(
    to bottom,
    rgba(var(--color-body-rgb, 244, 245, 248), 1) 0%,
    rgba(var(--color-body-rgb, 244, 245, 248), 1) 78%,
    rgba(var(--color-body-rgb, 244, 245, 248), 0.82) 86%,
    rgba(var(--color-body-rgb, 244, 245, 248), 0.5) 93%,
    rgba(var(--color-body-rgb, 244, 245, 248), 0.18) 97%,
    rgba(var(--color-body-rgb, 244, 245, 248), 0) 100%
  );
}
</style>