<template>
  <!--
    自定义 Toast 容器

    设计要点：
    - 由 toast.js 以命令式方式挂载到 body（不走 Varlet Snackbar），
      因此这里只需渲染队列，不需要外部 props。
    - 位置：PC 右下角 / 移动端底部居中（避开底部导航与安全区）
    - 最多同时显示 MAX_VISIBLE 条，超出的排队，前面的消失后补上
    - 相同文案在 MERGE_WINDOW 内合并为「文案 ×N」
  -->
  <div class="toast-root" :class="{ 'is-mobile': isMobile }">
    <TransitionGroup name="toast" tag="div" class="toast-list">
      <div
        v-for="item in visibleItems"
        :key="item.id"
        class="toast-item"
        :class="`toast-item--${item.type}`"
        role="status"
        aria-live="polite"
      >
        <!-- loading 用旋转图标，其余类型用左侧色条区分语义 -->
        <span v-if="item.type === 'loading'" class="toast-spinner" aria-hidden="true"></span>
        <span class="toast-text">{{ item.content }}</span>
        <!-- 合并计数：同一文案短时间重复出现时提示次数 -->
        <span v-if="item.count > 1" class="toast-count">×{{ item.count }}</span>
        <button
          v-if="item.dismissible"
          type="button"
          class="toast-close"
          :aria-label="closeLabel"
          @click="dismiss(item.id)"
        >
          <VarIcon name="window-close" size="18" />
        </button>
      </div>
    </TransitionGroup>
  </div>
</template>

<script setup>
import { ref, computed, onMounted, onUnmounted } from 'vue'
import { useI18n } from 'vue-i18n'
// ToastHost 由 toast.js 用 createApp 独立挂载，不经过主应用的全局组件注册，
// 因此 var-icon 需要显式导入，不能依赖 unplugin 的自动导入
import { Icon as VarIcon } from '@varlet/ui'

const { t } = useI18n()

/**
 * 队列状态
 * item: { id, type, content, count, dismissible, timer, duration }
 */
const items = ref([])

// 同时显示的最大条数：超出排队，避免堆叠溢出屏幕
const MAX_VISIBLE = 3
// 相同文案的合并窗口（ms）
const MERGE_WINDOW = 2000

const closeLabel = computed(() => t('common.close'))

// 只渲染前 MAX_VISIBLE 条
const visibleItems = computed(() => items.value.slice(0, MAX_VISIBLE))

const isMobile = ref(window.innerWidth < 768)
const onResize = () => { isMobile.value = window.innerWidth < 768 }

let seq = 0

/** 清理某条目的计时器 */
const clearItemTimer = (item) => {
  if (item.timer) {
    clearTimeout(item.timer)
    item.timer = null
  }
}

/** 为条目安排自动关闭（duration=0 表示常驻，需手动 clear） */
const scheduleClose = (item) => {
  clearItemTimer(item)
  if (!item.duration || item.duration <= 0) return
  item.timer = setTimeout(() => {
    dismiss(item.id)
  }, item.duration)
}

/** 移除条目；若队列中还有等待项，它们会自动补位（computed 切片） */
const dismiss = (id) => {
  const idx = items.value.findIndex(i => i.id === id)
  if (idx === -1) return
  clearItemTimer(items.value[idx])
  items.value.splice(idx, 1)
}

/**
 * 新增一条 toast
 * @returns {{ clear: () => void, content: string }}
 */
const push = (options) => {
  const { content = '', type = 'default', duration = 3000 } = options

  // 合并：相同类型 + 相同文案（loading 除外），只累加计数并重置计时，
  // 避免短时间内重复点击产生一长串相同提示
  const existing = type !== 'loading'
    ? items.value.find(i => i.type === type && i.content === content)
    : null
  if (existing) {
    existing.count += 1
    // 以最后一次的 duration 为准：避免原本常驻的项合并后仍不消失
    existing.duration = duration
    scheduleClose(existing)
    return makeHandle(existing.id)
  }

  const item = {
    id: ++seq,
    type,
    content,
    count: 1,
    duration,
    timer: null,
    // loading 常驻、靠 clear 控制，不显示关闭按钮
    dismissible: type !== 'loading',
  }

  items.value.push(item)
  scheduleClose(item)
  return makeHandle(item.id)
}

/** 返回给调用方的手柄：保持与 Varlet Snackbar 一致的 clear() 与 content 赋值 */
const makeHandle = (id) => {
  const handle = {
    clear: () => dismiss(id),
  }
  Object.defineProperty(handle, 'content', {
    get: () => items.value.find(i => i.id === id)?.content ?? '',
    set: (val) => {
      const item = items.value.find(i => i.id === id)
      if (!item) return
      item.content = val
      // 更新文案后重新计时，避免长任务过程中提前消失
      scheduleClose(item)
    },
  })
  return handle
}

/** 清空所有 toast */
const clearAll = () => {
  items.value.forEach(clearItemTimer)
  items.value = []
}

// 暴露给命令式 API（toast.js 通过 defineExpose 拿到）
defineExpose({ push, clearAll })

onMounted(() => {
  window.addEventListener('resize', onResize)
})

onUnmounted(() => {
  window.removeEventListener('resize', onResize)
  items.value.forEach(clearItemTimer)
})
</script>

<style scoped>
/* ---------- 容器定位 ----------
   PC：右下角，避开侧栏；移动端：底部居中，避开底部导航。
   --task-center-offset：任务中心胶囊可见时由 TaskCenter 写入，让 toast 自动上移避让 */
.toast-root {
  position: fixed;
  z-index: 3000;
  right: 24px;
  bottom: calc(24px + var(--safe-area-inset-bottom, 0px) + var(--task-center-offset, 0px));
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  gap: 10px;
  pointer-events: none;
}

.toast-root.is-mobile {
  right: 0;
  left: 0;
  bottom: calc(64px + 12px + var(--safe-area-inset-bottom, 0px) + var(--task-center-offset, 0px));
  align-items: center;
}

.toast-list {
  display: flex;
  flex-direction: column;
  gap: 10px;
  align-items: inherit;
  pointer-events: none;
}

/* ---------- 单条 toast ----------
   玻璃质感：与其他弹层统一（亮 0.76 / blur 8px；暗 0.68 / blur 10px） */
.toast-item {
  display: flex;
  align-items: center;
  gap: 10px;
  max-width: min(420px, calc(100vw - 32px));
  padding: 12px 14px;
  border-radius: 10px;
  font-size: 14px;
  line-height: 1.5;
  color: var(--color-on-surface);
  background: rgba(var(--color-surface-container-rgb, 244, 247, 252), 0.76);
  backdrop-filter: blur(8px) saturate(125%);
  -webkit-backdrop-filter: blur(8px) saturate(125%);
  border: 1px solid var(--color-outline-variant);
  box-shadow:
    0 8px 28px rgba(15, 23, 42, 0.14),
    inset 0 1px 0 rgba(255, 255, 255, 0.7),
    inset 0 -1px 0 rgba(255, 255, 255, 0.15);
  pointer-events: auto;
}

html.dark .toast-item {
  background: rgba(var(--color-surface-container-rgb, 27, 35, 49), 0.68);
  backdrop-filter: blur(10px) saturate(130%);
  -webkit-backdrop-filter: blur(10px) saturate(130%);
  border: none;
  box-shadow:
    0 8px 32px rgba(0, 0, 0, 0.45),
    inset 0 1px 0 rgba(255, 255, 255, 0.1),
    inset 0 -1px 0 rgba(255, 255, 255, 0.04);
}

/* 关闭毛玻璃后改为实色（与其它弹层一致） */
html.no-glass .toast-item {
  background: var(--color-surface-container);
  backdrop-filter: none;
  -webkit-backdrop-filter: none;
}

/* ---------- 语义色 ----------
   用左侧色条而非整块底色：既保留玻璃通透感，又能一眼区分类型 */
.toast-item::before {
  content: '';
  flex-shrink: 0;
  width: 3px;
  align-self: stretch;
  border-radius: 2px;
  background: var(--color-on-surface-variant);
  opacity: 0.35;
}

.toast-item--success::before {
  background: var(--color-success);
  opacity: 1;
}

.toast-item--error::before {
  background: var(--color-danger);
  opacity: 1;
}

.toast-item--warning::before {
  background: var(--color-warning);
  opacity: 1;
}

.toast-item--info::before {
  background: var(--color-primary);
  opacity: 1;
}

.toast-item--loading::before {
  display: none;
}

.toast-text {
  flex: 1;
  min-width: 0;
  white-space: pre-line;
  word-break: break-word;
}

.toast-count {
  flex-shrink: 0;
  font-size: 12px;
  font-variant-numeric: tabular-nums;
  color: var(--color-on-surface-variant);
}

.toast-close {
  flex-shrink: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 2px;
  margin: -2px -2px -2px 0;
  border: none;
  background: transparent;
  color: var(--color-on-surface-variant);
  cursor: pointer;
  border-radius: 4px;
  transition: background 0.15s, color 0.15s;
}

.toast-close:hover {
  background: var(--color-surface-container-highest);
  color: var(--color-on-surface);
}

/* ---------- loading 旋转图标 ---------- */
.toast-spinner {
  flex-shrink: 0;
  width: 16px;
  height: 16px;
  border: 2px solid var(--color-outline-variant);
  border-top-color: var(--color-primary);
  border-radius: 50%;
  animation: toast-spin 0.8s linear infinite;
}

@keyframes toast-spin {
  to {
    transform: rotate(360deg);
  }
}

@media (prefers-reduced-motion: reduce) {
  .toast-spinner {
    animation-duration: 2s;
  }
}

/* ---------- 进出场动画 ----------
   PC 右下角：从右侧滑入；移动端底部：从下方滑入 */
.toast-enter-active,
.toast-leave-active {
  transition: opacity 0.22s ease, transform 0.22s ease;
}

.toast-enter-from {
  opacity: 0;
  transform: translateX(16px) scale(0.96);
}

.toast-leave-to {
  opacity: 0;
  transform: translateX(16px) scale(0.96);
}

/* 移动端改为纵向滑入 */
.toast-root.is-mobile .toast-enter-from,
.toast-root.is-mobile .toast-leave-to {
  transform: translateY(12px) scale(0.98);
}

/* 列表重排时平滑过渡（前一条消失后补位） */
.toast-move {
  transition: transform 0.22s ease;
}

@media (prefers-reduced-motion: reduce) {
  .toast-enter-active,
  .toast-leave-active,
  .toast-move {
    transition-duration: 0.01ms;
  }
}
</style>
