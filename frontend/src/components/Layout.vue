<template>
  <div class="layout" :class="{ 'dark': isDark, 'menu-collapsed': isMenuCollapsed, 'is-mobile': isMobile, 'has-submenu-title': isMobile && subMenuLabel }">
      <side-menu
        v-if="!isMobile"
        :active="activeMenu"
        v-model:collapsed="isMenuCollapsed"
        @update:active="handleMenuChange"
        class="side-menu"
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
    </div>
</template>

<script setup>
import SideMenu from './SideMenu.vue'
import BottomNav from './BottomNav.vue'
import { componentMap, filteredMenuTree, setCurrentPlatform } from '../config/menu.js'
import { isDark } from '../config/theme.js'
import { VCONSOLE_ENABLED_KEY } from '../config/storage-keys.js'
import { useI18n } from 'vue-i18n'
import toast from './toast.js'
import api from '../utils/api.js'

const { t } = useI18n()

// 动态导入 Empty 组件，避免与 menu.js 中的动态导入冲突
const Empty = defineAsyncComponent(() => import('../views/Empty.vue'))

const isMobile = ref(window.innerWidth < 768)
const activeMenu = ref('nodes')
const isMenuCollapsed = ref(false)
const fastSettingMode = ref(false)

const handleMenuChange = (key) => {
  activeMenu.value = key
}

// 提供主题状态给子组件
provide('isDark', isDark)
// 提供当前菜单状态给子组件
provide('activeMenu', readonly(activeMenu))
provide('setActiveMenu', handleMenuChange)
provide('fastSettingMode', fastSettingMode)

// 仓库统计信息（下载量 + Stars），由 SideMenu / Settings 消费
const repoStats = reactive({ stars: null, totalDownload: null })
const repoStatsLoading = ref(false)
let repoStatsLoaded = false
let repoStatsRetryTimer = null
let repoStatsRetryCount = 0
const REPO_STATS_RETRY_DELAYS = [3000, 8000, 20000]

const loadRepoStats = async (force = false) => {
  if (repoStatsLoading.value || (repoStatsLoaded && !force)) return
  repoStatsLoading.value = true
  try {
    const { data } = await api.settings.getSysInfo({ keys: 'repo_stars,release_info' })
    if (data) {
      const stars = data.repo_stars?.stars
      if (typeof stars === 'number') repoStats.stars = stars
      const totalDownload = data.release_info?.total_download
      if (typeof totalDownload === 'number') repoStats.totalDownload = totalDownload
      const hasData = (repoStats.stars ?? 0) > 0 || (repoStats.totalDownload ?? 0) > 0
      if (hasData) {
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
    }
  } catch (e) {
    console.error('获取仓库统计信息失败:', e)
  } finally {
    repoStatsLoading.value = false
  }
}

provide('repoStats', readonly(repoStats))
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
  api.settings.getSysInfo({ keys: 'platform' }).then(res => {
    if (res?.data?.platform) {
      setCurrentPlatform(res.data.platform)
    }
  }).catch(() => {})
  // 仓库统计信息：异步加载，不阻塞首屏（后端返回缓存旧值并后台刷新）
  loadRepoStats()
})

onUnmounted(() => {
  window.removeEventListener('resize', handleResizeDebounced)
  clearTimeout(resizeTimer)
  clearTimeout(repoStatsRetryTimer)
})
</script>

<style scoped>
.layout {
  display: flex;
  height: var(--app-height, 100vh);
  background: var(--color-body);
  min-width: 0;
  overflow: hidden;
  padding: var(--safe-area-inset-top, 0px) var(--safe-area-inset-right, 0px) var(--safe-area-inset-bottom, 0px) var(--safe-area-inset-left, 0px);
}

.layout::before {
  content: '';
  position: fixed;
  top: 0;
  left: 0;
  right: 0;
  height: var(--safe-area-inset-top, 0px);
  background: linear-gradient(to bottom, var(--color-body) 60%, transparent 100%);
  pointer-events: none;
  z-index: 9999999;
}

.layout.has-submenu-title::before {
  background: var(--color-body);
}

.side-menu {
  flex-shrink: 0;
  position: fixed;
  left: var(--safe-area-inset-left, 0px);
  top: var(--safe-area-inset-top, 0px);
  height: calc(var(--app-height, 100vh) - var(--safe-area-inset-top, 0px) - var(--safe-area-inset-bottom, 0px));
  z-index: 100;
}

.main-content {
  flex: 1;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  min-width: 0;
  min-height: 0;
  margin-left: 200px;
  transition: margin-left 0.3s ease;
}

.menu-collapsed .main-content {
  margin-left: 72px;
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

.mobile-submenu-title {
  position: sticky;
  top: 0;
  z-index: 10;
  padding: 16px;
  padding-top: calc(var(--safe-area-inset-top, 0px) + 16px);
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
  padding-top: var(--safe-area-inset-top, 0px);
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

/* 媒体查询作为后备 */
@media (max-width: 767px) {
  .layout {
    flex-direction: column;
    height: var(--app-height, 100vh);
    padding: 0;
    position: relative;
  }
  
  .side-menu {
    position: relative;
    width: 100%;
    height: auto;
  }
  
  .main-content {
    width: 100%;
    margin-left: 0;
  }
  
  .content-wrapper {
    overflow-x: hidden;
    overflow-y: auto;
    padding: 0;
    padding-top: var(--safe-area-inset-top, 0px);
    flex: 1;
    min-width: 0;
    min-height: 0;
  }

  .content-wrapper[data-scroll="inner"] {
    overflow: hidden;
  }
}
</style>