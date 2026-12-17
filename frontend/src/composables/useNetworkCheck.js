import { ref, computed } from 'vue'
import { api } from '../utils/api.js'
import { buildDiagnosisContext, diagnose } from '../utils/networkDiagnosis.js'

const unwrapList = (res) => {
  if (Array.isArray(res)) return res
  if (res && Array.isArray(res.data)) return res.data
  return []
}

export function useNetworkCheck() {
  const loading = ref(false)
  const deepChecking = ref(false)
  const error = ref('')
  const context = ref(null)
  const runtimeError = ref('')
  const lastCheckedAt = ref(null)

  const report = computed(() => {
    if (!context.value) return { findings: [], passed: [] }
    return diagnose(context.value)
  })

  const load = async (profile, options = {}) => {
    const { deep = false } = options
    if (!profile) return null
    if (deep) deepChecking.value = true
    else loading.value = true
    error.value = ''

    let monitorFailure = ''
    try {
      const configPromise = api.configs.get(profile)
      const statusPromise = api.services.status(profile)
        .then((res) => res?.data === true || res === true)
        .catch(() => false)
      const monitorPromise = api.monitor.getList({
        profile,
        relay_path: true,
        proxy_info: true,
      }).catch((e) => {
        monitorFailure = e?.message || String(e)
        return null
      })
      const peersPromise = (deep
        ? api.peers.checkPeers({ profile })
        : api.peers.publicPeers({ profile })
      ).catch(() => null)
      const communityPeersPromise = api.peers.publicPeers({
        profile: '__network_check_community_only__',
      }).catch(() => null)
      const sysInfoPromise = api.settings.getSysInfo().catch(() => null)

      const [configRes, serviceRunning, monitorRes, peerRes, communityPeerRes, sysInfoRes] = await Promise.all([
        configPromise,
        statusPromise,
        monitorPromise,
        peersPromise,
        communityPeersPromise,
        sysInfoPromise,
      ])

      if (!configRes || !configRes.data) {
        throw new Error('Empty config response')
      }

      runtimeError.value = monitorFailure
      const nodes = unwrapList(monitorRes)
      const initialPeers = unwrapList(peerRes)
      const communityPeers = unwrapList(communityPeerRes)
      const platform = sysInfoRes?.data?.platform || ''

      context.value = buildDiagnosisContext({
        config: configRes.data || {},
        runtimeNodes: nodes,
        serviceRunning,
        initialPeers,
        communityPeers,
        platform,
        runtimeError: monitorFailure,
      })
      lastCheckedAt.value = Date.now()
      return context.value
    } catch (e) {
      error.value = e?.message || String(e)
      return null
    } finally {
      if (deep) deepChecking.value = false
      else loading.value = false
    }
  }

  const reset = () => {
    context.value = null
    error.value = ''
    runtimeError.value = ''
    lastCheckedAt.value = null
  }

  return {
    loading,
    deepChecking,
    error,
    runtimeError,
    context,
    report,
    lastCheckedAt,
    load,
    reset,
  }
}
