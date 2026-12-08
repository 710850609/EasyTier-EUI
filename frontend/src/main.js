import { createApp } from 'vue'
import '@varlet/ui/es/style'
import App from './App.vue'
import '@varlet/touch-emulator'
import i18n from './locales/index.js'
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
function setAppHeight() {
  const vh = window.visualViewport
    ? Math.round(window.visualViewport.height)
    : window.innerHeight
  document.documentElement.style.setProperty('--app-height', `${vh}px`)
}
setAppHeight()
if (window.visualViewport) {
  window.visualViewport.addEventListener('resize', setAppHeight)
  window.visualViewport.addEventListener('scroll', setAppHeight)
}
window.addEventListener('resize', setAppHeight)
window.addEventListener('orientationchange', setAppHeight)

// const updateTitle = () => {
//   api.settings.getSysInfo()
//   .then(res => document.title = `易组网 ${res.data.build_version}`)
// }

const app = createApp(App)
app.use(i18n)
app.mount('#app')
// updateTitle()