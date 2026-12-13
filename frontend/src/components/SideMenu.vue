<template>
  <div class="side-menu" :class="{ collapsed: isCollapsed }" @click="closeAll">
    <div class="logo">
      <div v-if="!isCollapsed" class="logo-brand">
        <span class="logo-text">{{ $t('settings.about.appName') }}</span>
      </div>
      <img v-if="isCollapsed" class="logo-img" src="/images/logo.png" alt="Logo" />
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
      >
        <svg-icon type="mdi" :path="mdilDotsHorizontal" class="stat-icon" size="18" />
      </div>
    </div>

    <!-- 微信赞赏码弹窗 -->
    <reward-dialog v-model:show="showReward" />

    <!-- 折叠态「更多」浮层 -->
    <Transition name="submenu">
      <div v-if="footerMenuOpen">
        <div class="footer-menu-overlay" @click="footerMenuOpen = false"></div>
        <div class="submenu-popup-content footer-menu-panel">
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
import { filteredMenuTree } from '../config/menu.js'
import SvgIcon from '@jamescoyle/vue-icon'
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

const showRewardDialog = () => {
  showReward.value = true
}

const onFooterAction = (action) => {
  footerMenuOpen.value = false
  action()
}

// 折叠态「更多」入口：与子菜单浮层互斥，避免两层浮层叠在一起
const toggleFooterMenu = () => {
  closeSubmenu()
  footerMenuOpen.value = !footerMenuOpen.value
}

// 子菜单弹出框状态
const SUBMENU_MARGIN = 12
const SUBMENU_MIN_HEIGHT = 160
const submenuPopup = ref({
  show: false,
  menu: null,
  top: 0,
  maxHeight: 0
})

const submenuPopupWrapperStyle = computed(() => ({
  top: `${submenuPopup.value.top}px`
}))

const submenuPopupContentStyle = computed(() => ({
  maxHeight: `${submenuPopup.value.maxHeight}px`
}))

const closeSubmenu = () => {
  submenuPopup.value.show = false
}

const closeAll = () => {
  closeSubmenu()
  footerMenuOpen.value = false
}

const onGlobalKeydown = (event) => {
  if (event.key === 'Escape') closeAll()
}

// 显示子菜单弹出框：再次点击同一入口收起；空间不足时钳制到视口内并允许内部滚动
const showSubmenuPopup = (menu, event) => {
  if (submenuPopup.value.show && submenuPopup.value.menu?.key === menu.key) {
    closeSubmenu()
    return
  }
  const rect = event.currentTarget.getBoundingClientRect()
  const viewportH = window.innerHeight
  footerMenuOpen.value = false
  const top = Math.max(
    SUBMENU_MARGIN,
    Math.min(rect.top, viewportH - SUBMENU_MARGIN - SUBMENU_MIN_HEIGHT)
  )
  submenuPopup.value = {
    show: true,
    menu,
    top,
    maxHeight: Math.max(SUBMENU_MIN_HEIGHT, viewportH - top - SUBMENU_MARGIN)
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
  border-radius: 50%;
  object-fit: cover;
  flex-shrink: 0;
}

.menu-list {
  flex: 1;
  overflow-y: auto;
  overflow-x: hidden;
  padding: 8px;
  scrollbar-width: thin;
  scrollbar-color: var(--color-outline-variant) transparent;
}

.menu-list:hover {
  scrollbar-color: var(--color-outline) transparent;
}

.menu-list::-webkit-scrollbar {
  width: 4px;
}

.menu-list::-webkit-scrollbar-thumb {
  background: var(--color-outline-variant);
  border-radius: 4px;
}

.menu-list:hover::-webkit-scrollbar-thumb {
  background: var(--color-outline);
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

/* 折叠态纯图标栏：有子菜单的项加角标，提示点击会弹出二级菜单 */
.side-menu.collapsed .menu-item.has-children::after {
  content: '';
  position: absolute;
  right: 9px;
  bottom: 9px;
  width: 4px;
  height: 4px;
  border-radius: 50%;
  background: currentColor;
  opacity: 0.5;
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
.submenu-overlay {
  position: fixed;
  top: 0;
  left: calc(var(--safe-area-inset-left, 0px) + var(--sidebar-width-collapsed, 72px));
  right: 0;
  bottom: 0;
  z-index: 99;
  background: radial-gradient(
    ellipse 60% 50% at 0% 50%,
    rgba(0, 0, 0, 0.06) 0%,
    transparent 70%
  );
  backdrop-filter: blur(4px);
  -webkit-backdrop-filter: blur(4px);
}

html.dark .submenu-overlay {
  background: radial-gradient(
    ellipse 60% 50% at 0% 50%,
    rgba(0, 0, 0, 0.35) 0%,
    transparent 70%
  );
}

.submenu-popup-wrapper {
  position: fixed;
  left: calc(var(--safe-area-inset-left, 0px) + var(--sidebar-width-collapsed, 72px));
  z-index: 100;
}

.submenu-popup-content {
  position: relative;
  overflow-x: hidden;
  overflow-y: auto;
  overscroll-behavior: contain;
  scrollbar-width: thin;
  scrollbar-color: var(--color-outline) transparent;
  background: rgba(var(--color-surface-container-rgb, 226, 236, 250), 0.08);
  backdrop-filter: blur(20px) saturate(140%);
  -webkit-backdrop-filter: blur(20px) saturate(140%);
  will-change: backdrop-filter;
  border-radius: 12px;
  padding: 12px;
  margin-left: 8px;
  min-width: 180px;
  border: none;
  box-shadow:
    0 8px 32px rgba(0, 0, 0, 0.10),
    inset 0 1px 0 rgba(255, 255, 255, 0.2);
}

html.dark .submenu-popup-content {
  background: rgba(var(--color-surface-container-rgb, 51, 65, 85), 0.18);
  box-shadow:
    0 8px 32px rgba(0, 0, 0, 0.45),
    inset 0 1px 0 rgba(255, 255, 255, 0.08);
}

/* 顶部高光条 */
.submenu-popup-content::after {
  content: '';
  position: absolute;
  top: 0;
  left: 20%;
  right: 20%;
  height: 1px;
  background: linear-gradient(
    90deg,
    transparent,
    rgba(255, 255, 255, 0.3),
    transparent
  );
  pointer-events: none;
  z-index: 1;
}

html.dark .submenu-popup-content::after {
  background: linear-gradient(
    90deg,
    transparent,
    rgba(255, 255, 255, 0.15),
    transparent
  );
}

/* 内发光边框 */
.submenu-popup-content::before {
  content: '';
  position: absolute;
  inset: 0;
  border-radius: inherit;
  padding: 1px;
  background: linear-gradient(
    180deg,
    rgba(255, 255, 255, 0.25) 0%,
    transparent 50%,
    rgba(255, 255, 255, 0.06) 100%
  );
  -webkit-mask: linear-gradient(#fff 0 0) content-box, linear-gradient(#fff 0 0);
  -webkit-mask-composite: xor;
  mask-composite: exclude;
  pointer-events: none;
  z-index: 0;
}

html.dark .submenu-popup-content::before {
  background: linear-gradient(
    180deg,
    rgba(255, 255, 255, 0.15) 0%,
    transparent 50%,
    rgba(255, 255, 255, 0.04) 100%
  );
}

/* 子菜单弹出过渡动画 */
.submenu-enter-active,
.submenu-leave-active {
  transition: opacity 0.2s ease;
}
.submenu-enter-active .submenu-overlay,
.submenu-leave-active .submenu-overlay {
  transition: opacity 0.2s ease, backdrop-filter 0.2s ease, -webkit-backdrop-filter 0.2s ease;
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
  backdrop-filter: blur(0px);
  -webkit-backdrop-filter: blur(0px);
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
    rgba(59, 130, 246, 0.22) 0%,
    transparent 70%
  );
  color: var(--color-on-primary-container);
  box-shadow: inset 0 0 0 1px rgba(59, 130, 246, 0.2);
}

html.dark .submenu-popup-item.active {
  background: radial-gradient(
    ellipse 80% 80% at 50% 50%,
    rgba(59, 130, 246, 0.28) 0%,
    transparent 70%
  );
  box-shadow: inset 0 0 0 1px rgba(59, 130, 246, 0.28);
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
  background: #3b82f6;
  box-shadow: 0 0 8px rgba(59, 130, 246, 0.5);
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

/* 复用子菜单弹层的玻璃质感，仅覆盖定位与内边距 */
.footer-menu-panel {
  position: fixed;
  left: calc(var(--safe-area-inset-left, 0px) + var(--sidebar-width-collapsed, 72px) + 8px);
  bottom: calc(var(--safe-area-inset-bottom, 0px) + var(--sidebar-footer-h) + 8px);
  z-index: 102;
  margin-left: 0;
  padding: 8px;
  min-width: 176px;
  max-height: min(60vh, 320px);
}

.footer-menu-title {
  padding: 4px 8px 7px;
  margin-bottom: 3px;
  border-bottom: 1px solid var(--color-outline-variant);
  font-size: 12px;
  font-weight: 600;
  color: var(--color-on-surface-variant);
}

.footer-menu-item {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px;
  border-radius: 8px;
  cursor: pointer;
  font-size: 13px;
  color: var(--color-on-surface);
  transition: background 0.15s ease;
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