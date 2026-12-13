/**
 * 更新提醒状态管理
 * 模块级单例，供设置页（开关）与全局底部横条共享
 * 开关状态持久化到后端 app_settings（通过 sys_info 读取，通过 set_* 接口写入）
 */
import { ref } from 'vue'
import api from '../utils/api.js'
// 版本比较统一走 utils/version.js，与设置页「可升级」提示保持一致（支持 v 前缀、多段数字和构建后缀）
import { isNewerVersion, normalizeVersion } from '../utils/version.js'

// 开关状态（内核提醒默认开启）
const kernelNotifyEnabled = ref(true)

// 应用更新提醒档位：off | stable | prerelease（prerelease 同时包含稳定版提醒，默认预发版）
const APP_NOTIFY_LEVELS = ['off', 'stable', 'prerelease']
const DEFAULT_APP_NOTIFY_LEVEL = 'prerelease'
const appNotifyLevel = ref(DEFAULT_APP_NOTIFY_LEVEL)

const normalizeNotifyLevel = (level) => (
  APP_NOTIFY_LEVELS.includes(level) ? level : DEFAULT_APP_NOTIFY_LEVEL
)

// 待展示通知：[{ type: 'kernel' | 'stable' | 'prerelease', version }]
const notifications = ref([])

// 用户已关闭横条，避免延迟重试再次弹出
let dismissed = false

function applySettings(sysInfo) {
  if (!sysInfo) return
  if (sysInfo.update_notify_kernel !== undefined) {
    kernelNotifyEnabled.value = !!sysInfo.update_notify_kernel
  }
  if (sysInfo.update_notify_app_level !== undefined) {
    appNotifyLevel.value = normalizeNotifyLevel(sysInfo.update_notify_app_level)
  }
}

// 将 sys_info 返回的开关字段同步到本地状态
export function applyUpdateNotifySettings(sysInfo) {
  applySettings(sysInfo)
}

export const setKernelNotify = (v) => {
  kernelNotifyEnabled.value = v
  api.settings.setUpdateNotifyKernel({ enabled: v }).catch(() => {})
  refreshNotify('kernel', v)
}

// 应用更新提醒档位（进阶式）：关闭 < 稳定版 < 预发版（预发档位同时包含稳定版提醒）
export const setAppNotifyLevel = async (level) => {
  const next = normalizeNotifyLevel(level)
  if (appNotifyLevel.value === next) return

  appNotifyLevel.value = next

  // 应用类提醒先清空，再按新档位重新检查；内核提醒不受影响
  notifications.value = notifications.value.filter(n => n.type === 'kernel')

  // 先等档位落盘，避免后续 sys_info 读到旧值把界面改回去
  await api.settings.setUpdateNotifyAppLevel({ level: next }).catch(() => {})
  if (next !== 'off') {
    dismissed = false
    checkUpdates()
  }
}

// 开关变化后同步横条：关闭时移除对应提醒，开启时重新检查
function refreshNotify(type, enabled) {
  if (!enabled) {
    notifications.value = notifications.value.filter(n => n.type !== type)
    return
  }
  dismissed = false
  checkUpdates()
}

// 检查更新，按开关状态生成通知列表
// 后端 release_info 缓存过期时会返回旧数据并后台刷新，首次无缓存时返回空数据，
// 因此当拿到的是空数据时延迟再检查一次，等待后台刷新写入缓存
// sysInfo 可传入已获取的 sys_info 数据（复用请求，避免重复拉取）
export async function checkUpdates(retry = true, sysInfo = null) {
  if (dismissed) return
  const [sysRes, kernelRes] = await Promise.allSettled([
    sysInfo ? Promise.resolve({ data: sysInfo }) : api.settings.getSysInfo({
      keys: 'build_version,et_version,release_info,update_notify_kernel,update_notify_app_level',
    }),
    api.etCore.getVersionList({ refresh: false }),
  ])

  const sys = sysRes.status === 'fulfilled' ? (sysRes.value?.data || {}) : {}
  applySettings(sys)
  const buildVersion = sys.build_version || ''
  const etVersion = sys.et_version || ''
  const releaseInfo = sys.release_info || {}

  let kernelLatest = ''
  if (kernelRes.status === 'fulfilled') {
    const versions = kernelRes.value?.data?.versions || []
    kernelLatest = versions[0]?.version || ''
    if (kernelLatest === 'Nightly') kernelLatest = versions[1]?.version || ''
  }

  const result = []
  if (kernelNotifyEnabled.value && etVersion && kernelLatest && isNewerVersion(kernelLatest, etVersion)) {
    result.push({ type: 'kernel', version: normalizeVersion(kernelLatest) })
  }

  const notifyLevel = appNotifyLevel.value
  const latestRelease = releaseInfo.latest_release?.version
  if (notifyLevel !== 'off' && buildVersion && latestRelease && isNewerVersion(latestRelease, buildVersion)) {
    result.push({ type: 'stable', version: normalizeVersion(latestRelease) })
  }

  const latestPrerelease = releaseInfo.latest_prerelease?.version
  if (notifyLevel === 'prerelease' && buildVersion && latestPrerelease && isNewerVersion(latestPrerelease, buildVersion)) {
    result.push({ type: 'prerelease', version: normalizeVersion(latestPrerelease) })
  }

  notifications.value = result

  // 首次启动后端无缓存时接口会先返回空数据并后台刷新，短延迟后重试一次
  // 传入 sysInfo 时，release_info 的缺失由调用方（Layout 的 loadRepoStats）负责重试
  const releaseMissing = !latestRelease && !latestPrerelease
  const kernelMissing = !kernelLatest
  const needRetry = kernelMissing || (releaseMissing && !sysInfo)
  if (retry && needRetry && result.length === 0) {
    setTimeout(() => { checkUpdates(false) }, 15000)
  }
}

// 关闭横条（会话内有效，下次启动重新检查）
export function dismissNotifications() {
  dismissed = true
  notifications.value = []
}

export { kernelNotifyEnabled, appNotifyLevel, notifications }