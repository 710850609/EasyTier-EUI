/**
 * 访问鉴权
 * 访问令牌由后端通过 HttpOnly Cookie 管理，前端 JS 无法读取，
 * 从根本上阻断 XSS 窃取令牌；前端仅负责鉴权失败事件广播。
 */

// 鉴权失败事件名，App 层监听后弹出登录界面
export const AUTH_REQUIRED_EVENT = 'eui-auth-required'

/**
 * 广播鉴权失败事件（令牌过期/缺失）
 */
export function notifyAuthRequired() {
  window.dispatchEvent(new CustomEvent(AUTH_REQUIRED_EVENT))
}