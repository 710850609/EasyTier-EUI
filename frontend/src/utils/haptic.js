/**
 * 触觉反馈（震动）工具函数
 * 优先通过原生桥接调用 Android 系统预定义点击触感，回退到 Web Vibration API
 *
 * 开关：设置页「外观与触感 → 震动反馈」控制，持久化在 localStorage。
 * 所有对外暴露的触发函数都会先检查开关，关闭后静默返回（调用方无需判断）。
 *
 * 关于「某些浏览器没有震动」：
 *  - 打包的 Android App 走 AndroidBridge（系统原生 Vibrator），一定有震动
 *  - 普通浏览器走 navigator.vibrate（W3C Vibration API），需要内核支持。
 *    部分第三方浏览器（如 Via、部分国产 WebView 壳）未实现该 API，
 *    或系统关闭了「触摸振动」，此时调用会被静默忽略，前端无法绕过。
 */

import { HAPTIC_ENABLED_KEY } from '../config/storage-keys.js'

// 震动总开关，默认开启（与旧行为一致，用户升级后不会突然失去反馈）
let hapticEnabled = true

// 从 localStorage 读取开关状态（模块加载时同步执行，保证首次点击就已生效）
const loadHapticSetting = () => {
  try {
    const saved = localStorage.getItem(HAPTIC_ENABLED_KEY)
    if (saved !== null) {
      hapticEnabled = JSON.parse(saved) !== false
    }
  } catch (e) {
    console.error('解析震动反馈设置失败:', e)
  }
}
loadHapticSetting()

/** 当前震动是否开启（供设置页初始化 switch） */
export const isHapticEnabled = () => hapticEnabled

/** 设置震动开关并持久化 */
export const setHapticEnabled = (enabled) => {
  hapticEnabled = !!enabled
  try {
    localStorage.setItem(HAPTIC_ENABLED_KEY, JSON.stringify(hapticEnabled))
  } catch (e) {
    console.error('保存震动反馈设置失败:', e)
  }
}

/** 当前环境是否具备震动能力（原生桥接或浏览器 Vibration API） */
export const isHapticSupported = () => {
  if (window.AndroidBridge) {
    const bridge = window.AndroidBridge
    if (bridge.hapticClick || bridge.hapticTick || bridge.vibrate) return true
  }
  return typeof navigator !== 'undefined' && typeof navigator.vibrate === 'function'
}

/**
 * 统一的底层震动出口（单次时长，单位 ms）
 * 注意：不使用多段模式（[振动, 停顿, 振动]）。
 * 多段模式在 Android 上会产生明显的「嗡—嗡」拖音，不如单次清脆。
 */
const fire = (durationMs) => {
  if (window.AndroidBridge && window.AndroidBridge.vibrate) {
    window.AndroidBridge.vibrate(durationMs)
    return
  }
  if (navigator.vibrate) {
    navigator.vibrate(durationMs)
  }
}

/**
 * 触发一次点击触感反馈（用于菜单、按钮点击）
 */
export const vibrate = () => {
  if (!hapticEnabled) return

  // Android WebView 中优先使用系统预定义点击触感（最符合原生底部导航反馈）
  if (window.AndroidBridge && window.AndroidBridge.hapticClick) {
    window.AndroidBridge.hapticClick()
    return
  }
  fire(15)
}

/**
 * 滚动到边界时的触感（顶/底）
 *
 * 手感设计：
 *  - App 内优先走 hapticTick（Android 10+ 的 EFFECT_TICK），比点击的 EFFECT_CLICK
 *    弱一档，是系统为「轻微刻度感」设计的效果。边界震动属于高频事件，
 *    用更轻的效果能保留「到边了」的确认感，又不会打扰。
 *  - 两者都是系统预定义触感，因此都清脆短促、无尾音。
 *    之前的 [8, 40, 8] 两段脉冲中间有 40ms 停顿，听起来像「嗡—嗡」，已弃用。
 *  - 旧 APK（只有 vibrate 方法）或浏览器回退到 10ms 单次震动。
 *  - 冷却作为兜底：即使上层逻辑异常重复调用，也不会连续震动。
 */
const EDGE_COOLDOWN = 400
const lastEdgeAt = { top: 0, bottom: 0 }

export const vibrateEdge = (edge = 'bottom') => {
  if (!hapticEnabled) return

  const now = Date.now()
  if (now - lastEdgeAt[edge] < EDGE_COOLDOWN) return
  lastEdgeAt[edge] = now

  // 优先使用更轻的系统刻度触感（比按钮点击弱一档，适合高频的边界反馈）
  if (window.AndroidBridge && window.AndroidBridge.hapticTick) {
    window.AndroidBridge.hapticTick()
    return
  }
  // 旧 APK：没有 hapticTick 时退回 hapticClick，手感仍然清脆
  if (window.AndroidBridge && window.AndroidBridge.hapticClick) {
    window.AndroidBridge.hapticClick()
    return
  }
  // 浏览器：单次短脉冲，不要多段模式
  fire(10)
}

export default {
  vibrate,
  vibrateEdge,
  isHapticEnabled,
  isHapticSupported,
  setHapticEnabled
}
