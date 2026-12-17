/**
 * 网络体检规则引擎（纯函数，不依赖 Vue / DOM）
 *
 * 输入：已保存配置 + 运行节点信息 + 初始节点状态 + 服务状态
 * 输出：按严重程度排序的检查发现（findings）与已通过项（passed）
 */

const toNumber = (value) => {
  if (value == null || value === '') return null
  const n = parseFloat(String(value).replace('%', '').trim())
  return Number.isFinite(n) ? n : null
}

const round = (value, digits = 1) => {
  if (value == null || !Number.isFinite(value)) return null
  const factor = 10 ** digits
  return Math.round(value * factor) / factor
}

const unique = (arr) => Array.from(new Set(arr))

const normalizePeerUri = (uri) => String(uri || '').trim().replace(/\/+$/, '').toLowerCase()

export const isWeakSecret = (secret) => {
  if (!secret) return true
  const s = String(secret)
  if (s.length < 8) return true
  if (/^(.)\1+$/.test(s)) return true
  const hasLetter = /[a-zA-Z]/.test(s)
  const hasDigit = /\d/.test(s)
  const hasSymbol = /[^a-zA-Z0-9]/.test(s)
  return [hasLetter, hasDigit, hasSymbol].filter(Boolean).length < 2
}

// 规则展示顺序：按“基础可用性 → 快速见效 → 同类效果聚合 → 兼容性/提示”排列，
// 同一 section 内按此顺序展示，避免按 id 字典序打乱相关性。
const RULE_ORDER = [
  // 必须处理
  'noPeers',
  'p2pOnlyNoDirect',
  'weakSecret',
  'encryptionDisabled',
  // 建议优化
  'noTunNoAccess',
  'noInitialPeers',
  'initialPeersUnavailable',
  'initialPeersNotConnected',
  'initialPeersFew',
  'packetLossFec',
  'proxyForLoss',
  'latencyHigh',
  'multiThreadOff',
  'relayOnly',
  'exitNodesUnreachable',
  'whitelistRpc',
  'platformUdpBroadcast',
  'platformIpv6Provider',
  'versionMismatch',
  // 提示
  'serviceStopped',
  'customRoutes',
]

const ruleOrderIndex = (id) => {
  const idx = RULE_ORDER.indexOf(id)
  return idx === -1 ? Number.MAX_SAFE_INTEGER : idx
}

export const SEVERITY_ORDER = {
  critical: 0,
  warning: 1,
  suggestion: 2,
  info: 3,
}

export function buildDiagnosisContext({
  config = {},
  runtimeNodes = [],
  serviceRunning = false,
  initialPeers = [],
  communityPeers = [],
  platform = '',
  runtimeError = '',
} = {}) {
  const cfg = config || {}
  const flags = cfg.flags || {}
  const identity = cfg.network_identity || {}

  const configPeers = (cfg.peer || [])
    .map((p) => (typeof p === 'string' ? p : p?.uri))
    .filter(Boolean)
  const peerList = Array.isArray(initialPeers) ? initialPeers : []
  const communityList = Array.isArray(communityPeers) ? communityPeers : []
  const nodes = Array.isArray(runtimeNodes) ? runtimeNodes : []
  const remoteNodes = nodes.filter((n) => n && n.cost !== 'Local')

  // 运行节点中连接对端的远端 URI（peer_uri 由后端从 tunnel.remote_addr.url 提取）
  const runtimePeerUriSet = new Set(
    nodes
      .map((n) => normalizePeerUri(n?.peer_uri))
      .filter(Boolean)
  )
  const communityUriSet = new Set(
    communityList
      .map((p) => normalizePeerUri(p?.uri))
      .filter(Boolean)
  )
  const peerStatusMap = new Map()
  peerList.forEach((p) => {
    const key = normalizePeerUri(p?.uri)
    if (key && !peerStatusMap.has(key)) peerStatusMap.set(key, p)
  })

  let configuredConnected = 0
  let configuredUnavailable = 0
  let configuredUnknown = 0
  let configuredPublic = 0
  configPeers.forEach((uri) => {
    const key = normalizePeerUri(uri)
    const connected = runtimePeerUriSet.has(key)
    if (connected) configuredConnected += 1
    const isCommunity = communityUriSet.has(key)
    if (isCommunity) {
      configuredPublic += 1
      const entry = peerStatusMap.get(key)
      if (!connected && entry && entry.status === 0) configuredUnavailable += 1
      else if (!connected && (!entry || entry.status !== 1)) configuredUnknown += 1
    } else if (!connected) {
      // 私有初始节点无法用公开检测验证，只能以运行节点 peer_uri 是否匹配为准
      configuredUnknown += 1
    }
  })

  const direct = remoteNodes.filter((n) => n.cost === 'p2p').length
  const relay = Math.max(remoteNodes.length - direct, 0)

  const latencyValues = remoteNodes
    .map((n) => toNumber(n.lat_ms))
    .filter((v) => v != null && v >= 0)
  const highLatencyCount = latencyValues.filter((v) => v > 150).length
  const lossValues = remoteNodes
    .map((n) => toNumber(n.loss_rate))
    .filter((v) => v != null && v >= 0)

  const avgLatency = latencyValues.length
    ? latencyValues.reduce((a, b) => a + b, 0) / latencyValues.length
    : null
  const maxLatency = latencyValues.length ? Math.max(...latencyValues) : null
  const avgLoss = lossValues.length
    ? lossValues.reduce((a, b) => a + b, 0) / lossValues.length
    : null
  const maxLoss = lossValues.length ? Math.max(...lossValues) : null

  const versions = unique(
    remoteNodes
      .map((n) => String(n.version || '').trim())
      .filter((v) => v && v !== '-' && v.toLowerCase() !== 'unknown')
  )

  const availableTotal = peerList.filter((p) => p && p.status === 1).length

  const knownIps = new Set(
    nodes
      .map((n) => String(n.ipv4 || '').trim())
      .filter(Boolean)
  )

  return {
    platform: platform || '',
    serviceRunning: !!serviceRunning,
    runtimeAvailable: !!serviceRunning && !runtimeError,
    runtimeError: runtimeError || '',
    config: cfg,
    flags,
    network: {
      name: identity.network_name || '',
      secret: identity.network_secret || '',
    },
    listeners: cfg.listeners || [],
    exitNodes: (cfg.exit_nodes || []).filter(Boolean),
    routes: (cfg.routes || []).filter(Boolean),
    proxyNetwork: cfg.proxy_network || [],
    hasSocks5: !!cfg.socks5_proxy,
    dns: cfg.dns || {},
    configPeerCount: configPeers.length,
    initialPeers: {
      total: peerList.length,
      available: availableTotal,
      configuredTotal: configPeers.length,
      configuredPublic,
      configuredConnected,
      configuredUnavailable,
      configuredUnknown,
    },
    peers: {
      total: remoteNodes.length,
      direct,
      relay,
      relayRatio: remoteNodes.length ? relay / remoteNodes.length : 0,
      local: nodes.length - remoteNodes.length,
    },
    metrics: {
      hasLatency: latencyValues.length > 0,
      avgLatency: round(avgLatency),
      maxLatency: round(maxLatency),
      highLatencyCount,
      hasLoss: lossValues.length > 0,
      avgLoss: round(avgLoss),
      maxLoss: round(maxLoss),
      versions,
    },
    knownIps,
  }
}

export function diagnose(ctx) {
  const findings = []
  const add = (id, severity, category, params = {}, action = null) => {
    findings.push({ id, severity, category, params, action })
  }

  const f = ctx.flags || {}
  const runtimeOn = ctx.serviceRunning && ctx.runtimeAvailable
  const peers = ctx.peers || {}
  const metrics = ctx.metrics || {}
  const initial = ctx.initialPeers || {}

  if (!ctx.serviceRunning) {
    add('serviceStopped', 'info', 'connectivity', {}, null)
  }

  if (ctx.serviceRunning && ctx.runtimeAvailable) {
    if (peers.total === 0) {
      add('noPeers', 'critical', 'connectivity', {}, null)
    }
  }

  // 初始节点
  if (ctx.configPeerCount === 0) {
    add('noInitialPeers', 'warning', 'connectivity', {}, { type: 'goto', target: 'basicPeers' })
  } else if (ctx.configPeerCount < 3) {
    add('initialPeersFew', 'suggestion', 'connectivity', { count: ctx.configPeerCount }, { type: 'goto', target: 'basicPeers' })
  }
  if (ctx.configPeerCount > 0 && initial.configuredUnavailable === ctx.configPeerCount) {
    add(
      'initialPeersUnavailable',
      'warning',
      'connectivity',
      { count: initial.configuredUnavailable },
      { type: 'goto', target: 'basicPeers' }
    )
  } else if (
    runtimeOn &&
    ctx.configPeerCount > 0 &&
    initial.configuredConnected === 0
  ) {
    add(
      'initialPeersNotConnected',
      'suggestion',
      'connectivity',
      { count: ctx.configPeerCount },
      { type: 'goto', target: 'basicPeers' }
    )
  }

  // 密码 / 加密
  const secret = ctx.network?.secret || ''
  if (!secret || isWeakSecret(secret)) {
    add(
      'weakSecret',
      secret ? 'warning' : 'critical',
      'security',
      {},
      { type: 'goto', target: 'basicSecret' }
    )
  }
  if (f.enable_encryption === false) {
    add('encryptionDisabled', 'critical', 'security', {}, { type: 'goto', target: 'security' })
  }

  // 平台约束
  if (f.enable_udp_broadcast_relay && ctx.platform && ctx.platform !== 'win32') {
    add('platformUdpBroadcast', 'suggestion', 'platform', {}, { type: 'goto', target: 'lanDiscovery' })
  }
  if (
    f.ipv6_public_addr_provider &&
    ctx.platform &&
    !['linux', 'trim'].includes(ctx.platform)
  ) {
    add('platformIpv6Provider', 'suggestion', 'platform', {}, { type: 'goto', target: 'ipv6' })
  }

  // 无 TUN 主动访问能力
  if (f.no_tun && !ctx.hasSocks5) {
    add('noTunNoAccess', 'warning', 'connectivity', {}, { type: 'goto', target: 'localProxy' })
  }

  // P2P / 中继
  if (runtimeOn) {
    if (f.p2p_only && peers.direct === 0) {
      add('p2pOnlyNoDirect', 'critical', 'peer', {}, { type: 'goto', target: 'p2pPolicy' })
    }
    if (!f.p2p_only && peers.total > 0 && peers.direct === 0) {
      add(
        'relayOnly',
        'suggestion',
        'peer',
        { total: peers.total, relay: peers.relay },
        { type: 'goto', target: 'natTraversal' }
      )
    }

    // 延迟：以最高延迟与高延迟节点数判断，避免平均值掩盖异常节点
    if (
      metrics.hasLatency &&
      metrics.highLatencyCount > 0 &&
      !f.latency_first &&
      !f.p2p_only
    ) {
      add(
        'latencyHigh',
        'suggestion',
        'performance',
        { count: metrics.highLatencyCount, max: metrics.maxLatency },
        { type: 'apply', patch: { flags: { latency_first: true } }, target: 'performance' }
      )
    }

    // 丢包：明显 → FEC；轻度 → KCP/QUIC 代理
    const highLoss = metrics.hasLoss && (metrics.maxLoss > 1 || metrics.avgLoss > 0.5)
    const lossForProxy = metrics.hasLoss && metrics.maxLoss > 0.3
    if (highLoss && !f.enable_udp_fec) {
      add(
        'packetLossFec',
        'warning',
        'performance',
        { maxLoss: metrics.maxLoss, avgLoss: metrics.avgLoss },
        { type: 'apply', patch: { flags: { enable_udp_fec: true } }, target: 'udpFec' }
      )
    }
    if (lossForProxy && !f.enable_kcp_proxy && !f.enable_quic_proxy) {
      add(
        'proxyForLoss',
        'suggestion',
        'performance',
        { maxLoss: metrics.maxLoss },
        { type: 'goto', target: 'connectionProxy' }
      )
    }

    if (f.multi_thread === false && peers.total > 0) {
      add(
        'multiThreadOff',
        'suggestion',
        'performance',
        {},
        { type: 'apply', patch: { flags: { multi_thread: true } }, target: 'performance' }
      )
    }

    // 出口节点可达性
    if (ctx.exitNodes.length > 0 && ctx.knownIps.size > 0) {
      const missing = ctx.exitNodes.filter((ip) => !ctx.knownIps.has(String(ip).trim()))
      if (missing.length > 0) {
        add(
          'exitNodesUnreachable',
          'warning',
          'routing',
          { nodes: missing.slice(0, 3).join(', ') },
          { type: 'goto', target: 'exitRoutes' }
        )
      }
    }

    // 版本一致性
    if (metrics.versions && metrics.versions.length > 1) {
      add(
        'versionMismatch',
        'suggestion',
        'compatibility',
        { versions: metrics.versions.join(', ') },
        null
      )
    }
  }

  // 路由 / 白名单（静态即可检查）
  if (ctx.routes.length > 0) {
    add(
      'customRoutes',
      'info',
      'routing',
      { count: ctx.routes.length },
      { type: 'goto', target: 'exitRoutes' }
    )
  }
  const whitelist = String(f.relay_network_whitelist || '').trim()
  if (whitelist && !f.relay_all_peer_rpc) {
    add(
      'whitelistRpc',
      'suggestion',
      'routing',
      { whitelist: whitelist.length > 24 ? `${whitelist.slice(0, 24)}…` : whitelist },
      { type: 'goto', target: 'relayWhitelist' }
    )
  }

  findings.sort((a, b) => {
    const oa = ruleOrderIndex(a.id)
    const ob = ruleOrderIndex(b.id)
    if (oa !== ob) return oa - ob
    return a.id.localeCompare(b.id)
  })

  const passed = []
  if (ctx.serviceRunning) passed.push('serviceRunning')
  if (f.enable_encryption !== false) passed.push('encryptionEnabled')
  if (runtimeOn && peers.direct > 0) passed.push('directAvailable')
  if (runtimeOn && metrics.hasLatency && metrics.maxLatency <= 150) passed.push('latencyGood')
  if (runtimeOn && metrics.hasLoss && metrics.maxLoss <= 0.5) passed.push('lossGood')
  if (ctx.configPeerCount >= 3 && initial.configuredUnavailable === 0) {
    passed.push('initialPeersGood')
  }
  if (runtimeOn && initial.configuredConnected > 0) {
    passed.push('initialPeersConnected')
  }

  return { findings, passed }
}
