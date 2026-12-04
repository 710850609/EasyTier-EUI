/**
 * 触觉反馈（震动）工具函数
 * 优先通过原生桥接调用 Android 系统预定义点击触感，回退到 Web Vibration API
 */

/**
 * 触发一次点击触感反馈（用于菜单、按钮点击）
 */
export const vibrate = () => {
  // Android WebView 中优先使用系统预定义点击触感（最符合原生底部导航反馈）
  if (window.AndroidBridge && window.AndroidBridge.hapticClick) {
    window.AndroidBridge.hapticClick()
    return
  }
  // 兼容旧 APK（仅有 vibrate 方法时回退）
  if (window.AndroidBridge && window.AndroidBridge.vibrate) {
    window.AndroidBridge.vibrate(10)
    return
  }
  // Web 环境回退到标准 Vibration API
  if (navigator.vibrate) {
    navigator.vibrate(10)
  }
}

export default {
  vibrate
}