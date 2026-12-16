<template>
  <div
    class="bottom-nav"
    :class="{ 'dark': isDark }"
    role="tablist"
    :aria-label="$t('menu.navigation')"
  >
    <div 
      v-for="item in filteredMenuTree" 
      :key="item.key"
      class="nav-item"
      :class="{ active: currentActive === item.key }"
      role="tab"
      :tabindex="currentActive === item.key ? 0 : -1"
      :aria-selected="currentActive === item.key"
      :aria-label="$t(item.label)"
      @click="handleNavClick(item)"
      @keydown.enter.prevent="handleNavClick(item)"
      @keydown.space.prevent="handleNavClick(item)"
      @keydown="onNavKeydown($event, item)"
    >
      <!-- Varlet 内置图标 -->
      <span class="nav-icon-box" aria-hidden="true">
        <var-icon v-if="isVarletIcon(item.icon)" :name="item.icon" :size="24" />
        <!-- SVG 图标 (@mdi/js 或 @mdi/light-js) -->
        <svg-icon
          v-else-if="isSvgIcon(item.icon)"
          type="mdi"
          :path="getIconPath(item.icon)"
          width="24"
          height="24"
        />
        <!-- 图片图标 -->
        <img v-else-if="isImageIcon(item.icon)" :src="item.icon" class="nav-icon" />
      </span>
      <span class="nav-label">{{ $t(item.label) }}</span>
      <!-- 红点微标：仅在「设置」项有新版本提醒时显示 -->
      <span
        v-if="hasUpdateBadge && item.key === UPDATE_BADGE_MENU_KEY"
        class="update-badge"
        :aria-label="$t('settings.updateBadgeTip')"
      ></span>
    </div>
  </div>
  
  <!-- 子菜单弹窗 - 动态适配任何有子菜单的项 -->
  <var-popup 
    v-model:show="showSubMenu" 
    position="bottom"
    :safe-area="false"
    :teleport="false"
  >
    <div class="submenu-popup">
      <div class="popup-title">{{ $t(currentSubMenuTitle) }}</div>
      <div 
        v-for="item in currentSubMenus" 
        :key="item.key"
        class="popup-item"
        :class="{ active: active === item.key }"
        @click="handleSubMenuClick(item.key)"
      >
        <!-- Varlet 内置图标 -->
        <var-icon v-if="isVarletIcon(item.icon)" :name="item.icon" size="20" />
        <!-- SVG 图标 (@mdi/js 或 @mdi/light-js) -->
        <svg-icon
          v-else-if="isSvgIcon(item.icon)"
          type="mdi"
          :path="getIconPath(item.icon)"
          width="20"
          height="20"
        />
        <!-- 图片图标 -->
        <img v-else-if="isImageIcon(item.icon)" :src="item.icon" class="popup-icon" />
        <span>{{ $t(item.label) }}</span>
      </div>
    </div>
  </var-popup>
</template>

<script setup>
import { filteredMenuTree, UPDATE_BADGE_MENU_KEY } from '../config/menu.js'
import { hasUpdateBadge } from '../composables/useUpdateNotify.js'
import SvgIcon from '@jamescoyle/vue-icon'
import { isVarletIcon, isImageIcon, isSvgIcon, getIconPath } from '../utils/iconHelper.js'
import { vibrate } from '../utils/haptic.js'

const props = defineProps({
  active: String
})

const emit = defineEmits(['update:active'])

// 注入主题状态
const isDark = inject('isDark', ref(false))

// 获取父菜单key
const getParentMenuKey = (key) => {
  if (key?.startsWith('softwares-') && key !== 'software') {
    return 'software'
  }
  return key
}

const currentActive = ref('nodes')
const showSubMenu = ref(false)
const currentSubMenus = ref([])
const currentSubMenuTitle = ref('')
const currentParentKey = ref('')

// 同步外部 active
watch(() => props.active, (val) => {
  currentActive.value = getParentMenuKey(val) || 'nodes'
}, { immediate: true })

const handleNavClick = (menu) => {
  vibrate()
  // 如果有子菜单，显示弹窗
  if (menu?.children && menu.children.length > 0) {
    currentSubMenus.value = menu.children
    currentSubMenuTitle.value = menu.label
    currentParentKey.value = menu.key
    showSubMenu.value = true
  } else {
    currentActive.value = menu.key
    emit('update:active', menu.key)
  }
}

// 方向键在 tab 间移动焦点（WAI-ARIA tablist 的键盘惯例）
const onNavKeydown = (event, menu) => {
  const keys = ['ArrowLeft', 'ArrowRight', 'Home', 'End']
  if (!keys.includes(event.key)) return
  event.preventDefault()

  const items = [...event.currentTarget.parentElement.querySelectorAll('.nav-item')]
  const index = items.indexOf(event.currentTarget)
  if (index < 0) return

  let nextIndex
  if (event.key === 'Home') nextIndex = 0
  else if (event.key === 'End') nextIndex = items.length - 1
  else nextIndex = (index + (event.key === 'ArrowRight' ? 1 : -1) + items.length) % items.length

  const next = items[nextIndex]
  // 让目标 tab 成为唯一可 Tab 键聚焦项，再移动焦点
  items.forEach(el => el.setAttribute('tabindex', '-1'))
  next.setAttribute('tabindex', '0')
  next.focus()
}

const handleSubMenuClick = (key) => {
  vibrate()
  showSubMenu.value = false
  currentActive.value = currentParentKey.value
  emit('update:active', key)
}
</script>

<style scoped>
.bottom-nav {
  position: absolute;
  bottom: 0;
  left: 0;
  right: 0;
  height: calc(64px + var(--safe-area-inset-bottom, 0px));
  padding-bottom: var(--safe-area-inset-bottom, 0px);
  background: transparent;
  display: flex;
  justify-content: space-around;
  align-items: center;
  z-index: 100;
}

/* 毛玻璃层
   通透感来自「高模糊 + 高饱和」而非降低不透明度：
   blur 抹掉背景细节只留色块，saturate 让透出的颜色更饱满，
   这样既有通透感，文字对比度又不会掉。
   底部保留较高不透明度、顶部渐隐，兼顾可读性与内容延伸感。 */
.bottom-nav::before {
  content: '';
  position: absolute;
  inset: 0;
  z-index: -1;
  background: rgba(var(--color-surface-rgb, 255, 255, 255), 0.70);
  backdrop-filter: blur(40px) saturate(200%);
  -webkit-backdrop-filter: blur(40px) saturate(200%);
  -webkit-mask-image: linear-gradient(
    to top,
    rgba(0, 0, 0, 1) 0%,
    rgba(0, 0, 0, 1) 82%,
    rgba(0, 0, 0, 0) 100%
  );
  mask-image: linear-gradient(
    to top,
    rgba(0, 0, 0, 1) 0%,
    rgba(0, 0, 0, 1) 55%,
    rgba(0, 0, 0, 0.9) 66%,
    rgba(0, 0, 0, 0) 100%
  );
}

/* 深色主题适配 */
.bottom-nav.dark {
  background: transparent;
}
.bottom-nav.dark::before {
  background: rgba(var(--color-surface-rgb, 30, 30, 30), 0.68);
}

/* 关闭毛玻璃：改用实色，避免没有虚化衬托时背景透出杂乱 */
html.no-glass .bottom-nav::before {
  background: var(--color-surface);
  backdrop-filter: none;
  -webkit-backdrop-filter: none;
}

html.no-glass .bottom-nav.dark::before {
  background: var(--color-surface);
}

.nav-item {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 4px;
  padding: 8px 16px;
  cursor: pointer;
  color: var(--color-on-surface-variant);
  transition: color 0.2s ease;
  /* 独立层叠上下文：让选中光晕（z-index: -1）压在图标与文字之下 */
  isolation: isolate;
}

/* ---------- 选中态：极淡主题色光晕 ----------
   之前用「背景色」做光晕，在亮色下几乎与背景同色（亮度差仅 0.0018），
   只能靠加描边补救 —— 那圈描边就是难看的圆环。改用主题色但把透明度压到很低：
   低透明度不会混出灰紫（脏），配合大半径扩散，选中感来自「一片柔光」而非「一个圆」。
   不设任何 border / box-shadow，避免出现可见的硬边界。 */
.nav-icon-box {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  flex-shrink: 0;
}

.nav-item::before {
  content: '';
  position: absolute;
  left: 50%;
  top: 50%;
  width: 72px;
  height: 72px;
  border-radius: 50%;
  background: radial-gradient(
    circle closest-side,
    rgba(var(--color-primary-rgb, 37, 99, 235), 0.16) 0%,
    rgba(var(--color-primary-rgb, 37, 99, 235), 0.10) 34%,
    rgba(var(--color-primary-rgb, 37, 99, 235), 0.04) 60%,
    rgba(var(--color-primary-rgb, 37, 99, 235), 0) 100%
  );
  opacity: 0;
  transform: translate(-50%, -50%) scale(0.6);
  transition:
    opacity 0.26s ease,
    transform 0.34s cubic-bezier(0.22, 1, 0.36, 1);
  pointer-events: none;
  z-index: -1;
}

.nav-item.active::before {
  opacity: 1;
  transform: translate(-50%, -50%) scale(1);
}

/* 暗色背景上低透明度彩色更不明显，适当提高一点强度 */
html.dark .nav-item::before {
  background: radial-gradient(
    circle closest-side,
    rgba(var(--color-primary-rgb, 96, 165, 250), 0.22) 0%,
    rgba(var(--color-primary-rgb, 96, 165, 250), 0.13) 34%,
    rgba(var(--color-primary-rgb, 96, 165, 250), 0.05) 60%,
    rgba(var(--color-primary-rgb, 96, 165, 250), 0) 100%
  );
}

/* 关闭毛玻璃时没有虚化衬托，略降强度避免显得发糊 */
html.no-glass .nav-item::before {
  background: radial-gradient(
    circle closest-side,
    rgba(var(--color-primary-rgb, 37, 99, 235), 0.13) 0%,
    rgba(var(--color-primary-rgb, 37, 99, 235), 0.08) 36%,
    rgba(var(--color-primary-rgb, 37, 99, 235), 0) 100%
  );
}

html.no-glass.dark .nav-item::before {
  background: radial-gradient(
    circle closest-side,
    rgba(var(--color-primary-rgb, 96, 165, 250), 0.18) 0%,
    rgba(var(--color-primary-rgb, 96, 165, 250), 0.10) 36%,
    rgba(var(--color-primary-rgb, 96, 165, 250), 0) 100%
  );
}

@media (prefers-reduced-motion: reduce) {
  .nav-item::before {
    transition: opacity 0.2s ease;
    transform: translate(-50%, -50%);
  }
  .nav-item.active::before {
    transform: translate(-50%, -50%);
  }
}

/* ---------- 更新提醒红点微标 ---------- */
.update-badge {
  position: absolute;
  top: 6px;
  right: 12px;
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--color-danger);
  box-shadow: 0 0 0 2px var(--color-surface);
  animation: update-badge-pulse 2s ease-in-out infinite;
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

/* 选中项文字/图标用 --color-primary-readable：
   该变量由主题层保证与背景对比度 >= 4.5，避免自定义暗色在深色背景上看不清 */
.nav-item.active {
  color: var(--color-primary-readable, var(--color-primary));
}

/* 键盘焦点环：仅键盘导航时出现，不干扰鼠标/触摸操作 */
.nav-item:focus-visible {
  outline: 2px solid var(--color-primary-readable, var(--color-primary));
  outline-offset: 2px;
  border-radius: 16px;
}

.nav-label {
  font-size: 12px;
  font-weight: 500;
}

.nav-icon {
  width: 24px;
  height: 24px;
  object-fit: contain;
}

.submenu-popup {
  padding: 16px;
  padding-bottom: calc(16px + var(--safe-area-inset-bottom, 0px));
  max-height: calc(var(--app-height, 100vh) - 40px - var(--safe-area-inset-bottom, 0px));
  overflow-y: auto;
  overscroll-behavior: contain;
  -webkit-overflow-scrolling: touch;
  /* 不再自绘玻璃：玻璃与边缘光统一由外层 var-popup__content 提供，
     否则这层低不透明度背景会盖住 popup 的顶部高光，且与页面其他弹窗质感不一致 */
  background: transparent;
  border-radius: 20px 20px 0 0;
}

.popup-title {
  font-size: 16px;
  font-weight: 700;
  margin-bottom: 16px;
  color: var(--color-on-surface);
  text-align: center;
}

.popup-item {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 14px 16px;
  border-radius: 8px;
  cursor: pointer;
  color: var(--color-on-surface);
  transition: all 0.2s;
  position: relative;
  margin-bottom: 2px;
}

.popup-item:hover {
  background: rgba(0, 0, 0, 0.04);
  box-shadow: inset 0 1px 0 rgba(0, 0, 0, 0.04);
}

html.dark .popup-item:hover {
  background: rgba(255, 255, 255, 0.1);
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.08);
}

/* 渐变分割线 */
.popup-item:not(:last-child)::after {
  content: '';
  position: absolute;
  bottom: -1px;
  left: 16px;
  right: 16px;
  height: 1px;
  background: linear-gradient(
    90deg,
    transparent,
    rgba(0, 0, 0, 0.08) 20%,
    rgba(0, 0, 0, 0.08) 80%,
    transparent
  );
  pointer-events: none;
}

html.dark .popup-item:not(:last-child)::after {
  background: linear-gradient(
    90deg,
    transparent,
    rgba(255, 255, 255, 0.1) 20%,
    rgba(255, 255, 255, 0.1) 80%,
    transparent
  );
}

/* 触摸按压反馈 */
.popup-item:active {
  background: rgba(0, 0, 0, 0.08);
  transition: background 0.05s;
}

html.dark .popup-item:active {
  background: rgba(255, 255, 255, 0.15);
}

.popup-item.active {
  background: radial-gradient(
    ellipse 80% 80% at 50% 50%,
    rgba(var(--color-primary-rgb, 37, 99, 235), 0.18) 0%,
    transparent 70%
  );
  color: var(--color-primary);
  box-shadow: inset 0 0 0 1px rgba(var(--color-primary-rgb, 37, 99, 235), 0.15);
}

html.dark .popup-item.active {
  background: radial-gradient(
    ellipse 80% 80% at 50% 50%,
    rgba(var(--color-primary-rgb, 96, 165, 250), 0.35) 0%,
    transparent 70%
  );
  box-shadow: inset 0 0 0 1px rgba(var(--color-primary-rgb, 96, 165, 250), 0.35);
}

/* Active 项左侧发光指示条 */
.popup-item.active::before {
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

.popup-icon {
  width: 20px;
  height: 20px;
  object-fit: contain;
}
</style>