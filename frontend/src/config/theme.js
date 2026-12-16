/**
 * 主题管理模块
 * 统一管理主题相关的逻辑和状态
 * 使用 Varlet StyleProvider 进行主题定制
 * @see https://www.varletjs.com/#/zh-CN/themes
 */

import { ref } from 'vue'
import { StyleProvider } from '@varlet/ui'
import { accentPresets, resolveTheme, DEFAULT_CUSTOM_ACCENT } from './colors.js'
import { isValidHex, normalizeHex } from '../utils/color.js'
import { THEME_MODE_KEY, PERFORMANCE_GLASS_EFFECT } from './storage-keys.js'

// localStorage key
const STORAGE_KEY = THEME_MODE_KEY

// 主题状态
const isDark = ref(false)
const themeMode = ref('system') // 'system' | 'light' | 'dark'
const accentColor = ref('blue') // 强调色预设 key，或 custom 表示自定义
const customAccentColor = ref(DEFAULT_CUSTOM_ACCENT)

// 旧版预设 key 迁移到新的 4 色预设，避免升级后突然回到默认蓝
const LEGACY_ACCENT_MAP = {
  indigo: 'violet',
  magenta: 'berry',
  rose: 'berry',
  slate: 'teal',
  amber: 'blue',
}

const normalizeAccent = (key) => {
  const mapped = LEGACY_ACCENT_MAP[key] || key
  if (mapped === 'custom' || accentPresets.some(preset => preset.key === mapped)) {
    return mapped
  }
  return 'blue'
}

const normalizeCustomAccent = (color) => (
  isValidHex(color) ? normalizeHex(color) : DEFAULT_CUSTOM_ACCENT
)

// 获取系统主题偏好
const getSystemTheme = () => {
  return window.matchMedia('(prefers-color-scheme: dark)').matches
}

// 应用主题 - 使用 Varlet StyleProvider
const applyTheme = (mode) => {
  themeMode.value = mode
  const shouldBeDark = mode === 'dark' || (mode === 'system' && getSystemTheme())
  isDark.value = shouldBeDark

  // 获取主题配置：基础主题 + 当前强调色派生
  const theme = resolveTheme(shouldBeDark, accentColor.value, customAccentColor.value)

  // 使用 Varlet StyleProvider 应用主题
  StyleProvider(theme)

  // 同步设置 CSS 变量到 html 元素，确保非 Varlet 组件也能使用
  const root = document.documentElement
  Object.entries(theme).forEach(([key, value]) => {
    root.style.setProperty(key, value)
  })

  // 设置 dark class 用于自定义样式
  document.documentElement.classList.toggle('dark', shouldBeDark)

  // 通知 Android 更新状态栏外观 支持（手机亮模式下，H5暗模式，状态栏字体变白色）
  if (window.AndroidBridge) {
    window.AndroidBridge.setThemeMode(mode)
  }
}

// 保存主题设置到 localStorage
const saveTheme = (mode) => {
  localStorage.setItem(STORAGE_KEY, JSON.stringify({
    mode,
    isDark: isDark.value,
    accent: accentColor.value,
    customAccent: customAccentColor.value,
  }))
}

// 从 localStorage 加载主题设置
const loadTheme = () => {
  const saved = localStorage.getItem(STORAGE_KEY)
  if (saved) {
    try {
      const { mode, accent, customAccent } = JSON.parse(saved)
      customAccentColor.value = normalizeCustomAccent(customAccent)
      accentColor.value = normalizeAccent(accent)
      if (mode && ['system', 'light', 'dark'].includes(mode)) {
        applyTheme(mode)
        return mode
      }
    } catch (error) {
      console.error('解析主题设置失败:', error)
    }
  }
  // 默认使用系统主题
  applyTheme('system')
  return 'system'
}

// 切换主题模式
export const setThemeMode = (mode) => {
  applyTheme(mode)
  saveTheme(mode)
}

// 切换强调色预设
export const setAccentColor = (key) => {
  const next = normalizeAccent(key)
  if (accentColor.value === next) return
  accentColor.value = next
  applyTheme(themeMode.value)
  saveTheme(themeMode.value)
}

// 应用自定义强调色（同时切换到 custom 档位并持久化）
export const setCustomAccentColor = (hex) => {
  customAccentColor.value = normalizeCustomAccent(hex)
  accentColor.value = 'custom'
  applyTheme(themeMode.value)
  saveTheme(themeMode.value)
}

// 监听系统主题变化
const listenSystemThemeChange = () => {
  const mediaQuery = window.matchMedia('(prefers-color-scheme: dark)')
  const handler = () => {
    if (themeMode.value === 'system') {
      applyTheme('system')
    }
  }
  mediaQuery.addEventListener('change', handler)
}

// 模块加载时自动初始化主题
const init = () => {
  loadTheme()
  listenSystemThemeChange()
}

// 执行初始化（在 DOM 就绪后）
if (typeof window !== 'undefined') {
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', init)
  } else {
    init()
  }
}

// 毛玻璃效果开关
const glassEffectEnabled = ref(true)

const initGlassEffect = () => {
  const saved = localStorage.getItem(PERFORMANCE_GLASS_EFFECT)
  if (saved !== null) {
    try {
      const enabled = JSON.parse(saved)
      glassEffectEnabled.value = enabled
      setGlassEffect(enabled)
    } catch (e) {
      console.error('解析毛玻璃设置失败:', e)
    }
  }
}

export const setGlassEffect = (enabled) => {
  glassEffectEnabled.value = enabled
  localStorage.setItem(PERFORMANCE_GLASS_EFFECT, JSON.stringify(enabled))
  document.documentElement.classList.toggle('no-glass', !enabled)
}

// 初始化毛玻璃效果
if (typeof window !== 'undefined') {
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', initGlassEffect)
  } else {
    initGlassEffect()
  }
}

// 主题选项配置
export const themeOptions = [
  { label: 'settings.theme.auto', value: 'system', icon: 'palette-outline' },
  { label: 'settings.theme.light', value: 'light', icon: 'white-balance-sunny' },
  { label: 'settings.theme.dark', value: 'dark', icon: 'weather-night' }
]

// 对外导出响应式状态
export { isDark, themeMode, accentColor, customAccentColor, accentPresets, glassEffectEnabled }