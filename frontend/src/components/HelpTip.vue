<template>
  <span
    ref="triggerRef"
    class="help-tip-trigger"
    role="button"
    tabindex="0"
    :aria-expanded="open"
    @click.stop="onClick"
    @keydown.enter.prevent="onKeydownTrigger"
    @keydown.space.prevent="onKeydownTrigger"
    @mouseenter="onTriggerEnter"
    @mouseleave="onTriggerLeave"
  >
    <slot />
  </span>

  <Teleport to="body">
    <div
      ref="popupRef"
      class="help-tip-popup"
      :class="{ 'is-open': open }"
      :style="{ zIndex }"
      role="tooltip"
      @mouseenter="onPopupEnter"
      @mouseleave="onPopupLeave"
    >
      <div class="help-tip-content" :style="contentStyle">
        <slot name="content">{{ content }}</slot>
      </div>
    </div>
  </Teleport>
</template>

<script setup>
import { computed, watch, nextTick } from 'vue'
import { useFloating } from '../composables/useFloating.js'
import { useZIndex } from '../composables/useZIndex.js'

const props = defineProps({
  content: {
    type: String,
    default: ''
  },
  placement: {
    type: String,
    default: 'bottom'
  },
  trigger: {
    type: String,
    default: 'click'
  },
  offset: {
    type: Number,
    default: 8
  },
  offsetX: {
    type: Number,
    default: 0
  },
  maxWidth: {
    type: [Number, String],
    default: 300
  },
  strategy: {
    type: String,
    default: 'fixed'
  }
})

const {
  open,
  triggerRef,
  popupRef,
  refresh,
  onClick,
  onKeydownTrigger,
  onTriggerEnter,
  onTriggerLeave,
  onPopupEnter,
  onPopupLeave
} = useFloating(props)

const zIndex = useZIndex()

const contentStyle = computed(() => {
  const mw = typeof props.maxWidth === 'number' ? `${props.maxWidth}px` : props.maxWidth
  return { maxWidth: `min(${mw}, calc(100vw - 32px))` }
})

// 内容变化（高度变化可能影响翻转/溢出判断）时重新校准定位
watch(
  () => props.content,
  () => {
    if (open.value) nextTick(refresh)
  }
)
</script>

<style>
.help-tip-trigger {
  display: inline-flex;
  align-items: center;
  cursor: pointer;
  outline: none;
}

.help-tip-popup {
  position: absolute;
  /* 层级由 useZIndex() 统一分配（见 src/composables/useZIndex.js），
     通过内联样式注入，保证始终浮于 Varlet 弹窗之上 */
  visibility: hidden;
  opacity: 0;
  pointer-events: none;
  transition: opacity 0.15s ease, visibility 0s linear 0.15s;
}

.help-tip-popup.is-open {
  visibility: visible;
  opacity: 1;
  pointer-events: auto;
  transition: opacity 0.15s ease, visibility 0s linear 0s;
}

.help-tip-content {
  position: relative;
  box-sizing: border-box;
  /* 与其它弹出层统一：亮色 alpha 0.76 / blur 8px，保证浮在任意背景上文字都清晰 */
  background: rgba(var(--color-surface-container-rgb, 244, 247, 252), 0.76);
  color: var(--color-on-surface, #1e293b);
  font-size: 13px;
  line-height: 1.6;
  padding: 10px 14px;
  border-radius: 16px;
  backdrop-filter: blur(8px) saturate(125%);
  -webkit-backdrop-filter: blur(8px) saturate(125%);
  border: 1px solid var(--color-outline-variant);
  box-shadow:
    0 12px 40px rgba(15, 23, 42, 0.12),
    inset 0 1px 0 rgba(255, 255, 255, 0.7),
    inset 0 -1px 0 rgba(255, 255, 255, 0.15);
  white-space: pre-line;
  word-break: break-word;
  overflow-wrap: break-word;
  text-align: left;
}

html.dark .help-tip-content {
  background: rgba(var(--color-surface-container-rgb, 27, 35, 49), 0.68);
  backdrop-filter: blur(10px) saturate(130%);
  -webkit-backdrop-filter: blur(10px) saturate(130%);
  border: none;
  box-shadow:
    0 12px 48px rgba(0, 0, 0, 0.5),
    0 0 0 1px rgba(255, 255, 255, 0.06),
    inset 0 1px 0 rgba(255, 255, 255, 0.1);
}

/* 顶部高光条 */
.help-tip-content::after {
  content: '';
  position: absolute;
  top: 0;
  left: 15%;
  right: 15%;
  height: 1px;
  background: linear-gradient(90deg, transparent, rgba(255, 255, 255, 0.4), transparent);
  pointer-events: none;
  z-index: 1;
}

html.dark .help-tip-content::after {
  background: linear-gradient(90deg, transparent, rgba(255, 255, 255, 0.18), transparent);
}

/* 发光边框 */
.help-tip-content::before {
  content: '';
  position: absolute;
  inset: 0;
  border-radius: inherit;
  padding: 1.5px;
  background: linear-gradient(
    180deg,
    rgba(255, 255, 255, 0.3) 0%,
    rgba(255, 255, 255, 0.05) 40%,
    transparent 70%,
    rgba(255, 255, 255, 0.08) 100%
  );
  -webkit-mask: linear-gradient(#fff 0 0) content-box, linear-gradient(#fff 0 0);
  -webkit-mask-composite: xor;
  mask-composite: exclude;
  pointer-events: none;
  z-index: 0;
}

html.dark .help-tip-content::before {
  background: linear-gradient(
    180deg,
    rgba(255, 255, 255, 0.18) 0%,
    rgba(255, 255, 255, 0.03) 40%,
    transparent 70%,
    rgba(255, 255, 255, 0.05) 100%
  );
}

/* 关闭毛玻璃后，改用实色背景（全局 no-glass 规则已移除 blur） */
html.no-glass .help-tip-content {
  background: var(--color-surface-container, #eaf0f8);
  backdrop-filter: none;
  -webkit-backdrop-filter: none;
  box-shadow: 0 8px 32px rgba(0, 0, 0, 0.18);
}

html.dark.no-glass .help-tip-content {
  background: var(--color-surface-container, #1e2435);
  box-shadow: 0 8px 32px rgba(0, 0, 0, 0.45);
}

</style>