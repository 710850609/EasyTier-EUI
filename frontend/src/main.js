import { createApp } from 'vue'
import '@varlet/ui/es/style'
import App from './App.vue'
import '@varlet/touch-emulator'
import i18n from './locales/index.js'
import { vibrateEdge } from './utils/haptic.js'
// import { api } from './utils/api.js'

const originalAddEventListener = EventTarget.prototype.addEventListener
EventTarget.prototype.addEventListener = function (type, listener, options) {
  // @varlet/touch-emulator 在全局添加 touchstart / touchmove 事件监听器时，没有设置 { passive: true } ，浏览器认为这些监听器可能会调用 preventDefault() 阻塞滚动，因此发出警告。
  let opts = options
  if (type === 'touchstart' || type === 'touchmove') {
    if (opts === undefined || opts === null) {
      opts = { passive: true }
    } else if (typeof opts === 'boolean') {
      opts = { capture: opts, passive: true }
    } else if (typeof opts === 'object' && opts.passive === undefined) {
      opts = { ...opts, passive: true }
    }
  }
  originalAddEventListener.call(this, type, listener, opts)
}

// 维护 --app-height：以 visualViewport 实际可见视口高度为准。
// 解决移动端地址栏收缩/展开、键盘弹出、以及不支持 dvh 的旧内核下
// 100vh 大于真实可见视口而导致的底部导航/弹出层溢出问题。
//
// 取三个来源的最小值，而不是只信 visualViewport：
//   · 窗口「进入/退出全屏」时（F11 或 Fullscreen API），resize 事件可能早于
//     窗口尺寸稳定就触发，visualViewport 会短暂给出旧值（且比实际大），
//     于是 --app-height 偏大，侧栏按这个高度排布，底部“更多”入口被挤出屏幕；
//     手动缩小浏览器会再触发一次 resize，值被纠正，所以表现为“全屏坏、缩小正常”。
//   · 取 min 后，任一来源滞后都不会把 --app-height 抬高（最多偏小，不会溢出）。
function readViewportHeight() {
  const candidates = []
  if (window.visualViewport?.height) candidates.push(window.visualViewport.height)
  if (document.documentElement?.clientHeight) candidates.push(document.documentElement.clientHeight)
  if (window.innerHeight) candidates.push(window.innerHeight)
  if (!candidates.length) return 0
  return Math.round(Math.min(...candidates))
}

function setAppHeight() {
  const vh = readViewportHeight()
  if (!vh) return
  document.documentElement.style.setProperty('--app-height', `${vh}px`)
}

// 全屏切换属于「尺寸变化 + 布局重排」的组合，单次事件取值常常是中间态；
// 补一次下一帧与两次延时复测，覆盖退出全屏后浏览器重新计算窗口尺寸的耗时。
function refreshAppHeight() {
  setAppHeight()
  requestAnimationFrame(setAppHeight)
  setTimeout(setAppHeight, 120)
  setTimeout(setAppHeight, 400)
}

setAppHeight()

// 飞牛 App 在 navigationStyle=custom 下会保留右上角悬浮菜单，且没有 Android 原生
// 桥接（Android 桌面端由 MainActivity 注入安全区变量）。识别到 WebView 顶部安全区
// 后额外预留一条顶部空间，避免应用内容被悬浮菜单或状态栏遮挡。
function detectFnosCustomNav() {
  try {
    if (window.AndroidBridge) {
      document.documentElement.classList.remove('fnos-custom-nav')
      return
    }
    const ua = navigator.userAgent || ''
    const isMobileWebView = /Android|iPhone|iPad|iPod/i.test(ua)
    const topInset = parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--safe-area-inset-top')) || 0
    document.documentElement.classList.toggle('fnos-custom-nav', isMobileWebView && topInset > 0)
  } catch (e) {
    // 忽略检测异常，保持默认布局
  }
}

detectFnosCustomNav()
window.addEventListener('resize', detectFnosCustomNav)
window.addEventListener('orientationchange', () => setTimeout(detectFnosCustomNav, 100))

if (window.visualViewport) {
  window.visualViewport.addEventListener('resize', setAppHeight)
  window.visualViewport.addEventListener('scroll', setAppHeight)
}
window.addEventListener('resize', setAppHeight)
window.addEventListener('orientationchange', refreshAppHeight)
// F11 与 Fullscreen API 都会派发 fullscreenchange；旧内核用 webkit 前缀
document.addEventListener('fullscreenchange', refreshAppHeight)
document.addEventListener('webkitfullscreenchange', refreshAppHeight)
// 移动端从后台切回、或浏览器工具栏重新展开时补测一次
document.addEventListener('visibilitychange', () => {
  if (document.visibilityState === 'visible') refreshAppHeight()
})

// 全局滚动条延迟隐藏：任意滚动容器滚动时给 <html> 打 is-scrolling，
// 停止 700ms 后移除（配合 App.vue 里的滚动条样式）。
// scroll 事件不冒泡，必须用 capture 才能在任意容器滚动时收到通知；
// passive 保证不阻塞滚动性能。这样一个监听即可覆盖全应用，各页面无需重复绑定。
const SCROLL_IDLE_MS = 700
let scrollIdleTimer = null
document.addEventListener('scroll', () => {
  const root = document.documentElement
  root.classList.add('is-scrolling')
  clearTimeout(scrollIdleTimer)
  scrollIdleTimer = setTimeout(() => {
    root.classList.remove('is-scrolling')
  }, SCROLL_IDLE_MS)
}, { capture: true, passive: true })

// 移动端：滚动到顶部/底部时给一次轻微触感反馈
//
// 相比上一版的优化（上一版体验不好，原因是触发了太多次）：
//  1. 只在「进入」边缘的瞬间触发一次。上一版只要 scrollTop 处于边缘就震，
//     而停在边缘继续拖动会持续产生 scroll 事件（橡皮筋回弹），
//     结果就是反复震动，像卡顿一样难受。
//  2. 必须真的离开过边缘一段距离（EDGE_ARM_DISTANCE）才「重新武装」，
//     避免边缘附近的细微抖动连续触发。
//  3. 每个滚动容器独立维护状态（WeakMap），嵌套滚动互不干扰。
//  4. 内容不足一屏时完全不触发（没有真正到达边缘的概念）。
const EDGE_THRESHOLD = 2
const EDGE_ARM_DISTANCE = 24

// 每个滚动容器的边缘状态：armed 表示「已离开边缘，下次回来应该震一下」
const edgeStates = new WeakMap()

const getEdgeState = (key) => {
  let state = edgeStates.get(key)
  if (!state) {
    // 初始都是 false：页面加载时可能本来就停在边缘，不应该立刻震
    state = { armedTop: false, armedBottom: false }
    edgeStates.set(key, state)
  }
  return state
}

document.addEventListener('scroll', (e) => {
  // 仅触屏设备启用，避免 PC 上滚轮到底也震动
  if (!window.matchMedia('(pointer: coarse)').matches) return

  // 滚动目标可能是某个容器，也可能是 document（整页滚动）
  const el = e.target
  const isDocument = el === document || el === document.documentElement || el === document.body
  const stateKey = isDocument ? document : el
  const scrollTop = isDocument ? window.scrollY : el.scrollTop
  const scrollHeight = isDocument
    ? document.documentElement.scrollHeight
    : el.scrollHeight
  const clientHeight = isDocument ? window.innerHeight : el.clientHeight

  // 内容不足一屏时不触发（没有实际滚动）
  if (scrollHeight <= clientHeight + EDGE_THRESHOLD) return

  const maxScrollTop = scrollHeight - clientHeight
  const state = getEdgeState(stateKey)

  // 离开边缘足够远 → 重新武装，下次回到边缘才会再震
  if (scrollTop > EDGE_ARM_DISTANCE) state.armedTop = true
  if (scrollTop < maxScrollTop - EDGE_ARM_DISTANCE) state.armedBottom = true

  if (scrollTop <= EDGE_THRESHOLD && state.armedTop) {
    state.armedTop = false
    vibrateEdge('top')
  } else if (scrollTop >= maxScrollTop - EDGE_THRESHOLD && state.armedBottom) {
    state.armedBottom = false
    vibrateEdge('bottom')
  }
}, { capture: true, passive: true })

// const updateTitle = () => {
//   api.settings.getSysInfo()
//   .then(res => document.title = `易组网 ${res.data.build_version}`)
// }

const app = createApp(App)
app.use(i18n)
app.mount('#app')
// updateTitle()