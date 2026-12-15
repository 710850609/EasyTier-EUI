<template>
  <!--
    全局任务中心胶囊：挂在 Layout 上，切页后仍能看到后台下载 / 安装 / 更新进度
    - 收起态只显示第一个运行中任务 + 还有 N 个任务
    - 点击展开列出全部运行中任务（复用 TaskProgress 的 compact 模式）
    - 通过 CSS 变量 --task-center-offset 通知 ToastHost 上移，避免互相遮挡
  -->
  <div
    ref="rootRef"
    class="task-center"
    :class="{ 'is-mobile': isMobile, 'is-empty': !activeTasks.length }"
  >
    <template v-if="activeTasks.length">
      <button
        type="button"
        class="task-center__capsule"
        :aria-expanded="expanded"
        :aria-label="$t('task.centerLabel')"
        @click="expanded = !expanded"
      >
        <span class="task-center__dot" :class="`is-${primary.status}`" aria-hidden="true"></span>
        <span class="task-center__title">{{ primaryTitle }}</span>
        <span v-if="primaryHasPercent" class="task-center__percent">{{ primaryPercent }}%</span>
        <span v-if="moreCount > 0" class="task-center__more">
          {{ $t('task.more', { count: moreCount }) }}
        </span>
        <var-icon :name="expanded ? 'chevron-down' : 'chevron-up'" size="18" />
      </button>

      <div v-if="expanded" class="task-center__panel">
        <task-progress v-for="task in activeTasks" :key="task.id" :task="task" compact />
      </div>
    </template>
  </div>
</template>

<script setup>
import { ref, computed, onMounted, onUnmounted, watch, nextTick } from 'vue'
import { useI18n } from 'vue-i18n'
import TaskProgress from './TaskProgress.vue'
import { activeTasks } from '../composables/useTaskProgress.js'

const { t } = useI18n()

const rootRef = ref(null)
const expanded = ref(false)
const isMobile = ref(window.innerWidth < 768)
const onResize = () => { isMobile.value = window.innerWidth < 768 }

const primary = computed(() => activeTasks.value[0] || null)
const moreCount = computed(() => Math.max(0, activeTasks.value.length - 1))

const primaryTitle = computed(() => {
  if (!primary.value?.titleKey) return ''
  return t(primary.value.titleKey, primary.value.titleParams || {})
})

const primaryHasPercent = computed(
  () => primary.value?.progress !== null && primary.value?.progress !== undefined
)
const primaryPercent = computed(() => Math.round(Number(primary.value?.progress) || 0))

// 任务全部结束时自动收起面板
watch(activeTasks, (list) => {
  if (!list.length) expanded.value = false
})

// 测量自身高度，写入 --task-center-offset 让 toast 上移避让
let resizeObserver = null
const syncOffset = () => {
  const el = rootRef.value
  const h = el && activeTasks.value.length ? el.getBoundingClientRect().height : 0
  document.documentElement.style.setProperty(
    '--task-center-offset',
    h > 0 ? `${Math.ceil(h) + 10}px` : '0px'
  )
}

onMounted(() => {
  window.addEventListener('resize', onResize)
  resizeObserver = new ResizeObserver(syncOffset)
  if (rootRef.value) resizeObserver.observe(rootRef.value)
  syncOffset()
})

watch([activeTasks, expanded], () => {
  nextTick(syncOffset)
})

onUnmounted(() => {
  window.removeEventListener('resize', onResize)
  resizeObserver?.disconnect()
  resizeObserver = null
  document.documentElement.style.removeProperty('--task-center-offset')
})
</script>

<style scoped>
.task-center {
  position: fixed;
  right: 24px;
  bottom: calc(24px + var(--safe-area-inset-bottom, 0px));
  z-index: 2900;
  display: flex;
  flex-direction: column-reverse;
  align-items: flex-end;
  gap: 8px;
  max-width: min(360px, calc(100vw - 32px));
  pointer-events: none;
}

.task-center.is-empty {
  display: none;
}

.task-center.is-mobile {
  left: 12px;
  right: 12px;
  bottom: calc(64px + 12px + var(--safe-area-inset-bottom, 0px));
  max-width: none;
  align-items: stretch;
}

.task-center__capsule {
  pointer-events: auto;
  display: inline-flex;
  align-items: center;
  gap: 8px;
  max-width: 100%;
  padding: 10px 12px;
  border-radius: 12px;
  font-family: inherit;
  font-size: 13px;
  color: var(--color-on-surface);
  text-align: left;
  cursor: pointer;
  background: rgba(var(--color-surface-container-rgb, 244, 247, 252), 0.76);
  backdrop-filter: var(--glass-blur, blur(8px) saturate(125%));
  -webkit-backdrop-filter: var(--glass-blur, blur(8px) saturate(125%));
  border: 1px solid var(--color-outline-variant);
  box-shadow:
    0 4px 24px rgba(15, 23, 42, 0.10),
    inset 0 1px 0 rgba(255, 255, 255, 0.7);
}

html.dark .task-center__capsule {
  background: rgba(var(--color-surface-container-rgb, 27, 35, 49), 0.68);
  backdrop-filter: blur(10px) saturate(130%);
  -webkit-backdrop-filter: blur(10px) saturate(130%);
  border: none;
  box-shadow:
    0 8px 40px rgba(0, 0, 0, 0.3),
    inset 0 1px 0 rgba(255, 255, 255, 0.1);
}

html.no-glass .task-center__capsule,
html.no-glass .task-center__panel {
  background: var(--color-surface-container);
  backdrop-filter: none;
  -webkit-backdrop-filter: none;
}

.task-center.is-mobile .task-center__capsule {
  width: 100%;
  justify-content: flex-start;
}

.task-center__dot {
  flex-shrink: 0;
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--color-primary);
}

.task-center__dot.is-stalled {
  background: var(--color-warning);
}

.task-center__title {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-weight: 600;
}

.task-center__percent {
  flex-shrink: 0;
  font-variant-numeric: tabular-nums;
  color: var(--color-primary);
}

.task-center__more {
  flex-shrink: 0;
  font-size: 12px;
  color: var(--color-on-surface-variant);
}

.task-center__panel {
  pointer-events: auto;
  display: flex;
  flex-direction: column;
  gap: 12px;
  width: min(320px, 100%);
  padding: 12px;
  border-radius: 12px;
  background: rgba(var(--color-surface-container-rgb, 244, 247, 252), 0.76);
  backdrop-filter: var(--glass-blur, blur(8px) saturate(125%));
  -webkit-backdrop-filter: var(--glass-blur, blur(8px) saturate(125%));
  border: 1px solid var(--color-outline-variant);
  box-shadow:
    0 4px 24px rgba(15, 23, 42, 0.10),
    inset 0 1px 0 rgba(255, 255, 255, 0.7);
}

html.dark .task-center__panel {
  background: rgba(var(--color-surface-container-rgb, 27, 35, 49), 0.68);
  backdrop-filter: blur(10px) saturate(130%);
  -webkit-backdrop-filter: blur(10px) saturate(130%);
  border: none;
  box-shadow:
    0 8px 40px rgba(0, 0, 0, 0.3),
    inset 0 1px 0 rgba(255, 255, 255, 0.1);
}

.task-center.is-mobile .task-center__panel {
  width: 100%;
}

@media (max-width: 767px) {
  .task-center {
    left: 12px;
    right: 12px;
    bottom: calc(64px + 12px + var(--safe-area-inset-bottom, 0px));
    max-width: none;
    align-items: stretch;
  }
}
</style>
