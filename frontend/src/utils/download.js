import api from './api.js'

/**
 * 打开下载链接，Android 端优先使用系统下载器
 * @param {string} url - 下载链接
 */
export function openDownloadUrl(url) {
  if (window.AndroidBridge && window.AndroidBridge.downloadFile) {
    console.log(`AndroidBridge available, using downloadFile: ${url}`)
    window.AndroidBridge.downloadFile(url)
  } else {
    window.open(url, '_blank')
  }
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