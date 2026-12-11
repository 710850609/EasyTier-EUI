<template>
  <div class="side-menu" :class="{ collapsed: isCollapsed }" @click="submenuPopup.show = false">
    <div class="logo">
      <span v-if="!isCollapsed" class="logo-text">{{ $t('settings.about.appName') }}</span>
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

    <div class="menu-list">
      <template v-for="menu in filteredMenuTree" :key="menu.key">
        <!-- 有子菜单的项 -->
        <div v-if="menu.children" class="menu-group">
          <div
            class="menu-item"
            :class="{ active: active?.startsWith(menu.key) }"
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

    <!-- 收缩状态下的子菜单弹出框 -->
    <Transition name="submenu">
      <div v-if="submenuPopup.show">
        <!-- 透明遮罩层，点击关闭 -->
        <div class="submenu-overlay" @click="submenuPopup.show = false"></div>
        <!-- 弹出框内容 -->
        <div
          class="submenu-popup-wrapper"
          :style="submenuPopupStyle"
        >
          <div class="submenu-popup-content" @click.stop>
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
import { SIDEBAR_COLLAPSED_KEY } from '../config/storage-keys.js'
import SvgIcon from '@jamescoyle/vue-icon'
import { isVarletIcon, isImageIcon, isSvgIcon, getIconPath } from '../utils/iconHelper.js'

const props = defineProps({
  active: String,
  collapsed: Boolean
})



const emit = defineEmits(['update:active', 'update:collapsed'])

const expandedKeys = ref([])
const isCollapsed = ref(props.collapsed || false)

// 子菜单弹出框状态
const submenuPopup = ref({
  show: false,
  menu: null,
  top: 0
})

// 弹出框位置样式
const submenuPopupStyle = computed(() => ({
  position: 'fixed',
  top: `${submenuPopup.value.top}px`,
  left: '72px',
  zIndex: 101
}))

// 显示子菜单弹出框
const showSubmenuPopup = (menu, event) => {
  const rect = event.currentTarget.getBoundingClientRect()
  submenuPopup.value.menu = menu
  submenuPopup.value.top = rect.top
  submenuPopup.value.show = true
}

// 处理子菜单点击
const handleSubmenuClick = (key) => {
  submenuPopup.value.show = false
  handleClick(key)
}

// 页面加载时从 localStorage 恢复折叠状态
onMounted(() => {
  const saved = localStorage.getItem(SIDEBAR_COLLAPSED_KEY)
  if (saved !== null) {
    isCollapsed.value = saved === 'true'
    emit('update:collapsed', isCollapsed.value)
  }
})

// 监听 props.collapsed 变化
watch(() => props.collapsed, (val) => {
  isCollapsed.value = val
})

// 监听 isCollapsed 变化，保存到 localStorage
watch(isCollapsed, (val) => {
  localStorage.setItem(SIDEBAR_COLLAPSED_KEY, String(val))
})

const toggleCollapse = () => {
  submenuPopup.value.show = false
  isCollapsed.value = !isCollapsed.value
  emit('update:collapsed', isCollapsed.value)
}

// 监听 active 变化，自动展开父菜单
watch(() => props.active, (val) => {
  if (val?.startsWith('software-') && !expandedKeys.value.includes('software')) {
    expandedKeys.value.push('software')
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
  height: var(--app-height, 100vh);
  background: var(--color-surface);
  display: flex;
  flex-direction: column;
  width: 200px;
  transition: width 0.3s ease;
}

/* 右侧分割线：贯穿整条侧栏，首尾渐隐，使折叠按钮压在连续线上而非线头上 */
.side-menu::after {
  content: '';
  position: absolute;
  top: 0;
  right: 0;
  bottom: 0;
  width: 1px;
  pointer-events: none;
  background: linear-gradient(
    180deg,
    transparent 0,
    var(--color-outline-variant) 32px,
    var(--color-outline-variant) calc(100% - 96px),
    transparent 100%
  );
}

.side-menu.collapsed {
  width: 72px;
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

.logo-text {
  position: absolute;
  left: 20px;
  right: 20px;
  top: 50%;
  transform: translateY(-50%);
  text-align: center;
  pointer-events: none;
  font-size: 18px;
  font-weight: 600;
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
  padding: 8px;
}

.menu-item {
  display: flex;
  align-items: center;
  padding: 12px 16px;
  margin-bottom: 4px;
  border-radius: 8px;
  cursor: pointer;
  transition: all 0.2s;
  color: var(--color-on-surface);
}

.side-menu.collapsed .menu-item {
  padding: 12px;
  justify-content: center;
}

.side-menu.collapsed .menu-icon {
  margin-right: 0;
}

.menu-item:hover {
  background: var(--color-surface-container-highest);
}

.menu-item.active {
  background: var(--color-primary-container);
  color: var(--color-on-primary-container);
}

.menu-icon {
  margin-right: 12px;
  color: var(--color-on-surface-variant);
}

.menu-item.active .menu-icon {
  color: var(--color-on-primary-container);
}

.menu-title {
  flex: 1;
  font-size: 14px;
}

.expand-icon {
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
  left: 72px;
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
  z-index: 100;
}

.submenu-popup-content {
  position: relative;
  overflow: hidden;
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
  font-weight: 600;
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
</style>