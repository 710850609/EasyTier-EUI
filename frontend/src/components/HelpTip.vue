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
import { ref, computed, watch, onMounted, onBeforeUnmount, nextTick } from 'vue'
import { createPopper } from '@popperjs/core'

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
  }
})

const open = ref(false)
const triggerRef = ref(null)
const popupRef = ref(null)
let popperInstance = null

// 触屏设备无 hover 能力，若仍用 hover 触发则提示永远弹不出来，
// 因此按设备实际 hover 能力自动降级为 click
const canHover = ref(true)
let hoverMediaQuery = null

const effectiveTrigger = computed(() => {
  if (props.trigger === 'hover' && !canHover.value) return 'click'
  return props.trigger
})

const contentStyle = computed(() => {
  const mw = typeof props.maxWidth === 'number' ? `${props.maxWidth}px` : props.maxWidth
  return { maxWidth: `min(${mw}, calc(100vw - 32px))` }
})

function buildOptions() {
  return {
    placement: props.placement,
    strategy: 'absolute',
    modifiers: [
      { name: 'offset', options: { offset: [props.offsetX, props.offset] } },
      { name: 'flip', options: { padding: 8 } },
      // altAxis 确保水平方向也不会溢出屏幕
      { name: 'preventOverflow', options: { padding: 8, altAxis: true } }
    ]
  }
}

function toggle() {
  if (open.value) {
    close()
  } else {
    openPopup()
  }
}

function close() {
  open.value = false
}

function openPopup() {
  if (open.value) return
  // 气泡始终参与布局（用 visibility 控制显隐），先同步更新定位再淡入，
  // 避免“先显示在错误位置、下一帧再跳正”导致底部导航栏闪烁。
  if (popperInstance) popperInstance.update()
  open.value = true
}

function onClick() {
  if (effectiveTrigger.value !== 'click') return
  toggle()
}

function onKeydownTrigger() {
  if (effectiveTrigger.value !== 'click') return
  toggle()
}

let hoverTimer = null

function clearHoverTimer() {
  if (hoverTimer) {
    clearTimeout(hoverTimer)
    hoverTimer = null
  }
}

function onTriggerEnter() {
  if (effectiveTrigger.value !== 'hover') return
  clearHoverTimer()
  openPopup()
}

function onTriggerLeave() {
  if (effectiveTrigger.value !== 'hover') return
  clearHoverTimer()
  hoverTimer = setTimeout(() => {
    open.value = false
  }, 120)
}

function onPopupEnter() {
  if (effectiveTrigger.value !== 'hover') return
  clearHoverTimer()
}

function onPopupLeave() {
  if (effectiveTrigger.value !== 'hover') return
  clearHoverTimer()
  open.value = false
}

function onDocumentClick(event) {
  if (!open.value) return
  const trigger = triggerRef.value
  const popup = popupRef.value
  if (trigger && trigger.contains(event.target)) return
  if (popup && popup.contains(event.target)) return
  close()
}

function onKeydown(event) {
  if (event.key === 'Escape') close()
}

const HOVER_QUERY = '(hover: hover) and (pointer: fine)'

function updateHoverCapability() {
  canHover.value = window.matchMedia(HOVER_QUERY).matches
}

onMounted(() => {
  popperInstance = createPopper(triggerRef.value, popupRef.value, buildOptions())
  document.addEventListener('click', onDocumentClick, true)
  document.addEventListener('keydown', onKeydown)

  hoverMediaQuery = window.matchMedia(HOVER_QUERY)
  updateHoverCapability()
  if (hoverMediaQuery.addEventListener) {
    hoverMediaQuery.addEventListener('change', updateHoverCapability)
  } else if (hoverMediaQuery.addListener) {
    hoverMediaQuery.addListener(updateHoverCapability)
  }
})

onBeforeUnmount(() => {
  document.removeEventListener('click', onDocumentClick, true)
  document.removeEventListener('keydown', onKeydown)
  clearHoverTimer()
  if (hoverMediaQuery) {
    if (hoverMediaQuery.removeEventListener) {
      hoverMediaQuery.removeEventListener('change', updateHoverCapability)
    } else if (hoverMediaQuery.removeListener) {
      hoverMediaQuery.removeListener(updateHoverCapability)
    }
    hoverMediaQuery = null
  }
  if (popperInstance) {
    popperInstance.destroy()
    popperInstance = null
  }
})

watch(
  () => [props.placement, props.offset, props.offsetX],
  () => {
    if (popperInstance) popperInstance.setOptions(buildOptions())
  }
)

watch(
  () => props.content,
  () => {
    if (open.value) nextTick(() => popperInstance && popperInstance.update())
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
  /* 接入 Varlet 层级体系：Varlet 弹窗起始 z-index 为 2000 且每次打开递增，
     此处默认值远高于该体系，避免气泡被弹窗遮挡；可用 --help-tip-z-index 覆盖 */
  z-index: var(--help-tip-z-index, 2147483000);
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
  background: rgba(var(--color-surface-container-rgb, 234, 240, 248), 0.05);
  color: var(--color-on-surface, #1e293b);
  font-size: 13px;
  line-height: 1.6;
  padding: 10px 14px;
  border-radius: 16px;
  backdrop-filter: blur(28px) saturate(140%);
  -webkit-backdrop-filter: blur(28px) saturate(140%);
  box-shadow:
    0 12px 48px rgba(0, 0, 0, 0.18),
    0 0 0 1px rgba(0, 0, 0, 0.04),
    inset 0 1px 0 rgba(255, 255, 255, 0.25);
  white-space: pre-line;
  word-break: break-word;
  overflow-wrap: break-word;
  text-align: left;
}

html.dark .help-tip-content {
  background: rgba(var(--color-surface-container-rgb, 30, 36, 53), 0.12);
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