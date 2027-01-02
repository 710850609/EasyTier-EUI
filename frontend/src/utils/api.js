/**
 * API 请求封装
 * 统一管理 HTTP 请求和基础路径
 */
import toast from '../components/toast.js'
import { getLanguage } from '../locales/index.js'
import { notifyAuthRequired } from './auth.js'

// 前端语言代码 → Accept-Language header 值映射
const LANG_TO_ACCEPT_LANGUAGE = {
  zh: 'zh-CN',
  zhtw: 'zh-TW',
  en: 'en-US',
  de: 'de-DE',
  fr: 'fr-FR',
  ja: 'ja-JP',
}

// 运行期按当前页面（index.html）所在目录推导 API 前缀。
// 例如 /cgi-bin/easytier-eui/ -> /cgi-bin/easytier-eui/api，
// /cgi/ThirdParty/EasyTier-EUI/index.cgi/ -> .../index.cgi/api，
// /app/EasyTier-EUI/ -> /app/EasyTier-EUI/api。
// 这样同一份前端 dist 可以挂载在任意 base_uri 下，无需按平台重新构建。
function resolveApiBase() {
  const dir = new URL('./', document.baseURI).pathname
  return `${dir.replace(/\/+$/, '')}/api`
}

const API_BASE = resolveApiBase()
// console.log(API_BASE)

// 活跃的 AbortController 映射，用于取消请求
const pendingControllers = new Map()

// 清理超时的请求
function cleanupTimeout() {
  const now = Date.now()
  for (const [key, { timestamp, controller }] of pendingControllers) {
    if (now - timestamp > 60000) {
      controller.abort()
      pendingControllers.delete(key)
    }
  }
}

// 定期清理，保存引用以便在 HMR 时清除
const cleanupInterval = setInterval(cleanupTimeout, 30000)

// HMR 热更新时清除旧定时器
if (import.meta.hot) {
  import.meta.hot.dispose(() => {
    clearInterval(cleanupInterval)
    for (const [, { controller }] of pendingControllers) {
      controller.abort()
    }
    pendingControllers.clear()
  })
}

function getFullUrl(url, data) {
  url = url.startsWith('http') ? url : `${window.location.origin}${API_BASE}${url}`
  let search_parts = ''
  Object.keys(data || {}).forEach(key => {
    search_parts += `&${key}=${data[key]}`
  })
  if (url.indexOf('?') > 0) {
    url += search_parts
  } else {
    url += '?' + search_parts.substring(1)
  }
  return url
}

/**
 * 取消指定请求
 * @param {string} requestId - 请求唯一标识
 */
export function cancelRequest(requestId) {
  const entry = pendingControllers.get(requestId)
  if (entry) {
    entry.controller.abort()
    pendingControllers.delete(requestId)
    console.log(`Request ${requestId} cancelled`)
  }
}

/**
 * 取消所有活跃请求
 */
export function cancelAllRequests() {
  const entries = [...pendingControllers]
  pendingControllers.clear()
  for (const [, { controller }] of entries) {
    controller.abort()
  }
  console.log('All requests cancelled')
}

/**
 * 发送 HTTP 请求
 * @param {string} url - 请求路径（会自动拼接 API_BASE）
 * @param {Object} options - fetch 选项
 * @param {Object} otherOptions - 其他选项
 * @param {number} otherOptions.timeout - 请求超时时间(ms)，默认30000
 * @param {string} otherOptions.requestId - 请求唯一标识，用于取消
 * @returns {Promise} - 返回响应数据
 */
async function request(url, options = {}, otherOptions = {}) {
  const toastError = (otherOptions.toastError === undefined || otherOptions.toastError == null) ? true : otherOptions.toastError
  const fullUrl = getFullUrl(url)
  const requestId = otherOptions.requestId || `${Date.now()}-${Math.random().toString(36).substr(2, 9)}`
  const timeout = otherOptions.timeout || 30000 // 默认30秒超时
  
  // 创建新的 AbortController
  const controller = new AbortController()
  const signal = controller.signal
  
  // 保存控制器
  pendingControllers.set(requestId, { controller, timestamp: Date.now() })
  
  const defaultOptions = {
    headers: {
      'Content-Type': 'application/json',
      'Accept-Language': LANG_TO_ACCEPT_LANGUAGE[getLanguage()] || 'zh-CN',
      ...options.headers
    },
    // 访问令牌由 HttpOnly Cookie 携带，同源请求自动附带，无需手动注入
    credentials: 'same-origin',
    signal
  }
  
  let timeoutId
  let isTimeout = false
  
  try {
    // 设置超时
    timeoutId = setTimeout(() => {
      isTimeout = true
      controller.abort()
      console.warn(`Request to ${fullUrl} timed out after ${timeout}ms`)
    }, timeout)
    
    const response = await fetch(fullUrl, { ...defaultOptions, ...options })
    
    clearTimeout(timeoutId)
    
    // 鉴权失败：令牌缺失或过期，通知上层弹出登录界面
    // 令牌续期由后端通过 Set-Cookie 自动更新，前端无需处理
    if (response.status === 401 && response.headers.get('X-Auth-Required') === '1') {
      notifyAuthRequired()
      const authError = new Error('需要访问令牌')
      authError.skipToast = true
      throw authError
    }
    
    const contentType = response.headers.get('content-type')
    if (!response.ok) {
      console.error(response)
      let message
      if (contentType && contentType.includes('application/json')) {
        const data = await response.json()
        message = data.data || 'Status error 500'
      } else {
        message = `HTTP status: ${response.status}\n${fullUrl}`
      }
      const error = new Error(message)
      error.status = response.status
      // 后端通过 Retry-After 头告知限流等待时长，供登录/改密等场景展示倒计时
      const retryAfter = response.headers.get('Retry-After')
      if (retryAfter != null && retryAfter !== '') {
        error.retryAfter = parseInt(retryAfter, 10) || 0
      }
      throw error
    }    
    // 根据响应类型解析数据
    if (contentType && contentType.includes('application/json')) {
      return await response.json().then(data => {
        if (data.code === 0) {
          return data
        }
        throw new Error(data.data || 'API error')
      })
    }
    return await response.text()
  } catch (error) {
    if (error.name === 'AbortError') {
      if (isTimeout) {
        const timeoutMsg = `请求超时 (${timeout / 1000}s): ${fullUrl}`
        console.error(timeoutMsg)
        if (toastError) {
          toast.error(timeoutMsg)
        }
        throw new Error(timeoutMsg)
      }
      console.warn(`Request ${requestId} was cancelled`)
      // 手动取消操作不提示错误
      throw error
    }
    
    console.error('API request failed:', error)
    if (toastError && !error.skipToast) {
      toast.error(error.message)
    }
    throw error
  } finally {
    clearTimeout(timeoutId)
    pendingControllers.delete(requestId)
  }
}

/**
 * GET 请求
 * @param {string} url - 请求路径
 * @param {Object} params - URL 参数
 * @param {Object} otherOptions - 其他选项
 * @param {number} otherOptions.timeout - 超时时间
 * @param {string} otherOptions.requestId - 请求标识
 * @returns {Promise}
 */
export function get(url, params = {}, otherOptions = {}) {
  const queryString = new URLSearchParams(params).toString()
  const fullUrl = queryString ? `${url}?${queryString}` : url
  return request(fullUrl, { method: 'GET' }, otherOptions)
}

/**
 * POST 请求
 * @param {string} url - 请求路径
 * @param {Object} data - 请求体数据
 * @param {Object} options - fetch 选项
 * @param {Object} otherOptions - 其他选项
 * @returns {Promise}
 */
export function post(url, data = {}, options = {}, otherOptions = {}) {
  return request(url, {
    method: 'POST',
    body: JSON.stringify(data),
    ...options
  }, otherOptions)
}

/**
 * PUT 请求
 * @param {string} url - 请求路径
 * @param {Object} data - 请求体数据
 * @param {Object} options - fetch 选项
 * @param {Object} otherOptions - 其他选项
 * @returns {Promise}
 */
export function put(url, data = {}, options = {}, otherOptions = {}) {
  return request(url, {
    method: 'PUT',
    body: JSON.stringify(data),
    ...options  
  }, otherOptions)
}

/**
 * DELETE 请求
 * @param {string} url - 请求路径
 * @param {Object} options - fetch 选项
 * @param {Object} otherOptions - 其他选项
 * @returns {Promise}
 */
export function del(url, options = {}, otherOptions = {}) {
  return request(url, { method: 'DELETE', ...options }, otherOptions) 
}

// API 接口定义
export const api = {
  // 节点相关
  monitor: {
    getList: (params = {}) => get('/monitor/list', params, {toastError: false}),
    getLogs: (params = {}) => get('/monitor/get_logs', params, { toastError: false }),
  },
  
  // 配置相关
  configs: {
    save: (data) => post('/configs/save', data, {}, {toastError: false}),
    saveToml: (data) => post('/configs/save_toml', data),
    get: (profile) => get('/configs/get', profile ? { profile: profile } : {}),
    getToml: (profile) => get('/configs/get_toml', profile ? { profile } : {}),
    getShareConfigDownloadUrl: (profile) => getFullUrl('/configs/download_share_config', profile ? { profile } : {}),
    getShareConfigStr: (profile) => get('/configs/get_share_config_str', profile ? { profile } : {}),
    listConfigStatus: () => get('/configs/list_config_status', {}, {toastError: false}),
    listConfigFiles: () => get('/configs/list_config_files', {}, {toastError: false}),
    delete: (profile) => post('/configs/delete', { profile }, {}, {toastError: false}),
    rename: (oldProfile, newProfile) => post('/configs/rename', { oldProfile, newProfile }, {}, {toastError: false}),
    getLanIps: () => get('/configs/list_lan_ips', {}),
    parseToml: (data) => post('/configs/parse_toml', data, {}, {toastError: false}),
  },
  peers: {
    checkPeers: (params = {}) => get('/peers/check_peers', params),
    publicPeers: (params = {}) => get('/peers/public_peers', params),
    setEuiPeerSource: (params = {}) => post('/peers/set_eui_peer_source', params),
    getEuiPeerSource: (params = {}) => post('/peers/get_eui_peer_source', params),
    setPeerSource: (params = {}) => post('/peers/set_peer_source', params),
  },
  // 服务相关
  services: {
    status: (profile) => get('/services/status', { profile: profile }),
    restart: (profile) => post('/services/restart', { profile: profile }),
    start: (profile) => post('/services/start', { profile: profile }, {toastError: false}),
    stop: (profile) => post('/services/stop', { profile: profile }),
    systemService: (profile, enabled) => post('/services/system_service', { profile, enabled }),
    autoStart: (profile, enabled) => post('/services/auto_start', { profile, enabled }),
  },
  
  // 窗口相关
  windows: {
    getDownloadMgrProUrl: (data) => getFullUrl('/windows/download_mgr_pro', data),
    startMgrDownload: (data) => post('/windows/download_mgr_pro', data),
    getMgrDownloadProgress: (data) => get('/windows/get_download_mgr_pro_progress', data),
    getMgrDownloadResultUrl: (data) => getFullUrl('/windows/download_mgr_pro_result', data),
  },

  // easytier-lite 相关
  etEui: {
    getDownloadEasyTierEuiUrl: (data) => getFullUrl('/et_eui/download_easytier_eui', data),
    startDownload: (data) => post('/et_eui/download_easytier_eui', data),
    getDownloadProgress: (data) => get('/et_eui/get_download_progress', data),
    getDownloadResultUrl: (data) => getFullUrl('/et_eui/download_result', data),
    update: (data) => post('/et_eui/update', data, {}, {toastError: false}),
    getUpdateProgress: (data) => get('/et_eui/get_update_progress', data, {toastError: false}),
    getReleaseInfo: (data) => get('/et_eui/get_release_info', data),
  },
  // ET 核心相关
  etCore: {
    // getReleaseInfo: (data) => get('/et_core/get_release_info', data),
    getVersionList: (params = {}) => get('/et_core/version_list', params),
    install: (data) => post('/et_core/install', data, {}, {toastError: false}),
    getInstallProgress: (data) => get('/et_core/get_install_progress', data, {toastError: false}),
    getEtLogLevel: (params = {}) => get('/et_core/get_log_level', params),
    setEtLogLevel: (params = {}) => post('/et_core/set_log_level', params),
    getVersionChangeLog: (params = {}) => get('/et_core/version_changelog', params),
  },
  // 设置相关
  settings: {
    getSysInfo: (params = {}, otherOptions = {}) => get('/settings/sys_info', params, { toastError: false, ...otherOptions }),
    getGithubMirrors: (params = {}, otherOptions = {}) => get('/settings/github_mirrors', params, otherOptions),
    deleteCache: () => post('/settings/delete_cache'),
    releaseConfig: () => post('/settings/release_eui_config'),
    getLogLevel: () => get('/settings/get_log_level', {}, { toastError: false }),
    setLogLevel: (params = {}) => post('/settings/set_log_level', params),
    getLogs: (params = {}) => get('/settings/get_logs', params, { toastError: false }),
    deleteLog: () => post('/settings/delete_log'),
    getDownloadLogUrl: () => getFullUrl('/settings/download_log'),
    // setEnabledStartRecovery: (params = {}) => post('/settings/enabled_start_recovery', params),
    setWebviewDebug: (params = {}) => post('/settings/set_webview_debug', params),
    setIgnoreSslErrors: (params = {}) => post('/settings/set_ignore_ssl_errors', params),
    setHttpsEnabled: (params = {}) => post('/settings/set_https_enabled', params),
    setSystemTrayEnabled: (params = {}) => post('/settings/set_system_tray_enabled', params),
    setUpdateNotifyKernel: (params = {}) => post('/settings/set_update_notify_kernel', params, {}, { toastError: false }),
    setUpdateNotifyAppLevel: (params = {}) => post('/settings/set_update_notify_app_level', params, {}, { toastError: false }),
    restartWeb: () => post('/settings/restart_web'),
  },
  // et app
  etApp: {
    getDownloadUrl: (params = {}) => get('/et_app/get_download_url', params),
    getAppInfo: (params = {}) => get('/et_app/get_app_info', params),
  },
  // 访问鉴权
  auth: {
    login: (password) => post('/auth/login', { password }, {}, { toastError: false }),
    setPassword: (password, oldPassword) => post('/auth/set_password', { password, old_password: oldPassword }, {}, { toastError: false }),
    setLocalAccessAuth: (params = {}) => post('/auth/set_local_access_auth', params, {}, { toastError: false }),
    setTokenTtl: (params = {}) => post('/auth/set_token_ttl', params, {}, { toastError: false }),
    resetPassword: () => post('/auth/reset_password', {}, {}, { toastError: false }),
    getDownloadToken: () => get('/auth/get_download_token', {}, { toastError: false }),
  },
  // STUN 穿透相关
  openwrt: {
    getStatus: () => get('/openwrt/get_status', {}, { toastError: false }),
    setEnabled: (enabled) => post('/openwrt/set_enabled', { enabled }, {}, { toastError: false }),
    setProfile: (profile, access) => post('/openwrt/set_profile', { profile, access }, {}, { toastError: false }),
  },
  stun: {
    getNatmapVersion: () => get('/stun/natmap_version', {}, { toastError: false }),
    installNatmap: () => post('/stun/natmap_install'),
    startStun: (config) => post('/stun/start_stun', config),
    stopStun: (id) => post('/stun/stop_stun', { id }),
    listStun: () => get('/stun/list_stun', {}, { toastError: false }),
    saveStun: (id, config) => post('/stun/save_stun', { id, config }),
    deleteStun: (id) => post('/stun/delete_stun', { id }),
    testPushTxtRecord: (config) => post('/stun/test_push_txt', config),
    natCheck: () => get('/stun/nat_check', {}, { toastError: false }),
    getBootAutostart: () => get('/stun/get_boot_autostart', {}, { toastError: false }),
    setBootAutostart: (enabled) => post('/stun/set_boot_autostart', { enabled }, {}, { toastError: false }),
  },
}

// 导出基础配置
export { API_BASE }
export default api