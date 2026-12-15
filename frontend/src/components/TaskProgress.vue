<template>
  <!--
    单个任务的进度展示（页面内 / 任务中心胶囊展开后共用）
    状态：running 正常轮询 / stalled 连续失败但仍在自动重试 / success / failed
  -->
  <div
    v-if="task"
    class="task-progress"
    :class="[`is-${task.status}`, { 'is-compact': compact }]"
  >
    <div class="task-progress__head">
      <span class="task-progress__title">
        <span class="task-progress__dot" :class="`is-${task.status}`" aria-hidden="true"></span>
        <span class="task-progress__title-text">{{ titleText }}</span>
      </span>
      <span v-if="hasPercent" class="task-progress__percent">{{ percent }}%</span>
    </div>

    <var-progress
      class="task-progress__bar"
      :value="hasPercent ? percent : 0"
      :indeterminate="!hasPercent"
      :color="barColor"
      :line-width="compact ? 4 : 6"
      :track="true"
      ripple
    />

    <div class="task-progress__foot">
      <span class="task-progress__desc">{{ task.description || ' ' }}</span>
      <span v-if="!compact" class="task-progress__elapsed">{{ elapsedText }}</span>
    </div>

    <!-- 网络失败不是终态：继续自动重试，同时给出手动立即重试入口 -->
    <div v-if="task.status === 'stalled'" class="task-progress__stalled">
      <span class="task-progress__stalled-text">{{ $t('task.networkRetry') }}</span>
      <var-button type="primary" size="mini" @click="onRetry">{{ $t('task.retry') }}</var-button>
    </div>
  </div>
</template>

<script setup>
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { retryTask, taskNow } from '../composables/useTaskProgress.js'

const props = defineProps({
  task: { type: Object, required: true },
  compact: { type: Boolean, default: false },
})

const { t } = useI18n()

const hasPercent = computed(() => props.task.progress !== null && props.task.progress !== undefined)
const percent = computed(() => {
  const n = Number(props.task.progress)
  return Number.isNaN(n) ? 0 : Math.round(n)
})

const titleText = computed(() => {
  if (!props.task.titleKey) return ''
  return t(props.task.titleKey, props.task.titleParams || {})
})

const barColor = computed(() => {
  switch (props.task.status) {
    case 'success': return 'var(--color-success)'
    case 'failed': return 'var(--color-danger)'
    case 'stalled': return 'var(--color-warning)'
    default: return 'var(--color-primary)'
  }
})

const elapsedText = computed(() => {
  const sec = Math.max(0, Math.floor((taskNow.value - props.task.startedAt) / 1000))
  const m = Math.floor(sec / 60)
  const s = sec % 60
  return t('task.elapsed', { time: `${m}:${String(s).padStart(2, '0')}` })
})

const onRetry = () => retryTask(props.task.id)
</script>

<style scoped>
.task-progress {
  display: flex;
  flex-direction: column;
  gap: 8px;
  width: 100%;
  text-align: left;
}

.task-progress__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}

.task-progress__title {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  font-size: 13px;
  font-weight: 600;
  color: var(--color-on-surface);
}

.task-progress__title-text {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.task-progress__dot {
  flex-shrink: 0;
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--color-primary);
}

.task-progress__dot.is-stalled { background: var(--color-warning); }
.task-progress__dot.is-success { background: var(--color-success); }
.task-progress__dot.is-failed { background: var(--color-danger); }

.task-progress__percent {
  flex-shrink: 0;
  font-size: 13px;
  font-variant-numeric: tabular-nums;
  color: var(--color-primary);
}

.task-progress.is-stalled .task-progress__percent { color: var(--color-warning); }
.task-progress.is-failed .task-progress__percent { color: var(--color-danger); }
.task-progress.is-success .task-progress__percent { color: var(--color-success); }

.task-progress__foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  font-size: 12px;
  line-height: 1.5;
  color: var(--color-on-surface-variant);
}

.task-progress__desc {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.task-progress__elapsed {
  flex-shrink: 0;
  font-variant-numeric: tabular-nums;
}

.task-progress__stalled {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 6px 8px;
  border-radius: 8px;
  background: rgba(var(--color-warning-rgb, 234, 88, 12), 0.12);
  font-size: 12px;
  color: var(--color-on-surface);
}

.task-progress__stalled-text {
  flex: 1;
  min-width: 0;
}

.task-progress__stalled :deep(.var-button) {
  height: 24px;
  padding: 0 10px;
  font-size: 12px;
}

/* 胶囊内使用的紧凑模式：隐藏已用时，描述字号更小 */
.task-progress.is-compact {
  gap: 5px;
}

.task-progress.is-compact .task-progress__title {
  font-size: 12px;
}

.task-progress.is-compact .task-progress__percent {
  font-size: 12px;
}

.task-progress.is-compact .task-progress__foot {
  font-size: 11px;
}
</style>
