<template>
  <div class="wizard-page">
    <div class="wizard-shell">
      <!-- 头部 -->
      <div class="wizard-header">
        <div class="wizard-header-left">
          <div class="wizard-title-wrap">
            <div class="wizard-title">{{ t('config.wizard.title') }}</div>
            <div class="wizard-step-label">{{ currentStepLabel }}</div>
          </div>
        </div>
        <var-button text round class="wizard-close-btn" @click="handleClose">
          <var-icon name="window-close" size="22" />
        </var-button>
      </div>

      <!-- 步骤条 -->
      <div v-if="step <= 4 && (mode !== 'join' || step === 1)" class="wizard-progress">
        <div
          v-for="(labelKey, idx) in stepKeys"
          :key="labelKey"
          class="progress-item"
          :class="{ 'is-active': step >= idx + 1, 'is-current': step === idx + 1 }"
        >
          <span class="progress-index">{{ idx + 1 }}</span>
          <span class="progress-label">{{ t('config.wizard.' + labelKey) }}</span>
        </div>
      </div>

      <div class="wizard-body" :class="{ 'wizard-body--peers': step === 3 }">
        <!-- 跨步骤持续提示 -->
        <div v-if="mode === 'create' && step >= 2 && step <= 4 && (nameShortWarning || passwordWeakWarning)" class="wizard-warnings">
          <div v-if="nameShortWarning" class="wizard-warning">
            {{ t('config.wizard.nameShortWarning') }}
          </div>
          <div v-if="passwordWeakWarning" class="wizard-warning">
            {{ t('config.wizard.weakPasswordWarning') }}
          </div>
        </div>

        <!-- 步骤 1：选择方式 -->
        <template v-if="step === 1">
          <p class="wizard-desc">{{ t('config.wizard.chooseModeDesc') }}</p>
          <div class="role-grid">
            <button type="button" class="role-card" @click="chooseMode('create')">
              <span class="role-icon">
                <svg-icon type="mdi" :path="mdiPlusBoxOutline" size="24" color="var(--color-primary, #2563eb)" />
              </span>
              <div class="role-content">
                <div class="role-title">{{ t('config.wizard.modeCreate') }}</div>
                <div class="role-desc">{{ t('config.wizard.modeCreateDesc') }}</div>
              </div>
            </button>
            <button type="button" class="role-card" :disabled="joinLoading" @click="joinByScan">
              <span class="role-icon">
                <svg-icon type="mdi" :path="mdiQrcodeScan" size="24" color="var(--color-primary, #2563eb)" />
              </span>
              <div class="role-content">
                <div class="role-title">{{ t('config.wizard.modeScanJoin') }}</div>
                <div class="role-desc">{{ t('config.wizard.modeScanJoinDesc') }}</div>
              </div>
            </button>
            <button type="button" class="role-card" :disabled="joinLoading" @click="joinByClipboard">
              <span class="role-icon">
                <svg-icon type="mdi" :path="mdiClipboardTextOutline" size="24" color="var(--color-primary, #2563eb)" />
              </span>
              <div class="role-content">
                <div class="role-title">{{ t('config.wizard.modeClipboardJoin') }}</div>
                <div class="role-desc">{{ t('config.wizard.modeClipboardJoinDesc') }}</div>
              </div>
            </button>
          </div>
          <div v-if="joinLoading" class="wizard-loading">
            <var-loading type="circle" size="small" />
            <span>{{ t('config.wizard.joinParsing') }}</span>
          </div>
          <div v-if="joinError" class="wizard-error">{{ joinError }}</div>
        </template>

        <!-- 步骤 2：网络身份 -->
        <template v-else-if="step === 2">
          <var-form :key="identityFormKey" ref="identityForm" class="identity-form">
            <p class="wizard-desc">{{ t('config.wizard.createHint') }}</p>
            <div class="wizard-field">
              <div class="field-label">{{ t('config.networkName') }}</div>
              <var-input
                v-model="networkName"
                :placeholder="t('config.wizard.namePlaceholder')"
                variant="outlined"
                size="small"
                :rules="[validateNetworkNameInput]"
              />
            </div>
            <div class="wizard-field">
              <div class="field-label">{{ t('config.networkSecret') }}</div>
              <var-input
                v-model="networkSecret"
                :type="showSecret ? 'text' : 'password'"
                :placeholder="t('config.wizard.secretPlaceholder')"
                variant="outlined"
                size="small"
                :rules="[validateNetworkSecretInput]"
              >
                <template #append-icon>
                  <svg-icon
                    type="mdi"
                    :path="showSecret ? mdiEyeOff : mdiEye"
                    width="18"
                    height="18"
                    class="eye-icon"
                    @click="showSecret = !showSecret"
                  />
                </template>
              </var-input>
            </div>
            <div class="wizard-inline-actions">
              <var-button type="primary" size="small" @click="fillEmptyRandom">
                {{ t('config.wizard.generate') }}
              </var-button>
            </div>
          </var-form>
          <div v-if="submitError" class="wizard-error">{{ submitError }}</div>
        </template>

        <!-- 步骤 3：连接方式 -->
        <template v-else-if="step === 3">
          <p class="wizard-desc">{{ t('config.wizard.peersDesc') }}</p>
          <div class="peers-toolbar">
            <var-button
              size="small"
              :loading="peersLoading"
              :disabled="peersChecking"
              @click="loadPeers(true)"
            >
              <var-icon name="refresh" size="16" />
              {{ t('config.wizard.refresh') }}
            </var-button>
            <var-button
              size="small"
              :loading="peersChecking"
              :disabled="peersLoading"
              @click="checkPeersNow"
            >
              {{ peersChecking ? t('config.wizard.checking') : t('config.wizard.checkPeers') }}
            </var-button>
          </div>

          <div v-if="peersLoading && !peerOptions.length && !peersError" class="wizard-loading">
            <span>{{ t('config.wizard.peersLoading') }}</span>
          </div>
          <div v-else-if="peersError" class="wizard-warning">
            {{ t('config.wizard.peersLoadFailed', { error: peersError }) }}
          </div>
          <div v-else-if="!displayPeers.length" class="wizard-warning">
            {{ t('config.wizard.peersEmpty') }}
          </div>
          <div v-else class="peers-list">
            <div
              v-for="p in displayPeers"
              :key="p.uri"
              class="peer-row"
              :class="{ selected: peers.includes(p.uri) }"
              role="button"
              tabindex="0"
              @click="togglePeer(p.uri)"
              @keydown.enter.prevent="togglePeer(p.uri)"
              @keydown.space.prevent="togglePeer(p.uri)"
            >
              <span class="peer-check" :class="{ checked: peers.includes(p.uri) }">
                <var-icon v-if="peers.includes(p.uri)" name="check" size="14" />
              </span>
              <div class="peer-main">
                <div class="peer-uri">{{ p.hostname ? `${p.hostname} · ${p.uri}` : p.uri }}</div>
                <div class="peer-tags">
                  <span v-if="p.status === 0" class="peer-tag bad">✕</span>
                  <span v-if="p.latency > 0" class="peer-tag">{{ p.latency }}ms</span>
                  <span v-if="p.relay == 1" class="peer-tag">{{ t('config.relay') }}</span>
                  <span v-if="p.owner" class="peer-tag owner">{{ p.owner }}</span>
                </div>
              </div>
            </div>
          </div>

          <div class="custom-peer-row">
            <var-input
              v-model="customPeer"
              :placeholder="t('config.wizard.customPeerPlaceholder')"
              variant="outlined"
              size="small"
            />
            <var-button type="primary" size="small" @click="addCustomPeer">
              {{ t('config.wizard.addPeer') }}
            </var-button>
          </div>
          <div v-if="!peers.length" class="wizard-warning">
            {{ t('config.wizard.noPeersWarning') }}
          </div>
        </template>

        <!-- 步骤 4：确认并启动 -->
        <template v-else-if="step === 4">
          <p class="wizard-desc">{{ t('config.wizard.confirmDesc') }}</p>
          <div class="summary-card">
            <div class="summary-row">
              <span class="summary-label">{{ t('config.wizard.labelMode') }}</span>
              <span class="summary-value">{{ modeLabel }}</span>
            </div>
            <div class="summary-row">
              <span class="summary-label">{{ t('config.networkName') }}</span>
              <span class="summary-value">{{ resolvedNetworkName }}</span>
            </div>
            <div class="summary-row">
              <span class="summary-label">{{ t('config.networkSecret') }}</span>
              <span class="summary-value">{{ maskedSecret }}</span>
            </div>
            <div class="summary-row">
              <span class="summary-label">{{ t('config.initialPeers') }}</span>
              <span class="summary-value">{{ t('config.wizard.peersCount', { count: peers.length }) }}</span>
            </div>
            <div class="summary-row">
              <span class="summary-label">{{ autostartLabel }}</span>
              <var-switch v-model="autostart" variant :size="switchSize" />
            </div>
          </div>
          <template v-if="mode === 'join'">
            <div class="join-info-box">
              <div class="field-label">{{ t('config.initialPeers') }}（{{ peers.length }}）</div>
              <div v-if="peers.length" class="join-peer-list">
                <div v-for="uri in peers" :key="uri" class="join-peer-item">{{ uri }}</div>
              </div>
              <div class="wizard-desc">{{ t('config.wizard.joinPeersReadonlyHint') }}</div>
            </div>
            <div v-if="joinPeerWarningKey" class="wizard-warning">
              {{ t(joinPeerWarningKey) }}
            </div>
            <div v-if="joinSecretWarning" class="wizard-warning">
              {{ t('config.wizard.joinSecretMissingWarning') }}
            </div>
          </template>
          <div v-else-if="!peers.length" class="wizard-warning">
            {{ t('config.wizard.noPeersWarning') }}
          </div>
          <div v-if="submitError" class="wizard-error">{{ submitError }}</div>
        </template>

        <!-- 步骤 5：完成 -->
        <template v-else>
          <div class="done-header">
            <div class="done-icon">
              <var-icon name="check" size="28" />
            </div>
            <div>
              <div class="done-title">{{ t('config.wizard.doneTitle') }}</div>
              <div class="done-desc">{{ t('config.wizard.doneDesc') }}</div>
            </div>
          </div>
          <div v-if="completion && completion.serviceOk === false" class="wizard-error">
            {{ t('config.wizard.serviceFailed', { error: completion.serviceError || '' }) }}
          </div>
          <div class="summary-card">
            <div class="summary-row">
              <span class="summary-label">{{ t('config.wizard.profile') }}</span>
              <span class="summary-value">{{ completion?.profile }}</span>
            </div>
            <div class="summary-row">
              <span class="summary-label">{{ t('config.networkName') }}</span>
              <span class="summary-value">{{ completion?.networkName }}</span>
            </div>
            <div class="summary-row">
              <span class="summary-label">{{ t('config.hostname') }}</span>
              <span class="summary-value">{{ completion?.hostname || t('config.wizard.hostnameDefault') }}</span>
            </div>
            <div class="summary-row">
              <span class="summary-label">{{ t('config.wizard.labelNodes') }}</span>
              <span class="summary-value">{{ nodeCount == null ? t('config.wizard.nodesUnknown') : nodeCount }}</span>
            </div>
          </div>

          <div class="share-card">
            <div class="share-title">{{ t('config.wizard.shareTitle') }}</div>
            <div class="share-body">
              <img v-if="shareQrDataUrl" :src="shareQrDataUrl" class="share-qr" alt="QR Code" />
              <div v-else class="share-qr-placeholder">
                <var-loading type="circle" size="small" />
              </div>
              <div class="share-info">
                <p class="share-hint">{{ t('config.wizard.shareHint') }}</p>
                <var-button size="small" type="primary" @click="copyShareConfig">
                  {{ t('config.wizard.copyConfig') }}
                </var-button>
              </div>
            </div>
          </div>

          <div class="wizard-done-actions">
            <var-button type="default" @click="emit('view-nodes')">
              {{ t('config.wizard.viewNodes') }}
            </var-button>
            <var-button type="primary" @click="emit('close')">
              {{ t('config.wizard.openEditor') }}
            </var-button>
          </div>
        </template>
      </div>

      <!-- 底部操作 -->
      <div v-if="step >= 2 && step <= 4" class="wizard-footer">
        <var-button text :disabled="submitting" @click="goBack">
          {{ mode === 'join' ? t('config.wizard.joinReselect') : t('config.wizard.prev') }}
        </var-button>
        <div class="wizard-footer-spacer"></div>
        <var-button
          v-if="step < 4"
          type="primary"
          :disabled="submitting"
          @click="goNext"
        >
          {{ t('config.wizard.next') }}
        </var-button>
        <var-button
          v-else
          type="primary"
          :loading="submitting"
          @click="doSubmit"
        >
          {{ submitting ? t('config.wizard.submitting') : t('config.saveAndStart') }}
        </var-button>
      </div>
    </div>

    <QrScannerOverlay v-model:show="showQrScanner" @scanned="onJoinScanSuccess" />
  </div>
</template>

<script setup>
import { ref, computed, watch, onMounted, onUnmounted } from 'vue'
import { useI18n } from 'vue-i18n'
import QRCode from 'qrcode'
import SvgIcon from '@jamescoyle/vue-icon'
import { mdiEye, mdiEyeOff, mdiPlusBoxOutline, mdiQrcodeScan, mdiClipboardTextOutline } from '@mdi/js'
import api from '../utils/api.js'
import toast from './toast.js'
import { copyToClipboard, readFromClipboard } from '../utils/clipboard.js'
import QrScannerOverlay from './QrScannerOverlay.vue'

const props = defineProps({
  platform: { type: String, default: '' },
  existingConfigs: { type: Array, default: () => [] },
  submitHandler: { type: Function, required: true },
})

const emit = defineEmits(['close', 'view-nodes'])
const { t } = useI18n()

const stepKeys = ['stepRole', 'stepIdentity', 'stepPeers', 'stepConfirm']

const step = ref(1)
const mode = ref('')
const networkName = ref('')
const networkSecret = ref('')
const showSecret = ref(false)
const identityForm = ref(null)
const identityFormKey = ref(0)
const autostart = ref(true)
const isMobile = ref(window.innerWidth < 768)
const switchSize = computed(() => (isMobile.value ? 20 : 16))
let resizeHandler = null
const peers = ref([])
const peersTouched = ref(false)
const peersLoaded = ref(false)
const peerOptions = ref([])
const peersLoading = ref(false)
const peersChecking = ref(false)
const peersError = ref('')
const customPeer = ref('')
const joinParsed = ref(null)
const joinLoading = ref(false)
const joinError = ref('')
const joinPeerWarningKey = ref('')
const joinSecretWarning = ref(false)
const showQrScanner = ref(false)
const submitting = ref(false)
const submitError = ref('')
const completion = ref(null)
const shareQrDataUrl = ref('')
const shareConfigStr = ref('')
const nodeCount = ref(null)

const currentStepLabel = computed(() => {
  if (step.value === 5) return t('config.wizard.stepDone')
  if (mode.value === 'join' && step.value === 4) return t('config.wizard.stepJoinConfirm')
  return t('config.wizard.' + stepKeys[step.value - 1])
})

const randomString = (len) => {
  const chars = 'abcdefghijklmnopqrstuvwxyz0123456789'
  const arr = new Uint8Array(len)
  if (window.crypto?.getRandomValues) {
    window.crypto.getRandomValues(arr)
  } else {
    for (let i = 0; i < len; i++) arr[i] = Math.floor(Math.random() * 256)
  }
  return Array.from(arr, (b) => chars[b % chars.length]).join('')
}
const generateNetworkName = () => `et-${randomString(6)}`
const generateNetworkSecret = () => randomString(16)

// 仅填充空字段，保留用户已输入内容
const fillEmptyRandom = () => {
  if (!String(networkName.value || '').trim()) networkName.value = generateNetworkName()
  if (!String(networkSecret.value || '').trim()) networkSecret.value = generateNetworkSecret()
  // 重建表单以清除此前的必填/长度校验错误提示
  identityFormKey.value++
}

const validateNetworkNameInput = (v) => {
  const val = v == null ? '' : String(v).trim()
  if (!val) return t('config.networkNameRequired')
  if (val.length < 3) return t('config.networkNameMinLength')
  return true
}

const validateNetworkSecretInput = (v) => {
  const val = v == null ? '' : String(v).trim()
  if (!val) return t('config.networkSecretRequired')
  if (val.length < 3) return t('config.networkSecretMinLength')
  return true
}

const nameShortWarning = computed(() => (
  mode.value === 'create' && !!networkName.value && networkName.value.length >= 1 && networkName.value.length < 5
))

const isWeakPassword = (s) => {
  if (!s) return false
  if (s.length < 8) return true
  if (/^(.)\1+$/.test(s)) return true
  const hasLetter = /[a-zA-Z]/.test(s)
  const hasDigit = /\d/.test(s)
  const hasSymbol = /[^a-zA-Z0-9]/.test(s)
  return [hasLetter, hasDigit, hasSymbol].filter(Boolean).length < 2
}

const passwordWeakWarning = computed(() => (
  mode.value === 'create' && isWeakPassword(networkSecret.value)
))

const resetDraftForNewMode = () => {
  networkName.value = ''
  networkSecret.value = ''
  showSecret.value = false
  identityFormKey.value++
  joinParsed.value = null
  joinError.value = ''
  joinLoading.value = false
  joinPeerWarningKey.value = ''
  joinSecretWarning.value = false
  showQrScanner.value = false
  peers.value = []
  peersTouched.value = false
  peersLoaded.value = false
  peerOptions.value = []
  peersError.value = ''
  submitError.value = ''
}

const chooseMode = (m) => {
  if (mode.value !== m) resetDraftForNewMode()
  mode.value = m
  step.value = 2
}

const resolvedNetworkName = computed(() => {
  if (mode.value === 'join') {
    return joinParsed.value?.network_identity?.network_name || ''
  }
  return networkName.value.trim()
})

const resolvedNetworkSecret = computed(() => {
  if (mode.value === 'join') {
    return joinParsed.value?.network_identity?.network_secret || ''
  }
  return networkSecret.value
})

const maskedSecret = computed(() => {
  const s = resolvedNetworkSecret.value || ''
  if (!s) return '-'
  return '•'.repeat(Math.min(s.length, 12))
})

const modeLabel = computed(() => {
  if (mode.value === 'create') return t('config.wizard.modeCreate')
  return t('config.wizard.modeJoin')
})

const autostartLabel = computed(() => (
  props.platform === 'android'
    ? t('config.wizard.androidAutostart')
    : t('config.wizard.labelAutostart')
))

const parseJoinConfig = async (tomlText) => {
  const res = await api.configs.parseToml({ toml: tomlText })
  const parsed = res.data
  if (!parsed || typeof parsed !== 'object' || !String(parsed.network_identity?.network_name || '').trim()) {
    throw new Error(t('config.wizard.joinInvalidConfig'))
  }
  joinParsed.value = parsed
  joinSecretWarning.value = !String(parsed.network_identity?.network_secret || '').trim()
  const rawPeers = Array.isArray(parsed.peer) ? parsed.peer : []
  const uris = []
  let invalidCount = 0
  rawPeers.forEach((p) => {
    const uri = typeof p === 'string' ? p : p?.uri
    if (typeof uri === 'string' && uri.trim()) {
      if (!uris.includes(uri.trim())) uris.push(uri.trim())
    } else {
      invalidCount += 1
    }
  })
  peers.value = uris
  peersTouched.value = true
  if (!uris.length) joinPeerWarningKey.value = 'config.wizard.joinPeersMissingWarning'
  else if (invalidCount > 0) joinPeerWarningKey.value = 'config.wizard.joinPeersInvalidWarning'
  else joinPeerWarningKey.value = ''
}

const joinByScan = () => {
  if (joinLoading.value) return
  if (mode.value !== 'join') resetDraftForNewMode()
  mode.value = 'join'
  joinError.value = ''
  showQrScanner.value = true
}

const onJoinScanSuccess = async (tomlText) => {
  showQrScanner.value = false
  joinLoading.value = true
  joinError.value = ''
  try {
    await parseJoinConfig(tomlText)
    step.value = 4
  } catch (e) {
    joinError.value = t('config.wizard.joinParseFailed', { error: e?.message || String(e) })
  } finally {
    joinLoading.value = false
  }
}

const joinByClipboard = async () => {
  if (joinLoading.value) return
  if (mode.value !== 'join') resetDraftForNewMode()
  mode.value = 'join'
  joinError.value = ''
  joinLoading.value = true
  let text = ''
  try {
    text = await readFromClipboard()
  } catch (e) {
    joinError.value = (e?.name === 'NotAllowedError' || e?.name === 'PermissionDeniedError')
      ? t('config.clipboardPermissionDenied')
      : t('config.wizard.joinClipboardReadFailed')
    joinLoading.value = false
    return
  }
  if (!text || !text.trim()) {
    joinError.value = t('config.wizard.joinClipboardEmpty')
    joinLoading.value = false
    return
  }
  try {
    await parseJoinConfig(text.trim())
    step.value = 4
  } catch (e) {
    joinError.value = t('config.wizard.joinParseFailed', { error: e?.message || String(e) })
  } finally {
    joinLoading.value = false
  }
}

const sortPeers = (list) => {
  const rank = (p) => (p.status === 1 ? 0 : p.status === -1 ? 1 : 2)
  return [...list].sort((a, b) => {
    const d = rank(a) - rank(b)
    if (d !== 0) return d
    const la = a.latency > 0 ? a.latency : 99999
    const lb = b.latency > 0 ? b.latency : 99999
    return la - lb
  })
}

const loadPeers = async (refresh = false) => {
  peersLoading.value = true
  peersError.value = ''
  try {
    let res = await api.peers.publicPeers({ refresh })
    let list = Array.isArray(res?.data) ? res.data : []
    if (list.length === 0 && !refresh) {
      try {
        res = await api.peers.publicPeers({ refresh: true })
        list = Array.isArray(res?.data) ? res.data : []
      } catch (e) {
        // keep empty list, handled by empty/warning UI
      }
    }
    peerOptions.value = sortPeers(list)
    peersLoaded.value = true
    if (!peersTouched.value && peers.value.length === 0) {
      const available = peerOptions.value.filter((p) => p.status !== 0)
      const defaults = (available.length ? available : peerOptions.value)
        .slice(0, 3)
        .map((p) => p.uri)
      peers.value = defaults
    }
  } catch (e) {
    peersError.value = e?.message || String(e)
    peerOptions.value = []
  } finally {
    peersLoading.value = false
  }
}

const loadPeersOnce = async () => {
  if (peersLoaded.value) return
  await loadPeers(false)
}

const displayPeers = computed(() => {
  const opts = [...peerOptions.value]
  peers.value.forEach((uri) => {
    if (!opts.some((p) => p.uri === uri)) {
      opts.unshift({ uri, status: -1, latency: -1, relay: -1, owner: '' })
    }
  })
  return opts
})

const togglePeer = (uri) => {
  peersTouched.value = true
  const idx = peers.value.indexOf(uri)
  if (idx > -1) peers.value.splice(idx, 1)
  else peers.value.push(uri)
}

const addCustomPeer = () => {
  const uri = customPeer.value.trim()
  if (!uri) {
    toast.warning(t('config.wizard.peerRequired'))
    return
  }
  if (peers.value.includes(uri)) {
    toast.warning(t('config.wizard.peerExists'))
    return
  }
  peersTouched.value = true
  peers.value.push(uri)
  if (!peerOptions.value.some((p) => p.uri === uri)) {
    peerOptions.value.unshift({ uri, status: -1, latency: -1, relay: -1, owner: '' })
  }
  customPeer.value = ''
}

const checkPeersNow = async () => {
  if (peersChecking.value) return
  peersChecking.value = true
  try {
    const res = await api.peers.checkPeers({})
    const list = Array.isArray(res?.data) ? res.data : []
    peerOptions.value = sortPeers(list)
    peersLoaded.value = true
    toast.success(t('config.checkSuccess'))
  } catch (e) {
    toast.error(t('config.checkFailed'))
  } finally {
    peersChecking.value = false
  }
}

const goNext = async () => {
  if (step.value === 2) {
    if (identityForm.value?.validate) {
      const valid = await identityForm.value.validate()
      if (!valid) return
    }
    step.value = 3
    await loadPeersOnce()
  } else if (step.value === 3) {
    step.value = 4
  }
}

const goBack = () => {
  if (step.value <= 1 || step.value >= 5) return
  if (step.value === 4 && mode.value === 'join') {
    resetDraftForNewMode()
    mode.value = ''
    step.value = 1
    return
  }
  step.value -= 1
}

const loadShareQr = async (profile) => {
  shareQrDataUrl.value = ''
  shareConfigStr.value = ''
  if (!profile) return
  try {
    const resp = await api.configs.getShareConfigStr(profile)
    shareConfigStr.value = resp.data
    const svg = await QRCode.toString(resp.data, {
      type: 'svg',
      errorCorrectionLevel: 'M',
      margin: 4,
      color: { dark: '#000000', light: '#ffffff' },
    })
    shareQrDataUrl.value = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`
  } catch (e) {
    console.error('Generate share QR failed:', e)
  }
}

const refreshNodeCount = async (profile) => {
  nodeCount.value = null
  if (!profile) return
  try {
    const res = await api.monitor.getList({ profile })
    nodeCount.value = Array.isArray(res?.data) ? res.data.length : 0
  } catch (e) {
    nodeCount.value = null
  }
}

const copyShareConfig = async () => {
  if (!shareConfigStr.value) return
  const ok = await copyToClipboard(shareConfigStr.value)
  if (ok) toast.success(t('config.copySuccess'))
  else toast.error(t('config.copyFailed'))
}

const doSubmit = async () => {
  if (submitting.value) return
  submitError.value = ''
  submitting.value = true
  try {
    const payload = {
      mode: mode.value,
      networkName: resolvedNetworkName.value,
      networkSecret: resolvedNetworkSecret.value,
      autostart: autostart.value,
      peers: mode.value === 'create' ? [...peers.value] : undefined,
      parsedData: mode.value === 'join' ? joinParsed.value : null,
    }
    const result = await props.submitHandler(payload)
    completion.value = result
    step.value = 5
    loadShareQr(result.profile)
    refreshNodeCount(result.profile)
  } catch (e) {
    submitError.value = t('config.wizard.submitFailed', { error: e?.message || String(e) })
    toast.error(submitError.value)
  } finally {
    submitting.value = false
  }
}

const handleClose = () => {
  emit('close')
}

onMounted(() => {
  resizeHandler = () => {
    isMobile.value = window.innerWidth < 768
  }
  window.addEventListener('resize', resizeHandler)
})

onUnmounted(() => {
  if (resizeHandler) {
    window.removeEventListener('resize', resizeHandler)
    resizeHandler = null
  }
})
</script>

<style scoped>
.wizard-page {
  flex: 1 1 0%;
  width: 100%;
  min-height: 0;
  overflow: hidden;
  display: flex;
  justify-content: center;
  padding: 12px 12px 16px;
  box-sizing: border-box;
}

.wizard-shell {
  width: 100%;
  max-width: 720px;
  height: 100%;
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.wizard-header {
  flex-shrink: 0;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.wizard-header-left {
  display: flex;
  align-items: center;
  gap: 4px;
  min-width: 0;
}

.wizard-title-wrap {
  min-width: 0;
}

.wizard-title {
  font-size: 20px;
  font-weight: 700;
  color: var(--color-text, #1e293b);
  line-height: 1.3;
}

.wizard-step-label {
  font-size: 13px;
  color: var(--color-text-secondary, #64748b);
}

.wizard-progress {
  flex-shrink: 0;
  display: flex;
  align-items: center;
  gap: 8px;
  overflow-x: auto;
  padding-bottom: 2px;
}

.progress-item {
  display: flex;
  align-items: center;
  gap: 6px;
  flex: 0 0 auto;
  opacity: 0.55;
  transition: opacity 0.2s;
}

.progress-item.is-active {
  opacity: 1;
}

.progress-index {
  width: 22px;
  height: 22px;
  border-radius: 50%;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 12px;
  font-weight: 700;
  background: var(--color-surface-container, #e2ecfa);
  color: var(--color-text-secondary, #64748b);
}

.progress-item.is-active .progress-index {
  background: var(--color-primary, #2563eb);
  color: #fff;
}

.progress-label {
  font-size: 13px;
  color: var(--color-text, #1e293b);
  white-space: nowrap;
}

.wizard-body {
  flex: 1 1 0%;
  min-height: 0;
  overflow-y: auto;
  background: var(--color-surface-container, #ffffff);
  border: 1px solid var(--color-outline-variant, rgba(148, 163, 184, 0.35));
  border-radius: 16px;
  padding: 20px;
  display: flex;
  flex-direction: column;
  gap: 16px;
  box-sizing: border-box;
}

.wizard-body--peers {
  overflow: hidden;
}

.wizard-body--peers > *:not(.peers-list) {
  flex-shrink: 0;
}

.identity-form {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.eye-icon {
  cursor: pointer;
  flex-shrink: 0;
}

.wizard-desc {
  margin: 0;
  font-size: 14px;
  line-height: 1.6;
  color: var(--color-text-secondary, #64748b);
}

.wizard-note {
  margin: 0;
  padding: 8px 10px;
  border-radius: 8px;
  font-size: 13px;
  line-height: 1.5;
  color: var(--color-primary, #2563eb);
  background: rgba(var(--color-primary-rgb, 37, 99, 235), 0.08);
}

.wizard-warnings {
  display: flex;
  flex-direction: column;
  gap: 8px;
  flex-shrink: 0;
}

.role-grid {
  display: grid;
  gap: 12px;
}

.role-card {
  display: flex;
  align-items: flex-start;
  gap: 12px;
  text-align: left;
  padding: 16px;
  border-radius: 12px;
  border: 1px solid var(--color-outline-variant, rgba(148, 163, 184, 0.35));
  background: transparent;
  cursor: pointer;
  transition: border-color 0.2s, background-color 0.2s, transform 0.15s;
  font: inherit;
  color: inherit;
}

.role-icon {
  flex: 0 0 auto;
  width: 40px;
  height: 40px;
  border-radius: 12px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  background: rgba(var(--color-primary-rgb, 37, 99, 235), 0.10);
}

.role-content {
  flex: 1;
  min-width: 0;
}

.role-card:hover,
.role-card:focus-visible {
  border-color: var(--color-primary, #2563eb);
  background: rgba(37, 99, 235, 0.06);
  outline: none;
}

.role-card:active {
  transform: scale(0.99);
}

.role-title {
  font-size: 16px;
  font-weight: 700;
  color: var(--color-text, #1e293b);
  margin-bottom: 4px;
}

.role-desc {
  font-size: 13px;
  line-height: 1.5;
  color: var(--color-text-secondary, #64748b);
}

.wizard-field {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.field-label {
  font-size: 14px;
  font-weight: 700;
  color: var(--color-text, #1e293b);
}

.wizard-inline-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.wizard-textarea {
  width: 100%;
  box-sizing: border-box;
  resize: vertical;
  min-height: 160px;
  padding: 10px 12px;
  border-radius: 10px;
  border: 1px solid var(--color-outline-variant, rgba(148, 163, 184, 0.5));
  background: transparent;
  color: var(--color-text, #1e293b);
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 13px;
  line-height: 1.5;
  outline: none;
}

.wizard-textarea:focus {
  border-color: var(--color-primary, #2563eb);
}

.wizard-error {
  font-size: 13px;
  line-height: 1.5;
  color: var(--color-danger, #dc2626);
  white-space: pre-wrap;
  word-break: break-word;
}

.wizard-warning {
  font-size: 13px;
  line-height: 1.5;
  padding: 8px 12px;
  border-radius: 10px;
  background: var(--color-warning-container, rgba(245, 158, 11, 0.15));
  color: var(--color-on-warning-container, #92400e);
  word-break: break-word;
}

.wizard-success {
  font-size: 13px;
  line-height: 1.5;
  padding: 8px 12px;
  border-radius: 10px;
  background: rgba(22, 163, 74, 0.12);
  color: #166534;
  word-break: break-word;
}

.role-card:disabled {
  opacity: 0.6;
  cursor: default;
}

.join-info-box {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 12px;
  border-radius: 12px;
  border: 1px solid var(--color-outline-variant, rgba(148, 163, 184, 0.35));
  background: var(--color-surface-container, rgba(255, 255, 255, 0.5));
}

.join-peer-list {
  display: flex;
  flex-direction: column;
  gap: 4px;
  max-height: 168px;
  overflow-y: auto;
}

.join-peer-item {
  padding: 6px 8px;
  border-radius: 8px;
  background: var(--color-surface-container-high, rgba(148, 163, 184, 0.15));
  color: var(--color-text, #1e293b);
  font-size: 12.5px;
  line-height: 1.4;
  word-break: break-all;
  user-select: text;
}

.wizard-loading {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 13px;
  color: var(--color-text-secondary, #64748b);
  padding: 12px 0;
}

.peers-toolbar {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.peers-toolbar :deep(.var-button) {
  background: rgba(var(--color-primary-rgb, 37, 99, 235), 0.10) !important;
  color: var(--color-primary, #2563eb) !important;
  box-shadow: none !important;
}

.peers-toolbar :deep(.var-button:hover:not(:disabled)) {
  background: rgba(var(--color-primary-rgb, 37, 99, 235), 0.18) !important;
}

.peers-toolbar :deep(.var-button:disabled) {
  opacity: 0.6;
}

.peers-list {
  flex: 1 1 0%;
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 6px;
  overflow-y: auto;
  padding-right: 2px;
}

.peer-row {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  padding: 10px 12px;
  border-radius: 10px;
  border: 1px solid var(--color-outline-variant, rgba(148, 163, 184, 0.3));
  cursor: pointer;
  transition: border-color 0.15s, background-color 0.15s;
}

.peer-row.selected {
  border-color: var(--color-primary, #2563eb);
  background: rgba(37, 99, 235, 0.06);
}

.peer-check {
  flex: 0 0 auto;
  width: 18px;
  height: 18px;
  margin-top: 1px;
  border-radius: 5px;
  border: 1.5px solid var(--color-outline-variant, #94a3b8);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  color: #fff;
  box-sizing: border-box;
}

.peer-check.checked {
  background: var(--color-primary, #2563eb);
  border-color: var(--color-primary, #2563eb);
}

.peer-main {
  min-width: 0;
  flex: 1;
}

.peer-uri {
  font-size: 13px;
  color: var(--color-text, #1e293b);
  word-break: break-all;
  line-height: 1.4;
}

.peer-tags {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
  margin-top: 4px;
}

.peer-tag {
  font-size: 12px;
  line-height: 1.4;
  padding: 0 6px;
  border-radius: 6px;
  background: var(--color-surface-container-high, rgba(148, 163, 184, 0.18));
  color: var(--color-text-secondary, #64748b);
}

.peer-tag.bad {
  color: var(--color-danger, #dc2626);
}

.peer-tag.owner {
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.custom-peer-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.custom-peer-row :deep(.var-input) {
  flex: 1;
  min-width: 0;
}

.summary-card {
  border-radius: 12px;
  border: 1px solid var(--color-outline-variant, rgba(148, 163, 184, 0.3));
  padding: 4px 14px;
  display: flex;
  flex-direction: column;
}

.summary-row {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
  padding: 10px 0;
  border-bottom: 1px solid var(--color-outline-variant, rgba(148, 163, 184, 0.2));
  font-size: 14px;
}

.summary-row :deep(.var-switch) {
  align-self: center;
  flex-shrink: 0;
}

.summary-row:last-child {
  border-bottom: none;
}

.summary-label {
  flex: 0 0 auto;
  color: var(--color-text-secondary, #64748b);
}

.summary-value {
  text-align: right;
  color: var(--color-text, #1e293b);
  font-weight: 600;
  word-break: break-all;
}

.done-header {
  display: flex;
  align-items: flex-start;
  gap: 12px;
}

.done-icon {
  flex: 0 0 auto;
  width: 44px;
  height: 44px;
  border-radius: 50%;
  background: rgba(22, 163, 74, 0.14);
  color: #16a34a;
  display: flex;
  align-items: center;
  justify-content: center;
}

.done-title {
  font-size: 17px;
  font-weight: 700;
  color: var(--color-text, #1e293b);
  margin-bottom: 4px;
}

.done-desc {
  font-size: 13px;
  line-height: 1.5;
  color: var(--color-text-secondary, #64748b);
}

.share-card {
  border-radius: 12px;
  border: 1px solid var(--color-outline-variant, rgba(148, 163, 184, 0.3));
  padding: 14px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.share-title {
  font-size: 14px;
  font-weight: 700;
  color: var(--color-text, #1e293b);
  text-align: center;
}

.share-body {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 12px;
}

.share-qr,
.share-qr-placeholder {
  width: 240px;
  height: 240px;
  border-radius: 10px;
  background: #fff;
  object-fit: contain;
}

.share-qr-placeholder {
  display: flex;
  align-items: center;
  justify-content: center;
  border: 1px solid var(--color-outline-variant, rgba(148, 163, 184, 0.3));
}

.share-info {
  width: 100%;
  display: flex;
  flex-direction: column;
  gap: 10px;
  align-items: center;
  text-align: center;
}

.share-hint {
  margin: 0;
  font-size: 13px;
  line-height: 1.5;
  color: var(--color-text-secondary, #64748b);
}

.wizard-done-actions {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
  flex-wrap: wrap;
}

.wizard-footer {
  flex-shrink: 0;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 4px 2px;
}

.wizard-footer-spacer {
  flex: 1;
}

@media (max-width: 767px) {
  .wizard-page {
    padding-bottom: calc(64px + var(--safe-area-inset-bottom, 0px) + 12px);
  }
}

@media (min-width: 640px) {
  .role-grid {
    grid-template-columns: repeat(3, 1fr);
  }

  .wizard-body {
    padding: 24px;
  }
}
</style>
