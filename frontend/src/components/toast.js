/**
 * Toast 命令式 API
 *
 * 实现说明：
 *  - 不再使用 Varlet 的 Snackbar：它的 allowMultiple 只是把多个 toast 以
 *    position: relative 依次下排（内部固定 top: 85%），没有数量上限、合并与排队，
 *    多条时会溢出屏幕（移动端两条就会超出可视区）。
 *  - 改为自建队列（ToastHost.vue）：最多同时 3 条 + 相同文案合并 + 超出排队。
 *
 * 对外契约保持不变（全项目 100+ 处调用、27 处依赖 clear/content），因此调用方零改动：
 *   const h = toast.loading('处理中')
 *   h.content = '进度 50%'   // 动态更新文案
 *   h.clear()                // 手动关闭
 *
 * 位置与视觉（见 ToastHost.vue）：
 *  - PC：右下角，避开侧栏；移动端：底部居中，避开底部导航与安全区
 *  - default/info/success/loading：玻璃质感，跟随设置页「毛玻璃效果」开关
 *  - error/warning：玻璃底 + 左侧语义色条（既保留通透感又能区分类型）
 */
import { createApp } from 'vue'
import i18n from '../locales/index.js'
import ToastHost from './ToastHost.vue'

const { t } = i18n.global

let hostApi = null
let hostContainer = null

/** 懒挂载 ToastHost 到 body（首次调用 toast 时才创建） */
function ensureHost() {
  if (hostApi) return hostApi

  hostContainer = document.createElement('div')
  hostContainer.id = 'toast-host'
  document.body.appendChild(hostContainer)

  const app = createApp(ToastHost)
  app.use(i18n)
  const instance = app.mount(hostContainer)
  hostApi = instance

  return hostApi
}

/**
 * 创建 Toast
 * @param {string} message 文案
 * @param {'default'|'success'|'warning'|'error'|'info'|'loading'} type
 * @param {number} duration 毫秒；0 表示常驻（需手动 clear）
 * @returns {{ clear: () => void, content: string }}
 */
function createToast(message, type = 'default', duration = 3000) {
  const host = ensureHost()
  return host.push({ content: message, type, duration })
}

export const toast = {
  success(message, duration = 3000) {
    return createToast(message, 'success', duration)
  },

  error(message, duration = 5000) {
    return createToast(message, 'error', duration)
  },

  warning(message, duration = 3000) {
    return createToast(message, 'warning', duration)
  },

  info(message, duration = 3000) {
    return createToast(message, 'info', duration)
  },

  loading(message = t('common.loading'), duration = 0) {
    return createToast(message, 'loading', duration)
  },

  /** 清空所有 toast */
  clearAll() {
    hostApi?.clearAll()
  }
}

export default toast
