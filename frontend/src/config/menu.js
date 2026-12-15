/**
 * 菜单配置
 * 统一维护应用的所有菜单项
 * 
 * 图标配置方式：
 * 1. Varlet 内置图标: icon: 'format-list-checkbox' (字符串)
 * 2. @mdi/js 图标: icon: { type: 'mdi', name: 'mdiHome' } - name 为库的导出名称
 * 3. @mdi/light-js 图标: icon: { type: 'mdil/light', name: 'mdilPencil' } - name 为库的导出名称
 * 4. 图片路径: icon: './images/windows.svg'
 * 
 * platforms 字段（可选）：限定菜单在哪些系统上显示
 *  - 未设置或为空数组：所有系统都显示
 *  - 设置为 ['win32', 'linux', 'trim']：仅在指定系统上显示
 *  - 平台值来自后端 /settings/sys_info 接口返回的 platform 字段
 */

import { ref, computed } from 'vue'
import { PLATFORM_CACHE_KEY } from './storage-keys.js'

// 核心页面（Nodes、Config）同步加载，确保首屏速度
const coreModules = import.meta.glob('../views/{Nodes,Config}.vue', { eager: true })

// 非核心页面延迟加载，减少首屏 bundle 体积
const lazyModules = import.meta.glob('../views/**/*.vue')

// 当前系统平台（由 Layout 启动时调用 setCurrentPlatform 设置）
// 初始值优先取上一次的缓存：首屏即可按平台过滤，避免"先显示后隐藏"的菜单闪现
const readCachedPlatform = () => {
  try {
    return localStorage.getItem(PLATFORM_CACHE_KEY) || ''
  } catch (e) {
    return ''
  }
}

export const currentPlatform = ref(readCachedPlatform())

export function setCurrentPlatform(platform) {
  if (!platform) return
  currentPlatform.value = platform
  try {
    localStorage.setItem(PLATFORM_CACHE_KEY, platform)
  } catch (e) {
    // 隐私模式等场景写缓存失败，忽略即可
  }
}

// 更新提醒红点挂载的菜单项（当前为「设置」）
export const UPDATE_BADGE_MENU_KEY = 'settings'

// 菜单树结构（每个节点单行）
export const menuTree = [
  { key: 'nodes', label: 'menu.nodes.label', icon: 'format-list-checkbox', title: 'menu.nodes.title', component: 'Nodes', scrollMode: 'inner' },
  { key: 'config', label: 'menu.config.label', icon: 'bookmark-outline', title: 'menu.config.title', component: 'Config', scrollMode: 'inner' },
  { key: 'stun', label: 'menu.stun.label', icon: { type: 'mdi', name: 'mdiAccessPointNetwork' }, title: 'menu.stun.title', component: 'Stun', platforms: ['win32', 'linux', 'trim'] },
  { key: 'software', label: 'menu.software.label', icon: 'shopping-outline', title: 'menu.software.title',
    children: [
      { key: 'softwares-windows', label: 'menu.software.windows', icon: { type: 'mdi', name: 'mdiMicrosoftWindows' }, component: 'softwares/Windows' },
      { key: 'softwares-macos', label: 'menu.software.macos', icon: { type: 'mdi', name: 'mdiLaptop' }, component: 'softwares/MacOS' },
      { key: 'softwares-linux', label: 'menu.software.linux', icon: { type: 'mdi', name: 'mdiPenguin' }, component: 'softwares/Linux' },
      { key: 'softwares-feiniu', label: 'menu.software.fnos', icon: { type: 'mdi', name: 'mdiAlphaFBox' }, component: 'softwares/FnOS' },
      { key: 'softwares-android', label: 'menu.software.android', icon: { type: 'mdi', name: 'mdiAndroid' }, component: 'softwares/Android' },
      { key: 'softwares-ios', label: 'menu.software.ios', icon: { type: 'mdi', name: 'mdiApple' }, component: 'softwares/IOS' },
      { key: 'softwares-harmonyos', label: 'menu.software.harmonyos', icon: { type: 'mdi', name: 'mdiCellphone' }, component: 'softwares/HarmonyOS' },
      { key: 'softwares-docker', label: 'menu.software.docker', icon: { type: 'mdi', name: 'mdiDocker' }, component: 'softwares/Docker' },
    ]
  },
  { key: 'settings', label: 'menu.settings.label', icon: 'cog-outline', title: 'menu.settings.title', component: 'Settings' }
]

// 扁平化菜单树
const flattenMenuTree = (items) => {
  const result = []
  items.forEach(item => {
    result.push(item)
    if (item.children) {
      result.push(...flattenMenuTree(item.children))
    }
  })
  return result
}

// 组件映射表（从菜单树构建）
// 只处理叶子节点（没有 children 的菜单项）
// 核心页面（Nodes, Config）同步加载，其他页面延迟加载
const buildComponentMap = () => {
  const map = {}
  const flatMenus = flattenMenuTree(menuTree)
  flatMenus.forEach(item => {
    if (!item.children && item.component) {
      const modulePath = `../views/${item.component}.vue`
      if (coreModules[modulePath]) {
        // 核心页面同步加载
        map[item.key] = coreModules[modulePath].default
      } else if (lazyModules[modulePath]) {
        // 非核心页面延迟加载，存储异步导入函数
        map[item.key] = lazyModules[modulePath]
      }
    }
  })
  return map
}

// 根据当前平台过滤菜单树
// 平台未知（首屏缓存为空）时先隐藏受限菜单：宁可稍后"出现"，也不要先出现再消失造成跳动
const filterByPlatform = (items) => {
  return items.filter(item => {
    if (!item.platforms || item.platforms.length === 0) return true
    return !!currentPlatform.value && item.platforms.includes(currentPlatform.value)
  }).map(item => {
    if (item.children) {
      const filteredChildren = filterByPlatform(item.children)
      if (filteredChildren.length === 0) return null
      return { ...item, children: filteredChildren }
    }
    return item
  }).filter(Boolean)
}

export const filteredMenuTree = computed(() => filterByPlatform(menuTree))

export const componentMap = buildComponentMap()

export default menuTree