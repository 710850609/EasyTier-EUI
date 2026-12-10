import { ref } from 'vue'

// 浮动层基数：需高于 Varlet 弹窗层级体系（其 z-index 从 2000 起、每次打开递增），
// 统一在此处管理，避免在各组件里散落魔法数字。所有自研浮动组件（Tooltip、Popover
// 等）都从这里分配，保证「永远浮在 Varlet 弹窗之上」且相互遮挡关系稳定。
export const FLOATING_BASE_Z_INDEX = 2147483000

let counter = 0

/**
 * 返回一个全局唯一、单调递增的 z-index。
 * 每个浮动组件实例在 setup 时分配一次，层级恒定，无需关心显隐时序。
 */
export function useZIndex() {
  const zIndex = ref(FLOATING_BASE_Z_INDEX + ++counter)
  return zIndex
}