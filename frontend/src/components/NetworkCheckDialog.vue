<template>
  <var-popup
    :show="show"
    position="bottom"
    class="network-check-popup"
    :close-on-click-overlay="!loading && !deepChecking"
    @update:show="onPopupShow"
  >
    <div class="check-shell">
      <div class="check-header">
        <div class="check-header-main">
          <div class="check-title">{{ t('config.check.title') }}</div>
          <div class="check-subtitle">{{ t('config.check.subtitle') }}</div>
          <div class="check-timing-hint">{{ t('config.check.timingHint') }}</div>
        </div>
        <var-button text round class="check-close-btn" @click="close">
          <var-icon name="window-close" size="22" />
        </var-button>
      </div>

      <div class="check-body">
        <div v-if="loading" class="check-state">
          <var-loading type="circle" size="normal" />
          <span>{{ t('config.check.loading') }}</span>
        </div>

        <template v-else>
          <div v-if="error" class="check-banner is-error">
            <span>{{ t('config.check.loadFailed', { error }) }}</span>
            <var-button size="small" type="primary" @click="runLoad()">
              {{ t('config.check.recheck') }}
            </var-button>
          </div>

          <template v-if="ctx">
            <div v-if="dirty && editable" class="check-banner is-info">
              {{ t('config.check.dirtyHint') }}
            </div>
            <div v-if="postRestartHint" class="check-banner is-info">
              {{ t('config.check.afterRestartHint') }}
            </div>
            <div v-if="ctx.serviceRunning && ctx.runtimeError" class="check-banner is-info">
              {{ t('config.check.runtimeUnavailable') }}
            </div>

            <div class="check-summary">
              <div class="health-badge" :class="'health-' + healthState">
                <span class="health-dot"></span>
                <span>{{ healthLabel }}</span>
              </div>
              <div class="stats-grid">
                <div class="stat-item">
                  <span class="stat-label">{{ t('config.check.statNodes') }}</span>
                  <span class="stat-value">{{ stats.nodes }}</span>
                </div>
                <div class="stat-item">
                  <span class="stat-label">{{ t('config.check.statDirect') }}</span>
                  <span class="stat-value">{{ stats.direct }}</span>
                </div>
                <div class="stat-item">
                  <span class="stat-label">{{ t('config.check.statRelay') }}</span>
                  <span class="stat-value">{{ stats.relay }}</span>
                </div>
                <div class="stat-item">
                  <span class="stat-label">{{ t('config.check.statLatency') }}</span>
                  <span class="stat-value">{{ stats.latency }}</span>
                </div>
                <div class="stat-item">
                  <span class="stat-label">{{ t('config.check.statHighLatency') }}</span>
                  <span class="stat-value" :class="{ bad: stats.highLatency > 0 }">{{ stats.highLatency }}</span>
                </div>
                <div class="stat-item">
                  <span class="stat-label">{{ t('config.check.statLoss') }}</span>
                  <span class="stat-value">{{ stats.loss }}</span>
                </div>
                <div class="stat-item">
                  <span class="stat-label">{{ t('config.check.statEncryption') }}</span>
                  <span class="stat-value" :class="{ ok: stats.encryption, bad: !stats.encryption }">
                    {{ stats.encryption ? t('config.check.on') : t('config.check.off') }}
                  </span>
                </div>
                <div class="stat-item">
                  <span class="stat-label">{{ t('config.check.statFec') }}</span>
                  <span class="stat-value" :class="{ ok: stats.fec }">
                    {{ stats.fec ? t('config.check.on') : t('config.check.off') }}
                  </span>
                </div>
                <div class="stat-item">
                  <span class="stat-label">{{ t('config.check.statProxy') }}</span>
                  <span class="stat-value" :class="{ ok: !!stats.proxy }">
                    {{ stats.proxy || t('config.check.off') }}
                  </span>
                </div>
              </div>
            </div>

            <div v-for="section in sections" :key="section.key" class="finding-section">
              <div class="finding-section-title" :class="'is-' + section.key">
                {{ t(section.titleKey) }}（{{ section.items.length }}）
              </div>
              <div
                v-for="f in section.items"
                :key="f.id"
                class="finding-card"
                :class="'is-' + section.key"
              >
                <div class="finding-head">
                  <span class="finding-dot"></span>
                  <div class="finding-title">{{ ruleText(f, 'title') }}</div>
                </div>
                <div class="finding-evidence">{{ ruleText(f, 'evidence') }}</div>
                <div class="finding-suggestion">{{ ruleText(f, 'suggestion') }}</div>
                <div v-if="f.action" class="finding-actions">
                  <var-button
                    v-if="f.action.type === 'apply' && editable"
                    type="primary"
                    size="small"
                    :disabled="isApplied(f.id)"
                    @click="onApply(f)"
                  >
                    {{ isApplied(f.id) ? t('config.check.applied') : t('config.check.applyAction') }}
                  </var-button>
                  <var-button
                    v-if="f.action.target"
                    size="small"
                    @click="onGoto(f)"
                  >
                    {{ t('config.check.gotoAction') }}
                  </var-button>
                </div>
              </div>
            </div>

            <div v-if="!report.findings.length" class="check-empty">
              {{ t('config.check.noFindings') }}
            </div>

            <details v-if="passedItems.length" class="passed-box">
              <summary>{{ t('config.check.sectionPassed') }}（{{ passedItems.length }}）</summary>
              <div class="passed-list">
                <div v-for="id in passedItems" :key="id" class="passed-item">
                  <var-icon name="check" size="14" />
                  <span>{{ t('config.check.passed.' + id) }}</span>
                </div>
              </div>
            </details>
          </template>
        </template>
      </div>

      <div v-if="editable && appliedIds.length > 0" class="check-pending">
        <div class="pending-text">
          <div class="pending-title">{{ t('config.check.pendingChanges', { count: appliedIds.length }) }}</div>
          <div class="pending-hint">{{ t('config.check.pendingHint') }}</div>
        </div>
        <var-button
          type="primary"
          size="small"
          :loading="savingRestarting"
          :disabled="loading || deepChecking"
          @click="onSaveRestartAndRecheck"
        >
          {{ savingRestarting ? t('config.check.savingRestarting') : t('config.check.saveRestartRecheck') }}
        </var-button>
        <div v-if="saveRestartError" class="pending-error">{{ saveRestartError }}</div>
      </div>

      <div class="check-footer">
        <var-button
          v-if="ctx && ctx.configPeerCount > 0"
          size="small"
          :loading="deepChecking"
          :disabled="loading || savingRestarting"
          @click="runLoad({ deep: true })"
        >
          {{ deepChecking ? t('config.check.deepChecking') : t('config.check.deepCheck') }}
        </var-button>
        <var-button
          size="small"
          type="primary"
          :loading="loading"
          :disabled="deepChecking || savingRestarting"
          @click="runLoad()"
        >
          {{ t('config.check.recheck') }}
        </var-button>
      </div>
    </div>
  </var-popup>
</template>

<script setup>
import { ref, computed, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNetworkCheck } from '../composables/useNetworkCheck.js'
import toast from './toast.js'

const props = defineProps({
  show: { type: Boolean, default: false },
  profile: { type: String, default: '' },
  editable: { type: Boolean, default: false },
  dirty: { type: Boolean, default: false },
  saveRestartHandler: { type: Function, default: null },
})

const emit = defineEmits(['update:show', 'apply', 'goto'])
const { t } = useI18n()

const {
  loading,
  deepChecking,
  error,
  context: ctx,
  report,
  load,
} = useNetworkCheck()

const appliedIds = ref([])
const savingRestarting = ref(false)
const saveRestartError = ref('')
const postRestartHint = ref(false)

const runLoad = async (options = {}) => {
  const res = await load(props.profile, options)
  if (!options.deep) appliedIds.value = []
  return res
}

watch(
  () => props.show,
  (val) => {
    if (val) {
      appliedIds.value = []
      saveRestartError.value = ''
      postRestartHint.value = false
      savingRestarting.value = false
      runLoad()
    }
  }
)

watch(
  () => props.profile,
  (val) => {
    if (props.show && val) {
      appliedIds.value = []
      saveRestartError.value = ''
      postRestartHint.value = false
      runLoad()
    }
  }
)

const onPopupShow = (val) => {
  emit('update:show', val)
}

const close = () => {
  emit('update:show', false)
}

const healthState = computed(() => {
  const items = report.value.findings
  if (items.some((f) => f.severity === 'critical')) return 'risk'
  if (
    items.some((f) => f.severity === 'warning' || f.severity === 'suggestion') ||
    (ctx.value && (!ctx.value.serviceRunning || ctx.value.runtimeError))
  ) {
    return 'warn'
  }
  return 'good'
})

const healthLabel = computed(() => {
  if (healthState.value === 'risk') return t('config.check.healthRisk')
  if (healthState.value === 'warn') return t('config.check.healthWarn')
  return t('config.check.healthGood')
})

const stats = computed(() => {
  const c = ctx.value
  if (!c) {
    return {
      nodes: 0, direct: 0, relay: 0, latency: '-', highLatency: '-', loss: '-',
      encryption: false, fec: false, proxy: '',
    }
  }
  const flags = c.flags || {}
  const proxyParts = []
  if (flags.enable_kcp_proxy) proxyParts.push('KCP')
  if (flags.enable_quic_proxy) proxyParts.push('QUIC')
  return {
    nodes: c.peers.total,
    direct: c.peers.direct,
    relay: c.peers.relay,
    latency: c.metrics.hasLatency ? `${c.metrics.maxLatency} ms` : '-',
    highLatency: c.metrics.hasLatency ? c.metrics.highLatencyCount : '-',
    loss: c.metrics.hasLoss ? `${c.metrics.maxLoss}%` : '-',
    encryption: flags.enable_encryption !== false,
    fec: !!flags.enable_udp_fec,
    proxy: proxyParts.join(' / '),
  }
})

const sections = computed(() => {
  const items = report.value.findings
  if (!items.length) return []
  return [
    {
      key: 'critical',
      titleKey: 'config.check.sectionCritical',
      items: items.filter((f) => f.severity === 'critical'),
    },
    {
      key: 'suggestion',
      titleKey: 'config.check.sectionSuggestion',
      items: items.filter((f) => f.severity === 'warning' || f.severity === 'suggestion'),
    },
    {
      key: 'info',
      titleKey: 'config.check.sectionInfo',
      items: items.filter((f) => f.severity === 'info'),
    },
  ].filter((s) => s.items.length > 0)
})

const passedItems = computed(() => report.value.passed || [])

const ruleText = (finding, part) => {
  return t(`config.check.rules.${finding.id}.${part}`, finding.params || {})
}

const isApplied = (id) => appliedIds.value.includes(id)

const onApply = (finding) => {
  if (!finding.action || !finding.action.patch) return
  emit('apply', finding.action.patch)
  saveRestartError.value = ''
  if (!isApplied(finding.id)) appliedIds.value.push(finding.id)
}

const onSaveRestartAndRecheck = async () => {
  if (savingRestarting.value) return
  if (typeof props.saveRestartHandler !== 'function') return
  savingRestarting.value = true
  saveRestartError.value = ''
  try {
    const res = await props.saveRestartHandler()
    if (!res || res.ok === false) {
      saveRestartError.value = t('config.check.saveRestartFailedWith', { error: res?.error || '' })
      return
    }
    appliedIds.value = []
    postRestartHint.value = true
    // 等待服务重启后状态稳定一点再复检
    await new Promise((resolve) => setTimeout(resolve, 1500))
    await runLoad()
    toast.success(t('config.check.saveRestartRecheckDone'))
  } catch (e) {
    saveRestartError.value = t('config.check.saveRestartFailedWith', { error: e?.message || String(e) })
  } finally {
    savingRestarting.value = false
  }
}

const onGoto = (finding) => {
  const target = finding.action?.target || ''
  emit('update:show', false)
  emit('goto', target)
}
</script>

<style scoped>
.check-shell {
  display: flex;
  flex-direction: column;
  height: min(84vh, 760px);
  max-height: calc(var(--app-height, 100vh) - 40px);
  box-sizing: border-box;
  color: var(--color-text, #1e293b);
}

.check-header {
  flex-shrink: 0;
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  padding: 18px 20px 12px;
}

.check-header-main {
  min-width: 0;
}

.check-title {
  font-size: 18px;
  font-weight: 700;
  line-height: 1.3;
  color: var(--color-text, #1e293b);
}

.check-subtitle {
  margin-top: 4px;
  font-size: 12.5px;
  line-height: 1.5;
  color: var(--color-text-secondary, #64748b);
}

.check-timing-hint {
  margin-top: 6px;
  font-size: 11.5px;
  line-height: 1.5;
  color: var(--color-text-secondary, #64748b);
  opacity: 0.85;
}

.check-close-btn {
  flex-shrink: 0;
}

.check-body {
  flex: 1 1 0%;
  min-height: 0;
  overflow-y: auto;
  padding: 4px 20px 12px;
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.check-state {
  flex: 1;
  min-height: 180px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 10px;
  font-size: 13px;
  color: var(--color-text-secondary, #64748b);
}

.check-banner {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 10px 12px;
  border-radius: 10px;
  font-size: 13px;
  line-height: 1.5;
  word-break: break-word;
}

.check-banner.is-info {
  background: rgba(var(--color-primary-rgb, 37, 99, 235), 0.08);
  color: var(--color-primary, #2563eb);
}

.check-banner.is-error {
  background: rgba(220, 38, 38, 0.1);
  color: #b91c1c;
}

html.dark .check-banner.is-error {
  color: #fca5a5;
}

.check-summary {
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding: 14px;
  border-radius: 14px;
  border: 1px solid var(--color-outline-variant, rgba(148, 163, 184, 0.35));
  background: var(--color-surface-container, rgba(255, 255, 255, 0.6));
}

.health-badge {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  align-self: flex-start;
  padding: 5px 12px;
  border-radius: 999px;
  font-size: 13px;
  font-weight: 700;
}

.health-badge.health-good {
  background: rgba(22, 163, 74, 0.14);
  color: #15803d;
}

.health-badge.health-warn {
  background: rgba(245, 158, 11, 0.16);
  color: #b45309;
}

.health-badge.health-risk {
  background: rgba(220, 38, 38, 0.12);
  color: #b91c1c;
}

html.dark .health-badge.health-good { color: #86efac; }
html.dark .health-badge.health-warn { color: #fcd34d; }
html.dark .health-badge.health-risk { color: #fca5a5; }

.health-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: currentColor;
}

.stats-grid {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 10px 12px;
}

.stats-grid .stat-item:last-child:nth-child(4n + 1) {
  grid-column: span 2;
}

.stat-item {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.stat-label {
  font-size: 12px;
  color: var(--color-text-secondary, #64748b);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.stat-value {
  font-size: 14px;
  font-weight: 700;
  color: var(--color-text, #1e293b);
}

.stat-value.ok { color: #15803d; }
.stat-value.bad { color: #b91c1c; }

html.dark .stat-value.ok { color: #86efac; }
html.dark .stat-value.bad { color: #fca5a5; }

.finding-section {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.finding-section-title {
  font-size: 13px;
  font-weight: 700;
}

.finding-section-title.is-critical { color: #b91c1c; }
.finding-section-title.is-suggestion { color: #b45309; }
.finding-section-title.is-info { color: var(--color-primary, #2563eb); }

html.dark .finding-section-title.is-critical { color: #fca5a5; }
html.dark .finding-section-title.is-suggestion { color: #fcd34d; }

.finding-card {
  border-radius: 12px;
  padding: 12px;
  border: 1px solid var(--color-outline-variant, rgba(148, 163, 184, 0.3));
  background: var(--color-surface-container, rgba(255, 255, 255, 0.55));
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.finding-card.is-critical {
  border-color: rgba(220, 38, 38, 0.35);
  background: rgba(220, 38, 38, 0.05);
}

.finding-card.is-suggestion {
  border-color: rgba(245, 158, 11, 0.38);
  background: rgba(245, 158, 11, 0.06);
}

.finding-head {
  display: flex;
  align-items: center;
  gap: 8px;
}

.finding-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  flex-shrink: 0;
  background: var(--color-primary, #2563eb);
}

.finding-card.is-critical .finding-dot { background: #dc2626; }
.finding-card.is-suggestion .finding-dot { background: #f59e0b; }

.finding-title {
  font-size: 14px;
  font-weight: 700;
  color: var(--color-text, #1e293b);
  line-height: 1.4;
}

.finding-evidence {
  font-size: 12.5px;
  line-height: 1.5;
  color: var(--color-text-secondary, #64748b);
  word-break: break-word;
}

.finding-suggestion {
  font-size: 13px;
  line-height: 1.55;
  color: var(--color-text, #1e293b);
  word-break: break-word;
}

.finding-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
  margin-top: 4px;
}

.check-empty {
  padding: 16px 0;
  text-align: center;
  font-size: 13px;
  color: var(--color-text-secondary, #64748b);
}

.passed-box {
  border-radius: 12px;
  border: 1px solid var(--color-outline-variant, rgba(148, 163, 184, 0.3));
  padding: 10px 12px;
  font-size: 13px;
}

.passed-box summary {
  cursor: pointer;
  font-weight: 600;
  color: #15803d;
}

html.dark .passed-box summary {
  color: #86efac;
}

.passed-list {
  margin-top: 10px;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.passed-item {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12.5px;
  color: var(--color-text-secondary, #64748b);
}

.check-pending {
  flex-shrink: 0;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px 12px;
  padding: 10px 20px;
  border-top: 1px solid var(--color-outline-variant, rgba(148, 163, 184, 0.25));
  background: rgba(var(--color-primary-rgb, 37, 99, 235), 0.06);
}

.pending-text {
  flex: 1 1 180px;
  min-width: 0;
}

.pending-title {
  font-size: 13px;
  font-weight: 700;
  color: var(--color-text, #1e293b);
}

.pending-hint {
  margin-top: 2px;
  font-size: 12px;
  line-height: 1.45;
  color: var(--color-text-secondary, #64748b);
}

.pending-error {
  flex-basis: 100%;
  font-size: 12.5px;
  line-height: 1.5;
  color: var(--color-danger, #dc2626);
  word-break: break-word;
}

html.dark .pending-error {
  color: #fca5a5;
}

.check-footer {
  flex-shrink: 0;
  display: flex;
  justify-content: flex-end;
  gap: 10px;
  padding: 12px 20px calc(20px + var(--safe-area-inset-bottom, 0px));
  border-top: 1px solid var(--color-outline-variant, rgba(148, 163, 184, 0.25));
}

@media (max-width: 480px) {
  .stats-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }

  .check-header,
  .check-body {
    padding-left: 16px;
    padding-right: 16px;
  }

  .check-footer {
    padding: 12px 16px calc(20px + var(--safe-area-inset-bottom, 0px));
  }

  .check-pending {
    padding: 10px 16px;
  }
}
</style>

<style>
.var-popup .var-popup__content.network-check-popup {
  display: flex;
  flex-direction: column;
  padding: 0;
  overflow: hidden;
}

@media (min-width: 768px) {
  .var-popup .var-popup__content.network-check-popup {
    left: 0;
    right: 0;
    width: 100%;
    max-width: 760px;
    margin-left: auto;
    margin-right: auto;
  }
}
</style>
