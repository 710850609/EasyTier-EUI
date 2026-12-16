<template>
  <var-dialog
    v-model:show="visible"
    :title="$t('settings.accent.customTitle')"
    :width="isMobile ? '88vw' : '380px'"
    :confirm-button="hexValid"
    :confirm-button-text="$t('common.confirm')"
    :cancel-button-text="$t('common.cancel')"
    :close-on-click-overlay="true"
    @confirm="handleConfirm"
  >
    <div class="accent-dialog">
      <div class="accent-picker" :aria-label="$t('settings.accent.selectColor')">
        <div
          ref="svAreaRef"
          class="accent-sv-area"
          :style="svAreaStyle"
          @pointerdown="onSvPointerDown"
        >
          <span class="accent-sv-pointer" :style="svPointerStyle"></span>
        </div>
        <input
          class="accent-hue-range"
          type="range"
          min="0"
          max="359"
          step="1"
          :value="Math.round(hsv.h)"
          :aria-label="$t('settings.accent.hue')"
          @input="onHueInput"
        />
      </div>

      <div class="accent-hex-row">
        <var-input
          v-model="hexText"
          class="accent-hex-input"
          size="small"
          variant="outlined"
          :placeholder="$t('settings.accent.hexPlaceholder')"
        />
      </div>

      <p v-if="!hexValid" class="accent-dialog__error">{{ $t('settings.accent.hexInvalid') }}</p>

      <div class="accent-preview" :style="previewStyle">
        <span class="accent-preview__title">{{ $t('settings.accent.previewTitle') }}</span>
        <div class="accent-preview__row">
          <span class="accent-preview__btn">{{ $t('settings.accent.previewPrimary') }}</span>
          <span class="accent-preview__chip">{{ $t('settings.accent.previewContainer') }}</span>
        </div>
      </div>

      <p class="accent-dialog__hint">{{ $t('settings.accent.customHint') }}</p>
    </div>
  </var-dialog>
</template>

<script setup>
import { computed, ref, watch, onMounted, onUnmounted } from 'vue'
import { isDark } from '../config/theme.js'
import { DEFAULT_CUSTOM_ACCENT } from '../config/colors.js'
import { buildCustomAccentVars, hexToRgb, isValidHex, normalizeHex, rgbToHex } from '../utils/color.js'

const props = defineProps({
  show: Boolean,
  modelValue: {
    type: String,
    default: DEFAULT_CUSTOM_ACCENT,
  },
})

const emit = defineEmits(['update:show', 'confirm'])

const isMobile = ref(window.innerWidth < 768)
const draftColor = ref(DEFAULT_CUSTOM_ACCENT)
const hexText = ref(DEFAULT_CUSTOM_ACCENT.toUpperCase())
const hsv = ref({ h: 262, s: 0.75, v: 0.93 })
const svAreaRef = ref(null)
let draggingSV = false

const visible = computed({
  get: () => props.show,
  set: (val) => emit('update:show', val),
})

const hexValid = computed(() => isValidHex(hexText.value))

function rgbToHsv([r, g, b]) {
  r /= 255
  g /= 255
  b /= 255
  const max = Math.max(r, g, b)
  const min = Math.min(r, g, b)
  const d = max - min
  let h = 0
  if (d !== 0) {
    if (max === r) h = ((g - b) / d) % 6
    else if (max === g) h = (b - r) / d + 2
    else h = (r - g) / d + 4
    h *= 60
    if (h < 0) h += 360
  }
  return {
    h,
    s: max === 0 ? 0 : d / max,
    v: max,
  }
}

function hsvToRgb({ h, s, v }) {
  const c = v * s
  const x = c * (1 - Math.abs(((h / 60) % 2) - 1))
  const m = v - c
  let rgb
  if (h < 60) rgb = [c, x, 0]
  else if (h < 120) rgb = [x, c, 0]
  else if (h < 180) rgb = [0, c, x]
  else if (h < 240) rgb = [0, x, c]
  else if (h < 300) rgb = [x, 0, c]
  else rgb = [c, 0, x]
  return rgb.map(value => (value + m) * 255)
}

const syncHsvFromHex = (hex) => {
  const next = rgbToHsv(hexToRgb(hex))
  // 黑/白/灰没有色相，保留当前色相，避免拖动饱和度/明度时色相跳回红色
  if (next.s === 0 || next.v === 0) next.h = hsv.value.h
  hsv.value = next
}

const setDraft = (hex) => {
  const normalized = normalizeHex(hex)
  draftColor.value = normalized
  hexText.value = normalized.toUpperCase()
  syncHsvFromHex(normalized)
}

const applyHsv = () => {
  const hex = rgbToHex(hsvToRgb(hsv.value))
  draftColor.value = hex
  hexText.value = hex.toUpperCase()
}

watch(() => props.show, (show) => {
  if (show) setDraft(normalizeHex(props.modelValue))
})

watch(hexText, (val) => {
  if (!isValidHex(val)) return
  const normalized = normalizeHex(val)
  if (normalized === draftColor.value) return
  draftColor.value = normalized
  syncHsvFromHex(normalized)
})

const updateSvFromEvent = (event) => {
  const rect = svAreaRef.value?.getBoundingClientRect()
  if (!rect) return
  const s = Math.max(0, Math.min(1, (event.clientX - rect.left) / rect.width))
  const v = 1 - Math.max(0, Math.min(1, (event.clientY - rect.top) / rect.height))
  hsv.value = { ...hsv.value, s, v }
  applyHsv()
}

const onSvPointerDown = (event) => {
  draggingSV = true
  updateSvFromEvent(event)
}

const onSvPointerMove = (event) => {
  if (draggingSV) updateSvFromEvent(event)
}

const onSvPointerUp = () => {
  draggingSV = false
}

const onHueInput = (event) => {
  const hue = Number(event.target.value)
  if (!Number.isFinite(hue)) return
  hsv.value = { ...hsv.value, h: hue }
  applyHsv()
}

const svAreaStyle = computed(() => ({
  backgroundColor: `hsl(${Math.round(hsv.value.h)}, 100%, 50%)`,
  backgroundImage:
    'linear-gradient(to top, #000, transparent), linear-gradient(to right, #fff, transparent)',
}))

const svPointerStyle = computed(() => ({
  left: `${hsv.value.s * 100}%`,
  top: `${(1 - hsv.value.v) * 100}%`,
  backgroundColor: draftColor.value,
}))

const previewStyle = computed(() => {
  const vars = buildCustomAccentVars(hexValid.value ? hexText.value : draftColor.value, isDark.value)
  return {
    '--preview-primary': vars['--color-primary'],
    '--preview-on-primary': vars['--color-on-primary'],
    '--preview-container': vars['--color-primary-container'],
    '--preview-on-container': vars['--color-on-primary-container'],
  }
})

const handleConfirm = () => {
  if (!hexValid.value) return
  emit('confirm', normalizeHex(hexText.value))
  visible.value = false
}

const onResize = () => {
  isMobile.value = window.innerWidth < 768
}

onMounted(() => {
  window.addEventListener('resize', onResize)
  window.addEventListener('pointermove', onSvPointerMove)
  window.addEventListener('pointerup', onSvPointerUp)
  window.addEventListener('pointercancel', onSvPointerUp)
})
onUnmounted(() => {
  window.removeEventListener('resize', onResize)
  window.removeEventListener('pointermove', onSvPointerMove)
  window.removeEventListener('pointerup', onSvPointerUp)
  window.removeEventListener('pointercancel', onSvPointerUp)
})
</script>

<style scoped>
.accent-dialog {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.accent-picker {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.accent-sv-area {
  position: relative;
  width: 100%;
  height: 160px;
  border-radius: 12px;
  cursor: crosshair;
  touch-action: none;
  box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.14);
}

.accent-sv-pointer {
  position: absolute;
  width: 18px;
  height: 18px;
  margin: -9px 0 0 -9px;
  border: 2px solid #ffffff;
  border-radius: 50%;
  box-shadow: 0 0 0 1px rgba(0, 0, 0, 0.35), 0 2px 6px rgba(0, 0, 0, 0.3);
  pointer-events: none;
}

.accent-hue-range {
  width: 100%;
  height: 14px;
  margin: 4px 0 0;
  border-radius: 999px;
  appearance: none;
  -webkit-appearance: none;
  background: linear-gradient(
    to right,
    #ff0000 0%,
    #ffff00 17%,
    #00ff00 33%,
    #00ffff 50%,
    #0000ff 67%,
    #ff00ff 83%,
    #ff0000 100%
  );
  cursor: pointer;
}

.accent-hue-range::-webkit-slider-thumb {
  appearance: none;
  -webkit-appearance: none;
  width: 20px;
  height: 20px;
  border: 2px solid #ffffff;
  border-radius: 50%;
  background: transparent;
  box-shadow: 0 0 0 1px rgba(0, 0, 0, 0.35), 0 2px 6px rgba(0, 0, 0, 0.28);
}

.accent-hue-range::-moz-range-thumb {
  width: 16px;
  height: 16px;
  border: 2px solid #ffffff;
  border-radius: 50%;
  background: transparent;
  box-shadow: 0 0 0 1px rgba(0, 0, 0, 0.35), 0 2px 6px rgba(0, 0, 0, 0.28);
}

.accent-hex-row {
  display: flex;
  align-items: center;
  gap: 10px;
}

.accent-hex-input {
  flex: 1;
  width: 100%;
}

.accent-dialog__error {
  margin: -6px 0 0;
  font-size: 12px;
  color: var(--color-danger);
}

.accent-preview {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 12px;
  border-radius: 12px;
  background: var(--color-surface-container);
}

.accent-preview__title {
  font-size: 12px;
  color: var(--color-text-secondary);
}

.accent-preview__row {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
}

.accent-preview__btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  height: 32px;
  padding: 0 16px;
  border-radius: 8px;
  background: var(--preview-primary);
  color: var(--preview-on-primary);
  font-size: 13px;
  font-weight: 600;
}

.accent-preview__chip {
  display: inline-flex;
  align-items: center;
  height: 28px;
  padding: 0 12px;
  border-radius: 8px;
  background: var(--preview-container);
  color: var(--preview-on-container);
  font-size: 12px;
  font-weight: 500;
}

.accent-dialog__hint {
  margin: 0;
  font-size: 12px;
  line-height: 1.5;
  color: var(--color-text-secondary);
}
</style>
