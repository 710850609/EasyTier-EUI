/**
 * 异步下载进度轮询通用工具
 * 用法:
 *   const { startDownload, progress, downloadingKey, downloading } = useAsyncDownload(
 *     async (params) => { ... },  // startDownloadFunc, 返回 { download_id }
 *     async ({download_id}) => { ... }, // queryProgressFunc, 返回进度
 *     (download_id) => { ... },  // buildResultUrl, 完成时打开
 *     3000  // poll interval
 *   )
 *   await startDownload(key, params)
 */
import { ref, computed, onUnmounted } from 'vue'
import toast from '../components/toast.js'
import i18n from '../locales/index.js'
import { appendDownloadToken } from './download.js'

const { t } = i18n.global

export function useAsyncDownload(startDownloadFunc, queryProgressFunc, buildResultUrl, pollInterval = 1500) {
  const downloadingKey = ref(null)
  const progress = ref(null)
  let pollTimer = null

  const downloading = computed(() => downloadingKey.value !== null)

  function stopPolling() {
    if (pollTimer) {
      clearInterval(pollTimer)
      pollTimer = null
    }
  }

  onUnmounted(() => {
    if (pollTimer) {
      toast.info(t('download.background', { key: downloadingKey.value }))
    }
    // stopPolling()
  })

  async function startDownload(key, params) {
    stopPolling()
    downloadingKey.value = key
    progress.value = { current_progress: 0, description: t('download.initializing'), status: 0 }

    try {
      const resp = await startDownloadFunc(params)
      const downloadId = resp.data.download_id

      pollTimer = setInterval(async () => {
        try {
          const result = await queryProgressFunc({ download_id: downloadId })
          progress.value = result.data
          if (result.data.status !== 0) {
            stopPolling()
            downloadingKey.value = null
            if (result.data.status === 2) {
              toast.error(result.data.description || t('download.failed'))
              progress.value = null
            } else {
              toast.success(result.data.description + '\n' + t('download.start'))
              const downloadUrl = buildResultUrl({ download_id: downloadId })
              const fileName = result.data.file_name || ''
              // 追加一次性令牌，绕过外部下载器无法携带 HttpOnly Cookie 的限制
              const finalUrl = await appendDownloadToken(downloadUrl)
              if (typeof window.pywebview !== 'undefined') {
                // pywebview 模式：委托给系统浏览器下载
                window.pywebview.api.window_open(finalUrl)
              } else if (window.AndroidBridge && window.AndroidBridge.downloadFile) {
                // AndroidBridge 模式：委托应用发起下载
                console.log(`AndroidBridge available, using downloadFile: ${finalUrl} , fileName: ${fileName}`)
                window.AndroidBridge.downloadFile(finalUrl, fileName)
              } else {
                // 浏览器模式：使用 <a> 标签点击触发下载，不会被 popup blocker 拦截
                const a = document.createElement('a')
                a.href = finalUrl
                a.download = ''
                document.body.appendChild(a)
                a.click()
                document.body.removeChild(a)
              }
              progress.value = null
            }
          }
        } catch (e) {
          stopPolling()
          downloadingKey.value = null
          progress.value = null
          throw e
        }
      }, pollInterval)

    } catch (e) {
      downloadingKey.value = null
      progress.value = null
      throw e
    }
  }

  return { startDownload, progress, downloadingKey, downloading, stopPolling }
}