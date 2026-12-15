/**
 * 全局任务进度中心
 *
 * 背景：内核安装 / 应用更新 / 资源下载都是「后端在跑、前端轮询」的长任务。
 * 之前状态和轮询都绑在页面组件里：切页时组件卸载，onUnmounted 清掉定时器，
 * 不但进度没了，页面里创建的常驻 loading toast 也永远等不到 clear() 而卡死。
 *
 * 设计要点：
 *  - 模块级单例任务表（tasks），生命周期与页面解耦：切页后任务继续，进度仍可查看
 *  - 轮询用 setTimeout 串行调度（上一次请求返回才排下一次），网络慢时不会请求堆积
 *  - 轮询失败不结束任务、不设超时：累计 errorCount，连续失败达到阈值后标记 stalled
 *    并展示「立即重试」，同时继续自动轮询；下一次成功自动清空错误并回到 running
 *  - 没有任何「按时间自动关闭运行中任务」的逻辑：GitHub 下载可能很慢，只有后端返回
 *    成功/失败、或手动重试才会推进状态
 *  - 终态任务（成功/失败）保留 FINISHED_LINGER_MS 毫秒后从任务表移除，仅用于页面
 *    进度条收尾展示
 */
import { reactive, computed, ref } from 'vue'

// 任务的业务 id：同 id 运行中不会重复发起
export const TASK_IDS = {
  DOWNLOAD_EUI: 'download:eui',
  DOWNLOAD_MGR: 'download:mgr',
  KERNEL_INSTALL: 'kernel-install',
  APP_UPDATE: 'app-update',
  APP_RESTART: 'app-restart',
}

// 连续失败达到该次数后标记 stalled（展示立即重试），但轮询不停止
const STALL_THRESHOLD = 5
// 终态任务在界面停留时长（只用于收尾展示，不是运行中超时）
export const FINISHED_LINGER_MS = 6000
const DEFAULT_INTERVAL = 1500

// id -> task（响应式）
const tasks = reactive({})
// id -> { token, interval, poll, onSuccess, onFail, resourceId, timer }
// 运行时句柄不放进响应式数据，避免定时器 id 触发无意义更新
const runtime = new Map()
// id -> 终态任务自动移除定时器
const lingerTimers = new Map()
// token 用来丢弃过期回调（同 id 重新发起任务后，旧回调不得再改状态）
let tokenSeq = 0

// 共享时钟：仅在存在运行中任务时每秒跳动，供「已用时」展示
export const taskNow = ref(Date.now())
let clockTimer = null

export function isTaskActive(task) {
  return !!task && (task.status === 'running' || task.status === 'stalled')
}

function syncClock() {
  const active = Object.values(tasks).some(isTaskActive)
  if (active && !clockTimer) {
    taskNow.value = Date.now()
    clockTimer = setInterval(() => {
      taskNow.value = Date.now()
    }, 1000)
  } else if (!active && clockTimer) {
    clearInterval(clockTimer)
    clockTimer = null
  }
}

function clearRuntimeTimer(rt) {
  if (rt && rt.timer) {
    clearTimeout(rt.timer)
    rt.timer = null
  }
}

function clearLingerTimer(id) {
  const timer = lingerTimers.get(id)
  if (timer) {
    clearTimeout(timer)
    lingerTimers.delete(id)
  }
}

function armLingerRemoval(id, task) {
  clearLingerTimer(id)
  const timer = setTimeout(() => {
    lingerTimers.delete(id)
    if (tasks[id] === task) delete tasks[id]
  }, FINISHED_LINGER_MS)
  lingerTimers.set(id, timer)
}

/** 移除任务及其所有定时器 */
export function removeTask(id) {
  const rt = runtime.get(id)
  if (rt) {
    clearRuntimeTimer(rt)
    runtime.delete(id)
  }
  clearLingerTimer(id)
  if (tasks[id]) {
    delete tasks[id]
    syncClock()
  }
}

/** 读取任务（响应式），不存在返回 null */
export function useTask(id) {
  return computed(() => tasks[id] || null)
}

/** 当前正在运行（含网络不稳定 stalled）的任务列表，按开始时间排序 */
export const activeTasks = computed(() =>
  Object.values(tasks)
    .filter(isTaskActive)
    .sort((a, b) => a.startedAt - b.startedAt)
)

function schedulePoll(id, rt, delay) {
  if (runtime.get(id) !== rt) return
  clearRuntimeTimer(rt)
  rt.timer = setTimeout(() => {
    rt.timer = null
    pollOnce(id, rt)
  }, delay)
}

async function pollOnce(id, rt) {
  const task = tasks[id]
  if (!task || runtime.get(id) !== rt) return

  let result
  try {
    result = await rt.poll(rt.resourceId)
  } catch (e) {
    if (runtime.get(id) !== rt) return
    task.errorCount += 1
    // 失败不结束任务、不设超时：继续自动轮询；达到阈值只切换为「网络不稳定」并显示重试
    if (task.errorCount >= STALL_THRESHOLD && task.status === 'running') {
      task.status = 'stalled'
      syncClock()
    }
    schedulePoll(id, rt, rt.interval)
    return
  }
  if (runtime.get(id) !== rt) return

  // 请求成功：错误计数归零，stalled 自动恢复 running
  if (task.errorCount > 0) task.errorCount = 0
  if (task.status === 'stalled') task.status = 'running'
  syncClock()

  const normalized = result || {}
  if (normalized.description != null) task.description = normalized.description
  if (normalized.progress != null && !Number.isNaN(Number(normalized.progress))) {
    task.progress = Math.max(0, Math.min(100, Number(normalized.progress)))
  }

  if (normalized.status === 'success') {
    finishTask(id, rt, 'success', normalized.raw)
    return
  }
  if (normalized.status === 'failed') {
    finishTask(id, rt, 'failed', normalized.raw)
    return
  }
  schedulePoll(id, rt, rt.interval)
}

function finishTask(id, rt, status, raw) {
  const task = tasks[id]
  if (!task || runtime.get(id) !== rt) return
  clearRuntimeTimer(rt)
  runtime.delete(id)
  task.status = status
  task.errorCount = 0
  syncClock()

  try {
    if (status === 'success') rt.onSuccess?.(raw, rt.resourceId)
    else rt.onFail?.(raw, rt.resourceId)
  } catch (e) {
    console.error('任务终态回调执行失败:', e)
  }

  // 终态收尾：只清理已经结束的任务展示，运行中的任务永远不会被这个定时器碰到
  armLingerRemoval(id, task)
}

/**
 * 启动一个任务
 * @param {Object} options
 * @param {string} options.id 任务唯一 id（TASK_IDS）
 * @param {string} [options.kind] 任务类型（用于图标/样式区分）
 * @param {string} [options.key] 附加标识（如下载的 windows-x86_64）
 * @param {string} [options.titleKey] 标题的 i18n key
 * @param {Object} [options.titleParams] 标题插值参数
 * @param {string} [options.description] 初始描述
 * @param {number|null} [options.progress=0] 初始进度（百分比，null 表示不确定进度）
 * @param {number} [options.interval=1500] 轮询间隔
 * @param {Function} [options.start] async () => resourceId，启动请求（可省略）
 * @param {Function} options.poll async (resourceId) => { status, progress, description, raw }
 * @param {Function} [options.onSuccess] (raw, resourceId) => void
 * @param {Function} [options.onFail] (raw, resourceId) => void
 * @returns {Promise<any>} start 请求完成即 resolve；start 失败则 reject（任务同时进入 failed）
 */
export function startTask(options) {
  const {
    id,
    kind = 'task',
    key = null,
    titleKey = '',
    titleParams = null,
    description = '',
    progress = 0,
    interval = DEFAULT_INTERVAL,
    start,
    poll,
    onSuccess,
    onFail,
  } = options

  // 同 id 任务仍在运行：不重复发起（避免连点 / 跨页重复触发）
  if (isTaskActive(tasks[id])) return Promise.resolve(tasks[id].resourceId)

  // 清理同 id 残留的终态任务与旧句柄
  removeTask(id)

  const token = ++tokenSeq
  tasks[id] = {
    id,
    kind,
    key,
    titleKey,
    titleParams,
    description,
    progress: progress == null ? null : progress,
    status: 'running',
    startedAt: Date.now(),
    errorCount: 0,
    retryCount: 0,
    token,
  }
  const task = tasks[id]
  const rt = {
    token,
    interval,
    poll,
    onSuccess,
    onFail,
    resourceId: undefined,
    timer: null,
  }
  runtime.set(id, rt)
  syncClock()

  const launch = async () => {
    if (typeof start === 'function') {
      let resourceId
      try {
        resourceId = await start()
      } catch (e) {
        if (runtime.get(id) === rt) {
          // 启动失败：任务进入 failed 并保留一小段展示，错误抛给调用方提示
          runtime.delete(id)
          task.status = 'failed'
          task.description = e?.message || task.description
          syncClock()
          armLingerRemoval(id, task)
        }
        throw e
      }
      if (runtime.get(id) !== rt) return resourceId
      rt.resourceId = resourceId
      task.resourceId = resourceId
      schedulePoll(id, rt, rt.interval)
      return resourceId
    }
    // 无启动请求（例如等待服务重启）：直接开始轮询
    schedulePoll(id, rt, rt.interval)
    return undefined
  }

  return launch()
}

/** 立即重试（用于网络不稳定 stalled 状态）：清零错误计数并立刻再轮询一次 */
export function retryTask(id) {
  const task = tasks[id]
  const rt = runtime.get(id)
  if (!task || !rt) return
  if (task.status !== 'stalled' && task.status !== 'running') return
  task.errorCount = 0
  task.retryCount += 1
  task.status = 'running'
  syncClock()
  clearRuntimeTimer(rt)
  pollOnce(id, rt)
}
