/**
 * 更新提醒状态管理
 * 模块级单例，供设置页（开关）、侧边栏 / 底部导航（红点微标）共享
 * 开关状态持久化到后端 app_settings（通过 sys_info 读取，通过 set_* 接口写入）
 *
 * 展示形态：
 *  - 当前版本提醒：菜单「设置」右侧的红色微标，由 hasUpdateBadge 驱动，不阻塞界面
 *  - 明细列表 notifications 仍会照常计算，供 UpdateNotifyBar.vue 等后续其它通知复用
 *
 * 数据来源（详见 checkUpdates）：
 *  - /settings/sys_info?keys=...  取 build_version / et_version / release_info / 开关项
 *  - /et_core/version_list        取内核 EasyTier 版本列表
 *  后端对 GitHub Release 结果有 60s 本地缓存，过期时返回旧值并后台刷新，因此轮询开销很小。
 */
import { ref, computed } from 'vue'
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

/**
 * 红点微标：只要存在任一待提醒的更新就亮起
 * 菜单「设置」项（侧边栏 / 底部导航）消费该状态，取代原来的底部横条
 */
const hasUpdateBadge = computed(() => notifications.value.length > 0)

// 已检查标记：避免同一时刻重复请求（首次加载 + 轮询 + 设置页同时触发时）
let checking = false
// 检查期间又有新的检查请求：等当前这次结束后补跑一次，避免开关切换被丢弃
let pendingRecheck = false
// 上次检查完成时间，用于「回到前台」时判断是否需要补一次
let lastCheckAt = 0
// 轮询定时器句柄
let pollTimer = null

// 定时拉取间隔：30 分钟。后端对 GitHub 结果有 60s 本地缓存，
// 轮询只会命中缓存或触发后台刷新，开销很小
const POLL_INTERVAL_MS = 30 * 60 * 1000
// 从后台切回前台时，距上次检查超过该间隔才补一次，避免频繁切页狂刷接口
const VISIBILITY_MIN_GAP_MS = 2 * 60 * 1000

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
    checkUpdates()
  }
}

// 开关变化后同步提醒：关闭时移除对应提醒，开启时重新检查
function refreshNotify(type, enabled) {
  if (!enabled) {
    notifications.value = notifications.value.filter(n => n.type !== type)
    return
  }
  checkUpdates()
}

// 检查更新，按开关状态生成通知列表
// 后端 release_info 缓存过期时会返回旧数据并后台刷新，首次无缓存时返回空数据，
// 因此当拿到的是空数据时延迟再检查一次，等待后台刷新写入缓存
// sysInfo 可传入已获取的 sys_info 数据（复用请求，避免重复拉取）
export async function checkUpdates(retry = true, sysInfo = null) {
  // 正在检查时：标记待补跑，当前这次结束后再跑一遍（开关切换等场景不能丢）
  if (checking) {
    pendingRecheck = true
    return
  }
  checking = true
  try {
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
    lastCheckAt = Date.now()

    // 首次启动后端无缓存时接口会先返回空数据并后台刷新，短延迟后重试一次
    // 传入 sysInfo 时，release_info 的缺失由调用方（Layout 的 loadRepoStats）负责重试
    const releaseMissing = !latestRelease && !latestPrerelease
    const kernelMissing = !kernelLatest
    const needRetry = kernelMissing || (releaseMissing && !sysInfo)
    if (retry && needRetry && result.length === 0) {
      setTimeout(() => { checkUpdates(false) }, 15000)
    }
  } finally {
    checking = false
    // 检查期间有新的请求：补跑一次（不再传 sysInfo，走实时接口）
    if (pendingRecheck) {
      pendingRecheck = false
      checkUpdates(false)
    }
  }
}

/**
 * 关闭通知明细（保留给后续其它通知形态使用，例如重新启用底部横条）
 * 注意：红点微标由 notifications 派生，调用后红点也会随之消失，
 * 下次 checkUpdates 成功时如果仍有新版本会重新亮起。
 */
export function dismissNotifications() {
  notifications.value = []
}

// 强制刷新一次（跳过「最近已检查」判断），供轮询与回到前台时使用
function pollOnce() {
  checkUpdates(false)
}

// 页面从后台切回前台时补一次检查（长时间挂机场景：定时器可能被浏览器节流）
function handleVisibilityChange() {
  if (document.visibilityState !== 'visible') return
  if (Date.now() - lastCheckAt < VISIBILITY_MIN_GAP_MS) return
  pollOnce()
}

/**
 * 启动前端定时拉取更新提醒
 * 由 Layout 在挂载时调用，卸载时用 stopUpdateNotifyPolling 清理
 * 定时器 + 可见性补检，保证长时间挂机也能发现新版本
 */
export function startUpdateNotifyPolling() {
  if (pollTimer) return
  pollTimer = setInterval(pollOnce, POLL_INTERVAL_MS)
  document.addEventListener('visibilitychange', handleVisibilityChange)
}

export function stopUpdateNotifyPolling() {
  if (pollTimer) {
    clearInterval(pollTimer)
    pollTimer = null
  }
  document.removeEventListener('visibilitychange', handleVisibilityChange)
}

export { kernelNotifyEnabled, appNotifyLevel, notifications, hasUpdateBadge }
