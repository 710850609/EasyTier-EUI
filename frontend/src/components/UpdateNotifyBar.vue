<template>
  <!--
    全局通知横条（当前版本默认不渲染）

    用途说明：
    - 版本更新提醒已改为菜单「设置」右侧的红点微标（见 config/menu.js 的 UPDATE_BADGE_MENU_KEY
      与 composables/useUpdateNotify.js 的 hasUpdateBadge），不再用底部横条打扰用户。
    - 本组件保留下来作为通用的「底部通知横条」容器，供后续其它通知（维护公告、安全提示、
      下载完成等）复用。需要展示时只需在 Layout.vue 中重新挂载 <update-notify-bar />，
      并按需把 v-for 的数据源换成对应的通知列表即可。
    - 数据源 notifications / dismissNotifications 仍由 useUpdateNotify.js 导出并持续维护，
      因此重新启用后可直接展示内核/稳定版/预发版三类更新提示。
  -->
  <transition name="update-bar">
    <div v-if="notifications.length" class="update-notify-bar" :class="{ 'is-mobile': isMobile }">
      <var-icon name="information-outline" class="bar-icon" size="20" />
      <div class="bar-messages">
        <div v-for="n in notifications" :key="n.type" class="bar-message">{{ message(n) }}</div>
      </div>
      <var-icon name="close" class="bar-close" size="20" @click="dismissNotifications" />
    </div>
  </transition>
</template>

<script setup>
import { notifications, dismissNotifications } from '../composables/useUpdateNotify.js'
import { useI18n } from 'vue-i18n'

const { t } = useI18n()
const isMobile = ref(window.innerWidth < 768)

// 通知类型 → 展示文案。新增通知类型时在这里补一条映射即可
const message = (n) => ({
  kernel: t('settings.notify.kernelUpdate', { version: n.version }),
  stable: t('settings.notify.stableUpdate', { version: n.version }),
  prerelease: t('settings.notify.prereleaseUpdate', { version: n.version }),
}[n.type])
</script>

<style scoped>
.update-notify-bar {
  position: fixed;
  /* 避开侧栏：侧栏底部是下载量/Stars/反馈/赞赏入口，通知条不应盖住 */
  left: var(--layout-sidebar-offset, 0px);
  right: 0;
  bottom: var(--safe-area-inset-bottom, 0px);
  z-index: 1000;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 12px 16px;
  background: var(--color-warning-container);
  color: var(--color-on-warning-container);
  border-top: 1px solid var(--color-warning);
  box-shadow: 0 -2px 12px rgba(0, 0, 0, 0.08);
}

/* 移动端避开底部导航（高 64px + safe-area） */
.update-notify-bar.is-mobile {
  bottom: calc(64px + var(--safe-area-inset-bottom, 0px));
}

.bar-icon {
  flex-shrink: 0;
  color: var(--color-warning);
}

.bar-messages {
  flex: 1;
  min-width: 0;
  font-size: 14px;
  line-height: 1.5;
}

.bar-close {
  flex-shrink: 0;
  cursor: pointer;
  opacity: 0.7;
  transition: opacity 0.2s;
}

.bar-close:hover {
  opacity: 1;
}

.update-bar-enter-active,
.update-bar-leave-active {
  transition: transform 0.25s ease, opacity 0.25s ease;
}

.update-bar-enter-from,
.update-bar-leave-to {
  transform: translateY(100%);
  opacity: 0;
}
</style>
