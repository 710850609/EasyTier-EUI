<template>
  <div ref="sideMenuRef" class="side-menu" :class="{ collapsed: isCollapsed }" @click="closeAll">
    <div class="logo">
      <div v-if="!isCollapsed" class="logo-brand">
        <span class="logo-text">{{ $t('settings.about.appName') }}</span>
      </div>
      <app-logo v-if="isCollapsed" class="logo-img" :size="32" :alt="$t('settings.about.appName')" />
      <var-button
        class="collapse-btn"
        text
        round
        :size="isCollapsed ? 'small' : 'mini'"
        @click="toggleCollapse"
      >
        <var-icon :name="isCollapsed ? 'menu-right' : 'menu-left'" />
      </var-button>
    </div>

    <div class="menu-list" @scroll="closeSubmenu">
      <template v-for="menu in filteredMenuTree" :key="menu.key">
        <!-- 有子菜单的项 -->
        <div v-if="menu.children" class="menu-group">
          <div
            class="menu-item"
            :class="{ 'section-active': isSectionActive(menu), 'has-children': isCollapsed }"
            :title="isCollapsed ? $t(menu.label) : undefined"
            @click.stop="isCollapsed ? showSubmenuPopup(menu, $event) : toggleExpand(menu.key)"
          >
            <!-- Varlet 内置图标 -->
            <var-icon v-if="isVarletIcon(menu.icon)" :name="menu.icon" class="menu-icon" />
            <!-- SVG 图标 (@mdi/js 或 @mdi/light-js) -->
            <svg-icon
              v-else-if="isSvgIcon(menu.icon)"
              type="mdi"
              :path="getIconPath(menu.icon)"
              class="menu-icon"
              width="24"
              height="24"
            />
            <!-- 图片图标 -->
            <img v-else-if="isImageIcon(menu.icon)" :src="menu.icon" class="menu-icon" />
            <span v-if="!isCollapsed" class="menu-title">{{ $t(menu.label) }}</span>
            <var-icon
              v-if="!isCollapsed"
              name="chevron-down"
              class="expand-icon"
              :class="{ expanded: expandedKeys.includes(menu.key) }"
            />
          </div>

          <div v-if="!isCollapsed && expandedKeys.includes(menu.key)" class="sub-menu-list">
            <div
              v-for="child in menu.children"
              :key="child.key"
              class="sub-menu-item"
              :class="{ active: active === child.key }"
              @click="handleClick(child.key)"
            >
              <!-- Varlet 内置图标 -->
              <var-icon v-if="isVarletIcon(child.icon)" :name="child.icon" size="18" />
              <!-- SVG 图标 (@mdi/js 或 @mdi/light-js) -->
              <svg-icon
                v-else-if="isSvgIcon(child.icon)"
                type="mdi"
                :path="getIconPath(child.icon)"
                width="18"
                height="18"
              />
              <!-- 图片图标 -->
              <img v-else-if="isImageIcon(child.icon)" :src="child.icon" class="submenu-icon" />
              <span>{{ $t(child.label) }}</span>
            </div>
          </div>
        </div>

        <!-- 无子菜单的项 -->
        <div
          v-else
          class="menu-item"
          :class="{ active: active === menu.key }"
          :title="isCollapsed ? $t(menu.label) : undefined"
          @click="handleClick(menu.key)"
        >
          <!-- Varlet 内置图标 -->
          <var-icon v-if="isVarletIcon(menu.icon)" :name="menu.icon" class="menu-icon" />
          <!-- SVG 图标 (@mdi/js 或 @mdi/light-js) -->
          <svg-icon
            v-else-if="isSvgIcon(menu.icon)"
            type="mdi"
            :path="getIconPath(menu.icon)"
            class="menu-icon"
            width="24"
            height="24"
          />
          <!-- 图片图标 -->
          <img v-else-if="isImageIcon(menu.icon)" :src="menu.icon" class="menu-icon" />
          <span v-if="!isCollapsed" class="menu-title">{{ $t(menu.label) }}</span>
          <!-- 红点微标：仅在「设置」项有新版本提醒时显示（折叠态吸附在图标右上角） -->
          <span
            v-if="hasUpdateBadge && menu.key === UPDATE_BADGE_MENU_KEY"
            class="update-badge"
            :class="{ collapsed: isCollapsed }"
            :aria-label="$t('settings.updateBadgeTip')"
          ></span>
        </div>
      </template>
    </div>

    <!-- 底部操作入口：展开态上排操作（反馈/赞赏）、下排数据（下载量/Stars）；折叠态收进「…」浮层 -->
    <div class="repo-stats" :class="{ collapsed: isCollapsed }">
      <template v-if="!isCollapsed">
        <div class="stats-grid">
          <div class="stat-cell cell-feedback">
            <help-tip
              trigger="hover"
              placement="top"
              :content="$t('menu.repoStats.feedbackTip')"
            >
              <div class="stat-item stat-feedback" @click="openFeedback">
                <var-icon name="message-text-outline" class="stat-icon" size="15" />
                <span class="stat-label">{{ $t('menu.repoStats.feedback') }}</span>
              </div>
            </help-tip>
          </div>
          <div class="stat-cell cell-reward">
            <help-tip
              trigger="hover"
              placement="top"
              :content="$t('menu.repoStats.rewardTip')"
            >
              <div class="stat-item stat-reward" @click="showReward = true">
                <var-icon name="thumb-up-outline" class="stat-icon" size="15" />
                <span class="stat-label">{{ $t('menu.repoStats.reward') }}</span>
              </div>
            </help-tip>
          </div>
          <div class="stat-cell cell-download">
            <help-tip
              v-if="downloadText"
              trigger="hover"
              placement="top"
              :content="$t('menu.repoStats.downloadTip', { count: downloadFullText })"
            >
              <div class="stat-item stat-download">
                <svg-icon type="mdi" :path="mdilDownload" size="15" class="stat-icon" />
                <span class="stat-value">{{ downloadText }}</span>
              </div>
            </help-tip>
          </div>
          <div class="stat-cell cell-stars">
            <help-tip
              v-if="starsText"
              trigger="hover"
              placement="top"
              :content="$t('menu.repoStats.starsTip', { count: starsFullText })"
            >
              <div class="stat-item stat-stars" @click="openRepo">
                <var-icon name="star-outline" class="stat-icon" size="15" />
                <span class="stat-value">{{ starsText }}</span>
              </div>
            </help-tip>
          </div>
        </div>
      </template>

      <div
        v-else
        class="stat-item stat-more"
        :class="{ 'is-open': footerMenuOpen }"
        role="button"
        tabindex="0"
        :aria-label="$t('menu.repoStats.more')"
        :aria-expanded="footerMenuOpen"
        @click.stop="toggleFooterMenu"
        @keydown.enter.prevent="toggleFooterMenu"
        @keydown.space.prevent="toggleFooterMenu"
        @mouseenter="openFooterMenuByHover"
        @mouseleave="scheduleFooterMenuClose"
      >
        <svg-icon type="mdi" :path="mdilDotsHorizontal" class="stat-icon" size="18" />
      </div>
    </div>

    <!-- 微信赞赏码弹窗 -->
    <reward-dialog v-model:show="showReward" />

    <!-- 折叠态「更多」浮层 -->
    <Transition name="submenu">
      <div v-if="footerMenuOpen">
        <div
          class="footer-menu-overlay"
          :class="{ 'is-passive': !footerMenuPinned }"
          @click="closeFooterMenu"
        ></div>
        <div
          class="submenu-popup-content footer-menu-panel"
          @mouseenter="cancelFooterMenuClose"
          @mouseleave="scheduleFooterMenuClose"
        >
          <div class="footer-menu-title">{{ $t('menu.repoStats.more') }}</div>
          <div class="footer-menu-item" @click="onFooterAction(openFeedback)">
            <var-icon name="message-text-outline" class="fm-icon" size="16" />
            <span class="fm-label">{{ $t('menu.repoStats.feedback') }}</span>
          </div>
          <div class="footer-menu-item" @click="onFooterAction(showRewardDialog)">
            <var-icon name="thumb-up-outline" class="fm-icon" size="16" />
            <span class="fm-label">{{ $t('menu.repoStats.reward') }}</span>
          </div>
          <div class="footer-menu-item" @click="onFooterAction(openRepo)">
            <var-icon name="star-outline" class="fm-icon" size="16" />
            <span class="fm-label">{{ $t('menu.repoStats.stars') }}</span>
            <span class="fm-value">{{ starsFullText || '—' }}</span>
          </div>
          <div class="footer-menu-item" @click="onFooterAction(openReleases)">
            <svg-icon type="mdi" :path="mdilDownload" size="16" class="fm-icon" />
            <span class="fm-label">{{ $t('menu.repoStats.download') }}</span>
            <span class="fm-value">{{ downloadFullText || '—' }}</span>
          </div>
        </div>
      </div>
    </Transition>

    <!-- 收缩状态下的子菜单弹出框 -->
    <Transition name="submenu">
      <div v-if="submenuPopup.show">
        <!-- 透明遮罩层，点击关闭 -->
        <div class="submenu-overlay" @click="closeSubmenu"></div>
        <!-- 弹出框内容 -->
        <div
          class="submenu-popup-wrapper"
          :style="submenuPopupWrapperStyle"
        >
          <div
            ref="submenuContentRef"
            class="submenu-popup-content"
            :style="submenuPopupContentStyle"
            @click.stop
          >
            <div class="submenu-popup-title">{{ $t(submenuPopup.menu?.label) }}</div>
            <div
              v-for="child in submenuPopup.menu?.children"
              :key="child.key"
              class="submenu-popup-item"
              :class="{ active: active === child.key }"
              @click="handleSubmenuClick(child.key)"
            >
              <!-- Varlet 内置图标 -->
              <var-icon v-if="isVarletIcon(child.icon)" :name="child.icon" size="18" />
              <!-- SVG 图标 (@mdi/js 或 @mdi/light-js) -->
              <svg-icon
                v-else-if="isSvgIcon(child.icon)"
                type="mdi"
                :path="getIconPath(child.icon)"
                width="18"
                height="18"
              />
              <!-- 图片图标 -->
              <img v-else-if="isImageIcon(child.icon)" :src="child.icon" class="submenu-icon" />
              <span>{{ $t(child.label) }}</span>
            </div>
          </div>
        </div>
      </div>
    </Transition>
  </div>
</template>

<script setup>
import { filteredMenuTree, UPDATE_BADGE_MENU_KEY } from '../config/menu.js'
import { hasUpdateBadge } from '../composables/useUpdateNotify.js'
import SvgIcon from '@jamescoyle/vue-icon'
import AppLogo from './AppLogo.vue'
import { mdilDownload, mdilDotsHorizontal } from '@mdi/light-js'
import RewardDialog from './RewardDialog.vue'
import HelpTip from './HelpTip.vue'
import { isVarletIcon, isImageIcon, isSvgIcon, getIconPath } from '../utils/iconHelper.js'
import { useI18n } from 'vue-i18n'

const props = defineProps({
  active: String,
  collapsed: Boolean
})

const emit = defineEmits(['update:active', 'update:collapsed'])

const { locale } = useI18n()

const repoStats = inject('repoStats', null)

const LOCALE_TAG_MAP = {
  zh: 'zh-CN',
  zhtw: 'zh-TW',
  en: 'en-US',
  de: 'de-DE',
  fr: 'fr-FR',
  ja: 'ja-JP'
}

const formatCount = (value) => {
  if (typeof value !== 'number' || value <= 0) return ''
  try {
    return new Intl.NumberFormat(LOCALE_TAG_MAP[locale.value] || 'zh-CN', {
      notation: 'compact',
      maximumFractionDigits: 1
    }).format(value)
  } catch (e) {
    return String(value)
  }
}

const formatFullCount = (value) => {
  if (typeof value !== 'number' || value <= 0) return ''
  try {
    return new Intl.NumberFormat(LOCALE_TAG_MAP[locale.value] || 'zh-CN').format(value)
  } catch (e) {
    return String(value)
  }
}

const downloadText = computed(() => formatCount(repoStats?.totalDownload))
const downloadFullText = computed(() => formatFullCount(repoStats?.totalDownload))
const starsText = computed(() => formatCount(repoStats?.stars))
const starsFullText = computed(() => formatFullCount(repoStats?.stars))

const openRepo = () => {
  window.open('https://github.com/710850609/EasyTier-EUI', '_blank')
}

const openReleases = () => {
  window.open('https://github.com/710850609/EasyTier-EUI/releases', '_blank')
}

const openFeedback = () => {
  window.open('https://github.com/710850609/EasyTier-EUI/issues/new?template=bug_report.yml', '_blank')
}

// 微信赞赏码弹窗
const showReward = ref(false)

const expandedKeys = ref([])
const isCollapsed = ref(props.collapsed || false)

// 折叠态「更多」浮层
const footerMenuOpen = ref(false)
// 两种打开方式要区分对待：
//   · 点击 / 键盘打开 = 常驻，只有点遮罩、选项、Esc 才关
//   · hover 打开 = 临时，指针移开就收回（否则鼠标划过底部就弹出一堆面板）
const footerMenuPinned = ref(false)
// 关闭延时：按钮与面板之间有 8px 间隙，指针斜着穿过去时会短暂离开按钮，
// 留出一点缓冲再关，避免「刚移到面板上就消失」
const FOOTER_MENU_CLOSE_DELAY = 160
let footerMenuCloseTimer = null

const clearFooterMenuCloseTimer = () => {
  if (footerMenuCloseTimer) {
    clearTimeout(footerMenuCloseTimer)
    footerMenuCloseTimer = null
  }
}

const closeFooterMenu = () => {
  clearFooterMenuCloseTimer()
  footerMenuPinned.value = false
  footerMenuOpen.value = false
}

// 入口 hover 打开：与子菜单浮层互斥，避免两层浮层叠在一起。
// 只在真正的指针设备上启用——触屏上 mouseenter 会紧跟 click 一起发，
// 面板刚出现就会被落到遮罩上的那次点击收回去，变成一闪而过。
const canOpenByHover = () =>
  typeof window.matchMedia === 'function' &&
  window.matchMedia('(hover: hover) and (pointer: fine)').matches

const openFooterMenuByHover = () => {
  if (!canOpenByHover()) return
  clearFooterMenuCloseTimer()
  if (footerMenuOpen.value) return
  closeSubmenu()
  footerMenuPinned.value = false
  footerMenuOpen.value = true
}

// 指针离开按钮或面板：延时收回（常驻状态不自动关）
const scheduleFooterMenuClose = () => {
  if (!footerMenuOpen.value || footerMenuPinned.value) return
  clearFooterMenuCloseTimer()
  footerMenuCloseTimer = setTimeout(() => {
    footerMenuOpen.value = false
    footerMenuCloseTimer = null
  }, FOOTER_MENU_CLOSE_DELAY)
}

const cancelFooterMenuClose = () => clearFooterMenuCloseTimer()

const showRewardDialog = () => {
  showReward.value = true
}

const onFooterAction = (action) => {
  closeFooterMenu()
  action()
}

// 折叠态「更多」入口：与子菜单浮层互斥，避免两层浮层叠在一起。
// hover 已经把它打开时，这一次点击按「确认」处理（转成常驻）而不是关闭——
// 否则会出现「鼠标一停上去、再点一下反而没了」的怪异手感。
const toggleFooterMenu = () => {
  clearFooterMenuCloseTimer()
  if (footerMenuOpen.value) {
    if (!footerMenuPinned.value) {
      footerMenuPinned.value = true
      return
    }
    closeFooterMenu()
    return
  }
  closeSubmenu()
  footerMenuPinned.value = true
  footerMenuOpen.value = true
}

// 子菜单弹出框状态
const SUBMENU_MARGIN = 12
const submenuPopup = ref({
  show: false,
  menu: null,
  top: 0,
  maxHeight: 0,
  // 内容完整放进视口时为 false，直接隐藏滚动条（避免亚像素舍入产生多余滚动条）
  scrollable: false
})

const submenuContentRef = ref(null)

// 侧栏根元素：弹层以它为定位参照（侧栏高度按 --app-height 计算，始终等于可视高度），
// 避免用 position: fixed + bottom 相对「布局视口」定位而在手机「电脑模式」下溢出屏幕
const sideMenuRef = ref(null)

const submenuPopupWrapperStyle = computed(() => ({
  top: `${submenuPopup.value.top}px`
}))

const submenuPopupContentStyle = computed(() => ({
  maxHeight: `${submenuPopup.value.maxHeight}px`,
  overflowY: submenuPopup.value.scrollable ? 'auto' : 'hidden'
}))

const closeSubmenu = () => {
  submenuPopup.value.show = false
}

const closeAll = () => {
  closeSubmenu()
  closeFooterMenu()
}

const onGlobalKeydown = (event) => {
  if (event.key === 'Escape') closeAll()
}

// 显示子菜单弹出框：再次点击同一入口收起。
// 定位策略：让第一个子选项与入口图标垂直居中对齐——鼠标从入口向右平移即可直接落入第一个选项；
// 同时整体钳制在可视区域内，内容放不下时用满可用高度并允许内部滚动。
//
// 坐标基准用侧栏根元素 .side-menu 的矩形：它的高度按 --app-height（可视视口）计算，
// 始终等于真实可见区域。手机浏览器「电脑模式」下布局视口比可视视口高，
// 若用 position: fixed + 视口坐标，弹窗会算到屏幕外。
const showSubmenuPopup = async (menu, event) => {
  if (submenuPopup.value.show && submenuPopup.value.menu?.key === menu.key) {
    closeSubmenu()
    return
  }
  const triggerRect = event.currentTarget.getBoundingClientRect()
  const menuRect = sideMenuRef.value?.getBoundingClientRect()
  const originTop = menuRect?.top ?? 0
  const originHeight = menuRect?.height ?? window.innerHeight
  closeFooterMenu()

  // 入口相对侧栏的纵向偏移
  const triggerTop = triggerRect.top - originTop
  const triggerCenter = triggerTop + triggerRect.height / 2
  const maxAvailable = Math.max(0, originHeight - SUBMENU_MARGIN * 2)

  // 首帧：先按入口位置渲染，最大高度用可用高度兜底，避免首帧抖动
  submenuPopup.value = {
    show: true,
    menu,
    top: Math.max(SUBMENU_MARGIN, Math.min(triggerTop, originHeight - SUBMENU_MARGIN)),
    maxHeight: maxAvailable
  }

  await nextTick()

  // scrollHeight 是内容完整高度（不受 max-height 裁剪），用它判断是否真的放不下
  const contentH = submenuContentRef.value?.scrollHeight || 0
  if (!contentH) return

  const naturalH = Math.min(contentH, maxAvailable)

  // 量出第一个子选项中心相对弹窗顶部的偏移，再反推弹窗顶部位置
  const contentRect = submenuContentRef.value?.getBoundingClientRect()
  const firstItemRect = submenuContentRef.value?.querySelector('.submenu-popup-item')?.getBoundingClientRect()
  const firstItemCenter = contentRect && firstItemRect
    ? firstItemRect.top + firstItemRect.height / 2 - contentRect.top
    : naturalH / 2
  const desiredTop = triggerCenter - firstItemCenter

  // 钳制在可视区域内；内容放不下时贴顶并允许内部滚动
  const maxTop = Math.max(SUBMENU_MARGIN, originHeight - SUBMENU_MARGIN - naturalH)
  const top = Math.min(maxTop, Math.max(SUBMENU_MARGIN, desiredTop))

  submenuPopup.value = {
    show: true,
    menu,
    top,
    maxHeight: naturalH,
    // 内容被裁剪时才允许滚动
    scrollable: contentH > naturalH
  }
}

// 处理子菜单点击
const handleSubmenuClick = (key) => {
  closeSubmenu()
  handleClick(key)
}

// 分组内包含当前页面时，仅点亮文字/图标，不整行填充，避免与子项双重高亮
const isSectionActive = (menu) => !!menu.children && !!props.active?.startsWith(menu.key)

// 折叠状态由 Layout 统一持久化（首屏即正确），这里只做双向同步
watch(() => props.collapsed, (val) => {
  isCollapsed.value = val
})

onMounted(() => {
  window.addEventListener('keydown', onGlobalKeydown)
})

onUnmounted(() => {
  window.removeEventListener('keydown', onGlobalKeydown)
  clearFooterMenuCloseTimer()
})

const toggleCollapse = () => {
  closeAll()
  isCollapsed.value = !isCollapsed.value
  emit('update:collapsed', isCollapsed.value)
}

// 监听 active 变化，自动展开所属分组（不依赖 key 前缀，避免 "software" / "softwares-*" 这类命名踩坑）
watch(() => props.active, (val) => {
  if (!val) return
  const parent = filteredMenuTree.value.find(menu => menu.children?.some(child => child.key === val))
  if (parent && !expandedKeys.value.includes(parent.key)) {
    expandedKeys.value.push(parent.key)
  }
}, { immediate: true })

const toggleExpand = (key) => {
  const index = expandedKeys.value.indexOf(key)
  if (index > -1) {
    expandedKeys.value.splice(index, 1)
  } else {
    expandedKeys.value.push(key)
  }
}

const handleClick = (key) => {
  emit('update:active', key)
}
</script>

<style scoped>
.side-menu {
  /* 底部操作区高度：右侧分割线终点等依赖该高度的样式共用同一基准 */
  --sidebar-footer-h: 64px;
  position: fixed;
  left: var(--safe-area-inset-left, 0px);
  top: var(--safe-area-inset-top, 0px);
  z-index: 100;
  height: calc(
    var(--app-height, 100vh) - var(--safe-area-inset-top, 0px) - var(--safe-area-inset-bottom, 0px)
  );
  /* 双保险：--app-height 由 JS 维护，进出全屏的瞬间可能滞后而偏大。
     这里再用 100dvh（随可视视口实时变化，不依赖 JS）封顶，
     保证侧栏永远不越过屏幕底部，底部“更多”入口不会被挤出可视区。
     不支持 dvh 的旧内核会忽略该行，退回上面的 --app-height 行为。 */
  max-height: calc(
    100dvh - var(--safe-area-inset-top, 0px) - var(--safe-area-inset-bottom, 0px)
  );
  width: var(--sidebar-width, 200px);
  flex-shrink: 0;
  background: var(--color-surface);
  display: flex;
  flex-direction: column;
  transition: width 0.3s ease;
}

/* 右侧分割线：贯穿菜单区，首尾渐隐，使折叠按钮压在连续线上而非线头上 */
.side-menu::after {
  content: '';
  position: absolute;
  top: 0;
  right: 0;
  bottom: var(--sidebar-footer-h);
  width: 1px;
  pointer-events: none;
  background: linear-gradient(
    180deg,
    transparent 0,
    var(--color-outline-variant) 32px,
    var(--color-outline-variant) calc(100% - 20px),
    transparent 100%
  );
}

.side-menu.collapsed {
  width: var(--sidebar-width-collapsed, 72px);
}

.logo {
  padding: 0 20px;
  height: calc(var(--toolbar-offset, 16px) + var(--toolbar-height, 68px));
  display: flex;
  align-items: center;
  justify-content: center;
  position: relative;
  flex-shrink: 0;
}

/* 底部分割线：左端渐隐，右端实线并与右侧竖线相接，与 PageToolbar 分割线语言一致 */
.logo::after {
  content: '';
  position: absolute;
  left: 0;
  right: 0;
  bottom: 0;
  height: 1px;
  pointer-events: none;
  background: linear-gradient(
    90deg,
    transparent 0,
    var(--color-outline-variant) 24%,
    var(--color-outline-variant) 100%
  );
}

.side-menu.collapsed .logo {
  padding: 0 12px;
}

/* 折叠按钮：圆心略偏左，让旋钮大部分落在侧栏内、小部分探出分割线 */
.collapse-btn {
  position: absolute;
  right: -8px;
  bottom: -14px;
  width: 28px;
  height: 28px;
  min-width: 28px;
  padding: 0;
  border-radius: 50%;
  background: var(--color-surface);
  border: 1px solid var(--color-outline-variant);
  box-shadow: 0 1px 4px rgba(15, 23, 42, 0.16);
  color: var(--color-primary);
  z-index: 2;
}

html.dark .collapse-btn {
  box-shadow: 0 1px 4px rgba(0, 0, 0, 0.55);
}

.collapse-btn:hover {
  background: var(--color-surface-container-high);
  border-color: var(--color-outline);
}

.collapse-btn :deep(.var-icon) {
  font-size: 18px;
}

.logo-brand {
  position: absolute;
  left: 20px;
  right: 20px;
  top: 50%;
  transform: translateY(-50%);
  display: flex;
  justify-content: center;
  pointer-events: none;
}

.logo-text {
  display: block;
  min-width: 0;
  font-size: 20px;
  font-weight: 500;
  color: var(--color-primary);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.logo-img {
  width: 32px;
  height: 32px;
  flex-shrink: 0;
}

.menu-list {
  flex: 1;
  overflow-y: auto;
  overflow-x: hidden;
  padding: 8px;
  /* 滚动条样式由 App.vue 全局统一（8px + 延迟隐藏） */
}

.repo-stats {
  position: relative;
  flex-shrink: 0;
  height: var(--sidebar-footer-h);
  display: flex;
  flex-direction: column;
  justify-content: center;
  gap: 2px;
  padding: 4px 10px 6px;
  overflow: hidden;
}

/* 与菜单区分隔的细线，让底栏视觉上更"落地" */
.repo-stats::before {
  content: '';
  position: absolute;
  top: 0;
  left: 10px;
  right: 10px;
  height: 1px;
  background: var(--color-outline-variant);
  opacity: 0.6;
}

.repo-stats.collapsed {
  padding: 0;
  align-items: center;
}

/* 2×2 网格：同列图标左缘对齐，整体居中 */
.stats-grid {
  display: grid;
  grid-template-columns: max-content max-content;
  justify-content: center;
  align-items: center;
  column-gap: 30px;
  row-gap: 2px;
}

.stat-cell {
  display: flex;
  align-items: center;
  min-width: 0;
}

.cell-feedback {
  grid-area: 1 / 1;
}

.cell-reward {
  grid-area: 1 / 2;
}

.cell-download {
  grid-area: 2 / 1;
}

.cell-stars {
  grid-area: 2 / 2;
}

.stat-cell :deep(.help-tip-trigger) {
  display: inline-flex;
  justify-content: flex-start;
}

.stat-item {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 4px 6px;
  min-width: 0;
  border-radius: 8px;
  cursor: pointer;
  color: var(--color-on-surface-variant);
  transition: background 0.2s, color 0.2s;
  user-select: none;
}

.stat-item:hover {
  background: var(--color-surface-container-highest);
}

.stat-icon {
  flex-shrink: 0;
  opacity: 0.8;
}

.stat-label {
  font-size: 12px;
  font-weight: 500;
  line-height: 1;
  white-space: nowrap;
}

.stat-value {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  font-size: 12px;
  font-weight: 500;
  line-height: 1;
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}

/* 下载量只做展示，不暗示可点击 */
.stat-download {
  cursor: default;
}

.stat-download:hover {
  background: transparent;
}

/* 通用 hover：反馈、Stars、赞赏三个入口统一主题色点亮 */
.stat-item:is(.stat-feedback, .stat-stars, .stat-reward):hover {
  color: var(--color-primary);
}

.stat-item:is(.stat-feedback, .stat-stars, .stat-reward):hover .stat-icon {
  opacity: 1;
}

/* 折叠态「更多」入口：常显主题色，悬浮/展开时加重 */
.stat-more {
  justify-content: center;
  color: var(--color-primary);
}

.stat-more .stat-icon {
  opacity: 0.7;
}

.stat-more:hover,
.stat-more.is-open {
  background: var(--color-primary-container);
  color: var(--color-on-primary-container);
}

.stat-more:hover .stat-icon,
.stat-more.is-open .stat-icon {
  opacity: 1;
}

.menu-item {
  position: relative;
  display: flex;
  align-items: center;
  padding: 12px 16px;
  margin-bottom: 4px;
  border-radius: 8px;
  cursor: pointer;
  transition: all 0.2s;
  color: var(--color-on-surface);
  overflow: hidden;
}

.side-menu.collapsed .menu-item {
  padding: 12px;
  justify-content: center;
}

.side-menu.collapsed .menu-icon {
  margin-right: 0;
}

/* 折叠态纯图标栏：有子菜单的项在右侧垂直居中放一个小右箭头，表示点击会弹出二级菜单；
   与图标中心线对齐，和「设置」右上角的更新提醒红点区分开 */
.side-menu.collapsed .menu-item.has-children::after {
  content: '';
  position: absolute;
  right: 8px;
  top: 50%;
  width: 5px;
  height: 5px;
  border-right: 1.5px solid currentColor;
  border-bottom: 1.5px solid currentColor;
  transform: translateY(-50%) rotate(-45deg);
  opacity: 0.55;
  pointer-events: none;
}
.menu-item:hover {
  background: var(--color-surface-container-highest);
}

.menu-item.active {
  background: var(--color-primary-container);
  color: var(--color-on-primary-container);
}

/* 分组内包含当前页面：只点亮文字与图标，填充交给子项 */
.menu-item.section-active {
  color: var(--color-primary);
}

.menu-item.section-active .menu-icon {
  color: var(--color-primary);
}

/* 折叠态看不到子项，由分组本身承担"当前页"的填充高亮 */
.side-menu.collapsed .menu-item.section-active {
  background: var(--color-primary-container);
  color: var(--color-on-primary-container);
}

.menu-icon {
  flex-shrink: 0;
  margin-right: 12px;
  color: var(--color-on-surface-variant);
}

.menu-item.active .menu-icon {
  color: var(--color-on-primary-container);
}

.menu-title {
  flex: 1;
  min-width: 0;
  font-size: 14px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.expand-icon {
  flex-shrink: 0;
  transition: transform 0.2s;
  color: var(--color-on-surface-variant);
}

.expand-icon.expanded {
  transform: rotate(180deg);
}

/* ---------- 更新提醒红点微标 ---------- */
/* 展开态：贴在菜单文字右侧；折叠态：吸附在图标右上角 */
.update-badge {
  flex-shrink: 0;
  width: 8px;
  height: 8px;
  margin-left: 6px;
  border-radius: 50%;
  background: var(--color-danger);
  box-shadow: 0 0 0 2px var(--color-surface);
  animation: update-badge-pulse 2s ease-in-out infinite;
}

.update-badge.collapsed {
  position: absolute;
  top: 8px;
  right: 10px;
  margin-left: 0;
}

@keyframes update-badge-pulse {
  0%, 100% {
    opacity: 1;
    transform: scale(1);
  }
  50% {
    opacity: 0.55;
    transform: scale(0.88);
  }
}

@media (prefers-reduced-motion: reduce) {
  .update-badge {
    animation: none;
  }
}

.menu-group {
  margin-bottom: 4px;
}

.sub-menu-list {
  padding-left: 8px;
}

.sub-menu-item {
  display: flex;
  align-items: center;
  padding: 10px 16px 10px 40px;
  border-radius: 8px;
  cursor: pointer;
  transition: all 0.2s;
  color: var(--color-on-surface-variant);
  font-size: 13px;
  gap: 8px;
}

.sub-menu-item:hover {
  background: var(--color-surface-container-highest);
}

.sub-menu-item.active {
  background: var(--color-primary-container);
  color: var(--color-on-primary-container);
}

/* 子菜单弹出框样式 */
/* 遮罩只负责「点击关闭」，不做背景模糊：
   全屏 backdrop-filter 会把整页糊掉、丢失上下文，且是移动端/WebView 的主要卡顿来源。
   弹窗本体仍保留玻璃质感（见 .submenu-popup-content）。 */
.submenu-overlay {
  position: fixed;
  inset: 0;
  z-index: 99;
  background: radial-gradient(
    ellipse 60% 50% at 0% 50%,
    rgba(0, 0, 0, 0.06) 0%,
    transparent 70%
  );
}

html.dark .submenu-overlay {
  background: radial-gradient(
    ellipse 60% 50% at 0% 50%,
    rgba(0, 0, 0, 0.18) 0%,
    transparent 70%
  );
}

/* 弹窗以侧栏为定位参照（见 showSubmenuPopup）：
   侧栏高度按 --app-height 计算，始终等于真实可视高度，
   因此不受手机「电脑模式」下布局视口高于可视视口的影响。 */
.submenu-popup-wrapper {
  position: absolute;
  left: 100%;
  z-index: 100;
}

.submenu-popup-content {
  position: relative;
  overflow-x: hidden;
  overflow-y: auto;
  overscroll-behavior: contain;
  /* 滚动条样式由 App.vue 全局统一（8px + 延迟隐藏） */
  /* 玻璃质感（亮色）：
     与全局弹出层（App.vue 的 .var-popup__content，覆盖上/下/左/右/中五个方向）保持一致：
       · 底色 alpha 0.76、底色变量同为 --color-surface-container-rgb
       · 模糊直接取 --glass-blur（= blur(8px) saturate(125%)），不再单独用 6px
       · 阴影与全局基础环境阴影同参（0 4px 24px），避免同一层级的浮层阴影深浅不一
     只是面板尺寸小，圆角仍收在 12px（全局弹窗为 20px），见下方说明。 */
  background: rgba(var(--color-surface-container-rgb, 244, 247, 252), 0.76);
  backdrop-filter: var(--glass-blur, blur(8px) saturate(125%));
  -webkit-backdrop-filter: var(--glass-blur, blur(8px) saturate(125%));
  will-change: backdrop-filter;
  /* 圆角按尺寸递减，而不是全站一个值：
       全局弹窗（320–600px 宽）20px → 工具栏下拉菜单（约 200–260px）16px → 本面板（180–220px）12px。
     同一个 20px 放到这里会占到宽度的 10%，四角像被切掉一块；而内部菜单项是 8px，
     容器 12px 正好维持「外框比内件圆角大一级」的层级感。
     所以这里的 12px 是有意为之，不要为了"和弹窗一致"改回 20px。 */
  border-radius: 12px;
  padding: 12px;
  margin-left: 8px;
  min-width: 180px;
  /* 亮色面板与白卡对比仅 1.07:1，需要细边框勾出边界（与面板 1.31:1） */
  border: 1px solid var(--color-outline-variant);
  /* 只保留顶边 1px 白高光（inset 0 1px）。
     原先还有一条 inset 0 -1px 的底边白反光：面板左下角紧贴侧栏投影，
     底下是暗的、底边却压着一条亮线，圆角处看起来像「角上有一块高光」，
     与「光自上而下」的方向也矛盾，这里直接去掉。 */
  box-shadow:
    0 4px 24px rgba(15, 23, 42, 0.10),
    inset 0 1px 0 rgba(255, 255, 255, 0.7);
}

html.dark .submenu-popup-content {
  /* 暗色：画布 #090c12 与容器 #1b2331 差值大（18,23,31），0.68 即可压住亮色内容（文字 6.34:1）；
     模糊/阴影与全局弹出层的暗色参数对齐（blur 10px、0 8px 40px）。
     暗色面板与画布已有亮度差，靠阴影即可，不加边框。 */
  background: rgba(var(--color-surface-container-rgb, 27, 35, 49), 0.68);
  backdrop-filter: blur(10px) saturate(130%);
  -webkit-backdrop-filter: blur(10px) saturate(130%);
  border: none;
  box-shadow:
    0 8px 40px rgba(0, 0, 0, 0.3),
    inset 0 1px 0 rgba(255, 255, 255, 0.1);
}

/* 关闭毛玻璃后改用实色（全局 no-glass 已移除 blur，这里补上底色回退） */
html.no-glass .submenu-popup-content {
  background: var(--color-surface-container);
}

html.no-glass .submenu-popup-content::after,
html.no-glass .submenu-popup-content::before {
  display: none;
}

/* 顶部高光条：直接复用全局 --glass-highlight（亮 0.45 / 暗 0.2），
   与 .var-popup__content::after 用同一支渐变，不再单独写一套更弱的 0.3/0.15 */
.submenu-popup-content::after {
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

/* 内发光边框：与全局 .var-popup__content::before 同参（1.5px 环、上亮下暗），
   渐变取自全局 --glass-panel-ring，亮/暗自适应，不再各写一份 */
.submenu-popup-content::before {
  content: '';
  position: absolute;
  inset: 0;
  border-radius: inherit;
  padding: 1.5px;
  background: var(--glass-panel-ring);
  -webkit-mask: linear-gradient(#fff 0 0) content-box, linear-gradient(#fff 0 0);
  -webkit-mask-composite: xor;
  mask-composite: exclude;
  pointer-events: none;
  z-index: 0;
}

/* 子菜单弹出过渡动画 */
.submenu-enter-active,
.submenu-leave-active {
  transition: opacity 0.2s ease;
}
.submenu-enter-active .submenu-overlay,
.submenu-leave-active .submenu-overlay {
  transition: opacity 0.2s ease;
}
.submenu-enter-active .submenu-popup-content,
.submenu-leave-active .submenu-popup-content {
  transition: opacity 0.2s ease 0.2s, transform 0.2s ease 0.2s;
}
.submenu-enter-from,
.submenu-leave-to {
  opacity: 0;
}
.submenu-enter-from .submenu-overlay,
.submenu-leave-to .submenu-overlay {
  opacity: 0;
}
.submenu-enter-from .submenu-popup-content,
.submenu-leave-to .submenu-popup-content {
  opacity: 0;
  transform: translateX(-12px);
}

.submenu-popup-title {
  font-size: 14px;
  font-weight: 700;
  color: var(--color-on-surface);
  padding: 8px 12px;
  border-bottom: 1px solid var(--color-outline);
  margin-bottom: 8px;
}

.submenu-popup-item {
  display: flex;
  align-items: center;
  padding: 10px 12px;
  border-radius: 8px;
  cursor: pointer;
  transition: all 0.2s;
  color: var(--color-on-surface);
  font-size: 13px;
  gap: 10px;
  position: relative;
  margin-bottom: 2px;
}

.submenu-popup-item:hover {
  background: rgba(0, 0, 0, 0.04);
  box-shadow: inset 0 1px 0 rgba(0, 0, 0, 0.04);
}

html.dark .submenu-popup-item:hover {
  background: rgba(255, 255, 255, 0.1);
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.08);
}

/* 渐变分割线 */
.submenu-popup-item:not(:last-child)::after {
  content: '';
  position: absolute;
  bottom: -1px;
  left: 12px;
  right: 12px;
  height: 1px;
  background: var(--divider-gradient);
  pointer-events: none;
}

/* 触摸按压反馈 */
.submenu-popup-item:active {
  background: rgba(0, 0, 0, 0.08);
  transition: background 0.05s;
}

html.dark .submenu-popup-item:active {
  background: rgba(255, 255, 255, 0.12);
}

.submenu-popup-item.active {
  background: radial-gradient(
    ellipse 80% 80% at 50% 50%,
    rgba(var(--color-primary-rgb, 37, 99, 235), 0.22) 0%,
    transparent 70%
  );
  color: var(--color-on-primary-container);
  box-shadow: inset 0 0 0 1px rgba(var(--color-primary-rgb, 37, 99, 235), 0.2);
}

html.dark .submenu-popup-item.active {
  background: radial-gradient(
    ellipse 80% 80% at 50% 50%,
    rgba(var(--color-primary-rgb, 96, 165, 250), 0.28) 0%,
    transparent 70%
  );
  box-shadow: inset 0 0 0 1px rgba(var(--color-primary-rgb, 96, 165, 250), 0.28);
}

/* Active 项左侧发光指示条 */
.submenu-popup-item.active::before {
  content: '';
  position: absolute;
  left: 4px;
  top: 50%;
  transform: translateY(-50%);
  width: 3px;
  height: 60%;
  border-radius: 2px;
  background: var(--color-primary);
  box-shadow: 0 0 8px rgba(var(--color-primary-rgb, 37, 99, 235), 0.5);
  pointer-events: none;
  z-index: 2;
}

.submenu-icon {
  width: 18px;
  height: 18px;
}

/* ---------- 折叠态「更多」浮层 ---------- */
.footer-menu-overlay {
  position: fixed;
  inset: 0;
  z-index: 101;
  background: transparent;
}

/* Hover 临时展开时遮罩不拦截指针：
   否则遮罩（z-index 101）盖住侧栏（100）后，指针一移动就落到遮罩上，
   按钮立刻收到 mouseleave → 面板刚弹出就被自己关掉。
   常驻态（点击打开）才启用遮罩接管"点外面关闭"。 */
.footer-menu-overlay.is-passive {
  pointer-events: none;
}

/* 复用子菜单弹层的玻璃质感。
   定位相对 .side-menu（position: fixed，高度自适应且始终可见），而不是相对视口：
   手机浏览器「电脑模式」下布局视口远高于可视视口，用 bottom 相对视口定位会溢出屏幕。
   .side-menu 已设 position: fixed，这里用 absolute 即可稳定跟随。 */
.footer-menu-panel {
  position: absolute;
  /* 底边距：按钮在底栏内垂直居中（半高 32px）、图标半高 13px，再加 8px 间距，
     得到按钮上沿基准 53px；最后整体压到 1/2（≈26px），
     面板底边落在「更多」按钮中心线略偏下，视觉上贴住按钮而不是悬在半空。 */
  --footer-menu-bottom: calc((var(--sidebar-footer-h, 64px) / 2 + 13px + 8px) * 0.5);
  left: calc(100% + 8px);
  bottom: var(--footer-menu-bottom);
  z-index: 102;
  margin-left: 0;
  /* 与 .submenu-popup-content 保持同一内边距和最小宽度，两个浮层视觉一致 */
  padding: 12px;
  min-width: 180px;
  /* 高度不超过按钮上方的可用空间，超出时内部滚动，保证永远不越出可视区域 */
  max-height: calc(100% - var(--footer-menu-bottom) - 12px);
  overflow-y: auto;
}

/* 标题样式与 .submenu-popup-title（应用二级菜单）保持一致，
   避免「更多」浮层标题比另一个浮层显得小一号 */
.footer-menu-title {
  padding: 8px 12px;
  margin-bottom: 8px;
  border-bottom: 1px solid var(--color-outline);
  font-size: 14px;
  font-weight: 700;
  color: var(--color-on-surface);
}

.footer-menu-item {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px 12px;
  margin-bottom: 2px;
  border-radius: 8px;
  cursor: pointer;
  font-size: 13px;
  color: var(--color-on-surface);
  transition: background 0.15s ease;
}

.footer-menu-item:last-child {
  margin-bottom: 0;
}

.footer-menu-item:hover {
  background: rgba(0, 0, 0, 0.05);
}

html.dark .footer-menu-item:hover {
  background: rgba(255, 255, 255, 0.08);
}

.fm-icon {
  flex-shrink: 0;
  color: var(--color-on-surface-variant);
}

.fm-label {
  flex: 1;
  min-width: 0;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.fm-value {
  flex-shrink: 0;
  font-size: 12px;
  color: var(--color-on-surface-variant);
  font-variant-numeric: tabular-nums;
}
</style>