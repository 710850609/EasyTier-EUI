import api from './api.js'

/**
 * 把下载链接交给当前平台完成交付（统一直达文件与任务下载两条路径）
 *  - pywebview（桌面壳）：交给系统浏览器打开，内嵌 WebView 无法保存文件
 *  - AndroidBridge：交给系统下载器（第二个参数是文件名，可为空）
 *  - 普通浏览器：用 <a download> 触发，不会被 popup blocker 拦截
 * @param {string} url - 下载链接（已追加令牌）
 * @param {string} [fileName] - 下载文件名（可空）
 */
export function deliverDownloadUrl(url, fileName = '') {
  if (typeof window.pywebview !== 'undefined' && window.pywebview?.api?.window_open) {
    window.pywebview.api.window_open(url)
    return
  }
  if (window.AndroidBridge && window.AndroidBridge.downloadFile) {
    console.log(`AndroidBridge available, using downloadFile: ${url}`)
    window.AndroidBridge.downloadFile(url, fileName)
    return
  }
  const a = document.createElement('a')
  a.href = url
  a.download = fileName || ''
  document.body.appendChild(a)
  a.click()
  document.body.removeChild(a)
}

/**
 * 打开下载链接（兼容旧调用）
 * 与任务完成后的交付共用 deliverDownloadUrl：普通浏览器由 <a download> 触发，
 * 不再用 window.open（异步回调里容易被 popup blocker 拦掉）
 * @param {string} url - 下载链接
 */
export function openDownloadUrl(url) {
  deliverDownloadUrl(url)
}

/**
 * 为同源下载 URL 追加一次性令牌
 * 外部下载器（系统浏览器、Android DownloadManager）无法携带 HttpOnly Cookie，
 * 通过一次性令牌在 URL 查询参数中完成鉴权。未启用访问密码或获取失败时返回原 URL。
 * @param {string} url - 原始下载 URL
 * @returns {Promise<string>} - 追加 token 后的 URL
 */
export async function appendDownloadToken(url) {
  try {
    const resp = await api.auth.getDownloadToken()
    const token = resp.data && resp.data.token
    if (!token) {
      return url
    }
    const sep = url.includes('?') ? '&' : '?'
    return `${url}${sep}token=${encodeURIComponent(token)}`
  } catch (e) {
    console.warn(`获取下载令牌失败，回退为原始 URL: ${e.message}`)
    return url
  }
}
