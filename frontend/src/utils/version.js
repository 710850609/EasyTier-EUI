/**
 * 版本号比较工具
 *
 * 支持以下形式的版本号：
 *  - 带/不带 v 前缀：v2.7.1 / 2.7.1
 *  - 多段数字：2.7.10 > 2.7.9（避免字符串比较把 2.7.10 判成小于 2.7.9）
 *  - 构建后缀：2.7.020604-20261201124454
 *
 * 规则：先按 '-' 拆分主版本与后缀，主版本按数字段逐段比较；
 * 主版本相同时：无后缀稳定版 > 带后缀预发布版；两个预发布后缀均为纯数字时按数值比较。
 */

/**
 * 归一化版本号：去掉开头的 v/V。
 * 接口返回的 tag（如 v2.7.1）带前缀，展示文案里已包含 "v"，需要先去掉避免出现 vv2.7.1。
 */
export function normalizeVersion(version) {
  return String(version ?? '').trim().replace(/^[vV]/, '')
}

function splitVersion(version) {
  const normalized = normalizeVersion(version)
  const dashIndex = normalized.indexOf('-')
  if (dashIndex === -1) {
    return { base: normalized, suffix: '' }
  }
  return {
    base: normalized.slice(0, dashIndex),
    suffix: normalized.slice(dashIndex + 1),
  }
}

function compareSegment(a, b) {
  const numA = Number(a)
  const numB = Number(b)
  const aIsNum = a !== '' && Number.isFinite(numA)
  const bIsNum = b !== '' && Number.isFinite(numB)

  if (aIsNum && bIsNum) {
    if (numA === numB) return 0
    return numA > numB ? 1 : -1
  }
  if (a === b) return 0
  return a > b ? 1 : -1
}

function compareNumericSuffix(a, b) {
  const normalizedA = a.replace(/^0+/, '') || '0'
  const normalizedB = b.replace(/^0+/, '') || '0'
  if (normalizedA === normalizedB) return 0
  if (normalizedA.length !== normalizedB.length) {
    return normalizedA.length > normalizedB.length ? 1 : -1
  }
  return normalizedA > normalizedB ? 1 : -1
}

function compareSuffix(a, b) {
  if (a === b) return 0
  // 同基础版本时，无后缀稳定版大于带后缀预发布版
  if (!a) return 1
  if (!b) return -1
  if (/^\d+$/.test(a) && /^\d+$/.test(b)) {
    return compareNumericSuffix(a, b)
  }
  return a > b ? 1 : -1
}

/**
 * 比较两个版本号
 * @returns {number} a > b 返回 1，a < b 返回 -1，相等返回 0
 */
export function compareVersion(a, b) {
  const va = splitVersion(a)
  const vb = splitVersion(b)
  const segmentsA = va.base ? va.base.split('.') : []
  const segmentsB = vb.base ? vb.base.split('.') : []
  const length = Math.max(segmentsA.length, segmentsB.length)

  for (let i = 0; i < length; i++) {
    const result = compareSegment(segmentsA[i] ?? '0', segmentsB[i] ?? '0')
    if (result !== 0) return result
  }

  return compareSuffix(va.suffix, vb.suffix)
}

/**
 * latest 是否比 current 更新
 */
export function isNewerVersion(latest, current) {
  return compareVersion(latest, current) > 0
}
