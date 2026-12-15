<template>
  <div class="bottom-nav" :class="{ 'dark': isDark }">
    <div 
      v-for="item in filteredMenuTree" 
      :key="item.key"
      class="nav-item"
      :class="{ active: currentActive === item.key }"
      @click="handleNavClick(item)"
    >
      <!-- Varlet 内置图标 -->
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

/* 毛玻璃渐变层 - 移动端提高不透明度，减少内容从导航栏透出造成的杂乱 */
.bottom-nav::before {
  content: '';
  position: absolute;
  inset: 0;
  z-index: -1;
  background: rgba(var(--color-surface-rgb, 255, 255, 255), 0.82);
  backdrop-filter: blur(28px);
  -webkit-backdrop-filter: blur(28px);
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
  background: rgba(var(--color-surface-rgb, 30, 30, 30), 0.86);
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
  transition: all 0.2s;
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

.nav-item.active {
  color: var(--color-primary);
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
    rgba(59, 130, 246, 0.18) 0%,
    transparent 70%
  );
  color: var(--color-primary);
  box-shadow: inset 0 0 0 1px rgba(59, 130, 246, 0.15);
}

html.dark .popup-item.active {
  background: radial-gradient(
    ellipse 80% 80% at 50% 50%,
    rgba(59, 130, 246, 0.35) 0%,
    transparent 70%
  );
  box-shadow: inset 0 0 0 1px rgba(59, 130, 246, 0.35);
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
  background: #3b82f6;
  box-shadow: 0 0 8px rgba(59, 130, 246, 0.5);
  pointer-events: none;
  z-index: 2;
}

.popup-icon {
  width: 20px;
  height: 20px;
  object-fit: contain;
}
</style>