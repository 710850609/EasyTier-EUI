<template>
  <div class="settings-page">
    <!-- 外观与触感 -->
    <var-paper class="settings-section-panel" :elevation="0">
      <var-collapse v-model="expandedBlocks" class="settings-collapse-inner">
        <var-collapse-item name="appearance">
          <template #title>
            <div class="collapse-title">
              <svg-icon type="mdi" :path="mdiBrightness6" width="24" height="24" color="var(--color-primary)" />
              <span class="block-title">{{ $t('settings.appearance.title') }}</span>
            </div>
          </template>
          <div class="collapse-content">
            <div class="theme-options">
              <div
                v-for="option in themeOptions"
                :key="option.value"
                class="theme-option"
                :class="{ active: currentThemeMode === option.value }"
                role="button"
                tabindex="0"
                :aria-pressed="currentThemeMode === option.value"
                @click="setThemeMode(option.value)"
                @keydown.enter.prevent="setThemeMode(option.value)"
                @keydown.space.prevent="setThemeMode(option.value)"
              >
                <var-icon :name="option.icon" size="20" />
                <span>{{ $t(option.label) }}</span>
              </div>
            </div>
            <div class="setting-row accent-row">
              <span class="setting-label">{{ $t('settings.appearance.accentColor') }}</span>
              <div class="accent-options" role="radiogroup" :aria-label="$t('settings.appearance.accentColor')">
                <button
                  v-for="option in accentPresets"
                  :key="option.key"
                  type="button"
                  role="radio"
                  class="accent-option"
                  :class="{ active: accentColor === option.key }"
                  :style="{
                    '--accent-preview': isDark ? option.dark : option.light,
                    '--accent-preview-on': isDark ? option.darkOn : option.lightOn,
                  }"
                  :aria-checked="accentColor === option.key"
                  :aria-label="$t(option.label)"
                  :title="$t(option.label)"
                  @click="setAccentColor(option.key)"
                >
                  <var-icon v-if="accentColor === option.key" name="check" size="14" />
                </button>
                <button
                  type="button"
                  role="radio"
                  class="accent-option accent-option--custom"
                  :class="{ active: accentColor === 'custom' }"
                  :style="customSwatchStyle"
                  :aria-checked="accentColor === 'custom'"
                  :aria-label="$t('settings.accent.custom')"
                  :title="$t('settings.accent.custom')"
                  @click="showAccentDialog = true"
                >
                  <var-icon name="palette-outline" size="14" />
                </button>
              </div>
            </div>
            <div class="setting-row">
              <span class="setting-label">{{ $t('settings.language.label') }}</span>
              <var-select
                class="setting-select"
                v-model="currentLanguage"
                variant="outlined"
                size="small"
                :on-change="changeLanguage"
                :line="true"
                :options="languageOptions"
                label-key="label"
                value-key="value"
              >
              </var-select>
            </div>
            <div class="setting-row">
              <span class="setting-label">{{ $t('settings.appearance.glassEffect') }}</span>
              <var-switch variant :size="switchSize" v-model="glassEffectEnabled" @change="toggleGlassEffect" />
            </div>
            <div class="setting-row">
              <span class="setting-label">
                {{ $t('settings.appearance.hapticFeedback') }}
                <help-tip trigger="hover" :content="hapticTipContent">
                  <var-icon name="help-circle-outline" size="16" class="help-icon" />
                </help-tip>
              </span>
              <var-switch variant :size="switchSize" v-model="hapticFeedbackEnabled" @change="toggleHapticFeedback" />
            </div>
            <div class="setting-row" v-if="platform === 'win32' || platform === 'darwin'">
              <span class="setting-label">{{ $t('settings.systemTray') }}</span>
              <var-switch variant :size="switchSize" v-model="systemTrayEnabled" @change="toggleSystemTray" />
            </div>
          </div>
        </var-collapse-item>
      </var-collapse>
    </var-paper>

    <!-- 内核 -->
    <var-paper class="settings-section-panel" :elevation="0">
      <var-collapse v-model="expandedBlocks" class="settings-collapse-inner">
        <var-collapse-item name="kernel">
          <template #title>
            <div class="collapse-title">
              <svg-icon type="mdi" :path="mdiShieldHome" width="24" height="24" color="var(--color-primary)" />
              <span class="block-title">{{ $t('settings.kernel.title') }}</span>
            </div>
          </template>
          <div class="collapse-content">
            <!-- 安卓ffi模式不支持设置日志 -->
            <div class="setting-row" v-if="platform !== 'android'">
              <span class="setting-label">{{ $t('settings.etLogLevel.label') }}</span>
              <var-select
                class="setting-select setting-row--stack"
                :placeholder="$t('settings.etLogLevel.placeholder')"
                v-model="etLogLevel"
                variant="outlined"
                size="small"
                :on-change="setEtLogLevel"
                :line="true"
                :options="logLevelOptions"
                label-key="label"
                value-key="value"
              >
              </var-select>
            </div>
            <!-- <var-divider /> -->
            <div class="setting-row">
              <span class="setting-label">{{ $t('settings.currentVersion') }} {{ etVersion.version || $t('settings.unknownVersion') }}</span>
              <var-select
                class="setting-select setting-row--stack"
                variant="outlined"
                :placeholder="$t('settings.optionalVersion')"
                size="small"
                v-model="etVersion.selected_version"
              >
                <template #default>
                  <var-option v-for="item in etVersionList" :key="item.version" :label="item.version" :value="item.version" class="version-option">
                    <var-cell :title="item.version">
                      <template #extra>
                        <div style="display: flex; align-items: center;">
                          <var-chip :type="item.download_count > 100000 ? 'success' : (item.download_count > 10000 ? 'primary' : 'danger')"  size="mini" style="writing-mode: horizontal-tb; white-space: nowrap;">
                            <var-icon name="download" size="12" />
                            {{ item.download_count }}
                          </var-chip>
                          <var-badge
                            size="mini"
                            :type="item.prerelease ? 'warning' : 'success'"
                            position="right-bottom"
                            :value="item.prerelease ? $t('settings.prerelease') : $t('settings.stable')">
                          </var-badge>
                        </div>
                      </template>
                    </var-cell>
                  </var-option>
                </template>
                <template #append-icon>
                  <var-icon
                    name="refresh"
                    :class="{ 'is-spinning': isFetchingVersionList }"
                    color="var(--color-primary)"
                    @click.stop="getEtReleaseInfo(true, true)"
                  />
                </template>
              </var-select>
            </div>
            <div class="setting-row" style="flex-direction: column; align-items: stretch;">
              <div class="setting-actions">
                <var-chip v-if="hasNewVersion" type="warning" size="mini" plain>{{ $t('common.canUpgrade') }}</var-chip>
                <var-button type="primary" size="small" @click="installEtCore()" auto-loading :loading="etInstallActive" :disabled="!etVersion.selected_version">
                    <!-- <var-icon name="download" /> -->
                    {{ $t('common.install') }}
                </var-button>
                <var-button type="primary" size="small" @click="handleShowEtChangeLog()" :disabled="!etVersion.selected_version">
                  {{ $t('common.updateContent') }}
                </var-button>
              </div>
              <div v-if="etInstallTask" style="display: flex; flex-direction: column; margin-top: 8px;">
                <task-progress :task="etInstallTask" />
              </div>
            </div>
            <div class="setting-row">
              <span class="setting-label">{{ $t('settings.updateNotify') }}</span>
              <var-switch variant :size="switchSize" v-model="kernelNotifyEnabled" :loading="kernelNotifySaving" :disabled="kernelNotifySaving" @change="setKernelNotify" />
            </div>
          </div>
        </var-collapse-item>
      </var-collapse>
    </var-paper>

    <!-- 版本 -->
    <var-paper class="settings-section-panel" :elevation="0">
      <var-collapse v-model="expandedBlocks" class="settings-collapse-inner">
        <var-collapse-item name="version">
          <template #title>
            <div class="collapse-title">
              <svg-icon type="mdi" :path="mdiMapOutline" width="24" height="24" color="var(--color-primary)" />
              <span class="block-title">{{ $t('settings.version') }}</span>
            </div>
          </template>
          <div class="collapse-content">
            <div class="setting-row">
              <div class="version-info-block">
                <span class="setting-label">{{ $t('settings.currentVersion') }}</span>
                <span class="version-value">{{ buildVersion }}</span>
              </div>
              <var-button type="primary" size="small" @click="getEuiReleaseInfo(true, true)" auto-loading :loading="isFetchingEuiReleaseInfo">
                <var-icon name="refresh" size="18" />
                {{ $t('settings.checkUpdate') }}
              </var-button>
            </div>
            <div class="setting-row" v-if="isFetchingEuiReleaseInfo && !euiReleaseInfo?.latest_release?.version">
              <div class="version-info-block">
                <span class="setting-label">{{ $t('settings.stableVersion') }}</span>
                <span class="version-value version-value--loading">
                  <var-loading type="circle" size="small" />
                  {{ $t('settings.toast.fetchingVersion') }}
                </span>
              </div>
            </div>
            <div class="setting-row" v-if="euiReleaseInfo?.latest_release?.version">
              <div class="version-info-block">
                <span class="setting-label">
                  {{ $t('settings.stableVersion') }}
                  <var-icon name="information-outline" size="18" color="var(--color-primary)" class="help-icon"
                  @click="setupShowEuiReleaseInfo('latest_release')" />
                </span>
                <span class="version-value">{{ euiReleaseInfo.latest_release.version }}</span>
              </div>
              <var-chip type="warning" size="mini" plain v-if="isNewerVersion(euiReleaseInfo.latest_release.version, buildVersion)">{{ $t('common.newVersion') }}</var-chip>
              <var-button type="primary" size="small" @click="installEuiVersion('release')" auto-loading
                 :disabled="updateActive"
                 v-if="euiReleaseInfo?.latest_release?.version && buildVersion !== euiReleaseInfo.latest_release.version">
                <var-icon name="download" />
                {{ $t('common.install') }}
              </var-button>
            </div>
            <div class="setting-row" v-if="euiReleaseInfo?.latest_prerelease?.version">
              <div class="version-info-block">
                <span class="setting-label">
                  {{ $t('settings.prereleaseVersion') }}
                  <var-icon name="information-outline" size="18" color="var(--color-primary)" class="help-icon"
                  @click="setupShowEuiReleaseInfo('latest_prerelease')" />
                </span>
                <span class="version-value">{{ euiReleaseInfo.latest_prerelease.version }}</span>
              </div>
              <var-chip type="warning" size="mini" plain v-if="isNewerVersion(euiReleaseInfo.latest_prerelease.version, buildVersion)">{{ $t('common.newVersion') }}</var-chip>
              <var-button type="primary" size="small" @click="installEuiVersion('prerelease')" auto-loading
                 :disabled="updateActive">
                <var-icon name="download" />
                {{ $t('common.install') }}
              </var-button>
            </div>
            <div class="setting-row" v-if="updateTask" style="flex-direction: column; align-items: stretch;">
              <task-progress :task="updateTask" />
            </div>
            <div class="setting-row">
              <span class="setting-label">
                {{ $t('settings.appUpdateNotify') }}
                <help-tip trigger="hover" :content="$t('settings.appUpdateNotifyTip')">
                  <var-icon name="help-circle-outline" size="16" class="help-icon" />
                </help-tip>
              </span>
              <div class="notify-level-wrap">
                <div
                  class="notify-level"
                  role="radiogroup"
                  :aria-label="$t('settings.appUpdateNotify')"
                  :aria-busy="appNotifyLevelSaving"
                >
                  <button
                    v-for="option in notifyLevelOptions"
                    :key="option.value"
                    type="button"
                    role="radio"
                    class="notify-level__item"
                    :class="{
                      active: appNotifyLevel === option.value,
                      'is-loading': appNotifySavingLevel === option.value,
                    }"
                    :aria-checked="appNotifyLevel === option.value"
                    :disabled="appNotifyLevelSaving"
                    @click="setAppNotifyLevel(option.value)"
                  >
                    <span class="notify-level__label">{{ $t(option.label) }}</span>
                    <span
                      v-if="appNotifySavingLevel === option.value"
                      class="notify-level__spinner"
                      aria-hidden="true"
                    ></span>
                  </button>
                </div>
              </div>
            </div>
          </div>
        </var-collapse-item>
      </var-collapse>
    </var-paper>

    <!-- 安全访问 -->
    <var-paper v-if="platform && platform !== 'openwrt'" class="settings-section-panel" :elevation="0">
      <var-collapse v-model="expandedBlocks" class="settings-collapse-inner">
        <var-collapse-item name="security">
          <template #title>
            <div class="collapse-title">
              <svg-icon type="mdi" :path="mdiSecurity" width="24" height="24" color="var(--color-primary)" />
              <span class="block-title">{{ $t('auth.secureAccess') }}</span>
            </div>
          </template>
          <div class="collapse-content">
            <div class="setting-row" v-if="platform !== 'trim' && platform !== 'android' && !isDocker">
              <span class="setting-label">{{ $t('settings.specifyIpPort') }}</span>
              <var-button type="primary" size="small" @click="releaseConfig" auto-loading>
                {{ $t('settings.releaseConfig') }}
              </var-button>
            </div>
            <div class="setting-row" v-if="httpsAvailable">
              <span class="setting-label">
                {{ $t('auth.httpsEnabled') }}
                <help-tip trigger="hover" :content="$t('auth.httpsTip')">
                  <var-icon name="help-circle-outline" size="16" class="help-icon" />
                </help-tip>
              </span>
              <var-switch variant :size="switchSize" v-model="httpsEnabled" :loading="changingHttps" @change="toggleHttpsEnabled" />
            </div>
            <div class="setting-row">
              <div class="auth-label-group">
                <span class="setting-label">{{ $t('auth.accessPassword') }}</span>
                <var-chip :type="accessPasswordEnabled ? 'success' : 'info'" size="mini">
                  {{ accessPasswordEnabled ? $t('auth.enabled') : $t('auth.disabled') }}
                </var-chip>
                <help-tip trigger="hover" :content="$t('auth.accessPasswordTip')">
                  <var-icon name="help-circle-outline" size="16" class="help-icon" />
                </help-tip>
              </div>
              <div class="auth-actions">
                <var-button type="primary" size="small" @click="openAccessPasswordPopup">
                  <var-icon name="lock" size="18" />
                  {{ accessPasswordEnabled ? $t('auth.changePassword') : $t('auth.setPassword') }}
                </var-button>
              </div>
            </div>
            <div class="setting-row" v-if="platform !== 'trim'">
              <span class="setting-label">
                {{ $t('auth.localAccessAuth') }}
                <help-tip trigger="hover" :content="$t('auth.localAccessAuthTip')">
                  <var-icon name="help-circle-outline" size="16" class="help-icon" />
                </help-tip>
              </span>
              <var-switch variant :size="switchSize" v-model="localAccessAuth" :disabled="!accessPasswordEnabled" :loading="changingLocalAccessAuth" @change="toggleLocalAccessAuth" />
            </div>
            <div class="setting-row" v-if="platform !== 'trim'">
              <span class="setting-label">
                {{ $t('auth.tokenTtl') }}
                <help-tip trigger="hover" :content="$t('auth.tokenTtlTip')">
                  <var-icon name="help-circle-outline" size="16" class="help-icon" />
                </help-tip>
              </span>
              <var-select
                class="setting-select"
                v-model="tokenTtl"
                variant="outlined"
                size="small"
                :disabled="!accessPasswordEnabled || changingTokenTtl"
                @change="changeTokenTtl"
                :options="tokenTtlOptions"
                label-key="label"
                value-key="value"
              >
              </var-select>
            </div>
            <div class="setting-row" v-if="platform !== 'trim'">
              <span class="setting-label">{{ $t('auth.restartWebService') }}</span>
              <var-button type="primary" size="small" @click="restartWebService" :loading="restartingWeb">
                <var-icon name="restart" size="18" />
                {{ $t('auth.restart') }}
              </var-button>
            </div>
          </div>
        </var-collapse-item>
      </var-collapse>
    </var-paper>

    <!-- OpenWrt 网络集成 -->
    <var-paper v-if="platform === 'openwrt'" class="settings-section-panel" :elevation="0">
      <var-collapse v-model="expandedBlocks" class="settings-collapse-inner">
        <var-collapse-item name="openwrt">
          <template #title>
            <div class="collapse-title">
              <svg-icon type="mdi" :path="mdiShieldHome" width="24" height="24" color="var(--color-primary)" />
              <span class="block-title">{{ $t('settings.openwrt.title') }}</span>
            </div>
          </template>
          <div class="collapse-content">
            <div class="setting-row">
              <div class="openwrt-switch-label">
                <span class="setting-label">{{ $t('settings.openwrt.enable') }}</span>
                <help-tip trigger="hover" :content="$t('settings.openwrt.enableHint')">
                  <var-icon name="help-circle-outline" size="16" class="help-icon" />
                </help-tip>
              </div>
              <var-switch
                variant
                :size="switchSize"
                v-model="openwrtEnabled"
                :loading="openwrtLoading || openwrtBusy"
                :disabled="openwrtLoading || openwrtBusy || !openwrtSupported"
                @change="toggleOpenwrtEnabled"
              />
            </div>
            <div v-if="openwrtBusy" class="openwrt-tip">{{ $t('settings.openwrt.saving') }}</div>
            <div v-if="openwrtStatus.last_error" class="openwrt-error">{{ $t('settings.openwrt.lastError') }}: {{ openwrtStatus.last_error }}</div>
            <div v-if="openwrtStatus.warnings.length" class="openwrt-warnings">
              <div class="openwrt-tip">{{ $t('settings.openwrt.warnings') }}</div>
              <div v-for="(warn, index) in openwrtStatus.warnings" :key="'openwrt-warn-' + index" class="openwrt-warning">{{ warn }}</div>
            </div>
            <div v-if="openwrtStatus.managed_profiles.length" class="openwrt-managed">
              <div class="openwrt-tip">{{ $t('settings.openwrt.managedProfiles') }}</div>
              <div v-for="item in openwrtStatus.managed_profiles" :key="'openwrt-profile-' + item.profile" class="openwrt-managed-item">
                <div class="openwrt-managed-name">{{ item.profile }}</div>
                <div class="openwrt-managed-meta">
                  {{ $t('settings.openwrt.interfaceLabel') }}: {{ item.interface }} · {{ $t('settings.openwrt.zoneLabel') }}: {{ item.zone }} · {{ $t('settings.openwrt.deviceLabel') }}: {{ item.device }}
                </div>
              </div>
            </div>
            <div v-if="openwrtEnabled && !openwrtStatus.managed_profiles.length" class="openwrt-tip">{{ $t('settings.openwrt.noManaged') }}</div>
          </div>
        </var-collapse-item>
      </var-collapse>
    </var-paper>

    <!-- 维护 -->
    <var-paper class="settings-section-panel" :elevation="0">
      <var-collapse v-model="expandedBlocks" class="settings-collapse-inner">
        <var-collapse-item name="maintenance">
          <template #title>
            <div class="collapse-title">
              <svg-icon type="mdi" :path="mdiWrench" width="24" height="24" color="var(--color-primary)" />
              <span class="block-title">{{ $t('settings.maintenance.title') }}</span>
            </div>
          </template>
          <div class="collapse-content">
            <div class="setting-row">
              <span class="setting-label">
                {{ $t('settings.optionalInitialNodes') }}
              </span>
              <var-select
                v-model="peerSource"
                multiple
                variant="outlined"
                :chip="true"
                size="small"
                class="setting-select"
                @change="savePeerSource"
              >
                <var-cell>
                  <template #icon>
                    <svg-icon type="mdi" :path="mdiDraw" color="var(--color-primary)" />
                  </template>
                  <template #description>
                    <var-input :placeholder="$t('settings.initialNodes.placeholder')" size="small" v-model="customPeerSource" blur-color="var(--color-primary)" />
                  </template>
                  <template #extra>
                    <var-button type="primary" size="small" @click="addPeerSource">{{ $t('config.addListener') }}</var-button>
                  </template>
                </var-cell>
                <var-option :label="$t('settings.initialNodes.eui')" value="_eui" />
                <var-option v-for="(e, index) in peerSourceOptions.filter(e => e.value !== '_eui')" :key="'custom-' + index" :label="e.label" :value="e.value" />
              </var-select>
            </div>
            <div class="setting-row">
              <span class="setting-label">
                {{ $t('settings.euiLogLevel.label') }}
              </span>
              <var-select
                class="setting-select"
                v-model="logLevel"
                variant="outlined"
                size="small"
                :line="true"
                :options="logLevelOptions"
                label-key="label"
                value-key="value"
                @change="changeLogLevel"
              >
              </var-select>
            </div>
            <div class="setting-row">
              <span class="setting-label">
                {{ $t('common.deleteLog') }}
              </span>
              <var-button type="primary" size="small" @click="deleteLog" auto-loading >
                <var-icon name="delete" size="18" />
                {{ $t('common.delete') }}
              </var-button>
            </div>
            <div class="setting-row">
              <span class="setting-label">
                {{ $t('common.deleteCache') }}
              </span>
              <var-button type="primary" size="small" @click="deleteCache" auto-loading >
                <var-icon name="delete" size="18" />
                {{ $t('common.delete') }}
              </var-button>
            </div>
            <div class="setting-row">
              <span class="setting-label">
                {{ $t('settings.exportLog') }}
                <help-tip trigger="hover" :content="$t('settings.exportLogTip')">
                  <var-icon name="help-circle-outline" size="16" class="help-icon" />
                </help-tip>
              </span>
              <var-button type="primary" size="small" @click="downloadLog">
                <var-icon name="download" size="18" />
                {{ $t('common.download') }}
              </var-button>
            </div>
            <div class="setting-row">
              <span class="setting-label">
                {{ $t('settings.githubDownload') }}
              </span>
              <var-button type="primary" size="small" @click="showGithubUrlPopup = true">
                <var-icon name="download" size="18" />
                {{ $t('common.download') }}
              </var-button>
            </div>
            <div class="setting-row">
              <span class="setting-label">
                {{ $t('common.installationPath') }}
              </span>
              <var-chip type="primary" size="small" style="word-break: break-all; white-space: normal; text-align: left;">{{ installPath }}</var-chip>
            </div>
          </div>
        </var-collapse-item>
      </var-collapse>
    </var-paper>

    <!-- 开发者选项 -->
    <var-paper class="settings-section-panel" :elevation="0" v-if="showDevContent">
      <var-collapse v-model="expandedBlocks" class="settings-collapse-inner">
        <var-collapse-item name="developer">
          <template #title>
            <div class="collapse-title">
              <svg-icon type="mdi" :path="mdiDevTo" width="24" height="24" color="var(--color-primary)" />
              <span class="block-title">{{ $t('settings.developer.title') }}</span>
            </div>
          </template>
          <div class="collapse-content">
            <div class="setting-row" v-if="platform === 'android'">
              <span class="setting-label">{{ $t('settings.developer.webviewDebug') }}</span>
              <var-switch variant :size="switchSize" v-model="webviewDebugEnabled" @change="toggleWebviewDebug" />
            </div>
            <div class="setting-row">
              <span class="setting-label">{{ $t('settings.developer.mobileDebug') }}</span>
              <var-switch variant :size="switchSize" v-model="vConsoleEnabled" @change="toggleVConsole" />
            </div>
            <div class="setting-row" v-if="platform === 'android'">
              <span class="setting-label">{{ $t('settings.developer.ignoreSslErrors') }}</span>
              <var-switch variant :size="switchSize" v-model="ignoreSslErrors" @change="toggleIgnoreSslErrors" />
            </div>
            <div class="setting-row">
              <span class="setting-label">{{ $t('settings.developer.testPeers') }}</span>
              <var-switch variant :size="switchSize" v-model="testPeerSourceEnabled" :loading="changingPeerSource" @change="togglePeerSource" />
            </div>
            <div class="setting-row">
              <span class="setting-label">{{ $t('settings.developer.visitUrl') }}</span>
              <div class="setting-input-group">
                <var-input v-model="visitUrl" variant="outlined" size="small" class="visit-url-input" :placeholder="$t('settings.developer.visitUrlPlaceholder')">
                  <template #append-icon>
                    <var-icon class="append-icon" name="share" :size="20" @click="jumpToUrl" :color="visitUrl ? 'var(--color-primary)' : 'var(--color-default)'"/>
                  </template>
                </var-input>
              </div>
            </div>
            <div class="setting-row">
              <span class="setting-label">{{ $t('settings.developer.githubMirror') }}</span>
              <var-button type="primary" size="small" :loading="isFetchingGithubMirrors" @click="openMirrorDetect">
                {{ $t('settings.developer.detect') }}
              </var-button>
            </div>
          </div>
        </var-collapse-item>
      </var-collapse>
    </var-paper>

    <!-- 关于 -->
    <var-paper class="settings-section-panel" :elevation="0">
      <var-collapse v-model="expandedBlocks" class="settings-collapse-inner">
        <var-collapse-item name="about">
          <template #title>
            <div class="collapse-title">
              <svg-icon type="mdi" :path="mdiInformation" width="24" height="24" color="var(--color-primary)" />
              <span class="block-title">{{ $t('settings.about.title') }}</span>
            </div>
          </template>
          <div class="collapse-content">
            <!-- 版本信息卡片 -->
            <div class="about-version-card">
              <div class="version-main">
                <app-logo
                  class="about-logo"
                  :size="50"
                  :alt="$t('settings.about.appName')"
                  @click="onAboutTitleClick"
                />
                <span class="version-name">{{ $t('settings.about.appName') }} {{ forUser ? $t('settings.about.liteVersion') : '' }}</span>
              </div>
              <div class="version-actions">
                <a class="shield-badge" href="https://github.com/710850609/EasyTier-EUI" target="_blank">
                  <span class="badge-label">
                    <svg-icon type="mdi" :path="mdiGithub" width="14" height="14" />
                    <span>{{ $t('settings.about.starsLabel') }}</span>
                  </span>
                  <span class="badge-value">{{ repoStarsText || '--' }}</span>
                </a>
                <var-chip elevation="0" @click="showRewardCdoe = true" type="primary" size="small" style="cursor: pointer;">{{ $t('settings.about.reward') }}</var-chip>
                <a href="https://github.com/710850609/EasyTier-EUI/issues/new?template=bug_report.yml" target="_blank" style="text-decoration: none;">
                  <var-chip elevation="0" type="primary" size="small" style="cursor: pointer;">{{ $t('settings.about.feedback') }}</var-chip>
                </a>
              </div>
            </div>
            <!-- 简介 -->
            <div class="about-section">
              <div class="about-content">
                <p>{{ $t('settings.about.description1') }}</p>
                <p>{{ $t('settings.about.description2') }}</p>
    <!--            <p>{{ $t('settings.about.description3') }}</p>-->
                <p>{{ $t('settings.about.description4') }}</p>
                <div class="about-stats">
                  <a class="shield-badge" href="https://github.com/710850609/EasyTier-EUI/releases" target="_blank">
                    <span class="badge-label">
                      <svg-icon type="mdi" :path="mdiDownload" width="14" height="14" />
                      <span>{{ $t('settings.about.downloadCount') }}</span>
                    </span>
                    <span class="badge-value">{{ repoDownloadText || '--' }}</span>
                  </a>
                </div>
              </div>
            </div>
          </div>
        </var-collapse-item>
      </var-collapse>
    </var-paper>

    <!-- GitHub辅助下载 -->
    <var-dialog v-model:show="showGithubUrlPopup" :title="$t('settings.githubDownload')" :confirm-button-text="$t('settings.githubDownloadReadClipboard')" safe-area="false" @confirm="confirmGithubDownload" @cancel="showGithubUrlPopup = false">
      <p>{{ $t('settings.githubDownloadDesc') }}</p>
    </var-dialog>

    <!-- GitHub 加速检测 -->
    <var-dialog v-model:show="showMirrorDetect" :title="$t('settings.developer.detectResult')"
      :width="isMobile ? '88vw' : '420px'"
      :confirm-button="!isFetchingGithubMirrors"
      :cancel-button="isFetchingGithubMirrors"
      :confirm-button-text="$t('common.close')"
      :cancel-button-text="$t('common.cancel')"
      :close-on-click-overlay="true"
      :on-before-close="handleMirrorDetectBeforeClose"
      :on-closed="resetMirrorDetectState">
      <div class="mirror-detect">
        <div v-if="isFetchingGithubMirrors" class="mirror-detect__loading">
          <var-loading size="normal" />
          <p class="mirror-detect__tip">{{ $t('settings.developer.detecting') }}</p>
        </div>
        <div v-else-if="mirrorDetectError" class="mirror-detect__tip">{{ mirrorDetectError }}</div>
        <div v-else-if="githubMirrors.length === 0" class="mirror-detect__tip">{{ $t('common.noData') }}</div>
        <div v-else class="mirror-detect__list">
          <div v-for="item in githubMirrors" :key="item.url" class="mirror-detect__item">
            <span class="mirror-detect__url">{{ item.label || $t('settings.developer.direct') }}</span>
            <span class="mirror-detect__delay" :class="{ 'is-slow': item.delay > 1 }">{{ item.delay }}s</span>
          </div>
        </div>
      </div>
    </var-dialog>

    <!-- 赞赏码 -->
    <reward-dialog v-model:show="showRewardCdoe" />

    <!-- 更新说明弹窗（易组网 / 内核共用） -->
    <changelog-dialog v-model:show="showEuiReleaseInfo" :content="euiChangeMarkdown" />
    <changelog-dialog v-model:show="showEtChangeLog" :content="etChangeLog" />

    <!-- 访问密码设置 -->
    <var-dialog v-model:show="showAccessPasswordPopup" @before-close="beforeCloseAccessPassword" width="340px"
      :close-on-click-overlay="false"
      :confirm-button-text="$t('common.save')" :cancel-button-text="$t('common.cancel')">
      <template #title>
        <span>{{ $t('auth.setPassword') }}</span>
      </template>
      <div class="access-password-form">
        <p class="auth-tip">{{ $t('auth.accessPasswordTip') }}</p>
        <var-input
          v-if="accessPasswordEnabled && !isLocal"
          v-model="accessPasswordOld"
          :type="showAccessPasswordOld ? 'text' : 'password'"
          variant="outlined"
          size="small"
          :placeholder="$t('auth.oldPasswordPlaceholder')"
        >
          <template #append-icon>
            <svg-icon
              type="mdi"
              :path="showAccessPasswordOld ? mdiEyeOff : mdiEye"
              width="18"
              height="18"
              @click="showAccessPasswordOld = !showAccessPasswordOld"
              class="eye-icon"
              size="8"
            />
          </template>
        </var-input>
        <div v-if="accessPasswordEnabled && !isLocal" class="access-password-form__forgot" @click="resetDialogRef.open()">{{ $t('auth.forgotPassword') }}</div>
        <var-input
          v-model="accessPasswordValue"
          :type="showAccessPasswordValue ? 'text' : 'password'"
          variant="outlined"
          size="small"
          :placeholder="$t('auth.newPasswordPlaceholder')"
        >
          <template #append-icon>
            <svg-icon
              type="mdi"
              :path="showAccessPasswordValue ? mdiEyeOff : mdiEye"
              width="18"
              height="18"
              @click="showAccessPasswordValue = !showAccessPasswordValue"
              class="eye-icon"
              size="8"
            />
          </template>
        </var-input>
        <var-input
          v-model="accessPasswordConfirm"
          :type="showAccessPasswordConfirm ? 'text' : 'password'"
          variant="outlined"
          size="small"
          :placeholder="$t('auth.confirmPasswordPlaceholder')"
        >
          <template #append-icon>
            <svg-icon
              type="mdi"
              :path="showAccessPasswordConfirm ? mdiEyeOff : mdiEye"
              width="18"
              height="18"
              @click="showAccessPasswordConfirm = !showAccessPasswordConfirm"
              class="eye-icon"
              size="8"
            />
          </template>
        </var-input>
      </div>
    </var-dialog>

    <ResetPasswordDialog ref="resetDialogRef" />
    <AccentColorDialog
      v-model:show="showAccentDialog"
      :model-value="accentDialogInitialColor"
      @confirm="setCustomAccentColor"
    />
  </div>
</template>

<script setup>
import ResetPasswordDialog from '../components/ResetPasswordDialog.vue'
import RewardDialog from '../components/RewardDialog.vue'
import ChangelogDialog from '../components/ChangelogDialog.vue'
import AccentColorDialog from '../components/AccentColorDialog.vue'
import AppLogo from '../components/AppLogo.vue'
import { buildCustomAccentVars } from '../utils/color.js'
import HelpTip from '../components/HelpTip.vue'
import TaskProgress from '../components/TaskProgress.vue'
import { useTask, startTask, isTaskActive, TASK_IDS } from '../composables/useTaskProgress.js'
import {
  themeOptions, setThemeMode, themeMode, accentColor, customAccentColor, accentPresets,
  setAccentColor, setCustomAccentColor, isDark, glassEffectEnabled, setGlassEffect,
} from '../config/theme.js'
import {
  kernelNotifyEnabled, kernelNotifySaving, appNotifyLevel, appNotifySavingLevel, appNotifyLevelSaving,
  setKernelNotify, setAppNotifyLevel, applyUpdateNotifySettings, checkUpdates,
} from '../composables/useUpdateNotify.js'
import { VCONSOLE_ENABLED_KEY } from '../config/storage-keys.js'
import { isHapticEnabled, setHapticEnabled, isHapticSupported, vibrate } from '../utils/haptic.js'
import toast from '../components/toast.js'
import api, { cancelRequest } from '../utils/api.js'
import { getAcceleratedDownloadUrl } from '../utils/github.js'
import { openDownloadUrl, appendDownloadToken, deliverDownloadUrl } from '../utils/download.js'
import { isNewerVersion } from '../utils/version.js'
import { setLanguage, getLanguage } from '../locales/index.js'
import { useI18n } from 'vue-i18n'
import SvgIcon from '@jamescoyle/vue-icon'
import { mdiBrightness6, mdiDevTo, mdiMapOutline, mdiInformation, mdiWrench, mdiDraw, mdiEye, mdiEyeOff, mdiSecurity, mdiShieldHome, mdiGithub, mdiDownload } from '@mdi/js'

// 手风琴折叠面板的展开状态（多开模式，非 accordion），桌面与移动端默认展开「内核」「版本」
const expandedBlocks = ref(['kernel', 'version'])
const { t, locale } = useI18n()
const currentLanguage = ref(getLanguage())
const peerSourceOptions = ref([])

const peerSource = ref([])
const customPeerSource = ref('')
const showDevContent = ref(false)
const vConsoleEnabled = ref(false)
const webviewDebugEnabled = ref(false)
const ignoreSslErrors = ref(false)
const httpsAvailable = ref(false)
const httpsEnabled = ref(false)
const changingHttps = ref(false)
const restartingWeb = ref(false)
const systemTrayEnabled = ref(true)
const accessPasswordEnabled = ref(false)
const localAccessAuth = ref(false)
const changingLocalAccessAuth = ref(false)
const tokenTtl = ref(30 * 60)
const changingTokenTtl = ref(false)
const isLocal = ref(false)
const showAccessPasswordPopup = ref(false)
const showAccessPasswordOld = ref(false)
const showAccessPasswordValue = ref(false)
const showAccessPasswordConfirm = ref(false)
const accessPasswordOld = ref('')
const accessPasswordValue = ref('')
const accessPasswordConfirm = ref('')
const resetDialogRef = ref(null)
const changingPeerSource = ref(false)
const testPeerSourceEnabled = ref(false)
const vConsoleInstance = ref(null)
const isFetchingVersionList = ref(false)
const isFetchingEuiReleaseInfo = ref(false)
const isFetchingGithubMirrors = ref(false)
const etVersion = ref({ version: '', raw_version: '', latest_version: '', selected_version: '' })
const etVersionList = ref([])
const githubMirrors = ref([])
const visitUrl = ref('')
const buildVersion = ref('')
const installPath = ref('')
const forUser = ref(false)
const showRewardCdoe = ref(false)
const showGithubUrlPopup = ref(false)
const showMirrorDetect = ref(false)
const mirrorDetectError = ref('')
const platform = ref('')
const openwrtSupported = ref(false)
const openwrtEnabled = ref(false)
const openwrtLoading = ref(false)
const openwrtBusy = ref(false)
const openwrtStatus = ref({
  managed_profiles: [],
  warnings: [],
  last_error: '',
})
const isMobile = ref(window.innerWidth < 768)
const switchSize = computed(() => (isMobile.value ? 20 : 16))
let resizeHandler = null
let isUnmounted = false
// 内核安装 / 应用更新任务：由全局任务中心持有（切页不中断），页面只读进度
const etInstallTask = useTask(TASK_IDS.KERNEL_INSTALL)
const updateTask = useTask(TASK_IDS.APP_UPDATE)
const etInstallActive = computed(() => isTaskActive(etInstallTask.value))
const updateActive = computed(() => isTaskActive(updateTask.value))
const isDocker = ref(false)
const logLevel = ref('warn')
const etLogLevel = ref('error')
const euiReleaseInfo = ref({})
const euiChangeMarkdown = ref('')
// const enabledStartRecovery = ref(false)
const showEuiReleaseInfo = ref(false)
const showEtChangeLog = ref(false)
const etChangeLog = ref('')
const logLevelOptions = computed(() => [
  { value: 'off', label: t('settings.logLevel.disabled') },
  { value: 'error', label: t('settings.logLevel.error') },
  { value: 'warn', label: t('settings.logLevel.warn') },
  { value: 'info', label: t('settings.logLevel.info') },
  { value: 'debug', label: t('settings.logLevel.debug') },
])

const languageOptions = [
  { value: 'zh', label: '简体中文' },
  { value: 'zhtw', label: '繁體中文' },
  { value: 'en', label: 'English' },
  { value: 'de', label: 'Deutsch' },
  { value: 'fr', label: 'Français' },
]

const showAccentDialog = ref(false)
const customSwatchStyle = computed(() => {
  if (accentColor.value !== 'custom') return {}
  const vars = buildCustomAccentVars(customAccentColor.value, isDark.value)
  return {
    '--accent-preview': vars['--color-primary'],
  }
})
// 打开自定义取色器时的初始颜色：已选自定义沿用上次值；选中固定预设时取当前主题对应色
const accentDialogInitialColor = computed(() => {
  if (accentColor.value === 'custom') return customAccentColor.value
  const preset = accentPresets.find(item => item.key === accentColor.value) || accentPresets[0]
  return isDark.value ? preset.dark : preset.light
})

const notifyLevelOptions = [
  { value: 'off', label: 'settings.notifyLevel.off' },
  { value: 'stable', label: 'settings.notifyLevel.stable' },
  { value: 'prerelease', label: 'settings.notifyLevel.prerelease' },
]

const tokenTtlOptions = computed(() => [
  { value: 5 * 60, label: t('auth.tokenTtlOptions.5m') },
  { value: 15 * 60, label: t('auth.tokenTtlOptions.15m') },
  { value: 30 * 60, label: t('auth.tokenTtlOptions.30m') },
  { value: 60 * 60, label: t('auth.tokenTtlOptions.1h') },
  { value: 2 * 60 * 60, label: t('auth.tokenTtlOptions.2h') },
  { value: 12 * 60 * 60, label: t('auth.tokenTtlOptions.12h') },
  { value: 24 * 60 * 60, label: t('auth.tokenTtlOptions.1d') },
])

const changeLanguage = (val) => {
  setLanguage(val)
  if (platform.value === 'android') {
    api.settings.getSysInfo()
  }
}

const toggleGlassEffect = (val) => {
  setGlassEffect(val)
}

// 震动反馈开关：值来自 haptic.js 模块级状态，改动即时生效（无需刷新）
const hapticFeedbackEnabled = ref(isHapticEnabled())
const toggleHapticFeedback = (val) => {
  setHapticEnabled(val)
  // 开启时震一下作为预览，让用户立即感知效果；关闭时无需反馈
  if (val) vibrate()
}

/**
 * 震动反馈的说明文案
 * 分两种环境给出针对性提示——浏览器里没有震动时，用户最需要知道「为什么」，
 * 而不是反复拨开关。
 */
const hapticTipContent = computed(() => {
  const supported = isHapticSupported()
  if (!supported) {
    return t('settings.appearance.hapticUnsupportedTip')
  }
  // 已打包 App：原生震动，必然可用，只需说明受控范围
  if (window.AndroidBridge) {
    return t('settings.appearance.hapticAppTip')
  }
  // 普通浏览器：能检测到 API，但仍可能被系统/浏览器设置拦截
  return t('settings.appearance.hapticBrowserTip')
})

// const toggleEnabledStartRecovery = (val) => {
//   api.settings.setEnabledStartRecovery({ enabled: val })
//     .then(() => toast.success(t(val ? 'settings.startRecoveryEnabled' : 'settings.startRecoveryDisabled')))
//     .catch(() => {
//       enabledStartRecovery.value = !val
//     })
// }

const devClickCount = ref(0)
let devClickResetTimer = null

const enableDevContent = () => {
  if (showDevContent.value) return
  showDevContent.value = true
  loadPeerSource()
  toast.success(t('settings.toast.devEnabled'))
}

const onAboutTitleClick = () => {
  if (showDevContent.value) return
  devClickCount.value += 1
  clearTimeout(devClickResetTimer)
  devClickResetTimer = setTimeout(() => { devClickCount.value = 0 }, 1500)
  if (devClickCount.value >= 5) {
    devClickCount.value = 0
    clearTimeout(devClickResetTimer)
    enableDevContent()
  }
};

const hasNewVersion = computed(() => etVersion.value.version && etVersion.value.version !== 'Nightly' && etVersion.value.latest_version && isNewerVersion(etVersion.value.latest_version, etVersion.value.version))
// 计算当前主题模式（从 theme.js 获取）
const currentThemeMode = computed(() => themeMode.value)

const repoStats = inject('repoStats', null)
const releaseInfo = inject('releaseInfo', null)
const versionInfo = inject('versionInfo', null)
const loadRepoStats = inject('loadRepoStats', null)

// 复用 Layout 已拉取的 release_info / 版本号，进入设置页即可立即展示
if (releaseInfo) {
  watch(releaseInfo, (val) => {
    if (!val) return
    if (!val.latest_release?.version && !val.latest_prerelease?.version) return
    const currentTime = euiReleaseInfo.value?.update_time || 0
    if (!euiReleaseInfo.value?.latest_release?.version || (val.update_time || 0) >= currentTime) {
      euiReleaseInfo.value = val
    }
  }, { immediate: true })
}

if (versionInfo) {
  watch(versionInfo, (val) => {
    if (!val) return
    const fetchingText = t('settings.toast.fetchingVersion')
    if (val.buildVersion && (!buildVersion.value || buildVersion.value === fetchingText)) {
      buildVersion.value = val.buildVersion
    }
    if (val.etVersion && !etVersion.value.version) {
      etVersion.value.version = val.etVersion
    }
  }, { immediate: true })
}

const LOCALE_TAG_MAP = {
  zh: 'zh-CN',
  zhtw: 'zh-TW',
  en: 'en-US',
  de: 'de-DE',
  fr: 'fr-FR',
  ja: 'ja-JP'
}

const formatCompact = (value) => {
  if (typeof value !== 'number' || value <= 0) return ''
  try {
    return new Intl.NumberFormat(LOCALE_TAG_MAP[locale.value] || 'zh-CN', {
      notation: 'compact',
      maximumFractionDigits: 1
    }).format(value)
  } catch (e) {
    return String(value)
  }
}

const repoStarsText = computed(() => formatCompact(repoStats?.stars))
const repoDownloadText = computed(() => formatCompact(repoStats?.totalDownload))

// 加载 VConsole（动态导入）
const loadVConsole = async () => {
  try {
    const VConsole = await import('vconsole')
    vConsoleInstance.value = new VConsole.default()
    return true
  } catch (error) {
    console.error('加载 VConsole 失败:', error)
    return false
  }
}

// 切换 VConsole
const toggleVConsole = async (val) => {
  // 保存开关状态
  localStorage.setItem(VCONSOLE_ENABLED_KEY, val ? 'true' : 'false')

  if (val) {
    const loaded = await loadVConsole()
    if (loaded) {
      toast.success(t('settings.toast.vconsoleEnabled'))
    } else {
      toast.error(t('settings.toast.vconsoleFailed'))
      vConsoleEnabled.value = false
      localStorage.setItem(VCONSOLE_ENABLED_KEY, 'false')
    }
  } else {
    if (vConsoleInstance.value) {
      vConsoleInstance.value.destroy()
      vConsoleInstance.value = null
    }
    toast.success(t('settings.toast.vconsoleDisabled'))
  }
}

const toggleWebviewDebug = async (val) => {
  try {
    await api.settings.setWebviewDebug({ enabled: val })
  } catch (e) {
    webviewDebugEnabled.value = !val
    console.error('toggleWebviewDebug failed:', e)
  }
}

const toggleIgnoreSslErrors = async (val) => {
  try {
    await api.settings.setIgnoreSslErrors({ enabled: val })
  } catch (e) {
    ignoreSslErrors.value = !val
    console.error('toggleIgnoreSslErrors failed:', e)
  }
}

const toggleSystemTray = async (val) => {
  try {
    await api.settings.setSystemTrayEnabled({ enabled: val })
    toast.success(t(val ? 'settings.toast.systemTrayEnabled' : 'settings.toast.systemTrayDisabled'))
  } catch (e) {
    systemTrayEnabled.value = !val
    console.error('toggleSystemTray failed:', e)
  }
}

const toggleHttpsEnabled = async (val) => {
  changingHttps.value = true
  try {
    await api.settings.setHttpsEnabled({ enabled: val })
    httpsEnabled.value = val
    toast.success(t(val ? 'settings.toast.httpsEnabled' : 'settings.toast.httpsDisabled'))
  } catch (e) {
    httpsEnabled.value = !val
    console.error('toggleHttpsEnabled failed:', e)
  } finally {
    changingHttps.value = false
  }
}

const toggleLocalAccessAuth = async (val) => {
  if (!accessPasswordEnabled.value) {
    localAccessAuth.value = false
    return
  }
  changingLocalAccessAuth.value = true
  try {
    await api.auth.setLocalAccessAuth({ enabled: val })
    localAccessAuth.value = val
    toast.success(t(val ? 'settings.toast.localAuthEnabled' : 'settings.toast.localAuthDisabled'))
  } catch (e) {
    localAccessAuth.value = !val
    console.error('toggleLocalAccessAuth failed:', e)
  } finally {
    changingLocalAccessAuth.value = false
  }
}

let lastTokenTtl = 30 * 60

const changeTokenTtl = async (val) => {
  if (!accessPasswordEnabled.value) return
  changingTokenTtl.value = true
  try {
    await api.auth.setTokenTtl({ seconds: val })
    lastTokenTtl = val
    tokenTtl.value = val
    toast.success(t('auth.tokenTtlSaved'))
  } catch (e) {
    tokenTtl.value = lastTokenTtl
    console.error('changeTokenTtl failed:', e)
  } finally {
    changingTokenTtl.value = false
  }
}

const restartWebService = async () => {
  if (restartingWeb.value) return
  vibrate()
  restartingWeb.value = true
  let loadingToast = null
  try {
    await api.settings.restartWeb()
    // 页面即将跳转，常驻 loading 由这里持有句柄：跳转失败时可在 catch 中清理
    loadingToast = toast.loading(t('settings.toast.restartWebService'))
    const targetProtocol = httpsEnabled.value ? 'https:' : 'http:'
    const targetUrl = `${targetProtocol}//${window.location.host}${window.location.pathname}${window.location.search}${window.location.hash}`
    // https → http 降级：跨协议 fetch 会被混合内容策略拦截，改用顶层导航（不受限制）
    const isDowngrade = window.location.protocol === 'https:' && !httpsEnabled.value
    if (isDowngrade) {
      setTimeout(() => { window.location.href = targetUrl }, 3000)
    } else {
      setTimeout(() => waitForServerAndReload(targetUrl), 1500)
    }
  } catch (e) {
    restartingWeb.value = false
    loadingToast?.clear()
    console.error('restartWebService failed:', e)
  }
}

const waitForServerAndReload = (targetUrl, attempt = 0) => {
  // 只探测与当前页面同协议，保证不受混合内容限制
  const probeUrl = `${window.location.protocol}//${window.location.host}/`

  const controller = new AbortController()
  const timer = setTimeout(() => controller.abort(), 2000)
  fetch(probeUrl, { redirect: 'manual', cache: 'no-store', signal: controller.signal })
    .then(() => {
      clearTimeout(timer)
      window.location.href = targetUrl
    })
    .catch(() => {
      clearTimeout(timer)
      if (attempt >= 30) {
        window.location.href = targetUrl
      } else {
        setTimeout(() => waitForServerAndReload(targetUrl, attempt + 1), 1000)
      }
    })
}

const openAccessPasswordPopup = () => {
  accessPasswordOld.value = ''
  accessPasswordValue.value = ''
  accessPasswordConfirm.value = ''
  showAccessPasswordOld.value = false
  showAccessPasswordValue.value = false
  showAccessPasswordConfirm.value = false
  showAccessPasswordPopup.value = true
}

const saveAccessPassword = async () => {
  const oldPwd = accessPasswordOld.value || ''
  const pwd = accessPasswordValue.value || ''
  const confirm = accessPasswordConfirm.value || ''
  if (pwd && pwd !== confirm) {
    toast.warning(t('auth.passwordMismatch'))
    return false
  }
  if (pwd && pwd.length < 4) {
    toast.warning(t('auth.passwordTooShort'))
    return false
  }
  // 已启用密码且非本机访问时，修改/清除均需校验旧密码；本机访问免校验
  if (accessPasswordEnabled.value && !isLocal.value && !oldPwd) {
    toast.warning(t('auth.oldPasswordRequired'))
    return false
  }
  const loadingToast = toast.loading(t('common.loading'))
  try {
    const resp = await api.auth.setPassword(pwd, oldPwd)
    const data = resp && resp.data ? resp.data : null
    accessPasswordEnabled.value = !!(data && data.enabled)
    // 清除访问密码后，本地访问认证失去意义，同步关闭
    if (!accessPasswordEnabled.value) {
      localAccessAuth.value = false
    }
    // 令牌由后端通过 HttpOnly Cookie 自动更新（设置→新令牌，清除→清空）
    toast.success(t(pwd ? 'auth.passwordSet' : 'auth.passwordCleared'))
    return true
  } catch (e) {
    toast.error((e && e.message) || t(pwd ? 'auth.passwordSet' : 'auth.passwordCleared'))
    return false
  } finally {
    loadingToast.clear()
  }
}

const beforeCloseAccessPassword = async (action, done) => {
  if (action !== 'confirm') {
    return done()
  }
  const ok = await saveAccessPassword()
  if (ok) {
    done()
  }
}

const togglePeerSource = async (val) => {
  changingPeerSource.value = true
  try {
    await api.peers.setEuiPeerSource({ source: val ? 'test' : 'stable' })
    testPeerSourceEnabled.value = val
    toast.success(t(val ? 'settings.toast.peerSourceTest' : 'settings.toast.peerSourceStable'))
  } catch (e) {
    testPeerSourceEnabled.value = !val
    console.error('切换节点来源失败:', e)
  } finally {
    changingPeerSource.value = false
  }
}

const loadPeerSource = async () => {
  try {
    const { data } = await api.peers.getEuiPeerSource()
    testPeerSourceEnabled.value = data.source === 'test'
  } catch (e) {
    console.error('获取节点来源失败:', e)
    testPeerSourceEnabled.value = false
  }
}

const savePeerSource = async () => {
  const loadingToast = toast.loading(t('settings.toast.saving'))
  try {
    await api.peers.setPeerSource({ peer_source: peerSource.value })
  } catch (e) {
    console.error('保存初始节点失败:', e)
  } finally {
    loadingToast.clear()
  }
}

const addPeerSource = () => {
  const val = customPeerSource.value.trim()
  if (!val) {
    toast.error(t('settings.toast.peerSourceEmpty'))
    return
  }
  if (peerSourceOptions.value.some(item => item.value === val)) {
    toast.error(t('settings.toast.peerSourceDuplicate'))
    return
  }
  peerSourceOptions.value.push({ value: val, label: val })
  peerSource.value.push(val)
  customPeerSource.value = ''
  savePeerSource()
}

// 获取当前版本
const getEtReleaseInfo = async (refresh, showTip = true) => {
  isFetchingVersionList.value = true
  try {
    const params = {}
    if (refresh !== undefined && refresh !== null) params.refresh = refresh
    const resp = await api.etCore.getVersionList(params)
    etVersionList.value = resp.data.versions || []
    etVersion.value.latest_version = etVersionList.value[0]?.version || ''
    if (etVersion.value.latest_version === 'Nightly') {
      etVersion.value.latest_version = etVersionList.value[1]?.version || ''
    }
    if (!etVersion.value.selected_version) {
      etVersion.value.selected_version = etVersion.value.latest_version
    }
    if (refresh && showTip) {      
      toast.success(t('settings.toast.versionRefreshed') + '\n' + formatDate(new Date(resp.data.update_time)))
    }
    if (refresh) {
      await checkUpdates({ retry: false, scope: 'kernel', versions: resp.data.versions || [] })
    }
  } catch (e) {
    console.error('获取版本列表失败:', e)
  } finally {
    isFetchingVersionList.value = false
  }
}

const installEtCore = () => {
  // 安装进行中忽略重复点击（按钮虽已 loading，仍可能被快速连点）
  if (etInstallActive.value) return

  vibrate()
  const version = etVersion.value.selected_version
  startTask({
    id: TASK_IDS.KERNEL_INSTALL,
    kind: 'install',
    titleKey: 'task.installingKernel',
    description: t('settings.toast.preparingUpdate'),
    progress: 0,
    interval: 1000,
    start: async () => {
      const { data: installResp } = await api.etCore.install({ version })
      return installResp.install_id
    },
    poll: async (installId) => {
      const { data: progress } = await api.etCore.getInstallProgress({ install_id: installId })
      const status = progress.status === 1 ? 'success' : (progress.status === 2 ? 'failed' : 'running')
      return {
        status,
        progress: Number(progress.current_progress) || 0,
        description: progress.description || '',
        raw: progress,
      }
    },
    onSuccess: (progress) => {
      toast.success(progress.description || t('settings.toast.kernelInstalled', { version }))
      getSysInfo()
      if (platform.value === 'android') {
        toast.success(t('settings.toast.restartToApply'))
      }
    },
    onFail: (progress) => {
      toast.error(progress?.description || t('settings.toast.updateFailed'))
    },
  }).catch((e) => {
    toast.error(e?.message || t('settings.toast.updateFailed'))
  })
}

const MIRROR_DETECT_REQUEST_ID = 'settings-github-mirrors-detect'
let mirrorDetectSeq = 0

const handleMirrorDetectBeforeClose = (action, done) => {
  mirrorDetectSeq++
  cancelRequest(MIRROR_DETECT_REQUEST_ID)
  done()
}

const resetMirrorDetectState = () => {
  isFetchingGithubMirrors.value = false
  mirrorDetectError.value = ''
}

const openMirrorDetect = () => {
  showMirrorDetect.value = true
  if (isFetchingGithubMirrors.value) return
  getGithubMirrors(true)
}

const getGithubMirrors = async (refresh = false) => {
  const seq = ++mirrorDetectSeq
  try {
    isFetchingGithubMirrors.value = true
    mirrorDetectError.value = ''
    const { data } = await api.settings.getGithubMirrors({ refresh }, { toastError: false, timeout: 120000, requestId: MIRROR_DETECT_REQUEST_ID })
    if (seq !== mirrorDetectSeq) return
    githubMirrors.value = data
  } catch (e) {
    if (seq !== mirrorDetectSeq) return
    console.error('获取 GitHub 加速地址失败:', e)
    mirrorDetectError.value = e.message || t('settings.toast.detectFailed')
  } finally {
    if (seq === mirrorDetectSeq) {
      isFetchingGithubMirrors.value = false
    }
  }
}

const jumpToUrl = () => {
  const url = visitUrl.value.trim()
  if (!url) return
  const target = /^https?:\/\//i.test(url) ? url : `https://${url}`
  window.open(target, '_blank')
}

const applyOpenwrtStatus = (data) => {
  const status = data || {}
  openwrtSupported.value = !!status.supported
  openwrtEnabled.value = openwrtSupported.value && !!status.enabled
  openwrtStatus.value = {
    managed_profiles: Array.isArray(status.managed_profiles) ? status.managed_profiles : [],
    warnings: Array.isArray(status.warnings) ? status.warnings : [],
    last_error: status.last_error || '',
  }
}

const loadOpenwrtStatus = async () => {
  if (platform.value !== 'openwrt') return
  openwrtLoading.value = true
  try {
    const { data } = await api.openwrt.getStatus()
    applyOpenwrtStatus(data)
  } catch (e) {
    console.error('loadOpenwrtStatus failed:', e)
    applyOpenwrtStatus({ supported: false, enabled: false })
  } finally {
    openwrtLoading.value = false
  }
}

const toggleOpenwrtEnabled = async (val) => {
  if (platform.value !== 'openwrt' || openwrtBusy.value) return
  const enabled = typeof val === 'boolean' ? val : openwrtEnabled.value
  openwrtBusy.value = true
  try {
    const { data } = await api.openwrt.setEnabled(enabled)
    applyOpenwrtStatus(data)
    toast.success(t(enabled ? 'settings.openwrt.enabledToast' : 'settings.openwrt.disabledToast'))
  } catch (e) {
    openwrtEnabled.value = !enabled
    openwrtStatus.value = {
      ...openwrtStatus.value,
      last_error: e?.message || t('settings.openwrt.failed'),
    }
    toast.error(e?.message || t('settings.openwrt.failed'))
  } finally {
    openwrtBusy.value = false
  }
}

const getSysInfo = async () => {
  const fetchingText = t('settings.toast.fetchingVersion')
  const hasInitialBuildVersion = !!buildVersion.value && buildVersion.value !== fetchingText
  if (!buildVersion.value) buildVersion.value = fetchingText
  try {
    const { data } = await api.settings.getSysInfo()
    buildVersion.value = data.build_version || buildVersion.value
    installPath.value = data.install_path
    forUser.value = data.for_user
    platform.value = data.platform
    if (platform.value === 'openwrt') {
      loadOpenwrtStatus()
    }
    isDocker.value = data.is_docker
    logLevel.value = data.log_level
    etVersion.value.version = data.et_version || ''
    etLogLevel.value = data.et_log_level || 'error'
    if (Array.isArray(data.peer_source_list)) {
      peerSourceOptions.value = data.peer_source_list.map(e => ({ value: e, label: e }))
      peerSource.value = data.peer_source_list
    }
    // enabledStartRecovery.value = data.enabled_start_recovery || false
    webviewDebugEnabled.value = data.webview_debug || false
    ignoreSslErrors.value = data.ignore_ssl_errors || false
    httpsAvailable.value = data.https_available !== undefined ? data.https_available : false
    httpsEnabled.value = data.https_enabled !== undefined ? data.https_enabled : false
    systemTrayEnabled.value = data.system_tray_enabled !== undefined ? data.system_tray_enabled : true
    applyUpdateNotifySettings(data)
    accessPasswordEnabled.value = data.access_password_enabled !== undefined ? data.access_password_enabled : false
    localAccessAuth.value = data.local_access_auth !== undefined ? !!data.local_access_auth : false
    tokenTtl.value = data.access_token_ttl !== undefined ? data.access_token_ttl : (30 * 60)
    lastTokenTtl = tokenTtl.value
    isLocal.value = data.is_local !== undefined ? !!data.is_local : false
    if (data.release_info) {
      euiReleaseInfo.value = data.release_info
    }
  } catch (e) {
    console.error('获取版本号失败:', e)
    if (!hasInitialBuildVersion && (!buildVersion.value || buildVersion.value === fetchingText)) {
      buildVersion.value = t('settings.toast.fetchVersionFailed')
    }
  }
}

const installEuiVersion = (versionType) => {
  if (forUser.value) {
    toast.error(t('settings.toast.liteNotSupported'))
    return
  }
  // 更新进行中忽略重复点击
  if (updateActive.value) return

  vibrate()
  let targetVersion = null
  let pollErrorCount = 0
  startTask({
    id: TASK_IDS.APP_UPDATE,
    kind: 'update',
    titleKey: 'task.updatingApp',
    description: t('settings.toast.preparingUpdate'),
    progress: 0,
    interval: 1500,
    start: async () => {
      const { data: updateResp } = await api.etEui.update({ ver_tag: versionType })
      return updateResp.update_id
    },
    poll: async (updateId) => {
      let progress
      try {
        const resp = await api.etEui.getUpdateProgress({ update_id: updateId })
        progress = resp.data
        pollErrorCount = 0
      } catch (e) {
        // 原逻辑：已拿到目标版本后进度接口连续失败 3 次，说明后端已进入重启阶段，
        // 视为更新包就绪，直接转去等待服务重启（不弹成功 toast、不重复安装 apk）
        pollErrorCount++
        if (pollErrorCount >= 3 && targetVersion) {
          return {
            status: 'success',
            progress: 100,
            description: t('settings.toast.updateReady'),
            raw: { restartOnly: true },
          }
        }
        throw e
      }
      if (progress.update_version) {
        targetVersion = progress.update_version
      }
      const status = progress.status === 1 ? 'success' : (progress.status === 2 ? 'failed' : 'running')
      return {
        status,
        progress: Number(progress.current_progress) || 0,
        description: progress.description || '',
        raw: progress,
      }
    },
    onSuccess: (progress) => {
      if (!progress?.restartOnly) {
        toast.success(progress.description || t('settings.toast.updateReady'))
        if (progress.file_path && window.AndroidBridge && window.AndroidBridge.installApk) {
          window.AndroidBridge.installApk(progress.file_path)
        }
      }
      if (platform.value !== 'android') {
        waitForRestart(targetVersion)
      }
    },
    onFail: (progress) => {
      toast.error(progress?.description || t('settings.toast.updateFailed'))
    },
  }).catch((e) => {
    toast.error(e?.message || t('settings.toast.updateRequestFailed'))
  })
}

const waitForRestart = (targetVersion) => {
  let retryCount = 0
  startTask({
    id: TASK_IDS.APP_RESTART,
    kind: 'restart',
    titleKey: 'task.waitingRestart',
    description: t('settings.toast.restarting'),
    // 不确定进度：进度条走 indeterminate
    progress: null,
    interval: 2000,
    poll: async () => {
      retryCount++
      try {
        const { data: sysInfo } = await api.settings.getSysInfo()
        if (sysInfo.build_version === targetVersion) {
          return {
            status: 'success',
            progress: null,
            description: t('settings.toast.updateCompleted'),
            raw: sysInfo,
          }
        }
      } catch (e) {
        // 服务重启中，连接失败属于正常现象，忽略
      }
      if (retryCount >= 60) {
        return {
          status: 'failed',
          progress: null,
          description: t('settings.updateTimeout'),
          raw: null,
        }
      }
      return {
        status: 'running',
        progress: null,
        description: t('settings.toast.restarting'),
        raw: null,
      }
    },
    onSuccess: (sysInfo) => {
      buildVersion.value = sysInfo?.build_version || targetVersion
      toast.success(t('settings.toast.updateCompleted'))
      window.location.reload()
    },
    onFail: () => {
      toast.error(t('settings.updateTimeout'))
    },
  }).catch((e) => {
    console.error('等待服务重启失败:', e)
  })
}

const setEtLogLevel = async (level) => {
  const loadingToast = toast.loading(t('settings.settingLogLevel'))
  try {
    await api.etCore.setEtLogLevel({ level: level })
    const selectedLabel = logLevelOptions.value.find(item => item.value === level)?.label || level
    toast.success(t('settings.logLevelSet', {label: selectedLabel}))
  } finally {
    loadingToast.clear()
  }
}

const changeLogLevel = async (level) => {
  const loadingToast = toast.loading(t('settings.settingLogLevel'))
  try {
    await api.settings.setLogLevel({ log_level: level })
    const selectedLabel = logLevelOptions.value.find(item => item.value === level)?.label || level
    toast.success(t('settings.logLevelSet', { label: selectedLabel }))
  } finally {
    loadingToast.clear()
  }
}

const deleteLog = async () => {
  const { data } = await api.settings.deleteLog()
  toast.success(data || t('settings.logDeleted'))
}

const downloadLog = async () => {
  const downloadUrl = api.settings.getDownloadLogUrl()
  const finalUrl = await appendDownloadToken(downloadUrl)
  deliverDownloadUrl(finalUrl)
}

const EUI_RELEASE_RETRY_DELAYS = [3000, 8000, 15000]
let euiReleaseRetryTimer = null
let euiReleaseRetryCount = 0

const clearEuiReleaseRetry = () => {
  if (euiReleaseRetryTimer) {
    clearTimeout(euiReleaseRetryTimer)
    euiReleaseRetryTimer = null
  }
}

const scheduleEuiReleaseRetry = () => {
  if (euiReleaseRetryTimer || euiReleaseRetryCount >= EUI_RELEASE_RETRY_DELAYS.length) return
  const delay = EUI_RELEASE_RETRY_DELAYS[euiReleaseRetryCount++]
  euiReleaseRetryTimer = setTimeout(() => {
    euiReleaseRetryTimer = null
    if (isUnmounted) return
    getEuiReleaseInfo(undefined, false)
  }, delay)
}

const getEuiReleaseInfo = async (refresh, showTip = true) => {
  if (refresh) clearEuiReleaseRetry()
  isFetchingEuiReleaseInfo.value = true
  try {
    const params = { no_assets: true }
    if (refresh !== undefined && refresh !== null) params.refresh = refresh
    const { data } = await api.etEui.getReleaseInfo(params)
    euiReleaseInfo.value = data
    const hasRelease = !!(data?.latest_release?.version || data?.latest_prerelease?.version)
    if (hasRelease) {
      euiReleaseRetryCount = 0
      clearEuiReleaseRetry()
    } else if (!refresh) {
      // 后端无缓存时首次请求会立即返回空数据并在后台刷新，短延迟补查几次
      scheduleEuiReleaseRetry()
    }
    if (refresh && showTip) {
      toast.success(t('settings.versionRefreshed', { update_time: formatDate(data.update_time) }))
    }
    if (refresh) {
      await checkUpdates({ retry: false, scope: 'app' })
    }
  } catch (e) {
    console.error('获取易组网版本信息失败:', e)
  } finally {
    isFetchingEuiReleaseInfo.value = false
  }
}

const setupShowEuiReleaseInfo = (releaseType) => {
  const info = euiReleaseInfo.value[releaseType]
  if (!releaseType || !info) {
    return
  }
  euiChangeMarkdown.value = `
# ${ info.version }
>  ${formatDate(euiReleaseInfo.value.update_time)} ${t('settings.about.changelogDownloadCount')}  ${info.download_count }
## ${t('common.updateContent')}
${ info.changelog }
`
  showEuiReleaseInfo.value = true
}

const handleShowEtChangeLog = async () => {
  const selectedVersion = etVersion.value.selected_version
  try {
    const { data } = await api.etCore.getVersionChangeLog({ version: selectedVersion })
    etChangeLog.value = data || ''
    showEtChangeLog.value = true
  } catch (e) {
    console.error('获取内核更新内容失败:', e)
  }
}

const deleteCache = async () => {
  const { data } = await api.settings.deleteCache()
  toast.success(data || t('settings.cacheCleared'))
}

const releaseConfig = async () => {
  const { data } = await api.settings.releaseConfig()
  toast.success(data || t('common.save'))
}

const extractRealGithubUrl = (url) => {
  const githubIndex = url.indexOf('https://github.com')
  if (githubIndex > 0) {
    return url.substring(githubIndex)
  }
  return url
}

const isValidGithubUrl = (url) => {
  const githubDomains = [
    'https://github.com',
    'https://api.github.com',
    'https://raw.githubusercontent.com',
    'https://codeload.github.com'
  ]
  return githubDomains.some(domain => url.startsWith(domain))
}

const confirmGithubDownload = async () => {
  try {
    const rawUrl = await navigator.clipboard.readText()
    if (!rawUrl || !rawUrl.trim()) {
      toast.warning(t('settings.githubDownloadEmpty'))
      return
    }
    const realUrl = extractRealGithubUrl(rawUrl.trim())
    if (!isValidGithubUrl(realUrl)) {
      toast.warning(`${t('settings.githubDownloadInvalid')}\n${realUrl}`)
      return
    }
    const acceleratedUrl = await getAcceleratedDownloadUrl(realUrl)
    showGithubUrlPopup.value = false
    openDownloadUrl(acceleratedUrl)
  } catch {
    toast.warning(t('settings.githubDownloadEmpty'))
  }
}

const formatDate = (date, sep = '-') => {
    const f = new Intl.DateTimeFormat(LOCALE_TAG_MAP[locale.value] || 'zh-CN', {
        year: 'numeric',
        month: '2-digit',
        day: '2-digit',
        hour: '2-digit',
        minute: '2-digit',
        second: '2-digit',
        hour12: false
    });
    const p = f.formatToParts(date);
    const get = (t) => p.find(x => x.type === t).value;
    return `${get('year')}${sep}${get('month')}${sep}${get('day')} ${get('hour')}:${get('minute')}:${get('second')}`;
}

onMounted(() => {
  resizeHandler = () => {
    isMobile.value = window.innerWidth < 768
  }
  window.addEventListener('resize', resizeHandler)

  // VConsole 开发者工具：恢复上次开关状态
  const vconsoleEnabled = localStorage.getItem(VCONSOLE_ENABLED_KEY) === 'true'
  vConsoleEnabled.value = vconsoleEnabled

  if (vconsoleEnabled) {
    showDevContent.value = true
    Promise.allSettled([loadVConsole(), loadPeerSource()])
  }

  // 支持通过 URL #dev 打开开发者选项
  if (window.location.hash === '#dev') {
    enableDevContent()
  }

  // 并行加载所有初始化数据（互不依赖，任一失败不影响其他）
  // 版本列表/发布信息进入页面不传 refresh，由后端按缓存 TTL 自动控制；
  // 手动点击「检查更新」/ 刷新按钮时才传 refresh=true 强制同步刷新 GitHub 数据
  const initTasks = [
    getSysInfo(),
    getEtReleaseInfo(undefined, false),
  ]
  // Layout 已经拉取过 release_info 时直接复用，缺失时才由设置页兜底请求
  const hasLayoutReleaseInfo = !!(
    euiReleaseInfo.value?.latest_release?.version ||
    euiReleaseInfo.value?.latest_prerelease?.version
  )
  if (!hasLayoutReleaseInfo) {
    initTasks.push(getEuiReleaseInfo(undefined, false))
  }
  Promise.allSettled(initTasks)
  loadRepoStats?.()
})

onUnmounted(() => {
  isUnmounted = true
  clearEuiReleaseRetry()
  if (resizeHandler) {
    window.removeEventListener('resize', resizeHandler)
    resizeHandler = null
  }
  // 安装/更新任务由全局任务中心持有并继续轮询，这里不再清理其定时器
  clearTimeout(devClickResetTimer)
})
</script>

<style scoped>
/* var-select 下拉框毛玻璃效果 - 样式已移至全局样式文件 */

.settings-page {
  padding: var(--page-top-gap) 0 0;
  max-width: 800px;
  margin: 0 auto;
}

.settings-section-panel {
  margin-top: var(--section-gap);
  border-radius: 16px;
  overflow: hidden;
  background: var(--color-surface-container-low) !important;
  border: none;
  box-shadow: var(--card-shadow);
}

.settings-section-panel:first-of-type {
  margin-top: 0;
}

.settings-collapse-inner {
  width: 100%;
}

:deep(.settings-collapse-inner .var-collapse-item) {
  border-radius: 12px;
  overflow: hidden;
  background: transparent !important;
}

:deep(.settings-collapse-inner .var-collapse-item__header) {
  padding: 14px 20px;
}

:deep(.settings-collapse-inner .var-collapse-item__content) {
  padding: 0 20px 12px;
}

.block-title {
  font-size: 16px;
  font-weight: 700;
  color: var(--color-text);
}

.collapse-title {
  display: flex;
  align-items: center;
  gap: 8px;
}

.openwrt-switch-label {
  display: flex;
  align-items: center;
  gap: 4px;
}

.openwrt-tip {
  margin-top: 6px;
  font-size: 12px;
  color: var(--color-text-secondary, var(--color-on-surface-variant));
  line-height: 1.5;
}

.openwrt-warning {
  margin-top: 4px;
  font-size: 12px;
  color: var(--color-warning, #f59e0b);
  line-height: 1.5;
  word-break: break-word;
}

.openwrt-error {
  margin-top: 8px;
  font-size: 12px;
  color: var(--color-danger, #ef4444);
  line-height: 1.5;
  word-break: break-word;
}

.openwrt-managed {
  margin-top: 10px;
}

.openwrt-managed-item {
  margin-top: 4px;
  padding: 8px 10px;
  border-radius: 8px;
  background: var(--color-surface-container);
}

.openwrt-managed-name {
  font-size: 13px;
  font-weight: 600;
  word-break: break-all;
}

.openwrt-managed-meta {
  margin-top: 2px;
  font-size: 12px;
  color: var(--color-text-secondary, var(--color-on-surface-variant));
  word-break: break-all;
}

.mirror-link, .source-link {
  color: var(--color-primary);
  text-decoration: none;
  display: inline-flex;
  align-items: center;
  gap: 4px;
}

.test-link {
  margin-top: 8px;
}

/* 强制 badge 横向显示 */
:deep(.var-badge__content) {
  white-space: nowrap !important;
  min-width: fit-content !important;
}

/* 刷新图标旋转动画 */
.is-spinning {
  animation: spin 1s linear infinite;
}

@keyframes spin {
  from {
    transform: rotate(0deg);
  }
  to {
    transform: rotate(360deg);
  }
}

/* GitHub 加速检测弹窗 */
.mirror-detect {
  min-height: 120px;
}

.mirror-detect__loading {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 16px;
  padding: 24px 0;
}

.mirror-detect__tip {
  font-size: 13px;
  color: var(--color-text-secondary);
  text-align: center;
  padding: 16px 0;
}

.mirror-detect__list {
  display: flex;
  flex-direction: column;
  max-height: min(320px, 45vh);
  overflow-y: auto;
}

.mirror-detect__item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 10px 0;
  font-size: 13px;
  border-bottom: 1px solid var(--color-outline-variant);
}

.mirror-detect__item:last-child {
  border-bottom: none;
}

.mirror-detect__url {
  flex: 1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--color-text);
}

.mirror-detect__delay {
  flex: 0 0 auto;
  font-weight: 700;
  color: var(--color-success);
}

.mirror-detect__delay.is-slow {
  color: var(--color-warning);
}

:deep(.var-cell__description) {
  margin-top: 4px;
}

/* 内核版本管理样式 */
.kernel-actions {
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding: 0 16px 16px;
}

.version-select {
  width: 100%;
}

.action-buttons {
  display: flex;
  gap: 12px;
  justify-content: flex-end;
}

/* 主题选项样式 */
.theme-options {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 12px;
  padding-bottom: 16px;
  margin-bottom: 16px;
  border-bottom: 1px solid rgba(var(--color-outline-variant-rgb), 0.55);
}

.theme-option {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
  padding: 12px 8px;
  border-radius: 20px;
  border: 2px solid var(--color-outline);
  cursor: pointer;
  transition: all 0.2s ease;
  text-align: center;
  color: var(--color-text);
}

.theme-option:hover {
  border-color: var(--color-primary);
  background: var(--color-surface-container);
  cursor: pointer;
}

.theme-option:focus-visible {
  outline: 2px solid var(--color-primary);
  outline-offset: 2px;
}

.theme-option.active {
  border-color: var(--color-primary);
  background: var(--color-primary-container);
  color: var(--color-on-primary-container);
}

.theme-option span {
  font-size: 14px;
  font-weight: 500;
}

/* 主题色选择 */
.accent-options {
  display: flex;
  flex: 0 0 auto;
  align-items: center;
  justify-content: flex-end;
  flex-wrap: wrap;
  gap: 10px;
}

.accent-option {
  position: relative;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  padding: 0;
  border: none;
  border-radius: 50%;
  background: var(--accent-preview);
  color: var(--accent-preview-on);
  cursor: pointer;
  box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.18);
  transition: transform 0.15s ease, box-shadow 0.15s ease;
}

.accent-option:hover {
  transform: scale(1.08);
}

.accent-option.active {
  box-shadow:
    0 0 0 2px var(--color-surface-container-low),
    0 0 0 4px var(--accent-preview);
}

.accent-option:focus-visible {
  outline: 2px solid var(--color-primary);
  outline-offset: 4px;
}

.accent-option :deep(.var-icon) {
  color: var(--accent-preview-on);
}

/* 自定义入口：未选中时显示彩色环 + 调色盘图标，选中后显示当前自定义色 */
.accent-option--custom {
  background: conic-gradient(
    from 0deg,
    #ef4444,
    #f59e0b,
    #10b981,
    #3b82f6,
    #8b5cf6,
    #ec4899,
    #ef4444
  );
  color: #ffffff;
}

/* 选中自定义色时保留彩色环和调色盘图标，仅用外圈显示当前自定义配色 */
.accent-option--custom.active {
  background: conic-gradient(
    from 0deg,
    #ef4444,
    #f59e0b,
    #10b981,
    #3b82f6,
    #8b5cf6,
    #ec4899,
    #ef4444
  );
  color: #ffffff;
}

.accent-option--custom :deep(.var-icon) {
  color: currentColor;
}

/* 设置行样式 */
.setting-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 14px 0;
  gap: 6px;
  min-height: 60px;
  box-sizing: border-box;
  border-bottom: 1px solid rgba(var(--color-outline-variant-rgb), 0.55);
  flex-wrap: wrap;
  --field-decorator-outlined-small-margin-top: 4px;
  --field-decorator-outlined-small-margin-bottom: 4px;
}

.setting-row :deep(.var-button) {
  height: 32px;
}

.setting-row:last-child {
  border-bottom: none;
}

.version-info-block {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.version-value {
  font-size: 12px;
  font-weight: 400;
  color: var(--color-text-secondary);
}

.version-value--loading {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}

.setting-label {
  font-size: 13px;
  font-weight: 500;
  color: var(--color-text);
  flex: 1;
  min-width: 60px;
}

.setting-select {
  flex: 0 1 200px;
  min-width: 140px;
}

.setting-select :deep(.var-select__select) .var-chip {
  background: var(--color-primary-container) !important;
  color: var(--color-on-primary-container) !important;
}

.setting-input-group {
  flex: 0 1 200px;
  min-width: 140px;
  display: flex;
  align-items: center;
  gap: 8px;
}

.setting-input-group .visit-url-input {
  flex: 1;
}

/* 应用更新提醒档位（进阶式：关闭 → 稳定版 → 预发版） */
.notify-level-wrap {
  display: inline-flex;
  align-items: center;
  flex: 0 0 auto;
}

.notify-level__item {
  position: relative;
}

/* 分段按钮保存中：和普通按钮 loading 一致，隐藏文字并在按钮中心显示转圈 */
.notify-level__item.is-loading .notify-level__label {
  visibility: hidden;
}

.notify-level__spinner {
  position: absolute;
  top: 50%;
  left: 50%;
  width: 12px;
  height: 12px;
  margin: -6px 0 0 -6px;
  border: 2px solid currentColor;
  border-top-color: transparent;
  border-radius: 50%;
  opacity: 0.8;
  animation: notify-level-spin 0.7s linear infinite;
  pointer-events: none;
}

@keyframes notify-level-spin {
  to {
    transform: rotate(360deg);
  }
}

@media (prefers-reduced-motion: reduce) {
  .notify-level__spinner {
    animation-duration: 1.5s;
  }
}

.notify-level__item:disabled {
  cursor: wait;
}

.notify-level {
  display: inline-flex;
  flex: 0 0 auto;
  gap: 2px;
  padding: 3px;
  border-radius: 10px;
  background: var(--color-surface-container-high);
  box-shadow: inset 0 1px 2px rgba(15, 23, 42, 0.06);
}

.notify-level__item {
  border: none;
  background: transparent;
  color: var(--color-on-surface-variant);
  font-family: inherit;
  font-size: 12px;
  font-weight: 500;
  line-height: 1;
  padding: 7px 10px;
  border-radius: 8px;
  cursor: pointer;
  white-space: nowrap;
  transition: background-color 0.18s ease, color 0.18s ease, box-shadow 0.18s ease;
}

.notify-level__item:hover {
  color: var(--color-on-surface);
}

.notify-level__item.active {
  background: var(--color-primary);
  color: var(--color-on-primary);
  box-shadow: none;
}

.notify-level__item:focus-visible {
  outline: 2px solid var(--color-primary);
  outline-offset: 2px;
}


.setting-actions {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 12px;
  margin-left: auto;
}

/* 访问鉴权样式 */
.auth-label-group {
  display: flex;
  align-items: center;
  gap: 8px;
}

.auth-label-group .setting-label {
  flex: 0 0 auto;
  min-width: 0;
}

.auth-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.auth-tip {
  font-size: 12px;
  font-weight: 400;
  color: var(--color-text-secondary);
  white-space: normal;
  line-height: 1.6;
}

.help-icon {
  color: var(--color-primary);
  cursor: pointer;
  margin-left: 1px;
  transition: color 0.2s;
}

.help-icon:hover {
  color: var(--color-info);
}

.access-password-form {
  display: flex;
  flex-direction: column;
  gap: 16px;
  padding: 8px 15px;
}

.access-password-form .auth-tip {
  margin: 0;
}

.access-password-form__forgot {
  font-size: 13px;
  color: var(--color-primary);
  cursor: pointer;
  align-self: flex-end;
}

.eye-icon {
  cursor: pointer;
  opacity: 0.54;
}

/* 关于部分样式 */
.about-version-card {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 16px;
  margin-bottom: 16px;
}

.version-main {
  display: flex;
  align-items: center;
  gap: 12px;
}

/* 关于页 logo：跟随主题色，点击进入隐藏入口 */
.about-logo {
  cursor: pointer;
}

.version-name {
  font-size: 16px;
  font-weight: 500;
  color: var(--color-on-primary-container);
}

.version-actions {
  display: flex;
  align-items: center;
  gap: 12px;
}

.about-section {
  margin-bottom: 10px;
  padding-bottom: 10px;
  border-bottom: 1px solid rgba(var(--color-outline-variant-rgb), 0.55);
}

.about-section:last-child {
  margin-bottom: 0;
  padding-bottom: 0;
  border-bottom: none;
}

/*.about-title {*/
/*  font-size: 13px;*/
/*  font-weight: 700;*/
/*  color: var(--color-text-secondary);*/
/*  margin-bottom: 8px;*/
/*}*/

.about-content {
  font-size: 14px;
  color: var(--color-text);
  line-height: 1.6;
}

.about-content p {
  margin: 4px 0;
}

.about-stats {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  margin-top: 8px;
}

.shield-badge {
  display: inline-flex;
  align-items: center;
  border-radius: 6px;
  overflow: hidden;
  font-size: 12px;
  line-height: 20px;
  font-family: var(--font-sans);
  text-decoration: none;
  cursor: pointer;
  transition: opacity 0.2s;
}

.shield-badge:hover {
  opacity: 0.85;
}

.badge-label {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 0 8px;
  background: #555;
  color: #fff;
}

.badge-value {
  padding: 0 8px;
  background: #007ec6;
  color: #fff;
  font-variant-numeric: tabular-nums;
}

/*.path-code {*/
/*  display: inline-block;*/
/*  padding: 8px 12px;*/
/*  background: var(--color-surface);*/
/*  border-radius: 8px;*/
/*  font-family: monospace;*/
/*  font-size: 13px;*/
/*  color: var(--color-text-secondary);*/
/*  word-break: break-all;*/
/*  max-width: 100%;*/
/*}*/

/*.stats-row {*/
/*  display: flex;*/
/*  flex-wrap: wrap;*/
/*  gap: 12px;*/
/*  align-items: center;*/
/*}*/

/*.version-row {*/
/*  display: flex;*/
/*  align-items: center;*/
/*  justify-content: space-between;*/
/*  padding: 6px 0;*/
/*}*/

/* 移动端响应式 */
@media (max-width: 767px) {
  .settings-page {
    padding: var(--page-gutter);
    padding-bottom: calc(64px + var(--safe-area-inset-bottom, 0px) + 16px);
  }

  /* 移动端卡片减负：统一圆角、弱化阴影，内部间距走密度 token */
  .settings-section-panel {
    border-radius: var(--mobile-card-radius, 16px);
    box-shadow: none;
  }

  /* 暗色模式去掉阴影后补一层很淡的边框，保持卡片与画布的层次 */
  html.dark .settings-section-panel {
    border: 1px solid rgba(var(--color-outline-variant-rgb), 0.55);
  }

  :deep(.settings-collapse-inner .var-collapse-item__header) {
    padding: 12px var(--mobile-card-pad, 16px);
  }

  :deep(.settings-collapse-inner .var-collapse-item__content) {
    padding: 0 var(--mobile-card-pad, 16px) 12px;
  }

  /* 小屏降低分割线存在感，避免层层横线把页面切碎；行高略收紧 */
  .setting-row {
    min-height: 54px;
    padding: 12px 0;
    border-bottom-color: rgba(var(--color-outline-variant-rgb), 0.35);
  }

  .theme-options {
    padding-bottom: 12px;
    margin-bottom: 12px;
    border-bottom-color: rgba(var(--color-outline-variant-rgb), 0.35);
  }

  /* 主题色行：取消 84px 标签最小宽度，5 个色块（4 预设 + 自定义）保持一行靠右 */
  .accent-row .setting-label {
    min-width: 0;
    flex: 0 0 auto;
    margin-right: auto;
  }

  .accent-options {
    flex-wrap: nowrap;
    gap: 8px;
  }

  .accent-option {
    width: 30px;
    height: 30px;
  }

  /* 小屏收缩右侧控件宽度，避免左侧文案被挤到换行 */
  .setting-select {
    flex: 0 1 46%;
    min-width: 120px;
  }

  .setting-input-group {
    flex: 0 1 46%;
    min-width: 120px;
  }

  .setting-label {
    min-width: 84px;
  }

  .notify-level__item {
    padding: 7px 8px;
  }

  /* 内核版本行：下拉菜单需完整展示版本号/下载量/预发标记，
     纵向堆叠让 select 独占整行宽度 */
  .setting-row--stack {
    flex-direction: column;
    align-items: stretch;
    gap: 8px;
    min-width: 180px;
  }

  .setting-row--stack .setting-label {
    min-width: 0;
  }

  .setting-row--stack .setting-select {
    flex: 1 1 auto;
    width: 100%;
    min-width: 0;
    max-width: none;
  }

  .about-version-card {
    flex-direction: column;
    gap: 8px;
    text-align: center;
  }

  .version-main {
    flex-direction: row;
    flex-wrap: wrap;
    justify-content: center;
  }

  .version-name {
    font-size: 18px;
  }

  .version-actions {
    flex-wrap: wrap;
    justify-content: center;
  }

  /*.stats-row {*/
  /*  flex-direction: column;*/
  /*  align-items: flex-start;*/
  /*}*/

  /*.path-code {*/
  /*  font-size: 12px;*/
  /*  padding: 6px 10px;*/
  /*}*/

  .var-option :deep(.var-cell.var-cell--border) {
    /* 下拉框 左右无边距 */
    padding: 0px 0px 0px 0px !important;
  }
}
</style>
<!-- 全局样式，影响下拉 option -->
<style>
.version-option {
  padding: 0;
}
</style>