/**
 * 颜色工具：用于从主题主色派生整套强调色 CSS 变量
 * 支持 #rgb / #rrggbb，非法输入回退到默认蓝色 #2563eb
 */

const DEFAULT_COLOR = '#2563eb'

export function normalizeHex(color) {
  let hex = String(color ?? '').trim().replace(/^#/, '')
  if (/^[0-9a-fA-F]{3}$/.test(hex)) {
    hex = hex.split('').map(c => c + c).join('')
  }
  if (!/^[0-9a-fA-F]{6}$/.test(hex)) return DEFAULT_COLOR
  return `#${hex.toLowerCase()}`
}

export function hexToRgb(color) {
  const hex = normalizeHex(color).slice(1)
  return [
    parseInt(hex.slice(0, 2), 16),
    parseInt(hex.slice(2, 4), 16),
    parseInt(hex.slice(4, 6), 16),
  ]
}

export function isValidHex(color) {
  const hex = String(color ?? '').trim().replace(/^#/, '')
  return /^[0-9a-fA-F]{3}$/.test(hex) || /^[0-9a-fA-F]{6}$/.test(hex)
}

const clamp = (value, min, max) => Math.max(min, Math.min(max, value))

export function rgbToHsl([r, g, b]) {
  r /= 255
  g /= 255
  b /= 255
  const max = Math.max(r, g, b)
  const min = Math.min(r, g, b)
  const l = (max + min) / 2
  if (max === min) return { h: 0, s: 0, l }
  const d = max - min
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min)
  let h
  if (max === r) h = (g - b) / d + (g < b ? 6 : 0)
  else if (max === g) h = (b - r) / d + 2
  else h = (r - g) / d + 4
  return { h: h * 60, s, l }
}

export function hslToRgb({ h, s, l }) {
  const hue = ((h % 360) + 360) % 360 / 360
  if (s === 0) {
    const v = l * 255
    return [v, v, v]
  }
  const q = l < 0.5 ? l * (1 + s) : l + s - l * s
  const p = 2 * l - q
  const hueToRgb = (t) => {
    if (t < 0) t += 1
    if (t > 1) t -= 1
    if (t < 1 / 6) return p + (q - p) * 6 * t
    if (t < 1 / 2) return q
    if (t < 2 / 3) return p + (q - p) * (2 / 3 - t) * 6
    return p
  }
  return [
    hueToRgb(hue + 1 / 3) * 255,
    hueToRgb(hue) * 255,
    hueToRgb(hue - 1 / 3) * 255,
  ]
}

export function rgbToHex(rgb) {
  const [r, g, b] = rgb.map(v => Math.max(0, Math.min(255, Math.round(v))))
  return `#${[r, g, b].map(v => v.toString(16).padStart(2, '0')).join('')}`
}

/** 线性混色：ratio 为 colorB 的占比（0~1） */
export function mixColor(colorA, colorB, ratio) {
  const a = hexToRgb(colorA)
  const b = hexToRgb(colorB)
  const t = Math.max(0, Math.min(1, ratio))
  return rgbToHex(a.map((v, i) => v * (1 - t) + b[i] * t))
}

export function relativeLuminance(color) {
  const channels = hexToRgb(color).map(v => {
    const s = v / 255
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4
  })
  return 0.2126 * channels[0] + 0.7152 * channels[1] + 0.0722 * channels[2]
}

export function contrastRatio(colorA, colorB) {
  const l1 = relativeLuminance(colorA)
  const l2 = relativeLuminance(colorB)
  return (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05)
}

/** 根据对比度自动选择浅色或深色前景 */
export function pickOnColor(background, light = '#ffffff', dark = '#0c1929') {
  return contrastRatio(background, light) >= contrastRatio(background, dark) ? light : dark
}

/**
 * 由主色派生强调色相关 CSS 变量
 * 亮色：容器混白、容器文字压暗；暗色：容器混深色表面、容器文字提亮
 */
export function buildAccentVars(primaryColor, isDark = false) {
  const primary = normalizeHex(primaryColor)
  const onPrimary = pickOnColor(primary)
  const container = isDark
    ? mixColor(primary, '#171925', 0.8)
    : mixColor(primary, '#ffffff', 0.88)
  const onContainer = isDark
    ? mixColor(primary, '#ffffff', 0.65)
    : mixColor(primary, '#0b1220', 0.5)
  const [r, g, b] = hexToRgb(primary)

  return {
    '--color-primary': primary,
    '--color-primary-rgb': `${r}, ${g}, ${b}`,
    '--color-on-primary': onPrimary,
    '--color-primary-container': container,
    '--color-on-primary-container': onContainer,
    '--dialog-title-color': primary,
  }
}

/**
 * 任意自定义颜色的派生：
 * 1. 保持色相，限制/调整明度到适合当前亮暗模式的区间
 * 2. 保证 primary 与 on-primary 对比度 >= 4.5
 * 3. container/on-container 对比度不足时继续微调前景
 */
export function buildCustomAccentVars(inputColor, isDark = false) {
  const base = normalizeHex(inputColor)
  const { h, s: rawS, l: rawL } = rgbToHsl(hexToRgb(base))
  // 过高的饱和度在亮色/暗色下容易刺眼，做上限收敛
  const s = clamp(rawS, 0, 0.9)
  let l = isDark
    ? clamp(rawL, 0.58, 0.78)
    : clamp(rawL, 0.32, 0.58)

  let primary = rgbToHex(hslToRgb({ h, s, l }))
  let onPrimary = pickOnColor(primary)
  for (let i = 0; i < 80 && contrastRatio(primary, onPrimary) < 4.5; i++) {
    // 前景是深色 => 提高背景明度；前景是白色 => 降低背景明度
    const foregroundIsLight = relativeLuminance(onPrimary) > 0.5
    l = clamp(l + (foregroundIsLight ? -0.01 : 0.01), 0, 1)
    primary = rgbToHex(hslToRgb({ h, s, l }))
    onPrimary = pickOnColor(primary)
  }

  const vars = buildAccentVars(primary, isDark)
  // 极端情况下容器前景仍不足 4.5 时，继续向可读方向混合
  let onContainer = vars['--color-on-primary-container']
  const container = vars['--color-primary-container']
  let mixRatio = 0.5
  while (contrastRatio(container, onContainer) < 4.5 && mixRatio < 1) {
    onContainer = isDark
      ? mixColor(primary, '#ffffff', mixRatio)
      : mixColor(primary, '#0b1220', mixRatio)
    mixRatio += 0.05
  }
  return {
    ...vars,
    '--color-on-primary': onPrimary,
    '--color-on-primary-container': onContainer,
  }
}
