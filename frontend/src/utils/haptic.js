/**
 * 触觉反馈（震动）工具函数
 * 优先通过原生桥接调用 Android Vibrator，回退到 Web Vibration API
 */

/**
 * 触发一次短震动
 * @param {number} durationMs - 震动时长（毫秒），默认 15ms
 */
export const vibrate = (durationMs = 15) => {
  // Android WebView 中优先使用原生桥接
  if (window.AndroidBridge && window.AndroidBridge.vibrate) {
    window.AndroidBridge.vibrate(durationMs)
    return
  }
  // Web 环境回退到标准 Vibration API
  if (navigator.vibrate) {
    navigator.vibrate(durationMs)
  }
}

export default {
  vibrate
}