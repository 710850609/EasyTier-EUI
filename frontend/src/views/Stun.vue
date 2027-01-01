<template>
  <div class="stun-page">
    <!-- 1. 提示弹窗 -->
    <var-popup v-model:show="showTipPopup" position="top">
      <div class="tip-popup-content">
        <div class="tip-popup-header">
          <svg-icon type="mdi" :path="mdiInformationOutline" size="20" color="var(--color-primary)"></svg-icon>
          <span class="tip-popup-title">{{ $t('stun.tipTitle') }}</span>
        </div>
        <p>{{ $t('stun.tipContent') }}</p>
        <p class="tip-notice">{{ $t('stun.tipNotice') }}</p>
        <ul>
          <li>{{ $t('stun.tipItem1') }}</li>
          <li>{{ $t('stun.tipItem2') }}</li>
          <li>{{ $t('stun.tipItem3') }}</li>
          <li>{{ $t('stun.tipItem4') }}</li>
        </ul>
      </div>
    </var-popup>

    <!-- 2. STUN 核心 -->
    <var-paper class="stun-block" :elevation="0">
      <div class="block-header">
        <svg-icon type="mdi" :path="mdiShieldLock" size="24" color="var(--color-primary)"></svg-icon>
        <span class="block-title">{{ $t('stun.stunCore') }}</span>
      </div>
      <var-divider />

      <div v-if="initialLoading" class="core-row">
        <div class="sk-pill sk-line"><div class="sk-breathe"></div></div>
        <div class="sk-pill sk-line"><div class="sk-breathe"></div></div>
      </div>
      <template v-else>
        <div class="core-row">
          <a class="setting-link" href="https://github.com/heiher/natmap" target="_blank" rel="noopener">{{ $t('stun.natmap') }}</a>
          <span class="version-value" :class="{ 'version-value--muted': !existsNatmap }">
            {{ existsNatmap ? (natmapVersion || $t('stun.unknownVersion')) : $t('stun.notInstalled') }}
          </span>
          <div class="core-actions">
            <var-button class="core-btn" type="primary" size="small" @click="checkNatType" :loading="natTypeChecking">
              <var-icon name="magnify" />
              {{ $t('stun.checkNatType') }}
            </var-button>
            <var-button v-if="!existsNatmap" class="core-btn" type="primary" size="small" @click="installNatmap" :loading="natmapInstalling">
              <var-icon name="download" />
              {{ $t('stun.installNatmap') }}
            </var-button>
            <var-button v-else class="core-btn" type="primary" size="small" @click="checkNatmapVersion" :loading="natmapChecking">
              <var-icon name="refresh" />
              {{ $t('stun.checkVersion') }}
            </var-button>
          </div>
        </div>

        <div class="nat-result-row" v-if="natTypeResult">
          <span class="setting-label">{{ $t('stun.natType') }}:</span>
          <span class="nat-protocol-label">TCP</span>
          <var-chip :type="getNatTypeChipType(natTypeResult.tcp)" size="mini" plain>
            {{ getNatTypeName(natTypeResult.tcp) }}
          </var-chip>
          <span class="nat-protocol-label">UDP</span>
          <var-chip :type="getNatTypeChipType(natTypeResult.udp)" size="mini" plain>
            {{ getNatTypeName(natTypeResult.udp) }}
          </var-chip>
        </div>
<!--        <div class="nat-result-row nat-result-row&#45;&#45;muted" v-else>-->
<!--          <span class="nat-result-empty">{{ $t('stun.notChecked') }}</span>-->
<!--        </div>-->

        <div v-if="natTypeResult" class="nat-hint-row" :class="isNatGood ? 'nat-hint--success' : 'nat-hint--warning'">
          <span>{{ isNatGood ? $t('stun.natGoodHint') : $t('stun.natBadHint') }}</span>
        </div>
      </template>
    </var-paper>

    <!-- 2.1 系统级开机自启（仅桌面版） -->
    <var-paper v-if="isDesktop && bootAutostartSupported" class="stun-block" :elevation="0">
      <div class="boot-autostart-row">
        <div class="boot-autostart-info">
          <div class="block-header">
            <svg-icon type="mdi" :path="mdiPower" size="24" color="var(--color-primary)"></svg-icon>
            <span class="block-title">{{ $t('stun.bootAutostartTitle') }}</span>
          </div>
          <p class="boot-autostart-hint">{{ $t('stun.bootAutostartHint') }}</p>
          <p
            v-if="bootAutostartEnabled && !bootAutostartServiceInstalled && !bootAutostartLoading"
            class="boot-autostart-warning"
          >{{ $t('stun.bootAutostartReenableHint') }}</p>
        </div>
        <var-switch
          variant
          v-model="bootAutostartEnabled"
          :loading="bootAutostartLoading || bootAutostartBusy"
          :disabled="bootAutostartLoading || bootAutostartBusy"
          @change="toggleBootAutostart"
        />
      </div>
    </var-paper>

    <!-- 3.1 Nat 穿透 -->
    <var-paper class="stun-block" :elevation="0">
      <div class="block-header">
        <svg-icon type="mdi" :path="mdiAccessPointNetwork" size="24" color="var(--color-primary)"></svg-icon>
        <span class="block-title">{{ $t('stun.natTraversal') }}</span>
        <var-button type="primary" size="mini" round text @click="showTipPopup = true">
          <var-icon name="help-circle-outline" size="14" />
        </var-button>
        <div class="block-header-actions">
          <var-button type="primary" size="small" @click="addProfile">
            <var-icon name="plus" />
            {{ $t('stun.addProfile') }}
          </var-button>
        </div>
      </div>
      <var-divider />

      <!-- 空状态：除提示文案外给出直接入口，避免用户找不到下一步 -->
      <div class="profile-empty" v-if="initialLoading">
        <div class="sk-pill sk-profile-line" v-for="n in 2" :key="n"><div class="sk-breathe"></div></div>
      </div>
      <div class="profile-empty" v-else-if="profiles.length === 0">
        <span class="profile-empty-text">{{ $t('stun.noProfiles') }}</span>
        <var-button type="primary" size="small" @click="addProfile">
          <var-icon name="plus" />
          {{ $t('stun.addProfile') }}
        </var-button>
      </div>

      <div class="profile-list" v-else>
        <template v-for="(p, idx) in profiles" :key="p.id">
        <div
          class="profile-row"
          :class="{ 'profile-row--active': !isDraft && idx === activeProfileIndex }"
          @click="switchProfile(idx)"
        >
          <div class="profile-row-line profile-row-line--header">
            <span
              class="status-dot"
              aria-hidden="true"
              :style="{ background: p.running ? 'var(--color-success)' : 'var(--color-text-disabled)' }"
            />
            <button
              type="button"
              class="profile-row-name"
              :aria-current="!isDraft && idx === activeProfileIndex ? 'true' : undefined"
              @click.stop="switchProfile(idx)"
            >{{ p.name }}</button>
            <var-chip size="mini" plain type="primary">
              <template v-if="p.stunConfig.listenProtocol">
                {{ p.stunConfig.listenProtocol }}:{{ p.stunConfig.listenPort }}
              </template>
            </var-chip>
            <var-chip size="mini" plain type="warning">
              stun | {{ ['tcp', 'ws', 'wss'].includes(p.stunConfig.listenProtocol) ? 'tcp' : 'udp' }}{{ p.stunConfig.bindPort ? ":" + p.stunConfig.bindPort : "" }}
            </var-chip>
            <div class="profile-row-actions" @click.stop>
              <var-button
                v-if="!p.running"
                type="primary"
                size="small"
                :loading="startingIds.has(p.id)"
                :disabled="stoppingIds.has(p.id)"
                @click="startStun(idx)"
              >
                {{ $t('stun.start') }}
              </var-button>
              <var-button
                v-if="p.running"
                type="danger"
                size="small"
                :loading="stoppingIds.has(p.id)"
                :disabled="startingIds.has(p.id)"
                @click="stopStun(idx)"
              >
                {{ $t('stun.stop') }}
              </var-button>
            </div>
          </div>
          <div class="profile-row-line" v-if="p.running && p.mapping">
            <span class="profile-row-arrow">stun →</span>
            <span
              class="profile-row-mapping"
              role="button"
              tabindex="0"
              @click.stop="copyText(`${p.stunConfig.listenProtocol}://${p.mapping.public_addr}:${p.mapping.public_port}`)"
              @keydown.enter.prevent.stop="copyText(`${p.stunConfig.listenProtocol}://${p.mapping.public_addr}:${p.mapping.public_port}`)"
              @keydown.space.prevent.stop="copyText(`${p.stunConfig.listenProtocol}://${p.mapping.public_addr}:${p.mapping.public_port}`)"
            >
              {{ p.stunConfig.listenProtocol }}://{{ p.mapping.public_addr }}:{{ p.mapping.public_port }}
            </span>
          </div>
          <div class="profile-row-line" v-if="p.running && p.mapping && p.mapping.dns_record">
            <span class="profile-row-arrow">dns →</span>
            <span
              class="profile-row-dns"
              role="button"
              tabindex="0"
              @click.stop="copyText(p.mapping.dns_record)"
              @keydown.enter.prevent.stop="copyText(p.mapping.dns_record)"
              @keydown.space.prevent.stop="copyText(p.mapping.dns_record)"
            >
              {{ p.mapping.dns_record }}
            </span>
          </div>
          <div class="profile-row-line" v-if="p.running && p.error_msg">
            <span
              class="profile-row-error"
              role="button"
              tabindex="0"
              @click.stop="copyText(p.error_msg)"
              @keydown.enter.prevent.stop="copyText(p.error_msg)"
              @keydown.space.prevent.stop="copyText(p.error_msg)"
            >{{ p.error_msg }}</span>
          </div>
        </div>
        <var-divider v-if="idx < profiles.length - 1" />
        </template>
      </div>
    </var-paper>

    <!-- 3.2 Natmap 设置 + 变动配置 -->
    <var-paper class="stun-block" :elevation="0" v-if="activeProfile">
      <div class="block-header">
        <svg-icon type="mdi" :path="mdiTune" size="24" color="var(--color-primary)"></svg-icon>
        <span class="block-title">{{ isDraft ? $t('stun.newSettings') : activeProfile.name }} {{ $t('stun.natmapSettings') }}</span>
        <span class="dirty-badge" v-if="isDirty">{{ $t('stun.unsaved') }}</span>
        <div class="block-header-actions">
          <var-button type="danger" size="small" @click="removeProfile">
            <var-icon :name="isDraft ? 'window-close' : 'delete'" />
            {{ $t('stun.deleteProfile') }}
          </var-button>
        </div>
      </div>
      <var-divider />

      <!-- Natmap 参数 -->
      <div class="form-grid">
        <div class="form-row">
          <label class="form-label">{{ $t('stun.profileName') }}</label>
          <var-input
            variant="outlined"
            size="small"
            v-model="activeProfile.name"
          />
        </div>

        <div class="form-row">
          <label class="form-label">
            {{ $t('stun.listenProtocol') }}
            <var-chip size="mini" plain type="warning">
                  stun | {{ ['tcp', 'ws', 'wss'].includes(activeProfile.stunConfig.listenProtocol) ? 'tcp' : 'udp' }}
            </var-chip>
          </label>
          <var-select
            variant="outlined"
            size="small"
            v-model="activeProfile.stunConfig.listenProtocol"
            @change="onListenProtocolChange"
          >
            <var-option label="tcp" value="tcp" />
            <var-option label="udp" value="udp" />
            <var-option label="quic" value="quic" />
            <var-option label="wg" value="wg" />
            <var-option label="ws" value="ws" />
            <var-option label="wss" value="wss" />
            <var-option label="faketcp" value="faketcp" />
          </var-select>
        </div>

        <div class="form-row">
          <label class="form-label">{{ $t('stun.listenPort') }}</label>
          <var-input
            variant="outlined"
            size="small"
            type="number"
            inputmode="numeric"
            v-model="activeProfile.stunConfig.listenPort"
          />
        </div>

        <div class="form-row">
          <label class="form-label">{{ $t('stun.forwardBindPort') }}</label>
          <var-input
            variant="outlined"
            size="small"
            type="number"
            inputmode="numeric"
            v-model="activeProfile.stunConfig.bindPort"
            :placeholder="$t('stun.forwardBindPortPlaceholder')"
          />
        </div>
      </div>

      <var-divider />

      <!-- 公网IP/端口变更推送 -->
      <div class="section-label">
        {{ $t('stun.changePushLabel') }}
      </div>
      <div class="form-grid">
        <div class="form-row">
          <label class="form-label">{{ $t('stun.dnsProvider') }}
            <a v-if="currentProviderWebsite" :href="currentProviderWebsite" target="_blank" class="provider-link">
              &#x2197; {{ $t('stun.website') }}
            </a>
          </label>
          <var-select
            variant="outlined"
            size="small"
            v-model="activeProfile.changeConfig.dnsProvider"
            :placeholder="$t('stun.dnsProviderPlaceholder')"
          >
            <var-option
              v-for="(meta, key) in dnsProviderMeta"
              :key="key"
              :label="key === '' ? $t('common.none') : key"
              :value="key"
            />
          </var-select>
        </div>

        <div class="form-row" v-for="field in currentProviderFields" :key="field.key">
          <label class="form-label">{{ field.name }}</label>
          <var-input
            variant="outlined"
            size="small"
            v-model="activeProfile.changeConfig[field.key]"
            :placeholder="field.tip"
            :type="field.type === 'password' && fieldPasswordVisible[field.key] ? 'text' : field.type"
          >
            <template v-if="field.type === 'password'" #append-icon>
              <svg-icon
                type="mdi"
                :path="fieldPasswordVisible[field.key] ? mdiEyeOff : mdiEye"
                width="18"
                height="18"
                @click="fieldPasswordVisible[field.key] = !fieldPasswordVisible[field.key]"
                class="eye-icon"
                size="8"
              />
            </template>
          </var-input>
        </div>
      </div>

      <div class="block-footer">
        <var-button type="primary" @click="saveCurrentConfig" :loading="saving">
          <var-icon name="content-save" />
          {{ $t('common.save') }}
        </var-button>
      </div>
    </var-paper>

    <var-dialog
      v-model:show="showDeleteConfirm"
      :title="deleteConfirmTitle"
      :confirm-button-loading="deleting"
      @confirm="confirmDeleteProfile"
    >
      <p style="color: var(--color-text-secondary); font-size: 14px; margin: 0;">
        {{ $t('stun.confirmDeleteDesc') }}
      </p>
    </var-dialog>

    <var-dialog
      v-model:show="showUnsavedConfirm"
      :title="$t('stun.unsaved')"
      :confirm-button-text="$t('common.confirm')"
      :cancel-button-text="$t('common.cancel')"
      @confirm="confirmDiscard"
      @cancel="pendingAction = null"
      @click-overlay="pendingAction = null"
    >
      <p style="color: var(--color-text-secondary); font-size: 14px; margin: 0;">
        {{ $t('stun.unsavedSwitchTip') }}
      </p>
    </var-dialog>
  </div>
</template>

<script setup>
import { ref, reactive, computed, onMounted, onUnmounted } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  mdiInformationOutline,
  mdiShieldLock,
  mdiAccessPointNetwork,
  mdiTune,
  mdiEye,
  mdiEyeOff,
  mdiPower
} from '@mdi/js'
import { copyToClipboard } from '../utils/clipboard.js'
import { vibrate } from '../utils/haptic.js'
import SvgIcon from '@jamescoyle/vue-icon'
import toast from '../components/toast.js'
import api from '../utils/api.js'
import { createPoller } from '../utils/poller.js'

const { t } = useI18n()

const listenPortDefaults = {
  tcp: '11010',
  udp: '11010',
  wg: '11011',
  ws: '11011',
  wss: '11012',
  quic: '11012',
  faketcp: '11013'
}

// DNS 服务商元数据：key 为 dnsProvider 值，fields 定义该服务商需要的输入项
// 新增服务商时只需在此处添加元数据即可
const dnsProviderMeta = computed(() => ({
  '': {website: '', fields: []},
  dynv6: {
    website: 'https://dynv6.com',
    fields: [
      { key: 'domain', name: t('stun.dynv6.domain'), tip: t('stun.dynv6.domainTip'), required: true, type: 'text' },
      { key: 'httpToken', name: t('stun.dynv6.httpToken'), tip: t('stun.dynv6.httpTokenTip'), required: true, type: 'password' },
    ]
  }
}))

function createDefaultProfile(item, index) {
  return reactive({
    id: item.id,
    name: item.name || ('stun-' + (index + 1)),
    running: false,
    mapping: null,
    error_msg: '',
    stunConfig: {
      listenProtocol: 'udp',
      listenPort: '11010',
      bindPort: '',
    },
    changeConfig: {
      dnsProvider: 'dynv6'
    }
  })
}

function onListenProtocolChange(value) {
  if (listenPortDefaults[value] && activeProfile.value) {
    activeProfile.value.stunConfig.listenPort = listenPortDefaults[value]
  }
}

// 每个字段独立的明文显示状态（按 field.key 存储）
const fieldPasswordVisible = reactive({})

const currentProviderFields = computed(() => {
  const provider = activeProfile.value?.changeConfig?.dnsProvider
  return dnsProviderMeta.value[provider]?.fields || []
})

const currentProviderWebsite = computed(() => {
  const provider = activeProfile.value?.changeConfig?.dnsProvider
  return dnsProviderMeta.value[provider]?.website || ''
})

// Natmap 信息
const natmapVersion = ref('')
const existsNatmap = ref(false)
const natmapInstalling = ref(false)
const natmapChecking = ref(false)
const natTypeChecking = ref(false)
const natTypeResult = ref(null)
const showTipPopup = ref(false)
const initialLoading = ref(true)
const saving = ref(false)
const deleting = ref(false)

// 系统级开机自启（仅桌面构建显示）
const isDesktop = ref(false)
const bootAutostartSupported = ref(true)
const bootAutostartEnabled = ref(false)
const bootAutostartServiceInstalled = ref(false)
const bootAutostartLoading = ref(true)
const bootAutostartBusy = ref(false)

async function loadBootAutostart() {
  bootAutostartLoading.value = true
  try {
    const { data: sysInfo } = await api.settings.getSysInfo({ keys: 'is_desktop' })
    isDesktop.value = !!sysInfo?.is_desktop
    if (!isDesktop.value) return
    const { data } = await api.stun.getBootAutostart()
    bootAutostartSupported.value = !!data?.supported
    bootAutostartEnabled.value = bootAutostartSupported.value && !!data?.enabled
    bootAutostartServiceInstalled.value = bootAutostartSupported.value && !!data?.service_installed
  } catch (e) {
    console.error('Failed to load boot autostart:', e)
    isDesktop.value = false
    bootAutostartEnabled.value = false
    bootAutostartServiceInstalled.value = false
  } finally {
    bootAutostartLoading.value = false
  }
}

async function toggleBootAutostart(val) {
  const enabled = typeof val === 'boolean' ? val : bootAutostartEnabled.value
  bootAutostartBusy.value = true
  try {
    const { data } = await api.stun.setBootAutostart(enabled)
    bootAutostartSupported.value = !!data?.supported
    bootAutostartEnabled.value = !!data?.enabled
    bootAutostartServiceInstalled.value = !!data?.service_installed
    toast.success(t(enabled ? 'stun.bootAutostartEnabled' : 'stun.bootAutostartDisabled'))
  } catch (e) {
    bootAutostartEnabled.value = !enabled
    console.error('toggleBootAutostart failed:', e)
    toast.error(e?.message || t('stun.bootAutostartFailed'))
  } finally {
    bootAutostartBusy.value = false
  }
}

const isNatGood = computed(() => {
  if (!natTypeResult.value) return null
  const tcp = String(natTypeResult.value.tcp)
  const udp = String(natTypeResult.value.udp)
  const good = (v) => v === '0' || v === '1'
  return good(tcp) || good(udp)
})

// 多配置
const profiles = reactive([])
const activeProfileIndex = ref(0)
const draftProfile = ref(null)
const editProfile = ref(null)
const showDeleteConfirm = ref(false)
const deleteTargetIdx = ref(-1)
const draftBaseline = ref(null)

const activeProfile = computed(() => {
  if (draftProfile.value) return draftProfile.value
  return editProfile.value
})

const isDraft = computed(() => !!draftProfile.value)

function snapshotProfile(profile) {
  return JSON.stringify({
    name: profile.name,
    stunConfig: profile.stunConfig,
    changeConfig: profile.changeConfig
  })
}

// 未保存变更检测
const isDirty = computed(() => {
  if (draftProfile.value) {
    if (draftBaseline.value === null) return true
    return snapshotProfile(draftProfile.value) !== draftBaseline.value
  }
  if (!editProfile.value) return false
  const origin = profiles[activeProfileIndex.value]
  if (!origin) return false
  return snapshotProfile(editProfile.value) !== snapshotProfile(origin)
})

// 从后端加载配置
async function loadConfig() {
  try {
    const { data } = await api.stun.listStun()
    if (data && Array.isArray(data) && data.length > 0) {
      draftProfile.value = null
      draftBaseline.value = null
      profiles.length = 0
      data.forEach((item, idx) => {
        const profile = createDefaultProfile(item, idx)
        if (item.stunConfig) Object.assign(profile.stunConfig, item.stunConfig)
        if (item.changeConfig) Object.assign(profile.changeConfig, item.changeConfig)
        if (item.mapping) profile.mapping = item.mapping
        profile.running = item.running || false
        profile.error_msg = item.error_msg || ''
        profiles.push(profile)
      })
      activeProfileIndex.value = 0
      editProfile.value = JSON.parse(JSON.stringify(profiles[0]))
    } else {
      profiles.length = 0
      activeProfileIndex.value = 0
      editProfile.value = null
    }
  } catch (e) {
    console.error('Failed to load STUN config:', e)
    toast.error(t('stun.configLoadFailed'))
  } finally {
    initialLoading.value = false
  }
}

// 切换配置
function switchProfile(index) {
  if (!isDraft.value && index === activeProfileIndex.value) return
  guardDirty(() => {
    draftProfile.value = null
    draftBaseline.value = null
    activeProfileIndex.value = index
    if (profiles[index]) {
      editProfile.value = JSON.parse(JSON.stringify(profiles[index]))
    }
  })
}

// 添加配置
function addProfile() {
  // 已在新建草稿中：直接返回，避免覆盖用户正在填写的内容。
  // 注意不能用 isDirty 判断——空白草稿的 baseline 与自身相同，isDirty 为 false，
  // guardDirty 会直接放行并覆盖草稿。
  if (isDraft.value) return
  guardDirty(() => {
    const draft = createDefaultProfile({}, profiles.length)
    draftProfile.value = draft
    draftBaseline.value = snapshotProfile(draft)
  })
}

// 未保存变更守卫：有修改时先确认
const showUnsavedConfirm = ref(false)
const pendingAction = ref(null)

function guardDirty(action) {
  if (isDirty.value) {
    pendingAction.value = action
    showUnsavedConfirm.value = true
    return
  }
  action()
}

function confirmDiscard() {
  const action = pendingAction.value
  pendingAction.value = null
  showUnsavedConfirm.value = false
  if (action) action()
}

// 删除配置
function removeProfile() {
  if (isDraft.value) {
    draftProfile.value = null
    draftBaseline.value = null
    editProfile.value = profiles[activeProfileIndex.value]
      ? JSON.parse(JSON.stringify(profiles[activeProfileIndex.value]))
      : null
    return
  }
  deleteTargetIdx.value = activeProfileIndex.value
  showDeleteConfirm.value = true
}

const deleteConfirmTitle = computed(() => {
  const name = deleteTargetIdx.value >= 0 ? profiles[deleteTargetIdx.value]?.name || '' : ''
  return t('stun.confirmDelete', { name })
})

async function confirmDeleteProfile() {
  const idx = deleteTargetIdx.value
  if (idx < 0 || idx >= profiles.length) return
  const profileId = profiles[idx].id
  deleting.value = true
  try {
    await api.stun.deleteStun(profileId)
    profiles.splice(idx, 1)
    if (profiles.length === 0) {
      activeProfileIndex.value = 0
      editProfile.value = null
    } else {
      activeProfileIndex.value = Math.min(activeProfileIndex.value, profiles.length - 1)
      editProfile.value = JSON.parse(JSON.stringify(profiles[activeProfileIndex.value]))
    }
    toast.success(t('stun.configDeleted'))
  } catch (e) {
    toast.error(t('stun.configDeleteFailed'))
  } finally {
    deleting.value = false
    showDeleteConfirm.value = false
  }
}

// 检查 Natmap 版本
async function checkNatmapVersion() {
  natmapChecking.value = true
  try {
    const { data } = await api.stun.getNatmapVersion()
    existsNatmap.value = data.exists_natmap || false
    natmapVersion.value = data.current_version || ''
  } catch (e) {
    toast.error(t('stun.checkVersionFailed'))
  } finally {
    natmapChecking.value = false
  }
}

// 检测 NAT 类型
async function checkNatType() {
  natTypeChecking.value = true
  try {
    const { data } = await api.stun.natCheck()
    if (data) {
      natTypeResult.value = { tcp: data.tcp, udp: data.udp }
    }
  } catch (e) {
    toast.error(t('stun.checkNatTypeFailed'))
  } finally {
    natTypeChecking.value = false
  }
}

// NAT 类型数值 → 显示名称
function getNatTypeName(raw) {
  const v = String(raw)
  if (v === '-1' || v === 'unknown') return 'unknown'
  return 'nat' + (Number(v))
}

function getNatTypeChipType(raw) {
  const v = String(raw)
  if (v === '-1' || v === 'unknown') return 'default'
  const n = Number(v)
  if (n <= 1) return 'success'
  if (n <= 3) return 'warning'
  return 'danger'
}

// 安装 Natmap
async function installNatmap() {
  natmapInstalling.value = true
  try {
    const { data } = await api.stun.installNatmap()
    if (data.success) {
      toast.success(t('stun.installNatmapSuccess'))
      await checkNatmapVersion()
    }
  } catch (e) {
    toast.error(t('stun.installNatmapFailed'))
  } finally {
    natmapInstalling.value = false
  }
}

// 启动/停止进行中的 profile id，用于防重入（按钮 auto-loading 只覆盖 Promise，
// 但 running 状态在请求返回后才置位，请求期间仍可重复点击）
const startingIds = ref(new Set())
const stoppingIds = ref(new Set())

// 启动 Natmap
async function startStun(idx) {
  const profile = profiles[idx]
  if (!profile || startingIds.value.has(profile.id)) return
  startingIds.value.add(profile.id)
  vibrate()
  try {
    await api.stun.startStun({ id: profile.id })
    profile.running = true
    toast.success(t('stun.startSuccess'))
    // 不再立即 fetchStunStatus：状态轮询每 5s 一次，若此刻手动拉取
    // 恰好早于后端状态落库，会把刚置位的 running 覆盖回 false，造成闪烁
  } catch (e) {
    toast.error(t('stun.startFailed'))
  } finally {
    startingIds.value.delete(profile.id)
  }
}

// 停止 Natmap
async function stopStun(idx) {
  const profile = profiles[idx]
  if (!profile || stoppingIds.value.has(profile.id)) return
  stoppingIds.value.add(profile.id)
  vibrate()
  try {
    await api.stun.stopStun(profile.id)
    profile.running = false
    profile.mapping = null
    profile.error_msg = ''
    toast.success(t('stun.stopSuccess'))
  } catch (e) {
    toast.error(t('stun.stopFailed'))
  } finally {
    stoppingIds.value.delete(profile.id)
  }
}

// 轮询 STUN 状态
const statusPoller = createPoller({ interval: 5000, immediate: false })

async function fetchStunStatus() {
  if (document.hidden) return
  try {
    const { data } = await api.stun.listStun()
    if (data && Array.isArray(data)) {
      const statusMap = {}
      data.forEach(item => { statusMap[item.id] = item })
      profiles.forEach(p => {
        const info = statusMap[p.id]
        if (!info) return
        p.running = info.running || false
        p.mapping = info.mapping || null
        p.error_msg = info.error_msg || ''
      })
    }
  } catch (e) {
    // 静默失败
  }
}

// 保存当前配置
async function saveCurrentConfig() {
  const profileToSave = activeProfile.value
  if (!profileToSave) return

  // 必填项校验
  if (!profileToSave.name || !profileToSave.name.trim()) {
    toast.error(t('stun.nameRequired'))
    return
  }
  if (!profileToSave.stunConfig?.listenProtocol) {
    toast.error(t('stun.listenProtocolRequired'))
    return
  }
  if (!profileToSave.stunConfig?.listenPort) {
    toast.error(t('stun.listenPortRequired'))
    return
  }

  // 变更推送必填校验（根据 DNS 服务商元数据）
  for (const field of currentProviderFields.value) {
    if (field.required && !profileToSave.changeConfig?.[field.key]) {
      toast.error(t('validate.required', { label: field.name }))
      return
    }
  }

  saving.value = true
  try {
    if (isDraft.value) {
      const res = await api.stun.saveStun(profileToSave.id, {
        name: profileToSave.name,
        stunConfig: { ...profileToSave.stunConfig },
        changeConfig: { ...profileToSave.changeConfig }
      })
      profileToSave.id = res.data.id
      profiles.push(profileToSave)
      draftProfile.value = null
      draftBaseline.value = null
      activeProfileIndex.value = profiles.length - 1
      editProfile.value = JSON.parse(JSON.stringify(profiles[activeProfileIndex.value]))
    } else {
      const p = profiles[activeProfileIndex.value]
      await api.stun.saveStun(p.id, {
        name: profileToSave.name,
        stunConfig: { ...profileToSave.stunConfig },
        changeConfig: { ...profileToSave.changeConfig }
      })
      Object.assign(p, {
        name: profileToSave.name,
        stunConfig: JSON.parse(JSON.stringify(profileToSave.stunConfig)),
        changeConfig: JSON.parse(JSON.stringify(profileToSave.changeConfig))
      })
      editProfile.value = JSON.parse(JSON.stringify(p))
      fetchStunStatus()
    }
    toast.success(t('stun.configSaved'))
  } catch (e) {
    toast.error(t('stun.configSaveFailed'))
  } finally {
    saving.value = false
  }
}

// 复制文本
async function copyText(text) {
  try {
    await copyToClipboard(text)
    vibrate()
    toast.success(t('nodes.copySuccess'))
  } catch (e) {
    toast.error(t('nodes.copyFailed'))
  }
}

onMounted(() => {
  loadConfig()
  loadBootAutostart()
  checkNatmapVersion()
  statusPoller.start(fetchStunStatus)
  document.addEventListener('visibilitychange', onVisibilityChange)
  window.addEventListener('beforeunload', onBeforeUnload)
})

onUnmounted(() => {
  statusPoller.stop()
  document.removeEventListener('visibilitychange', onVisibilityChange)
  window.removeEventListener('beforeunload', onBeforeUnload)
})

function onVisibilityChange() {
  if (document.hidden) {
    statusPoller.stop()
  } else {
    statusPoller.start(fetchStunStatus)
  }
}

function onBeforeUnload(e) {
  if (!isDirty.value) return
  e.preventDefault()
  e.returnValue = ''
}
</script>

<style scoped>
.stun-page {
  padding: var(--page-top-gap) 0 0;
  max-width: 800px;
  margin: 0 auto;
}

.stun-block {
  margin-bottom: var(--section-gap);
  padding: 16px;
  /* 与 Settings / Config 的卡片圆角统一（原为 20px） */
  border-radius: 16px;
  background: var(--color-surface-container-low) !important;
  border: none;
  box-shadow: var(--card-shadow);
}

.block-header {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 4px;
}

.boot-autostart-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 4px 0;
}

.boot-autostart-info {
  min-width: 0;
}

.boot-autostart-hint {
  margin: 0;
  font-size: 13px;
  line-height: 1.5;
  color: var(--color-text-secondary);
}

.boot-autostart-warning {
  margin: 6px 0 0;
  font-size: 13px;
  line-height: 1.5;
  color: var(--color-warning);
}

.block-title {
  font-size: 16px;
  font-weight: 700;
  color: var(--color-on-surface);
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tip-popup-content {
  padding: 16px 20px 20px;
  background: transparent;
  color: var(--color-text-secondary);
  font-size: 14px;
  line-height: 1.6;
}

.tip-popup-header {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 12px;
}

.tip-popup-title {
  font-size: 16px;
  font-weight: 700;
  color: var(--color-on-surface);
}

.tip-popup-content p {
  margin: 0 0 8px 0;
}

.tip-notice {
  font-size: 12px;
  /* 原硬编码 #d4a853 在亮色卡片上对比度仅 2.2:1，改用主题警告色 */
  color: var(--color-warning);
  white-space: pre-line;
}

.tip-popup-content ul {
  margin: 0;
  padding-left: 20px;
  list-style: none;
}

.tip-popup-content li {
  margin-bottom: 4px;
}

.setting-link {
  color: var(--color-primary);
  text-decoration: none;
  font-size: 14px;
  font-weight: 500;
  white-space: nowrap;
  cursor: pointer;
}

.setting-link:hover {
  text-decoration: underline;
}

.core-row {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
  padding: 8px 0;
}

.core-actions {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: 8px;
  margin-left: auto;
}

.core-btn {
  flex: 0 0 auto;
}

.setting-label {
  font-size: 14px;
  color: var(--color-text-secondary);
  white-space: nowrap;
}

.nat-protocol-label {
  font-size: 12px;
  font-weight: 500;
  white-space: nowrap;
}

.nat-result-row {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
  padding: 2px 0 8px;
}

.nat-result-row--muted {
  padding-bottom: 8px;
}

.nat-result-empty {
  font-size: 13px;
  color: var(--color-text-disabled);
}

.dirty-badge {
  font-size: 11px;
  line-height: 1;
  padding: 4px 8px;
  border-radius: 10px;
  color: var(--color-on-warning-container);
  background: var(--color-warning-container);
  white-space: nowrap;
}

.nat-hint-row {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 12px;
  margin-top: 4px;
  border-radius: 8px;
  font-size: 13px;
  line-height: 1.5;
}

.nat-hint--success {
  background: var(--color-success-container);
  color: var(--color-on-success-container);
}

.nat-hint--warning {
  background: var(--color-warning-container);
  color: var(--color-on-warning-container);
}

.version-value {
  font-size: 14px;
  font-weight: 500;
  color: var(--color-on-surface);
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.version-value--muted {
  color: var(--color-text-disabled);
}

/* 骨架屏 */
.sk-pill {
  border-radius: 7px;
  background: rgba(var(--color-on-surface-rgb, 0, 0, 0), 0.05);
  overflow: hidden;
  position: relative;
}

html.dark .sk-pill {
  background: rgba(255, 255, 255, 0.05);
}

/* 呼吸微光：用主题主色的 RGB 变量，避免硬编码色相与主题脱节。
   原实现用 rgba(127,90,240) / rgba(167,139,250)（H=255° 紫），
   比主题的 213-236° 明显更紫，切换主题后也不跟随。 */
.sk-breathe {
  position: absolute;
  inset: 0;
  border-radius: inherit;
  background: linear-gradient(
    90deg,
    transparent 0%,
    rgba(var(--color-primary-rgb, 37, 99, 235), 0.1) 20%,
    rgba(var(--color-primary-rgb, 37, 99, 235), 0.18) 40%,
    rgba(var(--color-primary-rgb, 37, 99, 235), 0.1) 60%,
    transparent 80%
  );
  animation: sk-breathe 2.4s ease-in-out infinite;
  will-change: opacity;
}

html.dark .sk-breathe {
  background: linear-gradient(
    90deg,
    transparent 0%,
    rgba(var(--color-primary-rgb, 96, 165, 250), 0.16) 20%,
    rgba(var(--color-primary-rgb, 96, 165, 250), 0.28) 40%,
    rgba(var(--color-primary-rgb, 96, 165, 250), 0.16) 60%,
    transparent 80%
  );
}

@keyframes sk-breathe {
  0%, 100% { opacity: 0.3; }
  50% { opacity: 1; }
}

.sk-line {
  height: 20px;
  width: 140px;
}

.sk-profile-line {
  height: 44px;
  width: 100%;
  border-radius: 8px;
}

/* 配置列表 */
.profile-list {
  display: flex;
  flex-direction: column;
}

.profile-empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 16px;
  padding: 24px 0;
}

.profile-empty-text {
  font-size: 14px;
  color: var(--color-text-disabled);
}

.profile-row {
  display: flex;
  flex-direction: column;
  padding: 10px 12px;
  border-radius: 8px;
  cursor: pointer;
  transition: background 0.15s;
  gap: 6px;
}

.profile-row:hover {
  background: var(--color-surface-container-highest);
}

.profile-row-name:focus-visible {
  outline: 2px solid var(--color-primary);
  outline-offset: 2px;
  border-radius: 4px;
}

.profile-row--active {
  background: var(--color-primary-container);
  border-left: 3px solid var(--color-primary);
  padding-left: 9px;
}

.status-dot {
  width: 10px;
  height: 10px;
  border-radius: 50%;
  flex-shrink: 0;
}

.profile-row-line {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.profile-row-name {
  font-size: 14px;
  font-weight: 500;
  color: var(--color-on-surface);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  min-width: 0;
  padding: 0;
  border: none;
  background: none;
  font-family: inherit;
  text-align: left;
  cursor: pointer;
}

.profile-row-arrow {
  font-size: 13px;
  color: var(--color-text-disabled);
  font-family: var(--font-mono);
}

/* 可复制元素（映射地址 / DNS 记录）加复制图标，
   让"可点击复制"这一交互在视觉上可发现——此前只有 cursor:pointer，
   移动端完全没有提示。
   不作用于 .profile-row-error：它是 flex 容器且错误信息可能多行，
   ::after 会作为独立 flex item 错位。 */
.profile-row-mapping::after,
.profile-row-dns::after {
  content: '⧉';
  margin-left: 5px;
  font-size: 10px;
  opacity: 0.55;
  vertical-align: middle;
}

.profile-row-mapping {
  font-size: 12px;
  color: var(--color-success);
  font-family: var(--font-mono);
  /* 与 Nodes.vue 的 .info-chip 同写法：rgba(var(--color-*-rgb), alpha) + 同色文字。
     alpha 取 0.24 —— 亮色卡片是纯白，0.12 叠上去 ΔL* 仅 4.4（几乎看不见），
     0.24 时 ΔL*≈9.0，色块才真正可辨。 */
  background: rgba(var(--color-success-rgb, 16, 185, 129), 0.24);
  padding: 1px 8px;
  border-radius: 4px;
  word-break: break-all;
  cursor: pointer;
  transition: background 0.15s;
}
.profile-row-mapping:hover {
  background: rgba(var(--color-success-rgb, 16, 185, 129), 0.34);
}

.profile-row-dns {
  font-size: 12px;
  color: var(--color-primary);
  font-family: var(--font-mono);
  background: rgba(var(--color-primary-rgb, 37, 99, 235), 0.24);
  padding: 1px 8px;
  border-radius: 4px;
  word-break: break-all;
  cursor: pointer;
  transition: background 0.15s;
}
.profile-row-dns:hover {
  background: rgba(var(--color-primary-rgb, 37, 99, 235), 0.34);
}

.profile-row-error {
  display: flex;
  align-items: flex-start;
  gap: 4px;
  font-size: 12px;
  color: var(--color-danger);
  font-family: var(--font-mono);
  background: rgba(var(--color-danger-rgb, 239, 68, 68), 0.22);
  padding: 4px 8px;
  border-radius: 4px;
  border: 1px solid rgba(var(--color-danger-rgb, 239, 68, 68), 0.32);
  white-space: pre-wrap;
  word-break: break-all;
  cursor: pointer;
  transition: background 0.15s;
  flex-basis: 100%;
  margin-top: 2px;
  max-height: 66px;
  overflow-y: auto;
}
.profile-row-error:hover {
  background: rgba(var(--color-danger-rgb, 239, 68, 68), 0.3);
}

/* 暗色下微调透明度（文字色由主题变量自动适配，无需覆盖） */
html.dark .profile-row-mapping {
  background: rgba(var(--color-success-rgb, 52, 211, 153), 0.2);
}
html.dark .profile-row-mapping:hover {
  background: rgba(var(--color-success-rgb, 52, 211, 153), 0.3);
}

html.dark .profile-row-dns {
  background: rgba(var(--color-primary-rgb, 96, 165, 250), 0.2);
}
html.dark .profile-row-dns:hover {
  background: rgba(var(--color-primary-rgb, 96, 165, 250), 0.3);
}

html.dark .profile-row-error {
  background: rgba(var(--color-danger-rgb, 248, 113, 113), 0.18);
  border-color: rgba(var(--color-danger-rgb, 248, 113, 113), 0.28);
}
html.dark .profile-row-error:hover {
  background: rgba(var(--color-danger-rgb, 248, 113, 113), 0.26);
}

.profile-row-actions {
  display: flex;
  align-items: center;
  gap: 4px;
  margin-left: auto;
  flex-shrink: 0;
}

/* 设置栏标题操作按钮 */
.block-header-actions {
  display: flex;
  align-items: center;
  gap: 4px;
  margin-left: auto;
}

.form-row {
  margin-bottom: 18px;
}

.eye-icon {
  cursor: pointer;
  opacity: 0.54;
}

.form-grid {
  display: grid;
  grid-template-columns: repeat(2, 1fr);
  gap: 0 16px;
}

@media (max-width: 767px) {
  .form-grid {
    grid-template-columns: 1fr;
  }
}

.section-label {
  display: flex;
  align-items: center;
  gap: 4px;
  font-size: 14px;
  font-weight: 700;
  color: var(--color-primary);
  margin-bottom: 12px;
  padding: 6px 0;
}

.form-label {
  display: block;
  font-size: 13px;
  color: var(--color-text-secondary);
  margin-bottom: 8px;
}

.block-footer {
  display: flex;
  gap: 12px;
  justify-content: flex-end;
  padding-top: 8px;
}

/* 移动端适配 */
@media (max-width: 767px) {
  .stun-page {
    padding: var(--page-gutter);
    padding-bottom: calc(64px + var(--safe-area-inset-bottom, 0px) + 16px);
  }

  /* 移动端卡片减负：统一 16px 内边距/圆角，弱化阴影 */
  .stun-block {
    padding: var(--mobile-card-pad, 16px);
    margin-bottom: var(--section-gap);
    border-radius: var(--mobile-card-radius, 16px);
    box-shadow: none;
  }

  /* 暗色模式去掉阴影后补一层很淡的边框，保持卡片与画布的层次 */
  html.dark .stun-block {
    border: 1px solid rgba(var(--color-outline-variant-rgb), 0.55);
  }

  /* 列表里的协议/端口标签降噪：统一成中性浅底，只保留状态点表达运行状态 */
  .profile-row :deep(.var-chip),
  .block-header :deep(.var-chip),
  .form-label :deep(.var-chip) {
    background: var(--color-surface-container) !important;
    color: var(--color-text-secondary) !important;
    border-color: transparent !important;
  }

  .core-row {
    flex-wrap: nowrap;
    gap: 6px;
  }

  .core-actions {
    flex: 0 0 auto;
    flex-wrap: nowrap;
    gap: 6px;
  }

  .core-btn {
    flex: 0 0 auto;
  }

  .version-value {
    flex: 1 1 auto;
    min-width: 0;
  }

  .nat-result-row {
    gap: 6px;
  }

  .profile-row {
    padding: 10px;
  }

  .block-footer {
    flex-direction: column;
  }

  .block-footer .var-button {
    width: 100%;
  }
}

.provider-link {
  font-size: 12px;
  color: var(--color-primary);
  text-decoration: none;
  margin-left: 8px;
}

.provider-link:hover {
  text-decoration: underline;
}
</style>