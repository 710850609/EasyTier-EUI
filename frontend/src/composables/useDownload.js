/**
 * 下载任务业务封装
 *
 * 只负责两件事：
 *  1. 把「下载接口」接到通用任务引擎 useTaskProgress 上（启动 / 轮询 / 归一化状态）
 *  2. 下载完成后的文件交付（结果 URL -> 追加一次性令牌 -> 平台交付）
 *
 * 轮询/重试/跨页存活/计时都由 useTaskProgress 统一管理，
 * 页面卸载不会再打断下载任务（以前 useAsyncDownload 挂在页面里会丢进度并残留 toast）。
 */
import { computed } from 'vue'
import { api } from '../utils/api.js'
import toast from '../components/toast.js'
import i18n from '../locales/index.js'
import { appendDownloadToken, deliverDownloadUrl } from '../utils/download.js'
import { TASK_IDS, startTask, useTask, isTaskActive } from './useTaskProgress.js'

const { t } = i18n.global

// 下载来源：易组网（各平台共用一套接口）与 Windows 管理器（独立接口）
const DOWNLOAD_SOURCES = {
  eui: {
    taskId: TASK_IDS.DOWNLOAD_EUI,
    start: (params) => api.etEui.startDownload(params),
    progress: (params) => api.etEui.getDownloadProgress(params),
    resultUrl: (params) => api.etEui.getDownloadResultUrl(params),
  },
  mgr: {
    taskId: TASK_IDS.DOWNLOAD_MGR,
    start: (params) => api.windows.startMgrDownload(params),
    progress: (params) => api.windows.getMgrDownloadProgress(params),
    resultUrl: (params) => api.windows.getMgrDownloadResultUrl(params),
  },
}

/**
 * 下载任务 composable
 * @param {'eui'|'mgr'} source 下载来源
 */
export function useDownload(source = 'eui') {
  const cfg = DOWNLOAD_SOURCES[source]
  const task = useTask(cfg.taskId)

  // 正在下载的标识（如 windows-x86_64）；没有进行中的任务时为 null
  const downloadingKey = computed(() => {
    const cur = task.value
    return isTaskActive(cur) ? cur.key : null
  })

  /**
   * 开始下载
   * @param {string} key 下载项标识（如 windows-x86_64），用于按钮 loading 与防重
   * @param {object} params 传给后端启动接口的参数
   */
  const startDownload = (key, params) => {
    // 同来源已有下载在跑：不重复发起（页面入口已有提示，这里兜底）
    if (downloadingKey.value) return Promise.resolve()

    return startTask({
      id: cfg.taskId,
      kind: 'download',
      key,
      titleKey: 'task.downloading',
      titleParams: { key },
      description: t('download.initializing'),
      progress: 0,
      interval: 1500,
      start: async () => {
        const resp = await cfg.start(params)
        return resp.data.download_id
      },
      poll: async (downloadId) => {
        const resp = await cfg.progress({ download_id: downloadId })
        const data = resp.data || {}
        // 后端约定：status 0 下载中，2 失败，其余（1）成功
        const status = data.status === 0 ? 'running' : (data.status === 2 ? 'failed' : 'success')
        return {
          status,
          progress: Number(data.current_progress) || 0,
          description: data.description || '',
          raw: data,
        }
      },
      onSuccess: async (raw, downloadId) => {
        const desc = raw?.description || ''
        toast.success(desc ? `${desc}\n${t('download.start')}` : t('download.start'))
        // 结果 URL 与一次性令牌：外部下载器（系统浏览器 / Android DownloadManager）
        // 无法携带 HttpOnly Cookie，用 token 查询参数完成鉴权
        try {
          const downloadUrl = cfg.resultUrl({ download_id: downloadId })
          const finalUrl = await appendDownloadToken(downloadUrl)
          deliverDownloadUrl(finalUrl, raw?.file_name || '')
        } catch (e) {
          console.error('交付下载文件失败:', e)
          toast.error(t('download.failed'))
        }
      },
      onFail: (raw) => {
        toast.error(raw?.description || t('download.failed'))
      },
    })
  }

  return { startDownload, task, downloadingKey }
}
