<template>
  <div class="config-page">
    <QuickSetupWizard
      v-if="quickSetupOpen"
      :platform="platform"
      :existing-configs="configList"
      :submit-handler="submitQuickSetup"
      @close="closeQuickSetupWizard"
      @view-nodes="goToNodesFromWizard"
    />
    <template v-else>
    <div v-if="isLoadingConfigList" class="config-skeleton">
      <div class="sk-toolbar">
        <div class="sk-pill sk-pill-select"><div class="sk-breathe"></div></div>
        <div class="sk-toolbar-right">
          <div class="sk-pill sk-pill-btn"><div class="sk-breathe"></div></div>
          <div class="sk-pill sk-pill-btn sk-pill-btn-sm"><div class="sk-breathe"></div></div>
        </div>
      </div>
      <div class="sk-content">
        <div class="sk-section" v-for="(section, idx) in skSections" :key="idx" :style="{ animationDelay: `${idx * 0.06}s` }">
          <div class="sk-collapse-title" v-if="section.collapsible">
            <div class="sk-pill sk-pill-icon"><div class="sk-breathe"></div></div>
            <div class="sk-pill sk-pill-title"><div class="sk-breathe"></div></div>
          </div>
          <div class="sk-section-title" v-else>
            <div class="sk-pill sk-pill-title"><div class="sk-breathe"></div></div>
          </div>
          <template v-if="section.inputRow">
            <div class="sk-input-row">
              <div class="sk-field-half">
                <div class="sk-pill sk-pill-label"><div class="sk-breathe"></div></div>
                <div class="sk-pill sk-pill-input"><div class="sk-breathe"></div></div>
              </div>
              <div class="sk-field-half">
                <div class="sk-pill sk-pill-label"><div class="sk-breathe"></div></div>
                <div class="sk-pill sk-pill-input"><div class="sk-breathe"></div></div>
              </div>
            </div>
          </template>
          <template v-if="section.chipSelect">
            <div class="sk-chip-select">
              <div class="sk-pill sk-pill-input sk-pill-chip"><div class="sk-breathe"></div></div>
            </div>
          </template>
          <template v-if="!section.collapsible && section.featureGrid">
            <div class="sk-feature-grid">
              <div class="sk-feature-item" v-for="i in section.featureGrid" :key="i">
                <div class="sk-pill sk-pill-check"><div class="sk-breathe"></div></div>
                <div class="sk-pill sk-pill-feature-label"><div class="sk-breathe"></div></div>
              </div>
            </div>
            <div class="sk-divider"></div>
          </template>
          <template v-if="!section.collapsible && section.inputs && section.inputs.length">
            <div class="sk-input-row" v-for="(row, ri) in section.inputs" :key="ri">
              <div class="sk-field-half" v-for="(col, ci) in row" :key="ci">
                <div class="sk-pill sk-pill-label"><div class="sk-breathe"></div></div>
                <div class="sk-pill sk-pill-input" :class="{ 'sk-pill-select-input': col === 'select' }"><div class="sk-breathe"></div></div>
              </div>
            </div>
          </template>
        </div>
      </div>
    </div>

    <div v-else-if="configList.length === 0" class="empty-state-full">
      <var-icon name="file-document-outline" size="56" color="var(--color-text-disabled)" />
      <p class="empty-title">{{ $t('config.noConfig') }}</p>
      <p class="empty-hint">{{ $t('config.noConfigHint') }}</p>
      <div class="empty-actions">
        <var-button type="primary" size="large" block @click="openQuickSetupWizard" auto-loading class="empty-quick-add">
          <svg-icon type="mdi" :path="mdiShapeSquareRoundedPlus" size="18"></svg-icon>
          {{ $t('config.wizard.start') }}
        </var-button>
        <var-button type="default" size="large" block @click="setupShowMode(2);" auto-loading class="empty-custom-add">
          <var-icon name="plus" size="18" />
          {{ $t('config.normalAdd') }}
        </var-button>
      </div>
    </div>

    <div v-else class="config-else-wrapper">
<!--      工具栏 -->
      <PageToolbar class="config-page-toolbar" :scrolled="toolbarScrolled">
        <template #leading>
          <var-select
            class="config-switcher"
            v-model="selectedConfig"
            :placeholder="$t('config.selectConfig')"
            variant="outlined"
            size="small"
            @change="onConfigSwitch"
          >
            <template #selected>
              <div class="config-option">
                <svg-icon type="mdi" :path="mdiAutorenew" :size="16" :color="currentConfigData.autostart ? 'var(--color-primary)' : 'var(--color-text-disabled)'"></svg-icon>
                <span>{{ truncateText(currentConfigData.name) }}</span>
              </div>
            </template>
            <var-option
              v-for="cfg in configList"
              :key="cfg.profile"
              :label="cfg.name"
              :value="cfg.profile"
            >
              <div class="config-option">
                <svg-icon type="mdi" :path="mdiAutorenew" :size="16" :color="cfg.autostart ? 'var(--color-primary)' : 'var(--color-text-disabled)'"></svg-icon>
                <span>{{ truncateText(cfg.name) }}</span>
              </div>
            </var-option>
          </var-select>
        </template>

        <template #actions v-if="selectedConfig">
          <var-button v-if="showMode !== 0" text class="exit-add-btn" @click="exitAddMode()" :loading="isDeletingConfig">
            <svg-icon type="mdi" :path="mdiArrowLeft" size="18"></svg-icon>
            <span class="exit-add-label">{{ $t('config.exitAdd') }}</span>
          </var-button>
          <var-button
            :type="isConfigDirty ? 'primary' : 'default'"
            size="normal"
            class="save-btn"
            :class="{ 'save-btn-idle': !isConfigDirty }"
            @click="saveConfig"
            auto-loading
          >{{ $t('config.save') }}</var-button>
        </template>

        <template #trailing v-if="selectedConfig && showMode === 0">
          <var-menu
            v-model:show="showMoreMenu"
            trigger="click"
            close-on-click-reference
            placement="bottom-end"
            :offset-y="10"
            :offset-x="isMobile ? 0 : 12"
          >
            <var-button text round class="toolbar-icon-btn" @click="vibrate()">
              <svg-icon type="mdi" :path="mdiDotsHorizontal" size="20" color="var(--color-on-surface)"></svg-icon>
            </var-button>
            <template #menu>
              <div class="more-menu" :class="{ 'more-menu-mobile': isMobile }">
                <div v-for="group in moreMenuGroups" :key="group.id" class="more-menu-group">
                  <!-- 开关行：左图标 + 标签 + 右侧 switch。
                       用真正的 switch 而非按钮，与下方「执行动作」的菜单项区分开；
                       切换后菜单不关闭，便于看到 loading 与状态变化。 -->
                  <div v-if="group.switchRow" class="menu-switch-row">
                    <svg-icon
                      type="mdi"
                      :path="group.switchRow.icon"
                      class="menu-icon"
                      :color="group.switchRow.active ? 'var(--color-primary)' : 'var(--color-text-disabled)'"
                    ></svg-icon>
                    <span class="menu-switch-label">{{ $t(group.switchRow.label) }}</span>
                    <var-switch
                      variant
                      :size="switchSize"
                      :model-value="group.switchRow.active"
                      :loading="group.switchRow.loading"
                      @change="group.switchRow.onChange"
                    />
                  </div>
                  <var-button
                    v-for="item in group.items"
                    :key="item.key"
                    text
                    block
                    class="menu-item-btn"
                    :class="{ 'delete-btn': item.danger }"
                    :loading="item.loading"
                    @click="item.action"
                  >
                    <svg-icon type="mdi" :path="item.icon" class="menu-icon"></svg-icon>
                    <span>{{ $t(item.label) }}</span>
                  </var-button>
                </div>
              </div>
            </template>
          </var-menu>
        </template>
      </PageToolbar>

      <div class="content-area" @scroll="handleContentScroll" v-if="selectedConfig">
        <var-form ref="form">
          <!-- 骨架屏遮罩层：覆盖在内容上方 -->
          <div v-if="isLoadingConfig" class="sk-overlay"></div>
          <var-paper class="config-section merged-section" :elevation="0">
            <!-- 基础设置 -->
            <div class="section-header">
              <div class="section-header-left">
                <svg-icon type="mdi" :path="mdiHomeEdit" width="24" height="24" color="var(--color-primary)" />
                <span class="section-title">{{ $t('config.basicSettings') }}</span>
              </div>
              <div class="section-header-doc">
                <a href="https://easytier.cn/guide/network/configurations.html" target="_blank">
                  <span>{{ $t('config.docLink') }}</span>
                  <var-icon name="share" color="var(--color-primary)" />
                </a>
                <a href="https://deepwiki.com/EasyTier/EasyTier" target="_blank">
                  <span>DeepWiki</span>
                  <svg-icon type="mdi" :path="mdiHeadDotsHorizontalOutline" color="var(--color-primary)" size="20"></svg-icon>
                </a>
              </div>
            </div>

              <div class="input-row">
                <var-cell>
                  <var-input
                    v-model="config.network_identity.network_name"
                    :placeholder="$t('config.networkName')"
                    size="small"
                    :rules="[validateNetworkNameInput]"
                    variant="outlined"
                  >
                    <template #prepend-icon>
                      <svg-icon type="mdi" :path="mdilAccount"></svg-icon>
                    </template>
                    <template #label>{{ $t('config.networkName') }}</template>
                  </var-input>
                </var-cell>
                <var-cell id="check-target-basicSecret">
                  <var-input
                    v-model="config.network_identity.network_secret"
                    :placeholder="$t('config.networkSecret')"
                    :type="showPassword ? 'text' : 'password'"
                    :rules="[validateNetworkSecretInput]"
                    size="small"
                    variant="outlined"
                  >
                    <template #prepend-icon>
                      <svg-icon type="mdi" :path="mdilLock" />
                    </template>
                    <template #label>{{ $t('config.networkSecret') }}</template>
                    <template #append-icon>
                      <svg-icon
                        type="mdi"
                        :path="showPassword ? mdiEyeOff : mdiEye"
                        width="18"
                        height="18"
                        @click="showPassword = !showPassword"
                        class="eye-icon"
                        size="8"
                      />
                    </template>
                  </var-input>
                </var-cell>
              </div>

              <var-cell class="peer-cell" id="check-target-basicPeers">
                <div class="peer-cell-header">
                  <div class="section-subtitle">
                    {{ $t('config.initialPeers') }}
                    <var-icon name="information-outline" size="12pt" @click="showPublicPeerTip = true" color="var(--color-primary)" class="help-icon" />
                  </div>
                </div>
                
                <var-select
                  variant="outlined"
                  size="small"
                  v-model="config.peer"
                  multiple
                  :placeholder="$t('config.nodeCountHint', { count: config.peer.length })"
                  :chip="true"
                  class="peer-select"
                  @focus="onSelectFocus('peer')"
                >
                  <!-- 已选节点：用自定义插槽 + JS 截断，而不是依赖 CSS ellipsis。
                       原因：Varlet 的 chip 嵌套 (select > label > chips > chip > text)
                       每层都是 flex 子项且默认 min-width:auto，逐层撑破后只能被
                       外层 overflow:hidden 硬切——文本溢出边框、删除按钮被挤出。
                       试过给每层补 min-width:0，在移动端仍不生效（chip 固定 height
                       且内部非 flex 布局，text-overflow 无法作用）。
                       JS 截断最直接：字符串变短，宽度自然受控，100% 可预期。
                       完整 URI 见下拉列表与 title。 -->
                  <template #selected>
                    <div v-if="config.peer.length" class="peer-selected">
                      <template v-if="!isMobile">
                        <var-chip
                          v-for="uri in config.peer"
                          :key="uri"
                          size="small"
                          closeable
                          class="peer-selected-chip"
                          :title="uri"
                          :on-close="() => removePeer(uri)"
                        >{{ ellipsisPeerUri(uri) }}</var-chip>
                      </template>
                      <template v-else>
                        <var-chip
                          size="small"
                          closeable
                          class="peer-selected-chip"
                          :title="config.peer[0]"
                          :on-close="() => removePeer(config.peer[0])"
                        >{{ ellipsisPeerUri(config.peer[0]) }}</var-chip>
                        <span
                          v-if="config.peer.length > 1"
                          class="peer-more-count"
                          :title="config.peer.slice(1).join('\n')"
                        >+{{ config.peer.length - 1 }}</span>
                      </template>
                    </div>
                  </template>
                  <template #default>
                    <div class="peer-custom-input" :key="selectInputRenderKey.peer">
                      <svg-icon type="mdi" :path="mdiDraw" color="var(--color-primary)" size="20" />
                      <var-input 
                        :placeholder="$t('config.customNodePlaceholder')" 
                        size="small" 
                        v-model="customPeer" 
                        class="peer-custom-field"
                      />
                      <var-button type="primary" size="small" @click="addPeer">{{ $t('config.add') }}</var-button>
                    </div>
                    
                    <div class="peer-options-list">
                      <var-option
                        v-for="peer in publicPeerOptions"
                        :key="peer.uri"
                        :value="peer.uri"
                        :label="peer.uri"
                        class="peer-option-wrapper"
                      >
                      <var-cell>
                        <template #title>
                          {{ peer.hostname || peer.uri }}
                        </template>
                        <template #description>
                          <div class="peer-info">
                            <div class="peer-sub-uri">
                              <!-- <span class="status-dot" v-if="peer.status in [1]" :class="peer.status == 1 ? 'status-online' : 'status-offline'"></span> -->
                              {{ peer.uri }}
                            </div>
                            <div class="peer-tags">
                              <span class="peer-tag latency-tag" :class="peer.latency < 500 ? (peer.latency < 100 ? 'latency-good' : 'latency-normal') : 'latency-bad'"  
                                v-if="peer.latency > 0">
                                {{ peer.latency }}ms
                              </span>
                              <span class="peer-tag unavailable-tag" v-if="peer.status === 0">✕</span>
                              <span class="peer-tag relay-tag" v-if="peer.relay == 1">{{ $t('config.relay') }}</span>
                              <span class="peer-tag dynamic-tag" v-if="peer.dynamic">{{ $t('config.dynamic') }}</span>
                              <span style="font-size: 12px; color: var(--color-primary);">{{ peer.hostname || '' }}</span>
                            </div>
                          </div>
                        </template>
                        <!-- <template #extra>
                          <div class="status-dot" v-if="peer.status in [0, 1]" :class="peer.status == 1 ? 'status-online' : 'status-offline'"></div>
                        </template> -->
                      </var-cell>
                      </var-option>
                    </div>
                  </template>
                  <template #append-icon>
                    <var-icon 
                      name="refresh" 
                      :class="{ 'is-spinning': isRefreshingPublicPeerOptions }"
                      color="var(--color-primary)"
                      @click.stop="refreshPublicPeerOptions(true, true)"
                    />
                  </template>
                </var-select>
              </var-cell>
          </var-paper>

          <!-- 本机信息 -->
          <var-paper :elevation="0" class="config-section-panel">
            <var-collapse v-model="advancedOpen" class="panel-section-inner">
              <var-collapse-item name="hostInfo">
              <template #title>
                <div class="collapse-title">
                  <svg-icon type="mdi" :path="mdiMonitor" width="24" height="24" color="var(--color-primary)" />
                  <span class="section-title">{{ $t('config.hostInfo') }}</span>
                </div>
              </template>
                <div class="flags-content" :key="'hostInfo-' + selectedConfig + '-' + advancedRenderKeys.hostInfo">
                  <div class="feature-section subgroup-block">
                    <div class="section-subtitle">{{ $t('config.group.hostIdentity') }}</div>
                    <div class="input-row">
                      <div class="input-section">
                        <help-tip trigger="hover" :content="$t('config.hostnameHint')">
                          <div class="section-subtitle">{{ $t('config.hostname') }}
                            <var-icon name="help-circle-outline" size="16" class="help-icon" />
                          </div>
                        </help-tip>
                        <var-input v-model="config.hostname" :placeholder="$t('config.hostnamePlaceholder')" variant="outlined" size="small" />
                      </div>
                      <div class="input-section">
                        <help-tip trigger="hover" :content="$t('config.virtualIpv4Hint')">
                          <div class="section-subtitle">{{ $t('config.virtualIpv4') }}
                            <var-icon name="help-circle-outline" size="16" class="help-icon" />
                          </div>
                        </help-tip>
                        <var-input v-model="config.ipv4" :placeholder="$t('config.virtualIpv4Placeholder')" variant="outlined" size="small" />
                      </div>
                    </div>
                  </div>
                  <var-divider />

                  <div class="feature-section subgroup-block">
                    <div class="section-subtitle">{{ $t('config.group.virtualNic') }}</div>
                    <div class="feature-grid">
                      <div
                        v-for="feature in virtualNicSwitches"
                        :key="feature.key"
                        class="feature-item"
                      >
                        <var-checkbox v-model="config.flags[feature.key]" :disabled="isFeatureDisabled(feature.key)">
                          {{ $t(feature.label) }}
                        </var-checkbox>
                        <help-tip v-if="feature.tooltip" trigger="hover" :content="$t(feature.tooltip)">
                          <var-icon name="help-circle-outline" size="16" class="help-icon" />
                        </help-tip>
                      </div>
                    </div>
                    <div class="input-row">
                      <div class="input-section">
                        <help-tip trigger="hover" :content="$t('config.tunNameHint')">
                          <div class="section-subtitle">{{ $t('config.tunName') }}
                            <var-icon name="help-circle-outline" size="16" class="help-icon" />
                          </div>
                        </help-tip>
                        <var-input v-model="config.flags.dev_name" :placeholder="$t('config.tunNamePlaceholder')" variant="outlined" size="small" :disabled="config.flags.no_tun" />
                      </div>
                      <div class="input-section">
                        <help-tip trigger="hover" :content="$t('config.tunMtuHint')">
                          <div class="section-subtitle">{{ $t('config.tunMtu') }}
                            <var-icon name="help-circle-outline" size="16" class="help-icon" />
                          </div>
                        </help-tip>
                        <var-input
                          v-model="mtuStr"
                          type="number"
                          :rules="validateMtuInput"
                          :placeholder="$t('config.tunMtuPlaceholder')"
                          variant="outlined"
                          size="small"
                          :disabled="config.flags.no_tun"
                        />
                        <div class="field-hint">{{ $t('config.effectiveMtuHint', { mtu: effectiveMtu }) }}</div>
                      </div>
                    </div>
                  </div>
                  <var-divider />

                  <div class="feature-section subgroup-block" id="check-target-ipv6">
                    <div class="section-subtitle">{{ $t('config.group.ipv6') }}</div>
                    <div class="feature-grid">
                      <div
                        v-for="feature in ipv6EnableSwitches"
                        :key="feature.key"
                        class="feature-item"
                      >
                        <var-checkbox v-model="config.flags[feature.key]" :disabled="isFeatureDisabled(feature.key)">
                          {{ $t(feature.label) }}
                        </var-checkbox>
                        <help-tip v-if="feature.tooltip" trigger="hover" :content="$t(feature.tooltip)">
                          <var-icon name="help-circle-outline" size="16" class="help-icon" />
                        </help-tip>
                      </div>
                      <div class="feature-item">
                        <var-checkbox v-model="config.ipv6_public_addr_provider" :disabled="!config.flags.enable_ipv6">
                          {{ $t('config.flags.ipv6_public_addr_provider.label') }}
                        </var-checkbox>
                        <help-tip trigger="hover" :content="$t('config.flags.ipv6_public_addr_provider.tooltip')">
                          <var-icon name="help-circle-outline" size="16" class="help-icon" />
                        </help-tip>
                      </div>
                      <div class="feature-item">
                        <var-checkbox v-model="config.ipv6_public_addr_auto" :disabled="!config.flags.enable_ipv6">
                          {{ $t('config.flags.ipv6_public_addr_auto.label') }}
                        </var-checkbox>
                        <help-tip trigger="hover" :content="$t('config.flags.ipv6_public_addr_auto.tooltip')">
                          <var-icon name="help-circle-outline" size="16" class="help-icon" />
                        </help-tip>
                      </div>
                    </div>
                    <div class="input-row single-column">
                      <div class="input-section">
                        <help-tip trigger="hover" :content="$t('config.ipv6PublicAddrPrefixHint')">
                          <div class="section-subtitle">{{ $t('config.ipv6PublicAddrPrefix') }}
                            <var-icon name="help-circle-outline" size="16" class="help-icon" />
                          </div>
                        </help-tip>
                        <var-input v-model="config.ipv6_public_addr_prefix" :placeholder="$t('config.ipv6PublicAddrPrefixPlaceholder')" variant="outlined" size="small" :disabled="!config.flags.enable_ipv6 || !config.ipv6_public_addr_provider" />
                      </div>
                    </div>
                  </div>
              </div>
            </var-collapse-item>
          </var-collapse>
        </var-paper>

          <!-- 连接方式 -->
          <var-paper :elevation="0" class="config-section-panel">
            <var-collapse v-model="advancedOpen" class="panel-section-inner">
              <var-collapse-item name="connection">
              <template #title>
                <div class="collapse-title">
                  <svg-icon type="mdi" :path="mdiLanConnect" width="24" height="24" color="var(--color-primary)" />
                  <span class="section-title">{{ $t('config.connectionMethod') }}</span>
                </div>
              </template>
                <div class="flags-content" :key="'connection-' + selectedConfig + '-' + advancedRenderKeys.connection">
                  <div class="feature-section subgroup-block">
                    <div class="section-subtitle">{{ $t('config.group.basicConnection') }}</div>
                    <div class="input-row">
                      <div class="input-section">
                        <div class="section-subtitle">{{ $t('config.defaultProtocol') }}</div>
                        <var-select
                          v-model="config.flags.default_protocol"
                          :placeholder="$t('config.defaultProtocol')"
                          variant="outlined"
                          :chip="true"
                          size="small"
                        >
                          <var-option v-for="(e, index) in defaultProtocolList" :key="index" :label="e.label" :value="e.value" />
                        </var-select>
                      </div>
                      <div class="input-section">
                        <div class="section-subtitle">{{ $t('config.listeners') }}
                          <help-tip trigger="hover" :content="$t('config.listenersHint')">
                              <var-icon name="help-circle-outline" size="16" class="help-icon" />
                          </help-tip>
                        </div>
                        <var-select
                          v-model="config.listeners"
                          multiple
                          :placeholder="$t('config.listenersCount', { n: config.listeners.length })"
                          variant="outlined"
                          :chip="true"
                          size="small"
                          @focus="onSelectFocus('listener')"
                        >
                          <var-cell :key="selectInputRenderKey.listener">
                            <template #icon>
                              <svg-icon type="mdi" :path="mdiDraw" color="var(--color-primary)" />
                            </template>
                            <template #description>
                              <var-input :placeholder="$t('config.customListenerPlaceholder')" size="small" v-model="customListener" blur-color="var(--color-primary)" />
                            </template>
                            <template #extra>
                              <var-button type="primary" size="small" @click="addListener">{{ $t('config.addListener') }}</var-button>
                            </template>
                          </var-cell>
                          <var-option v-for="(e, index) in listenerOptions" :key="index" :label="e" :value="e" />
                        </var-select>
                      </div>
                    </div>
                    <div class="feature-grid">
                      <div
                        v-for="feature in basicConnectionSwitches"
                        :key="feature.key"
                        class="feature-item"
                      >
                        <var-checkbox v-model="config.flags[feature.key]" :disabled="isFeatureDisabled(feature.key)">
                          {{ $t(feature.label) }}
                        </var-checkbox>
                        <help-tip v-if="feature.tooltip" trigger="hover" :content="$t(feature.tooltip)">
                          <var-icon name="help-circle-outline" size="16" class="help-icon" />
                        </help-tip>
                      </div>
                    </div>
                  </div>
                  <var-divider />

                  <div class="feature-section" id="check-target-p2pPolicy">
                    <div class="section-subtitle">{{ $t('config.group.p2pPolicy') }}</div>
                    <div class="feature-grid">
                      <div
                        v-for="feature in p2pSwitches"
                        :key="feature.key"
                        class="feature-item"
                      >
                        <var-checkbox v-model="config.flags[feature.key]" :disabled="isFeatureDisabled(feature.key)">
                          {{ $t(feature.label) }}
                        </var-checkbox>
                        <help-tip v-if="feature.tooltip" trigger="hover" :content="$t(feature.tooltip)">
                          <var-icon name="help-circle-outline" size="16" class="help-icon" />
                        </help-tip>
                      </div>
                    </div>
                  </div>
                  <var-divider />

                  <div class="feature-section" id="check-target-natTraversal">
                    <div class="section-subtitle">{{ $t('config.group.natTraversal') }}</div>
                    <div class="feature-grid">
                      <div
                        v-for="feature in natSwitches"
                        :key="feature.key"
                        class="feature-item"
                      >
                        <var-checkbox v-model="config.flags[feature.key]" :disabled="isFeatureDisabled(feature.key)">
                          {{ $t(feature.label) }}
                        </var-checkbox>
                        <help-tip v-if="feature.tooltip" trigger="hover" :content="$t(feature.tooltip)">
                          <var-icon name="help-circle-outline" size="16" class="help-icon" />
                        </help-tip>
                      </div>
                    </div>
                  </div>
                  <var-divider />

                  <div class="feature-section" id="check-target-lanDiscovery">
                    <div class="section-subtitle">{{ $t('config.group.lanDiscovery') }}</div>
                    <div class="feature-grid">
                      <div
                        v-for="feature in lanDiscoverySwitches"
                        :key="feature.key"
                        class="feature-item"
                      >
                        <var-checkbox v-model="config.flags[feature.key]" :disabled="isFeatureDisabled(feature.key)">
                          {{ $t(feature.label) }}
                        </var-checkbox>
                        <help-tip v-if="feature.tooltip" trigger="hover" :content="$t(feature.tooltip)">
                          <var-icon name="help-circle-outline" size="16" class="help-icon" />
                        </help-tip>
                      </div>
                    </div>
                  </div>
                  <var-divider />

                  <div class="feature-section" id="check-target-connectionProxy">
                    <div class="section-subtitle">{{ $t('config.connectionProxy') }}</div>
                    <div class="feature-grid">
                      <div
                        v-for="feature in connectionProxySwitches"
                        :key="feature.key"
                        class="feature-item"
                      >
                        <var-checkbox v-model="config.flags[feature.key]" :disabled="isFeatureDisabled(feature.key)">
                          {{ $t(feature.label) }}
                        </var-checkbox>
                        <help-tip v-if="feature.tooltip" trigger="hover" :content="$t(feature.tooltip)">
                          <var-icon name="help-circle-outline" size="16" class="help-icon" />
                        </help-tip>
                      </div>
                    </div>
                  </div>
                  <var-divider />

                  <div class="feature-section" id="check-target-udpFec">
                    <div class="section-subtitle udp-fec-title">
                      <span>{{ $t('config.udpFec') }}</span>
                      <var-chip class="udp-fec-chip" size="mini">{{ $t('config.experimental') }}</var-chip>
                    </div>
                    <div class="feature-grid">
                      <div
                        v-for="feature in udpFecSwitches"
                        :key="feature.key"
                        class="feature-item"
                      >
                        <var-checkbox v-model="config.flags[feature.key]" :disabled="isFeatureDisabled(feature.key)">
                          {{ $t(feature.label) }}
                        </var-checkbox>
                        <help-tip v-if="feature.tooltip" trigger="hover" :content="$t(feature.tooltip)">
                          <var-icon name="help-circle-outline" size="16" class="help-icon" />
                        </help-tip>
                      </div>
                    </div>
                  </div>
              </div>
            </var-collapse-item>
          </var-collapse>
          </var-paper>

          <!-- OpenWrt 网络集成 -->
          <var-paper v-if="openwrtAvailable" :elevation="0" class="config-section-panel">
            <var-collapse v-model="advancedOpen" class="panel-section-inner">
              <var-collapse-item name="openwrt">
                <template #title>
                  <div class="collapse-title">
                    <svg-icon type="mdi" :path="mdiRouterNetwork" width="24" height="24" color="var(--color-primary)" />
                    <span class="section-title">{{ $t('config.openwrt.title') }}</span>
                  </div>
                </template>
                <div class="flags-content">
                  <div class="feature-section subgroup-block">
                    <div class="section-subtitle">{{ $t('config.openwrt.accessControl') }}</div>
                    <p class="openwrt-hint">{{ $t('config.openwrt.accessHint') }}</p>
                    <div v-if="!openwrtEnabled" class="openwrt-warning">{{ $t('config.openwrt.masterDisabled') }}</div>
                    <div class="openwrt-access-list">
                      <div v-for="item in openwrtAccessItems" :key="item.key" class="openwrt-access-row">
                        <div class="openwrt-access-label">
                          <span>{{ $t(item.label) }}</span>
                          <help-tip trigger="hover" :content="$t(item.hint)">
                            <var-icon name="help-circle-outline" size="16" class="help-icon" />
                          </help-tip>
                          <var-chip v-if="item.risk" class="openwrt-risk-chip" type="warning" size="mini">{{ $t('config.openwrt.risk') }}</var-chip>
                        </div>
                        <var-switch
                          variant
                          :size="switchSize"
                          v-model="openwrtAccess[item.key]"
                          :loading="!!openwrtAccessSaving[item.key]"
                          :disabled="!openwrtEnabled || !!openwrtAccessSaving[item.key]"
                          @change="(val) => toggleOpenwrtAccess(item.key, val)"
                        />
                      </div>
                    </div>
                    <var-divider />
                    <div class="feature-section">
                      <div class="section-subtitle">{{ $t('config.openwrt.tunDevice') }}</div>
                      <p class="openwrt-hint">{{ $t('config.openwrt.tunDeviceHint') }}</p>
                      <div v-if="currentOpenwrtDevice" class="field-hint">{{ $t('config.openwrt.managedDevice', { device: currentOpenwrtDevice }) }}</div>
                      <div v-if="config.flags.no_tun" class="openwrt-warning">{{ $t('config.openwrt.noTunWarning') }}</div>
                    </div>
                  </div>
                </div>
              </var-collapse-item>
            </var-collapse>
          </var-paper>

          <!-- 性能安全 -->
          <var-paper :elevation="0" class="config-section-panel">
            <var-collapse v-model="advancedOpen" class="panel-section-inner">
              <var-collapse-item name="performance">
              <template #title>
                <div class="collapse-title">
                  <svg-icon type="mdi" :path="mdiTuneVariant" width="24" height="24" color="var(--color-primary)" />
                  <span class="section-title">{{ $t('config.performanceSecurity') }}</span>
                </div>
              </template>
                <div class="flags-content" :key="'performance-' + selectedConfig + '-' + advancedRenderKeys.performance">
                  <div class="feature-section subgroup-block" id="check-target-performance">
                    <div class="section-subtitle">{{ $t('config.group.performance') }}</div>
                    <div class="feature-grid">
                      <div
                        v-for="feature in performanceSwitches"
                        :key="feature.key"
                        class="feature-item"
                      >
                        <var-checkbox v-model="config.flags[feature.key]" :disabled="isFeatureDisabled(feature.key)">
                          {{ $t(feature.label) }}
                        </var-checkbox>
                        <help-tip v-if="feature.tooltip" trigger="hover" :content="$t(feature.tooltip)">
                          <var-icon name="help-circle-outline" size="16" class="help-icon" />
                        </help-tip>
                      </div>
                    </div>
                    <div class="input-row">
                      <div class="input-section">
                        <help-tip trigger="hover" :content="$t('config.workerCountHint')">
                          <div class="section-subtitle">{{ $t('config.workerCount') }}
                            <var-icon name="help-circle-outline" size="16" class="help-icon" />
                          </div>
                        </help-tip>
                        <var-input
                          v-model="multiThreadCountStr"
                          :placeholder="$t('config.workerCountPlaceholder')"
                          variant="outlined"
                          type="number"
                          :rules="(v) => (v === '' || v >= 2) || $t('config.workerCountError')"
                          size="small"
                          :disabled="!config.flags.multi_thread"
                        />
                      </div>
                      <div class="input-section">
                        <help-tip trigger="hover" :content="$t('config.compressionHint')">
                          <div class="section-subtitle">{{ $t('config.compression') }}
                            <var-icon name="help-circle-outline" size="16" class="help-icon" />
                          </div>
                        </help-tip>
                        <var-select
                          v-model="config.flags.data_compress_algo"
                          :placeholder="$t('config.compressionPlaceholder')"
                          variant="outlined"
                          :chip="true"
                          size="small"
                        >
                          <var-option v-for="(e, index) in compressionOptions" :key="index" :label="e.label" :value="e.value" />
                        </var-select>
                      </div>
                    </div>
                    <div class="input-row single-column">
                      <div class="input-section">
                        <help-tip trigger="hover" :content="$t('config.rateLimitRxHint')">
                          <div class="section-subtitle">{{ $t('config.rateLimitRx') }}
                            <var-icon name="help-circle-outline" size="16" class="help-icon" />
                          </div>
                        </help-tip>
                        <var-input
                          v-model="config.flags.instance_recv_bps_limit"
                          :placeholder="$t('config.rateLimitRxPlaceholder')"
                          variant="outlined"
                          type="number"
                          size="small"
                        />
                      </div>
                    </div>
                  </div>
                  <var-divider />

                  <div class="feature-section subgroup-block" id="check-target-security">
                    <div class="section-subtitle">{{ $t('config.group.security') }}</div>
                    <div class="feature-grid">
                      <div
                        v-for="feature in securitySwitches"
                        :key="feature.key"
                        class="feature-item"
                      >
                        <var-checkbox v-model="config.flags[feature.key]" :disabled="isFeatureDisabled(feature.key)">
                          {{ $t(feature.label) }}
                        </var-checkbox>
                        <help-tip v-if="feature.tooltip" trigger="hover" :content="$t(feature.tooltip)">
                          <var-icon name="help-circle-outline" size="16" class="help-icon" />
                        </help-tip>
                      </div>
                    </div>
                    <div class="input-row single-column">
                      <div class="input-section">
                        <help-tip trigger="hover" :content="$t('config.cipherHint')">
                          <div class="section-subtitle">{{ $t('config.cipher') }}
                            <var-icon name="help-circle-outline" size="16" class="help-icon" />
                          </div>
                        </help-tip>
                        <var-select
                          v-model="config.flags.encryption_algorithm"
                          :placeholder="$t('config.cipherPlaceholder')"
                          variant="outlined"
                          :chip="true"
                          size="small"
                          :line="true"
                          :disabled="!config.flags.enable_encryption"
                        >
                          <var-option v-for="(e, index) in encryptionAlgorithmList" :key="index" :label="e" :value="e" />
                        </var-select>
                      </div>
                    </div>
                  </div>
              </div>
            </var-collapse-item>
          </var-collapse>
          </var-paper>

          <!-- 代理与转发 -->
          <var-paper :elevation="0" class="config-section-panel">
            <var-collapse v-model="forwardOpen" class="panel-section-inner">
              <var-collapse-item name="forward">
                <template #title>
                  <div class="collapse-title">
                    <svg-icon type="mdi" :path="mdiRouterNetwork" width="24" height="24" color="var(--color-primary)" />
                    <span class="section-title">{{ $t('config.proxyForward') }}</span>
                  </div>
                </template>
                  <div class="forward-content" :key="'forward-' + selectedConfig + '-' + forwardRenderKey">
                    <div class="forward-section subgroup-block" id="check-target-exitRoutes">
                      <div class="section-subtitle">{{ $t('config.group.exitRoutes') }}</div>
                      <div class="feature-grid">
                        <div class="feature-item">
                          <var-checkbox v-model="config.flags.enable_exit_node">
                            {{ $t('config.flags.enable_exit_node.label') }}
                          </var-checkbox>
                          <help-tip trigger="hover" :content="$t('config.flags.enable_exit_node.tooltip')">
                            <var-icon name="help-circle-outline" size="16" class="help-icon" />
                          </help-tip>
                        </div>
                      </div>
                      <div class="input-row">
                        <div class="input-section">
                          <help-tip trigger="hover" :content="$t('config.exitNodesHint')">
                            <div class="section-subtitle">{{ $t('config.exitNodes') }}
                              <var-icon name="help-circle-outline" size="16" class="help-icon" />
                            </div>
                          </help-tip>
                          <var-select
                            v-model="config.exit_nodes"
                            :placeholder="$t('config.exitNodesPlaceholder')"
                            :multiple="true"
                            variant="outlined"
                            :chip="true"
                            size="small"
                            @focus="onSelectFocus('exitNode')"
                          >
                            <var-cell :key="selectInputRenderKey.exitNode">
                              <template #icon>
                                <svg-icon type="mdi" :path="mdiDraw" color="var(--color-primary)" />
                              </template>
                              <template #description>
                                <var-input :placeholder="$t('config.customExitNodePlaceholder')" size="small" v-model="customExitNode" blur-color="var(--color-primary)" />
                              </template>
                              <template #extra>
                                <var-button type="primary" size="small" @click="addExitNode">{{ $t('config.addExitNode') }}</var-button>
                              </template>
                            </var-cell>
                            <var-option v-for="(e, index) in config.exit_nodes" :key="index" :label="e" :value="e" />
                          </var-select>
                        </div>
                        <div class="input-section">
                          <help-tip trigger="hover" :content="$t('config.customRoutesHint')">
                            <div class="section-subtitle">{{ $t('config.customRoutes') }}
                              <var-icon name="help-circle-outline" size="16" class="help-icon" />
                            </div>
                          </help-tip>
                          <var-select
                            v-model="config.routes"
                            :placeholder="$t('config.customRoutesPlaceholder')"
                            :multiple="true"
                            variant="outlined"
                            :chip="true"
                            size="small"
                            @focus="onSelectFocus('route')"
                          >
                            <var-cell :key="selectInputRenderKey.route">
                              <template #icon>
                                <svg-icon type="mdi" :path="mdiDraw" color="var(--color-primary)" />
                              </template>
                              <template #description>
                                <var-input :placeholder="$t('config.customRoutePlaceholder')" size="small" v-model="customRoute" blur-color="var(--color-primary)" />
                              </template>
                              <template #extra>
                                <var-button type="primary" size="small" @click="addRoute">{{ $t('config.addCustomRoute') }}</var-button>
                              </template>
                            </var-cell>
                            <var-option v-for="(r, index) in config.routes" :key="index" :label="r" :value="r" />
                          </var-select>
                        </div>
                      </div>
                    </div>
                    <var-divider />
                    <div class="forward-section subgroup-block">
                      <help-tip trigger="hover" :offset-x="80" :content="$t('config.subnetProxyHint')">
                        <template #default>
                          <div class="section-subtitle">{{ $t('config.subnetProxy') }}
                            <var-icon name="help-circle-outline" size="16" class="help-icon" />
                          </div>
                        </template>
                      </help-tip>
                      <div class="feature-grid">
                        <div
                          v-for="feature in subnetProxySwitches"
                          :key="feature.key"
                          class="feature-item"
                        >
                          <var-checkbox v-model="config.flags[feature.key]" :disabled="isFeatureDisabled(feature.key)">
                            {{ $t(feature.label) }}
                          </var-checkbox>
                          <help-tip v-if="feature.tooltip" trigger="hover" :content="$t(feature.tooltip)">
                            <var-icon name="help-circle-outline" size="16" class="help-icon" />
                          </help-tip>
                        </div>
                      </div>
                      <div class="port-forward-table">
                        <div class="port-forward-row port-forward-header subnet-proxy-row">
                          <div class="port-forward-cell">{{ $t('config.subnetCidr') }}</div>
                          <div class="port-forward-cell">{{ $t('config.mappedCidr') }}</div>
                          <div class="port-forward-cell port-forward-actions">{{ $t('config.subnetProxyAction') }}</div>
                        </div>
                        <div class="port-forward-row subnet-proxy-row" v-for="(item, index) in config.proxy_network" :key="index">
                          <div class="port-forward-cell">
                            <span class="port-forward-label">{{ $t('config.subnetCidr') }}</span>
                            <var-select
                              v-model="item.subnet_cidr"
                              :placeholder="$t('config.subnetCidrPlaceholder')"
                              variant="outlined"
                              size="small"
                              :rules="[(v) => validateCidr(v, index, 'subnet')]"
                              @focus="onSelectFocus('subnetCidr-' + index)"
                            >
                              <var-cell :key="selectInputRenderKey['subnetCidr-' + index]">
                                <template #icon>
                                  <svg-icon type="mdi" :path="mdiDraw" color="var(--color-primary)" />
                                </template>
                                <template #description>
                                  <var-input
                                    v-model="customSubnetCidrs[index]"
                                    :placeholder="$t('config.customSubnetCidrPlaceholder')"
                                    size="small"
                                    blur-color="var(--color-primary)"
                                  />
                                </template>
                                <template #extra>
                                  <var-button type="primary" size="small" @click="addCustomSubnetCidr(index)">{{ $t('config.addSubnetCidr') }}</var-button>
                                </template>
                              </var-cell>
                              <var-option
                                v-for="(ip, ipIndex) in getSubnetCidrOptions(item)"
                                :key="ipIndex"
                                :label="ip"
                                :value="ip"
                              />
                            </var-select>
                          </div>
                          <div class="port-forward-cell">
                            <span class="port-forward-label">{{ $t('config.mappedCidr') }}</span>
                            <var-input
                              v-model="item.mapped_cidr"
                              :placeholder="$t('config.mappedCidrPlaceholder')"
                              variant="outlined"
                              size="small"
                              :rules="[(v) => validateCidr(v, index, 'mapped')]"
                            />
                          </div>
                          <div class="port-forward-cell port-forward-actions">
                            <var-button
                              type="danger"
                              size="small"
                              @click="removeProxyNetwork(index)"
                              icon
                            >
                              <var-icon name="trash-can-outline" />
                            </var-button>
                          </div>
                        </div>
                        <div class="port-forward-add-row">
                          <var-button type="primary" size="small" @click="addProxyNetwork">
                            <var-icon name="plus" />
                            {{ $t('config.addSubnetProxy') }}
                          </var-button>
                        </div>
                      </div>
                    </div>
                    <var-divider />
                    <div class="forward-section">
                      <help-tip trigger="hover" :offset-x="80" :content="$t('config.portForwardHint')">
                        <template #default>
                          <div class="section-subtitle">{{ $t('config.portForward') }}
                            <var-icon name="help-circle-outline" size="16" class="help-icon" />
                          </div>
                        </template>
                      </help-tip>
                      <div class="port-forward-table">
                        <div class="port-forward-row port-forward-header">
                          <div class="port-forward-cell">{{ $t('config.protocol') }}</div>
                          <div class="port-forward-cell">{{ $t('config.localAddress') }}</div>
                          <div class="port-forward-cell">{{ $t('config.remoteAddress') }}</div>
                          <div class="port-forward-cell port-forward-actions">{{ $t('config.portForwardAction') }}</div>
                        </div>
                        <div class="port-forward-row" v-for="(item, index) in config.port_forward" :key="index">
                          <div class="port-forward-cell">
                            <span class="port-forward-label">{{ $t('config.protocol') }}</span>
                            <var-select
                              v-model="item.proto"
                              variant="outlined"
                              size="small"
                            >
                              <var-option label="TCP" value="tcp" />
                              <var-option label="UDP" value="udp" />
                            </var-select>
                          </div>
                          <div class="port-forward-cell">
                            <span class="port-forward-label">{{ $t('config.localAddress') }}</span>
                            <var-input
                              v-model="item.bind_addr"
                              :placeholder="$t('config.localPlaceholder')"
                              variant="outlined"
                              size="small"
                            />
                          </div>
                          <div class="port-forward-cell">
                            <span class="port-forward-label">{{ $t('config.remoteAddress') }}</span>
                            <var-input
                              v-model="item.dst_addr"
                              :placeholder="$t('config.remotePlaceholder')"
                              variant="outlined"
                              size="small"
                            />
                          </div>
                          <div class="port-forward-cell port-forward-actions">
                            <var-button
                              type="danger"
                              size="small"
                              @click="removePortForward(index)"
                              icon
                            >
                              <var-icon name="trash-can-outline" />
                            </var-button>
                          </div>
                        </div>
                        <div class="port-forward-add-row">
                          <var-button type="primary" size="small" @click="addPortForward">
                            <var-icon name="plus" />
                            {{ $t('config.addPortForward') }}
                          </var-button>
                        </div>
                      </div>
                    </div>
                    <var-divider />
                    <div class="forward-section subgroup-block" id="check-target-localProxy">
                      <div class="section-subtitle">{{ $t('config.group.localProxy') }}</div>
                      <div class="input-row single-column">
                        <div class="input-section">
                          <div class="section-subtitle">{{ $t('config.socks5Port') }}
                            <help-tip trigger="hover" :content="$t('config.socks5PortHint')">
                              <var-icon name="help-circle-outline" size="16" class="help-icon" />
                            </help-tip>
                          </div>
                          <var-input
                            v-model="config.socks5_proxy"
                            :placeholder="$t('config.socks5Placeholder')"
                            variant="outlined"
                            type="number"
                            size="small"
                            :rules="(v) => (!v || (v >= 2 && v <= 65535)) || $t('config.portRangeError')"
                          />
                        </div>
                      </div>
                    </div>
                    <var-divider />
                    <div class="forward-section subgroup-block" id="check-target-relayWhitelist">
                      <div class="section-subtitle">{{ $t('config.group.relayWhitelist') }}</div>
                      <div class="feature-grid">
                        <div class="feature-item">
                          <var-checkbox v-model="config.flags.relay_all_peer_rpc">
                            {{ $t('config.flags.relay_all_peer_rpc.label') }}
                          </var-checkbox>
                          <help-tip trigger="hover" :content="$t('config.flags.relay_all_peer_rpc.tooltip')">
                            <var-icon name="help-circle-outline" size="16" class="help-icon" />
                          </help-tip>
                        </div>
                      </div>
                      <div class="input-row single-column">
                        <div class="input-section">
                          <help-tip trigger="hover" :content="$t('config.forwardWhitelistHint')">
                            <div class="section-subtitle">{{ $t('config.forwardWhitelist') }}
                              <var-icon name="help-circle-outline" size="16" class="help-icon" />
                            </div>
                          </help-tip>
                          <var-input
                            v-model="config.flags.relay_network_whitelist"
                            multiple
                            :placeholder="$t('config.forwardWhitelistPlaceholder')"
                            variant="outlined"
                            :chip="true"
                            size="small"
                          />
                          <div v-if="hasRelayWhitelist" class="field-hint">{{ $t('config.forwardWhitelistRpcHint') }}</div>
                        </div>
                      </div>
                    </div>
                  </div>
              </var-collapse-item>
            </var-collapse>
          </var-paper>

          <!-- Magic DNS -->
          <var-paper :elevation="0" class="config-section-panel">
            <var-collapse v-model="dnsOpen" class="panel-section-inner">
              <var-collapse-item name="dns">
                <template #title>
                  <div class="collapse-title">
                    <svg-icon type="mdi" :path="mdiDns" width="24" height="24" color="var(--color-primary)" />
                    <span class="section-title">{{ $t('config.magicDns') }}</span>
                  </div>
                </template>
                <div class="forward-content" :key="'dns-' + selectedConfig + '-' + dnsRenderKey">
                  <div class="feature-section">
                    <div class="feature-grid">
                      <div class="feature-item dns-master-switch">
                        <var-switch variant :size="switchSize" v-model="config.flags.accept_dns" />
                        <span class="dns-master-label">{{ $t('config.flags.accept_dns.label') }}</span>
                        <help-tip trigger="hover" :content="$t('config.flags.accept_dns.tooltip')">
                          <var-icon name="help-circle-outline" size="16" class="help-icon" />
                        </help-tip>
                      </div>
                    </div>
                  </div>
                  <var-divider />
                  <div class="dns-body" :class="{ 'dns-body-disabled': !config.flags.accept_dns }">
                    <div class="input-row">
                      <div class="input-section">
                        <help-tip trigger="hover" :content="$t('config.dnsDomainHint')">
                          <div class="section-subtitle">{{ $t('config.dnsDomain') }}
                            <var-icon name="help-circle-outline" size="16" class="help-icon" />
                          </div>
                        </help-tip>
                        <var-input
                          v-model="config.dns.domain"
                          :placeholder="$t('config.dnsDomainPlaceholder')"
                          variant="outlined"
                          size="small"
                          :rules="(v) => !v || isValidDnsName(v.trim()) || $t('config.dnsDomainInvalid')"
                        />
                      </div>
                    </div>

                    <var-divider />

                    <div class="dns-zone-section-title">
                      <help-tip trigger="hover" :content="$t('config.dnsZoneSectionHint')">
                        <div class="section-subtitle">{{ $t('config.dnsZoneSectionTitle') }}
                          <var-icon name="help-circle-outline" size="16" class="help-icon" />
                        </div>
                      </help-tip>
                    </div>

                    <div v-if="config.dns.zone.length" class="dns-zone-list">
                      <div class="forward-section dns-zone-card" v-for="(zone, zoneIndex) in config.dns.zone" :key="'dns-zone-' + zoneIndex">
                        <div class="dns-zone-header">
                          <div class="dns-zone-title">
                            <span>{{ $t('config.dnsZoneTitle', { index: zoneIndex + 1 }) }}</span>
                            <span v-if="zone.origin" class="dns-zone-origin">· {{ zone.origin }}</span>
                          </div>
                          <var-button type="danger" size="small" icon @click="requestRemoveDnsZone(zoneIndex)">
                            <var-icon name="trash-can-outline" />
                          </var-button>
                        </div>
                        <div class="input-row">
                          <div class="input-section">
                            <div class="section-subtitle">{{ $t('config.dnsZoneOrigin') }}</div>
                            <var-input
                              v-model="zone.origin"
                              :placeholder="$t('config.dnsZoneOriginPlaceholder')"
                              variant="outlined"
                              size="small"
                              :rules="(v) => !v || isValidDnsName(v.trim()) || $t('config.dnsZoneOriginInvalid', { index: zoneIndex + 1 })"
                            />
                          </div>
                          <div class="input-section">
                            <div class="section-subtitle">{{ $t('config.dnsZoneTtl') }}</div>
                            <var-input
                              v-model="zone.ttl"
                              type="number"
                              :placeholder="$t('config.dnsTtlPlaceholder')"
                              variant="outlined"
                              size="small"
                            />
                          </div>
                        </div>
                        <div class="port-forward-table">
                          <div class="port-forward-row port-forward-header dns-record-row">
                            <div class="port-forward-cell">{{ $t('config.dnsRecordName') }}</div>
                            <div class="port-forward-cell">{{ $t('config.dnsRecordType') }}</div>
                            <div class="port-forward-cell">{{ $t('config.dnsRecordValue') }}</div>
                            <div class="port-forward-cell">{{ $t('config.dnsRecordTtl') }}</div>
                            <div class="port-forward-cell port-forward-actions">{{ $t('config.dnsRecordAction') }}</div>
                          </div>
                          <template v-for="(record, recordIndex) in zone.records" :key="'dns-record-' + recordIndex">
                            <div class="port-forward-row dns-record-row">
                              <div class="port-forward-cell">
                                <span class="port-forward-label">{{ $t('config.dnsRecordName') }}</span>
                                <var-input
                                  v-model="record.name"
                                  :placeholder="$t('config.dnsRecordNamePlaceholder')"
                                  variant="standard"
                                  size="small"
                                  :rules="(v) => !v || isValidDnsRecordName(v.trim()) || $t('config.dnsRecordNameInvalid', { zone: zoneIndex + 1, index: recordIndex + 1 })"
                                />
                              </div>
                              <div class="port-forward-cell">
                                <span class="port-forward-label">{{ $t('config.dnsRecordType') }}</span>
                                <var-select v-model="record.type" variant="standard" size="small">
                                  <var-option v-for="t in dnsRecordTypes" :key="t" :label="t" :value="t" />
                                </var-select>
                              </div>
                              <div class="port-forward-cell">
                                <span class="port-forward-label">{{ $t('config.dnsRecordValue') }}</span>
                                <var-input
                                  v-model="record.value"
                                  :placeholder="dnsRecordValuePlaceholder(record.type)"
                                  variant="standard"
                                  size="small"
                                />
                              </div>
                              <div class="port-forward-cell">
                                <span class="port-forward-label">{{ $t('config.dnsRecordTtl') }}</span>
                                <var-input
                                  v-model="record.ttl"
                                  type="number"
                                  :placeholder="$t('config.dnsRecordTtlPlaceholder')"
                                  variant="standard"
                                  size="small"
                                />
                              </div>
                              <div class="port-forward-cell port-forward-actions">
                                <var-button type="danger" size="small" icon @click="removeDnsRecord(zoneIndex, recordIndex)">
                                  <var-icon name="trash-can-outline" />
                                </var-button>
                              </div>
                              <div v-if="dnsRecordFqdn(zone, record)" class="dns-record-preview">
                                <span class="dns-record-preview-domain">{{ dnsRecordFqdn(zone, record) }}</span>
                                <template v-if="record.value">
                                  <span class="dns-record-preview-arrow">→</span>
                                  <span class="dns-record-preview-value">{{ record.value }}</span>
                                </template>
                              </div>
                            </div>
                          </template>
                          <div class="port-forward-add-row">
                            <var-button type="primary" size="small" @click="addDnsRecord(zoneIndex)">
                              <var-icon name="plus" />
                              {{ $t('config.addDnsRecord') }}
                            </var-button>
                          </div>
                        </div>
                      </div>
                    </div>

                    <div v-else class="dns-empty">
                      <svg-icon type="mdi" :path="mdiDns" width="36" height="36" color="var(--color-text-secondary)" class="dns-empty-icon" />
                      <p class="dns-empty-text">{{ $t('config.dnsEmptyHint') }}</p>
                    </div>

                    <div class="dns-actions">
                      <var-button type="primary" size="small" @click="addDnsZone">
                        <var-icon name="plus" />
                        {{ $t('config.addDnsZone') }}
                      </var-button>
                      <var-button size="small" @click="addDnsExample">
                        {{ $t('config.dnsExample') }}
                      </var-button>
                    </div>
                  </div>
                </div>
              </var-collapse-item>
            </var-collapse>
          </var-paper>
        </var-form>
      </div>
    </div>

    <!-- 删除 DNS 区域确认 -->
    <var-dialog
      v-model:show="showDnsDeleteConfirm"
      :title="$t('config.dnsDeleteZoneTitle')"
      :confirm-button-text="$t('common.confirm')"
      :cancel-button-text="$t('common.cancel')"
      @confirm="confirmDnsZoneDelete"
    >
      <p style="color: var(--color-text-secondary); font-size: 14px; margin: 0;">
        {{ $t('config.dnsDeleteZoneDesc') }}
      </p>
    </var-dialog>

    <!-- 编辑配置弹窗 -->
    <var-popup v-model:show="showCodePage" position="bottom" class="code-editor-popup" :close-on-click-overlay="false">
      <div class="code-editor-wrapper">
        <div class="code-editor-header">
          <span class="editor-title">{{ $t('config.editConfigTitle', { name: truncateName(currentConfigData.name) }) }}</span>
          <var-space :size="[10, 20]">
            <var-button size="small" text @click="showCodePage = false">
              <var-icon name="window-close"/>
            </var-button>
            <var-button type="primary" size="small" @click="saveToml" auto-loading>
              <var-icon name="check"/>
            </var-button>
          </var-space>
        </div>
        <div class="code-editor-content-area">
          <CodeEditor v-model="configToml" language="toml" class="code-editor-inner" />
        </div>
      </div>
    </var-popup>

    <!-- 重命名配置弹窗 -->
    <var-dialog v-model:show="showRenameDialog" @before-close="confirmEditName"
      :close-on-click-overlay="false"
      :confirm-button-text="$t('common.confirm')" :cancel-button-text="$t('common.cancel')">
      <template #title>
        <span>{{ $t('config.renameTitle') }}</span>
      </template>
      <var-input
        size="small"
        variant="outlined"
        :placeholder="$t('config.renamePlaceholder')"
        v-model="editNameValue"
        :rules="[v => !!v || $t('config.nameRequired')]"
      />
    </var-dialog>

    <!-- 创建新配置弹窗 -->
    <var-dialog v-model:show="showCreateDialog" @before-close="beforeCloseCreateDilog"
      @closed="onCreateDialogClosed"
      :close-on-click-overlay="false"
      :cancel-button-text="$t('common.cancel')"
      :confirm-button-text="$t('common.confirm')">
      <template #title>
        <span>{{ $t('config.newConfigTitle') }}</span>
      </template>
      <var-input
        size="small"
        variant="outlined"
        :placeholder="$t('config.profileNameHint')"
        v-model="newConfigName"
        :rules="[v => !!v || $t('config.nameRequired')]"
      />
    </var-dialog>

    <!-- 分享配置弹窗 -->
    <var-dialog v-model:show="showShareConfigType" :title="$t('config.selectShareType')"
      :confirm-button-text="$t('config.downloadFile')"  @confirm="downloadConfig" 
      :cancel-button-text="$t('config.copyClipboard')" @cancel="copyConfig"
      width="320px">
      <div class="share-qr-area">
        <img v-if="shareQrDataUrl" :src="shareQrDataUrl" class="share-qr-img" alt="QR Code" />
        <var-loading v-else size="small" />
        <p class="share-qr-hint">{{ $t('config.shareQrHint') }}</p>
      </div>
    </var-dialog>

    <!-- 删除配置弹窗 -->
    <var-dialog v-model:show="showDeleteDialog" :title="$t('config.confirmDelete', { name: currentConfigData.name })"
      :confirm-button-text="$t('config.confirm')"  @confirm="deleteCurrentConfig" 
      :cancel-button-text="$t('config.cancel')" @cancel="showDeleteDialog = false">
    </var-dialog>

    <!-- 公共节点帮助弹窗 -->
    <var-popup position="top" v-model:show="showPublicPeerTip">
      <div class="help-content">
        <p class="help-paragraph"><span class="help-bold">{{ $t('config.peerHelp.publicPeer') }}</span>：{{ $t('config.peerHelp.publicPeerDesc') }}</p>
        <p class="help-paragraph"><span class="help-bold">{{ $t('config.peerHelp.peerRefresh') }}</span>：{{ $t('config.peerHelp.peerRefreshDesc') }}</p>
        <p class="help-paragraph"><span class="help-bold">{{ $t('config.peerHelp.peerCheck') }}</span>：{{ $t('config.peerHelp.peerCheckDesc') }}</p>
        <div style="margin-top: 20px;">
          <p class="help-paragraph"><span class="help-bold">{{ $t('config.peerHelp.thanks') }}</span></p>
          <var-table scroller-height="280px">
            <thead>
              <tr>
                <th>{{ $t('config.peerHelp.communityNode') }}</th>
                <th>{{ $t('config.peerHelp.provider') }}</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="item in publicPeerOptions" :key="item.uri">
                <td v-if="item.owner !== ''" style="font-size: 13px;">{{ item.uri }}</td>
                <td v-if="item.owner !== ''" style="font-size: 13px;">{{ item.owner }}</td>
              </tr>
            </tbody>
          </var-table>
        </div>
      </div>
  </var-popup>
    </template>
  </div>

  <NetworkCheckDialog
    v-model:show="showNetworkCheck"
    :profile="selectedConfig"
    :editable="true"
    :dirty="isConfigDirty"
    :save-restart-handler="saveAndRestartFromCheck"
    @apply="handleCheckApply"
    @goto="handleCheckGoto"
  />
</template>

<script setup>
import { copyToClipboard } from '../utils/clipboard.js'
import { openDownloadUrl, appendDownloadToken } from '../utils/download.js'
import { validateIP, validateIPPort, isValidIpv6Cidr } from '../utils/validate.js'
import { ref, reactive, computed, inject, onMounted, onUnmounted, nextTick, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import toast from '../components/toast.js'
import { api } from '../utils/api.js'
import CodeEditor from '../components/CodeEditor.vue'
import HelpTip from '../components/HelpTip.vue'
import PageToolbar from '../components/PageToolbar.vue'
import QuickSetupWizard from '../components/QuickSetupWizard.vue'
import NetworkCheckDialog from '../components/NetworkCheckDialog.vue'
import { vibrate } from '../utils/haptic.js'
import SvgIcon from '@jamescoyle/vue-icon'
import { mdiEye, mdiEyeOff, mdiHomeEdit, mdiRouterNetwork, mdiMonitor, mdiLanConnect, mdiTuneVariant, mdiPlus, mdiDrawPen, mdiShareOutline, mdiSquareEditOutline, mdiTrashCanOutline, mdiDraw, mdiShapeSquareRoundedPlus, mdiAutorenew, mdiHeadDotsHorizontalOutline, mdiArrowLeft, mdiDotsHorizontal, mdiDns, mdiStethoscope } from '@mdi/js'
import { mdilAccount, mdilLock } from '@mdi/light-js'
import QRCode from 'qrcode'


// 显示模式： 0 修改 1 快速新增 2 自定义新增 3 扫码新增 4 读剪切板新增
const { t } = useI18n()

const isMobile = ref(window.innerWidth < 768)
const switchSize = computed(() => (isMobile.value ? 20 : 16))
let resizeHandler = null

const segmenter = typeof Intl !== 'undefined' && typeof Intl.Segmenter === 'function'
  ? new Intl.Segmenter(undefined, { granularity: 'grapheme' })
  : null

/**
 * 按显示宽度截断文本（用于配置下拉的选中项与列表项）。
 *
 * maxWidth 单位：全角字符（中文等）= 2，ASCII = 1。
 * 移动端取 8（= 4 个中文字），与节点页一致；
 * PC 端选择框更宽（180-260px，可用约 194px），取 22（= 11 个中文字）。
 */
const truncateText = (str) => {
  if (!str) return ''
  const maxWidth = isMobile.value ? 6 : 18
  let width = 0
  let result = ''
  const graphemes = segmenter
    ? [...segmenter.segment(str)].map(s => s.segment)
    : Array.from(str)
  for (const g of graphemes) {
    const code = g.codePointAt(0)
    const isWide = (code >= 0x2E80 && code <= 0x9FFF)
      || (code >= 0xAC00 && code <= 0xD7AF)
      || (code >= 0xF900 && code <= 0xFAFF)
      || (code >= 0xFF00 && code <= 0xFF60)
      || (code >= 0xFFE0 && code <= 0xFFE6)
      || (code >= 0x1F000 && code <= 0x1FAFF)
      || (code >= 0x2600 && code <= 0x27BF)
    const gWidth = isWide ? 2 : 1
    if (width + gWidth > maxWidth) return `${result}...`
    result += g
    width += gWidth
  }
  return result
}

const truncateName = (str) => {
  if (!str) return ''
  const graphemes = segmenter
    ? [...segmenter.segment(str)].map(s => s.segment)
    : Array.from(str)
  return graphemes.length > 8 ? `${graphemes.slice(0, 8).join('')}...` : str
}

const showMode = ref(0)
const quickSetupOpen = inject('quickSetupOpen', ref(false))
const setActiveMenu = inject('setActiveMenu', null)
const publicPeerOptions = ref([])
const customPeer = ref('')
const customListener = ref('')
const advancedOpen = ref([])
// 移动端默认折叠「代理与转发」，把首屏留给基础配置
const forwardOpen = ref(isMobile.value ? [] : ['forward'])
const forwardRenderKey = ref(0)
const dnsOpen = ref([])
const dnsRenderKey = ref(0)
const advancedRenderKeys = ref({
  hostInfo: 0,
  connection: 0,
  performance: 0
})
// 下拉菜单内 var-input 渲染键，用于下拉打开后强制重建以正确显示 placeholder
const selectInputRenderKey = ref({
  peer: 0,
  listener: 0,
  exitNode: 0,
  route: 0
})

const onSelectFocus = (name) => {
  nextTick(() => {
    setTimeout(() => {
      selectInputRenderKey.value[name] = (selectInputRenderKey.value[name] || 0) + 1
    }, 150)
  })
}
const form = ref(null)
const showShareConfigType = ref(false)
const shareQrDataUrl = ref('')
const showCodePage = ref(false)
const isLoadingConfig = ref(false)
const isLoadingConfigList = ref(true)
// 配置是否已完成首次加载：加载前 config 还是默认对象（且用户版还会改写 no_tun），
// 与快照必然不一致，此时一律按"未修改"展示，避免按钮先蓝后灰闪烁
const configLoaded = ref(false)

const skSections = [
  { inputRow: true, chipSelect: true },
  { collapsible: true },
  { collapsible: true },
  { collapsible: true },
  { collapsible: true }
]

const configToml = ref('')
const isRefreshingPublicPeerOptions = ref(false)
const showPassword = ref(false)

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
const isPeerChecking = ref(false)
const changingAutostart = ref(false)
const isRenaming = ref(false)
const showDeleteDialog = ref(false)
const isDeletingConfig = ref(false)
const showPublicPeerTip = ref(false)
const showNetworkCheck = ref(false)
const showMoreMenu = ref(false)
const lanIps = ref([])
const customSubnetCidrs = ref([])
const platform = ref('android')
const openwrtStatus = ref({
  supported: false,
  enabled: false,
  profiles: {},
  managed_profiles: [],
  warnings: [],
  last_error: '',
})
const openwrtAccess = reactive({
  et_to_lan: false,
  et_to_wan: false,
  lan_to_et: false,
  wan_to_et: false,
})
const openwrtAccessSaving = reactive({
  et_to_lan: false,
  et_to_wan: false,
  lan_to_et: false,
  wan_to_et: false,
})
const openwrtAccessItems = [
  { key: 'lan_to_et', label: 'config.openwrt.access.lan_to_et', hint: 'config.openwrt.access.lan_to_etHint' },
  { key: 'et_to_lan', label: 'config.openwrt.access.et_to_lan', hint: 'config.openwrt.access.et_to_lanHint' },
  { key: 'et_to_wan', label: 'config.openwrt.access.et_to_wan', hint: 'config.openwrt.access.et_to_wanHint' },
  { key: 'wan_to_et', label: 'config.openwrt.access.wan_to_et', hint: 'config.openwrt.access.wan_to_etHint', risk: true },
]
const openwrtAvailable = computed(() => platform.value === 'openwrt'
  && openwrtStatus.value.supported
  && openwrtStatus.value.enabled)
const openwrtEnabled = computed(() => openwrtStatus.value.enabled)
const currentOpenwrtDevice = computed(() => {
  const managed = (openwrtStatus.value.managed_profiles || []).find(item => item.profile === selectedConfig.value)
  return managed?.device || (config.value?.flags?.dev_name || '').trim()
})
const configList = ref([])
const selectedConfig = ref('')
const showCreateDialog = ref(false)
const showRenameDialog = ref(false)
const newConfigName = ref('')
const editNameValue = ref('')
const customExitNode = ref('')
const customRoute = ref('')
const encryptionAlgorithmList = ref(['aes-gcm','xor','chacha20','aes-gcm-256','openssl-aes128-gcm','openssl-aes256-gcm','openssl-chacha20'])
const defaultProtocolList = computed(() => [{label: t('config.defaultOption'), value: ''}, {label: 'tcp', value: 'tcp'}, {label: 'udp', value: 'udp'}, {label: 'quic', value: 'quic'}, {label: 'wg', value: 'wg'}, {label: 'ws', value: 'ws'}, {label: 'wss', value: 'wss'}, {label: 'faketcp', value: 'faketcp'}])
const compressionOptions = computed(() => [{label: t('config.noCompression'), value: 1}, {label: 'zstd', value: 2}, {label: 'lzo', value: 3}])

// Magic DNS 支持的记录类型（与内核 DnsRecordType 对齐）
const dnsRecordTypes = ['A', 'AAAA', 'ANAME', 'CAA', 'CERT', 'CNAME', 'CSYNC', 'HINFO', 'HTTPS', 'MX', 'NAPTR', 'NS', 'OPENPGPKEY', 'PTR', 'SOA', 'SRV', 'SSHFP', 'SVCB', 'TLSA', 'TXT']

const config = ref({
  hostname: '',
  dhcp: true,
  ipv4: '',
  network_identity: { network_name: '', network_secret: '' },
  listeners: [],
  peer: [],
  proxy_network: [],
  exit_nodes: [],
  routes: [],
  socks5_proxy: null,
  port_forward: [],
  dns: {
    domain: '',
    zone: [],
  },
  ipv6_public_addr_provider: false,
  ipv6_public_addr_auto: false,
  ipv6_public_addr_prefix: '',
  flags: {
    bind_device: true,
    enable_ipv6: true,
    // proxy_forward_by_system: false,
    enable_encryption: true,
    private_mode: true,
    multi_thread: true,
    latency_first: true,
  },
})

const currentConfigData = computed(() => configList.value.find(c => c.profile === selectedConfig.value) || {})
const currentConfigAutostart = computed(() => currentConfigData.value.autostart || false)

const virtualNicSwitches = [
  { key: 'no_tun', label: 'config.flags.no_tun.label', tooltip: 'config.flags.no_tun.tooltip' },
]

const ipv6EnableSwitches = [
  { key: 'enable_ipv6', label: 'config.flags.enable_ipv6.label', tooltip: 'config.flags.enable_ipv6.tooltip' },
]

const basicConnectionSwitches = [
  { key: 'bind_device', label: 'config.flags.bind_device.label', tooltip: 'config.flags.bind_device.tooltip' },
]

const p2pSwitches = [
  { key: 'need_p2p', label: 'config.flags.need_p2p.label', tooltip: 'config.flags.need_p2p.tooltip' },
  { key: 'lazy_p2p', label: 'config.flags.lazy_p2p.label', tooltip: 'config.flags.lazy_p2p.tooltip' },
  { key: 'p2p_only', label: 'config.flags.p2p_only.label', tooltip: 'config.flags.p2p_only.tooltip' },
  { key: 'disable_p2p', label: 'config.flags.disable_p2p.label', tooltip: 'config.flags.disable_p2p.tooltip' },
]

const natSwitches = [
  { key: 'disable_tcp_hole_punching', label: 'config.flags.disable_tcp_hole_punching.label', tooltip: 'config.flags.disable_tcp_hole_punching.tooltip' },
  { key: 'disable_udp_hole_punching', label: 'config.flags.disable_udp_hole_punching.label', tooltip: 'config.flags.disable_udp_hole_punching.tooltip' },
  { key: 'disable_sym_hole_punching', label: 'config.flags.disable_sym_hole_punching.label', tooltip: 'config.flags.disable_sym_hole_punching.tooltip' },
  { key: 'disable_upnp', label: 'config.flags.disable_upnp.label', tooltip: 'config.flags.disable_upnp.tooltip' },
]

const lanDiscoverySwitches = [
  { key: 'enable_udp_broadcast_relay', label: 'config.flags.enable_udp_broadcast_relay.label', tooltip: 'config.flags.enable_udp_broadcast_relay.tooltip' },
]

/**
 * 互斥开关组。
 *
 * 只对内核语义上真正矛盾的开关做互斥（同时开启行为无意义/未定义）。
 *
 * - p2p_only 要求只与已建立 P2P 直连的节点通信，disable_p2p 禁止自动 P2P 直连，两者互斥。
 *   （need_p2p / lazy_p2p / disable_p2p 在源码中可共存：disable_p2p 仍与 need_p2p 节点建 P2P；
 *    enable_kcp_proxy 与 disable_kcp_input、enable_quic_proxy 与 disable_quic_input 分属出/入方向，也可同时开启，
 *    因此不再放入互斥组。）
 */
const MUTEX_GROUPS = [
  ['p2p_only', 'disable_p2p'],
]

const MUTEX_ALL_KEYS = MUTEX_GROUPS.flat()

// 记录上一次的开关状态，用于判断「本次被打开的是哪一项」
const mutexPrevState = ref({})

const snapshotMutexState = () => {
  const flags = config.value?.flags || {}
  const snap = {}
  for (const k of MUTEX_ALL_KEYS) snap[k] = !!flags[k]
  mutexPrevState.value = snap
}

const syncMutexFlags = () => {
  const flags = config.value?.flags
  if (!flags) return
  const prev = mutexPrevState.value

  for (const group of MUTEX_GROUPS) {
    // 找出本组内「从关变开」的那一项，即为用户本次主动开启的目标
    const opened = group.find(k => !!flags[k] && !prev[k])
    if (!opened) continue
    // 关闭同组其它项，保证互斥
    for (const k of group) {
      if (k !== opened) flags[k] = false
    }
  }

  snapshotMutexState()
}

watch(
  () => MUTEX_ALL_KEYS.map(k => !!config.value?.flags?.[k]),
  syncMutexFlags,
  { flush: 'sync' }
)

// 切换配置文件后重置基线，避免把历史状态误判为本次操作
watch(selectedConfig, () => {
  nextTick(snapshotMutexState)
})

// ===== 配置联动：禁用状态 & 父开关自动收敛 =====
const isFeatureDisabled = (key) => {
  const flags = config.value?.flags || {}
  if (key === 'latency_first') return !!flags.p2p_only
  if (key === 'use_smoltcp') return !!flags.no_tun
  return false
}

// 仅在用户操作触发时收敛子项；加载配置期间不修改已有配置
watch(
  () => !!config.value?.flags?.p2p_only,
  (val) => {
    if (!val || isLoadingConfig.value) return
    if (config.value?.flags) config.value.flags.latency_first = false
  }
)
watch(
  () => !!config.value?.flags?.no_tun,
  (val) => {
    if (!val || isLoadingConfig.value) return
    if (config.value?.flags) config.value.flags.use_smoltcp = true
  }
)
watch(
  () => !!config.value?.flags?.enable_udp_fec,
  (val) => {
    if (val || isLoadingConfig.value) return
    if (config.value?.flags) {
      config.value.flags.enable_udp_fec_kcp = false
      config.value.flags.enable_udp_fec_quic = false
    }
  }
)
// 勾选“纳入 KCP/QUIC 代理流量”时自动开启父项“UDP 向前纠错”
watch(
  () => [!!config.value?.flags?.enable_udp_fec_kcp, !!config.value?.flags?.enable_udp_fec_quic],
  ([kcp, quic]) => {
    if (isLoadingConfig.value) return
    if ((kcp || quic) && config.value?.flags && !config.value.flags.enable_udp_fec) {
      config.value.flags.enable_udp_fec = true
    }
  }
)
watch(
  () => !!config.value?.flags?.enable_ipv6,
  (val) => {
    if (val || isLoadingConfig.value) return
    if (config.value) {
      config.value.ipv6_public_addr_provider = false
      config.value.ipv6_public_addr_auto = false
    }
  }
)

const connectionProxySwitches = [
  { key: 'enable_kcp_proxy', label: 'config.flags.enable_kcp_proxy.label', tooltip: 'config.flags.enable_kcp_proxy.tooltip' },
  { key: 'disable_kcp_input', label: 'config.flags.disable_kcp_input.label', tooltip: 'config.flags.disable_kcp_input.tooltip' },
  { key: 'enable_quic_proxy', label: 'config.flags.enable_quic_proxy.label', tooltip: 'config.flags.enable_quic_proxy.tooltip' },
  { key: 'disable_quic_input', label: 'config.flags.disable_quic_input.label', tooltip: 'config.flags.disable_quic_input.tooltip' },
]

const udpFecSwitches = [
  { key: 'enable_udp_fec', label: 'config.flags.enable_udp_fec.label', tooltip: 'config.flags.enable_udp_fec.tooltip' },
  { key: 'enable_udp_fec_kcp', label: 'config.flags.enable_udp_fec_kcp.label', tooltip: 'config.flags.enable_udp_fec_kcp.tooltip' },
  { key: 'enable_udp_fec_quic', label: 'config.flags.enable_udp_fec_quic.label', tooltip: 'config.flags.enable_udp_fec_quic.tooltip' },
]

const performanceSwitches = [
  { key: 'latency_first', label: 'config.flags.latency_first.label', tooltip: 'config.flags.latency_first.tooltip' },
  { key: 'multi_thread', label: 'config.flags.multi_thread.label', tooltip: 'config.flags.multi_thread.tooltip' },
]

const securitySwitches = [
  { key: 'enable_encryption', label: 'config.flags.enable_encryption.label', tooltip: 'config.flags.enable_encryption.tooltip' },
  { key: 'private_mode', label: 'config.flags.private_mode.label', tooltip: 'config.flags.private_mode.tooltip' },
]

const subnetProxySwitches = [
  { key: 'proxy_forward_by_system', label: 'config.flags.proxy_forward_by_system.label', tooltip: 'config.flags.proxy_forward_by_system.tooltip' },
  { key: 'use_smoltcp', label: 'config.flags.use_smoltcp.label', tooltip: 'config.flags.use_smoltcp.tooltip' },
]

const listenerOptions = ref([
  'tcp://0.0.0.0:11010', 'tcp://[::]:11010',
  'udp://0.0.0.0:11010', 'udp://[::]:11010',
  'wg://0.0.0.0:11011', 'wg://[::]:11011',
  'ws://0.0.0.0:11011', 'ws://[::]:11011',
  'wss://0.0.0.0:11012', 'wss://[::]:11012',
  'quic://0.0.0.0:11012', 'quic://[::]:11012',
  'faketcp://0.0.0.0:11013', 'faketcp://[::]:11013',
])

const addListener = () => {
  const listener = customListener.value
  if (!listener) return
  config.value.listeners.unshift(listener)
  customListener.value = ''
}

const mtuStr = computed({
  get: () => config.value.flags.mtu != null ? String(config.value.flags.mtu) : '',
  set: (val) => { config.value.flags.mtu = val === '' ? null : parseInt(val, 10) }
})

// 实际生效的 TUN MTU：内核会为加密预留 28 字节（AEAD tag+nonce），为 UDP FEC 预留 16 字节
const effectiveMtu = computed(() => {
  const raw = mtuStr.value
  const parsed = raw === '' ? 1380 : parseInt(raw, 10)
  const base = Number.isFinite(parsed) ? parsed : 1380
  let mtu = base
  if (config.value?.flags?.enable_encryption) mtu -= 28
  if (config.value?.flags?.enable_udp_fec) mtu -= 16
  return Math.max(mtu, 0)
})

const mtuMinForFec = computed(() => (config.value?.flags?.enable_encryption ? 44 : 16))

const validateMtuInput = (v) => {
  if (v === '' || v == null) return true
  const n = Number(v)
  if (!(n >= 400 && n <= 1380)) return t('config.mtuRangeError')
  if (config.value?.flags?.enable_udp_fec && n < mtuMinForFec.value) {
    return t('config.mtuFecMinError', { min: mtuMinForFec.value })
  }
  return true
}

const hasRelayWhitelist = computed(() => {
  const v = config.value?.flags?.relay_network_whitelist
  if (Array.isArray(v)) return v.length > 0
  return typeof v === 'string' && v.trim().length > 0
})

const multiThreadCountStr = computed({
  get: () => config.value.flags.multi_thread_count != null ? String(config.value.flags.multi_thread_count) : '',
  set: (val) => { config.value.flags.multi_thread_count = val === '' ? null : parseInt(val, 10) }
})

const addPeer = () => {
  const peer = customPeer.value
  if (!peer) return
  publicPeerOptions.value.unshift({ uri: peer, src_uri: peer, latency: -1, status: -1 })
  config.value.peer.unshift(peer)
  customPeer.value = ''
}

/** 移除已选节点（自定义 chip 的关闭按钮调用） */
const removePeer = (uri) => {
  const idx = config.value.peer.indexOf(uri)
  if (idx > -1) config.value.peer.splice(idx, 1)
}

/**
 * 截断过长的 peer URI 用于 chip 显示：从左侧起计数，超出加省略号。
 *
 * 为什么在 JS 层截断而不是 CSS text-overflow：
 *   Varlet 的 chip 嵌套 select > label > chips > chip > text 中，每层都是
 *   flex 子项且默认 min-width:auto，会逐层按内容撑破；最终只能被最外层
 *   overflow:hidden 硬切——表现为文本溢出边框、删除按钮被挤出可视区，
 *   而 ellipsis 完全不出现。逐层补 min-width:0 在移动端仍无效
 *   （chip 固定 height，内部非 flex 布局）。JS 截断最可控。
 *
 * 例：wss://a3b80773907ce1336.app.workbuddy.host/et-ws?share=xxx
 *  →  wss://a3b80773907ce1336.app…
 */
const ellipsisPeerUri = (uri) => {
  if (!uri) return ''
  // 移动端更窄，PC 可放宽
  const maxLen = isMobile.value ? 24 : 42
  return uri.length > maxLen ? `${uri.slice(0, maxLen)}…` : uri
}

const addProxyNetwork = () => {
  if (!config.value.proxy_network) {
    config.value.proxy_network = []
  }
  const entries = config.value.proxy_network
  for (let i = 0; i < entries.length; i++) {
    const item = entries[i]
    if (!item.subnet_cidr || !item.subnet_cidr.trim()) {
      toast.warning(t('config.subnetCidrRequired', { index: i + 1 }))
      return
    }
    if (!cidrRegex.test(item.subnet_cidr.trim())) {
      toast.warning(t('config.subnetCidrInvalid', { index: i + 1 }))
      return
    }
    if (item.mapped_cidr && item.mapped_cidr.trim() && !cidrRegex.test(item.mapped_cidr.trim())) {
      toast.warning(t('config.mappedCidrInvalid', { index: i + 1 }))
      return
    }
  }
  config.value.proxy_network.push({ subnet_cidr: '', mapped_cidr: '' })
  customSubnetCidrs.value.push('')
}

const removeProxyNetwork = (index) => {
  config.value.proxy_network.splice(index, 1)
  customSubnetCidrs.value.splice(index, 1)
}

const getSubnetCidrOptions = (item) => {
  const options = [...(lanIps.value || [])]
  const current = item?.subnet_cidr ? String(item.subnet_cidr).trim() : ''
  if (current && !options.includes(current)) {
    options.unshift(current)
  }
  return options
}

const addCustomSubnetCidr = (index) => {
  const raw = (customSubnetCidrs.value[index] || '').trim()
  if (!raw) {
    toast.warning(t('config.subnetCidrRequired', { index: index + 1 }))
    return
  }
  if (!cidrRegex.test(raw)) {
    toast.warning(t('config.subnetCidrInvalid', { index: index + 1 }))
    return
  }
  const item = config.value.proxy_network?.[index]
  if (!item) return
  item.subnet_cidr = raw
  customSubnetCidrs.value[index] = ''
}

watch(
  () => config.value?.proxy_network,
  (list) => {
    customSubnetCidrs.value = Array.isArray(list) ? list.map(() => '') : []
  },
  { immediate: true }
)

function getCidrPrefixLength(cidr) {
  if (!cidr || !cidr.includes('/')) return -1
  const parts = cidr.split('/')
  const prefix = parseInt(parts[1], 10)
  if (isNaN(prefix) || prefix < 0 || prefix > 32) return -1
  return prefix
}

const cidrRegex = /^(\d{1,3}\.){3}\d{1,3}\/\d{1,2}$/
const routeRegex = /^(\d{1,3}\.){3}\d{1,3}(\/\d{1,2})?$/

const validateCidr = (v, index, field) => {
  if (!v) return true
  if (!cidrRegex.test(v)) {
    return t('config.invalidCidrFormat')
  }
  const prefix = getCidrPrefixLength(v)
  if (prefix < 0) {
    return t('config.invalidCidrFormat')
  }
  const item = config.value.proxy_network[index]
  if (item) {
    const otherField = field === 'subnet' ? item.mapped_cidr : item.subnet_cidr
    if (otherField && otherField.includes('/')) {
      const otherPrefix = getCidrPrefixLength(otherField)
      if (otherPrefix >= 0 && prefix !== otherPrefix) {
        return t('config.cidrPrefixMismatch')
      }
    }
  }
  return true
}

const validateSubnetProxy = () => {
  if (!config.value.proxy_network) return null
  const entries = config.value.proxy_network
  for (let i = 0; i < entries.length; i++) {
    const item = entries[i]
    if (!item.subnet_cidr || !item.subnet_cidr.trim()) {
      return t('config.subnetCidrRequired', { index: i + 1 })
    }
    if (!cidrRegex.test(item.subnet_cidr.trim())) {
      return t('config.subnetCidrInvalid', { index: i + 1 })
    }
    if (item.mapped_cidr && item.mapped_cidr.trim()) {
      if (!cidrRegex.test(item.mapped_cidr.trim())) {
        return t('config.mappedCidrInvalid', { index: i + 1 })
      }
      const subnetPrefix = getCidrPrefixLength(item.subnet_cidr.trim())
      const mappedPrefix = getCidrPrefixLength(item.mapped_cidr.trim())
      if (subnetPrefix !== mappedPrefix) {
        return t('config.cidrPrefixSizeMismatch', { index: i + 1 })
      }
    }
  }
  return null
}

const validateRoutes = () => {
  if (!config.value.routes || config.value.routes.length === 0) return null
  const entries = config.value.routes
  for (let i = 0; i < entries.length; i++) {
    if (!routeRegex.test(entries[i])) {
      return t('config.routeInvalid', { index: i + 1 })
    }
  }
  return null
}

const ensureInt = (str) => {
  if (str && typeof str === 'string') return parseInt(str, 10)
  return str
}

const createDefaultConfigDraft = () => ({
  hostname: '',
  dhcp: true,
  ipv4: '',
  network_identity: { network_name: '', network_secret: '' },
  listeners: [],
  peer: [],
  proxy_network: [],
  exit_nodes: [],
  routes: [],
  socks5_proxy: null,
  port_forward: [],
  dns: { domain: '', zone: [] },
  ipv6_public_addr_provider: false,
  ipv6_public_addr_auto: false,
  ipv6_public_addr_prefix: '',
  flags: {
    bind_device: true,
    enable_ipv6: true,
    enable_encryption: true,
    private_mode: true,
    multi_thread: true,
    latency_first: true,
  },
})

// 根据当前 config 组装保存请求数据（供完整配置页与快速组网向导共用）
const buildConfigPayload = (profile, isNewConfig) => {
  const cfg = config.value || {}
  const data = { ...cfg }
  data.flags = data.flags || {}
  data._profile = profile
  data._new_config = isNewConfig
  data.peer = (data.peer || []).map(e => (typeof e === 'string' ? { uri: e } : e))
  data.proxy_network = (data.proxy_network || [])
    .filter(e => e && e.subnet_cidr && String(e.subnet_cidr).trim())
    .map(e => {
      const result = { cidr: String(e.subnet_cidr).trim() }
      const mapped = e.mapped_cidr ? String(e.mapped_cidr).trim() : ''
      if (mapped) result.mapped_cidr = mapped
      return result
    })
  data.dhcp = !data.ipv4 || !String(data.ipv4).trim()
  const dnsForSave = buildDnsForSave()
  if (dnsForSave.hasContent) {
    data.dns = dnsForSave.data
  } else {
    data.dns = null
  }
  if (data.flags.enable_ipv6 === undefined) data.flags.enable_ipv6 = true
  if (data.flags.enable_encryption === undefined) data.flags.enable_encryption = true
  data.socks5_proxy = ensureInt(data.socks5_proxy)
  if (data.socks5_proxy && !isNaN(data.socks5_proxy) && data.socks5_proxy > 0) {
    data.socks5_proxy = `socks5://0.0.0.0:${data.socks5_proxy}`
  } else {
    delete data.socks5_proxy
  }
  if (data.flags.instance_recv_bps_limit > 0) {
    data.flags.instance_recv_bps_limit = ensureInt(data.flags.instance_recv_bps_limit)
  } else {
    delete data.flags.instance_recv_bps_limit
  }
  const flags = cfg.flags || data.flags || {}
  // 删除 flags 中 空 字段
  ['dev_name', 'encryption_algorithm', 'default_protocol', 'relay_network_whitelist'].forEach(key => {
    const val = flags[key]
    if (val == null || String(val).trim() === '') {
      data.flags[key] = null
    }
  })
  // 删除config一级属性， 空值 字段
  ['hostname', 'ipv4', 'rpc_portal', 'ipv6_public_addr_prefix'].forEach(key => {
    const val = cfg[key]
    if (val == null || String(val).trim() === '') {
      data[key] = null
    }
  })
  // 删除空数组字段
  ['peer', 'listeners', 'proxy_network', 'exit_nodes', 'port_forward', 'routes'].forEach(key => {
    if (data[key] == null || data[key].length === 0) {
      data[key] = null
    }
  })
  return data
}

const saveConfig = () => {
  return new Promise(async (resolve, reject) => {
    const valid = await form.value.validate()
    if (!valid) {
      reject();
      toast.error(t('config.validationFailed'))
      return
    }
    const pfError = validatePortForward()
    if (pfError) {
      reject();
      toast.error(pfError)
      return
    }
    const spError = validateSubnetProxy()
    if (spError) {
      reject();
      toast.error(spError)
      return
    }
    const rtError = validateRoutes()
    if (rtError) {
      reject();
      toast.error(rtError)
      return
    }
    const dnsError = validateMagicDns()
    if (dnsError) {
      reject();
      toast.error(dnsError)
      return
    }
    const ipv6Prefix = config.value.ipv6_public_addr_prefix
    if (ipv6Prefix && ipv6Prefix.trim() && !isValidIpv6Cidr(ipv6Prefix)) {
      reject();
      toast.error(t('config.ipv6PublicAddrPrefixInvalid'))
      return
    }      

    const checkStatus = async () => {
      return await api.services.status(selectedConfig.value).then(resp => resp.data).catch(e => {
        console.error('检查服务状态失败: ' + e.message)
        return false
      })
    }
    const autoStart = async () => {
      return await api.services.autoStart(selectedConfig.value, true)
        .then(() => {
          toast.success(platform.value === 'android' ? t('config.autoAndroidStartEnabled') : t('config.autostartSuccess'))
          currentConfigData.value.autostart = true
          currentConfigAutostart.value = true
        }).catch(e => {
          toast.error(t('config.autostartFailed', { error: e.message }))
        })
    }
    const data = buildConfigPayload(selectedConfig.value, showMode.value !== 0)

    api.configs.save(data).then(async res => {
      toast.success(t('config.saveSuccess'))
      configSnapshot.value = JSON.stringify(config.value)
      if (platform.value === 'android' && configList.value.length === 1) {
        await autoStart()
      }
      if (await checkStatus()) {
        const restartLoading = toast.loading(t('config.serviceRestarting'))
            await api.services.restart(selectedConfig.value).then((resp) => {
              const respData = resp.data || {}
              if (respData.rollback) {
                toast.warning(t('config.rollbackRestored') + (respData.error ? `: ${respData.error}` : ''))
              } else if (!respData.success) {
                toast.error(respData.error || t('config.saveFailed'))
              } else {
                toast.success(t('config.serviceStarted'))
              }
            }).finally(() => {
              restartLoading.clear()
            })
      }
      loadOpenwrtStatus()
      if (showMode.value !== 0) {
        exitAddMode(res.data.profile)
      }
    }).catch(e => {
      toast.error(t('config.saveFailed', { error: e.message }))
      reject(e)
    }).finally(() => {
      resolve()
    })
  }).catch(e => {
    console.error('保存配置失败:', e.message)
  })
}

const isUserEdition = () => window.location.href.includes('/EasyTier-EUI.User')

const submitQuickSetup = async (payload) => {
  payload = payload || {}
  const prevConfig = config.value
  const prevSelected = selectedConfig.value

  if (payload.mode === 'join' || payload.mode === 'import') {
    if (!payload.parsedData) throw new Error(t('config.wizard.joinInvalidConfig'))
    config.value = formatBackendConfigToConfig(payload.parsedData) || createDefaultConfigDraft()
    if (isUserEdition()) config.value.flags.no_tun = true
    // 加入网络：原样保留分享配置中的初始节点，不覆盖 peer
  } else {
    const draft = createDefaultConfigDraft()
    if (isUserEdition()) draft.flags.no_tun = true
    draft.network_identity.network_name = (payload.networkName || '').trim()
    draft.network_identity.network_secret = payload.networkSecret || ''
    draft.peer = Array.from(new Set(payload.peers || []))
    config.value = draft
  }

  const networkName = (config.value.network_identity?.network_name || payload.networkName || 'easytier').trim() || 'easytier'
  const desiredProfile = `${networkName}.toml`
  const data = buildConfigPayload(desiredProfile, true)

  let saveRes
  try {
    saveRes = await api.configs.save(data)
  } catch (e) {
    config.value = prevConfig
    selectedConfig.value = prevSelected
    throw e
  }
  const savedProfile = saveRes?.data?.profile || desiredProfile

  // 按向导选择开启/关闭开机自启（Android 为启动重连）
  try {
    await api.services.autoStart(savedProfile, payload.autostart !== false)
  } catch (e) {
    console.error('设置自启失败:', e)
  }

  let serviceOk = true
  let serviceError = ''
  try {
    const restartResp = await api.services.restart(savedProfile)
    const respData = restartResp?.data || {}
    if (respData.rollback) {
      serviceOk = false
      serviceError = t('config.rollbackRestored') + (respData.error ? `: ${respData.error}` : '')
    } else if (!respData.success) {
      serviceOk = false
      serviceError = respData.error || t('config.saveFailed')
    }
  } catch (e) {
    serviceOk = false
    serviceError = e?.message || String(e)
  }

  await loadConfigs()
  selectedConfig.value = savedProfile
  await loadConfig(savedProfile)
  api.peers.publicPeers({ profile: savedProfile }).then(d => {
    publicPeerOptions.value = d.data
  }).catch(() => {})

  return {
    profile: savedProfile,
    networkName: config.value.network_identity?.network_name || networkName,
    networkSecret: config.value.network_identity?.network_secret || payload.networkSecret || '',
    hostname: config.value.hostname || '',
    ipv4: config.value.ipv4 || '',
    serviceOk,
    serviceError,
  }
}

const CHECK_TARGET_PANELS = {
  ipv6: ['advancedOpen', 'hostInfo'],
  lanDiscovery: ['advancedOpen', 'connection'],
  p2pPolicy: ['advancedOpen', 'connection'],
  natTraversal: ['advancedOpen', 'connection'],
  connectionProxy: ['advancedOpen', 'connection'],
  udpFec: ['advancedOpen', 'connection'],
  performance: ['advancedOpen', 'performance'],
  security: ['advancedOpen', 'performance'],
  exitRoutes: ['forwardOpen', 'forward'],
  relayWhitelist: ['forwardOpen', 'forward'],
  localProxy: ['forwardOpen', 'forward'],
}

const handleCheckApply = (patch) => {
  if (!patch || !config.value) return
  if (patch.flags) {
    if (!config.value.flags) config.value.flags = {}
    Object.entries(patch.flags).forEach(([key, val]) => {
      config.value.flags[key] = val
    })
  }
  toast.success(t('config.check.applySuccess'))
}

const saveAndRestartFromCheck = async () => {
  try {
    const valid = await form.value?.validate()
    if (!valid) return { ok: false, error: t('config.validationFailed') }

    const precheck = validatePortForward() || validateSubnetProxy() || validateRoutes() || validateMagicDns()
    if (precheck) return { ok: false, error: precheck }

    const ipv6Prefix = config.value.ipv6_public_addr_prefix
    if (ipv6Prefix && ipv6Prefix.trim() && !isValidIpv6Cidr(ipv6Prefix)) {
      return { ok: false, error: t('config.ipv6PublicAddrPrefixInvalid') }
    }

    const data = buildConfigPayload(selectedConfig.value, showMode.value !== 0)
    let res
    try {
      res = await api.configs.save(data)
    } catch (e) {
      return { ok: false, error: e?.message || String(e) }
    }
    configSnapshot.value = JSON.stringify(config.value)
    const profile = res?.data?.profile || selectedConfig.value

    let serviceOk = true
    let serviceError = ''
    try {
      const restartResp = await api.services.restart(profile)
      const respData = restartResp?.data || {}
      if (respData.rollback) {
        serviceOk = false
        serviceError = t('config.rollbackRestored') + (respData.error ? `: ${respData.error}` : '')
      } else if (!respData.success) {
        serviceOk = false
        serviceError = respData.error || t('config.saveFailed')
      }
    } catch (e) {
      serviceOk = false
      serviceError = e?.message || String(e)
    }

    try {
      await loadConfigs()
      selectedConfig.value = profile
      await loadConfig(profile)
    } catch (e) {
      console.error('保存后刷新配置失败:', e)
    }

    if (!serviceOk) return { ok: false, error: serviceError }
    return { ok: true }
  } catch (e) {
    return { ok: false, error: e?.message || String(e) }
  }
}

const handleCheckGoto = async (target) => {
  showNetworkCheck.value = false
  if (!target) return
  const panel = CHECK_TARGET_PANELS[target]
  if (panel) {
    const [listName, item] = panel
    const listRef = listName === 'forwardOpen' ? forwardOpen : advancedOpen
    if (!listRef.value.includes(item)) listRef.value = [...listRef.value, item]
  }
  await nextTick()
  setTimeout(() => {
    const el = document.getElementById(`check-target-${target}`)
    if (!el) return
    el.scrollIntoView({ behavior: 'smooth', block: 'center' })
    el.classList.add('check-highlight')
    setTimeout(() => el.classList.remove('check-highlight'), 1900)
  }, 360)
}

const openQuickSetupWizard = () => {
  quickSetupOpen.value = true
}

const closeQuickSetupWizard = async () => {
  quickSetupOpen.value = false
  if (configList.value.length === 0) return
  if (!selectedConfig.value) {
    selectedConfig.value = configList.value[0].profile
    await loadConfig(selectedConfig.value)
  }
}

const goToNodesFromWizard = () => {
  quickSetupOpen.value = false
  if (typeof setActiveMenu === 'function') setActiveMenu('nodes')
}

const downloadConfig = async () => {
  const url = api.configs.getShareConfigDownloadUrl(selectedConfig.value)
  const finalUrl = await appendDownloadToken(url)
  openDownloadUrl(finalUrl)
}

const copyConfig = () => {
  api.configs.getShareConfigStr(selectedConfig.value).then(resp => {
    copyToClipboard(resp.data)
    toast.success(t('config.copied'))
  })
}

const openCodePage = () => {
  return new Promise((resolve, reject) => {
    api.configs.getToml(selectedConfig.value).then(res => {
      configToml.value = res.data
      showCodePage.value = true
      resolve()
    }).catch(e => reject(e))
  })
}

const saveToml = () => {
  return new Promise((resolve, reject) => {
    api.configs.saveToml({ toml: configToml.value, _profile: selectedConfig.value }).then(res => {
      toast.success(t('config.saveSuccess'))
      // 先检查服务状态，只有运行中才重启
      api.services.status(selectedConfig.value).then(resp => {
        if (resp.data) {
          const restartLoading = toast.loading(t('config.serviceRestarting'))
          api.services.restart(selectedConfig.value).then((resp) => {
            const data = resp.data || {}
            if (data.rollback) {
              toast.warning(t('config.rollbackRestored') + (data.error ? `: ${data.error}` : ''))
            } else if (!data.success) {
              toast.error(data.error || t('config.saveFailed'))
            } else {
              toast.success(t('config.serviceStarted'))
            }
            loadConfig(selectedConfig.value)
          }).finally(() => {
            restartLoading.clear()
            resolve()
          })
        } else {
          // 服务未运行，跳过重启
          loadConfig(selectedConfig.value)
          resolve()
        }
      }).catch(e => {
        console.error('检查服务状态失败:', e)
        loadConfig(selectedConfig.value)
        resolve()
      })
    }).catch(e => reject(e))
  })
}

const refreshPublicPeerOptions = (refresh = false, doCheck = false) => {
  isRefreshingPublicPeerOptions.value = true
  return new Promise((resolve, reject) => {
    api.peers.publicPeers({ 'profile': selectedConfig.value, 'refresh': refresh }).then(async (data) => {
      publicPeerOptions.value = data.data
      if (refresh) {
        toast.success(t('config.gotLatestNodes'))
      }
      const hasAvailable = data.data.filter(e => e.status == 1).length > 0
      if (doCheck || !hasAvailable) {
        await checkPeers()
      }
    }).finally(() => {
      isRefreshingPublicPeerOptions.value = false
      resolve()
    })
  })
}

const checkPeers = () => {
  return new Promise((resolve, reject) => {
    if (isPeerChecking.value) {
      toast.warning(t('config.checkingNodes'))
      return
    }
    const checkToast = toast.info(t('config.checkingNodesStart'), 30000)
    isPeerChecking.value = true
    api.peers.checkPeers({ 'profile': selectedConfig.value, 'refresh': true }).then(data => {
      publicPeerOptions.value = data.data
      toast.success(t('config.checkSuccess'))
      publicPeerOptions.value.sort((a, b) => {
        const aIn = config.value.peer.includes(a.uri);
        const bIn = config.value.peer.includes(b.uri);
        return bIn - aIn;
      });
    }).catch(() => {
      toast.error(t('config.checkFailed'))
    }).finally(() => {
      isPeerChecking.value = false
      checkToast.clear()
      resolve()
    })
  })
}

const formatDnsConfig = (json) => {
  const dns = json.dns || {}
  const zone = (dns.zone || []).map(z => ({
    origin: z.origin || '',
    ttl: z.ttl != null ? String(z.ttl) : null,
    records: (z.records || []).map(r => ({
      name: r.name || '',
      type: r.type || 'A',
      ttl: r.ttl != null ? String(r.ttl) : null,
      value: r.value != null ? String(r.value) : '',
    })),
  }))
  return {
    domain: dns.domain || '',
    zone,
  }
}

const formatBackendConfigToConfig = (json) => {
  json = json || {}
  // 迁移旧的 flags.tld_dns_zone 到 dns.domain（2.7.1 起被取代）
  if (json.flags?.tld_dns_zone && !(json.dns && json.dns.domain)) {
    if (!json.dns) json.dns = {}
    json.dns.domain = json.flags.tld_dns_zone
  }
  if (json.flags) delete json.flags.tld_dns_zone
  json.peer = (json.peer || []).map(e => e.uri)
  // 如果peer元素不在publicPeerOptions中，直接添加到publicPeerOptions中
  json.peer.forEach(peer => {
    if (!publicPeerOptions.value.some(o => o.uri === peer)) {
      publicPeerOptions.value.unshift({ uri: peer, src_uri: peer, latency: -1, status: -1 })
    }
  })
  json.proxy_network = (json.proxy_network || []).map(e => ({
    subnet_cidr: e.cidr || '',
    mapped_cidr: e.mapped_cidr || ''
  }))
  if (json.socks5_proxy) {
    json.socks5_proxy = json.socks5_proxy.replace('socks5://0.0.0.0:', '')
  }
  if (json.listeners) {
    json.listeners.forEach(e => {
      if (!listenerOptions.value.includes(e)) listenerOptions.value.unshift(e)
    })
  }
  if (json.flags?.mtu) json.flags.mtu = ensureInt(json.flags.mtu)
  if (json.flags?.multi_thread_count) json.flags.multi_thread_count = ensureInt(json.flags.multi_thread_count)
  if (json.flags?.instance_recv_bps_limit) json.flags.instance_recv_bps_limit = ensureInt(json.flags.instance_recv_bps_limit)
  return  {
    ...json,
    hostname: json.hostname ?? '',
    ipv4: json.ipv4 ?? '',
    routes: json.routes || [],
    listeners: json.listeners || [],
    exit_nodes: json.exit_nodes || [],
    port_forward: json.port_forward || [],
    peer: json.peer || [],
    socks5_proxy: json.socks5_proxy ?? null,
    dns: formatDnsConfig(json),
    ipv6_public_addr_provider: json.ipv6_public_addr_provider ?? false,
    ipv6_public_addr_auto: json.ipv6_public_addr_auto ?? false,
    ipv6_public_addr_prefix: json.ipv6_public_addr_prefix ?? '',
    flags: {
      ...json.flags,
      mtu: json.flags?.mtu ?? undefined,
      multi_thread_count: json.flags?.multi_thread_count ?? undefined,
    }
  }
}

const syncOpenwrtAccess = () => {
  const saved = openwrtStatus.value.profiles?.[selectedConfig.value]?.access || {}
  openwrtAccess.et_to_lan = !!saved.et_to_lan
  openwrtAccess.et_to_wan = !!saved.et_to_wan
  openwrtAccess.lan_to_et = !!saved.lan_to_et
  openwrtAccess.wan_to_et = !!saved.wan_to_et
}

const applyOpenwrtStatus = (data) => {
  const status = data || {}
  openwrtStatus.value = {
    supported: !!status.supported,
    enabled: !!status.enabled,
    profiles: status.profiles && typeof status.profiles === 'object' ? status.profiles : {},
    managed_profiles: Array.isArray(status.managed_profiles) ? status.managed_profiles : [],
    warnings: Array.isArray(status.warnings) ? status.warnings : [],
    last_error: status.last_error || '',
  }
  syncOpenwrtAccess()
}

const loadOpenwrtStatus = async () => {
  if (platform.value !== 'openwrt') return
  try {
    const { data } = await api.openwrt.getStatus()
    applyOpenwrtStatus(data)
  } catch (e) {
    console.error('loadOpenwrtStatus failed:', e)
    applyOpenwrtStatus({ supported: false, enabled: false })
  }
}

const toggleOpenwrtAccess = async (key, val) => {
  if (platform.value !== 'openwrt' || !openwrtAvailable.value || openwrtAccessSaving[key]) return
  const enabled = typeof val === 'boolean' ? val : !!openwrtAccess[key]
  openwrtAccess[key] = enabled
  openwrtAccessSaving[key] = true
  try {
    const { data } = await api.openwrt.setProfile(selectedConfig.value, {
      et_to_lan: !!openwrtAccess.et_to_lan,
      et_to_wan: !!openwrtAccess.et_to_wan,
      lan_to_et: !!openwrtAccess.lan_to_et,
      wan_to_et: !!openwrtAccess.wan_to_et,
    })
    applyOpenwrtStatus(data)
    toast.success(t('config.openwrt.saved'))
  } catch (e) {
    openwrtAccess[key] = !enabled
    toast.error(e?.message || t('config.openwrt.saveFailed'))
  } finally {
    openwrtAccessSaving[key] = false
  }
}

watch(
  () => [selectedConfig.value, openwrtStatus.value],
  () => syncOpenwrtAccess()
)

const loadConfig = (profile) => {
  isLoadingConfig.value = true
  advancedOpen.value = []
  forwardOpen.value = []
  dnsOpen.value = []
  return api.configs.get(profile).then(data => {
    const json = data?.data || {}
    config.value = formatBackendConfigToConfig(json)
    // 快照与 config 赋值同拍写入，避免中间态被判为"脏"而闪一次蓝色
    configSnapshot.value = JSON.stringify(config.value)
    configLoaded.value = true
    // 渲染后若子组件对 config 做过规整，再用规整后的值校准一次快照
    nextTick(() => {
      configSnapshot.value = JSON.stringify(config.value)
    })
    loadOpenwrtStatus()
  }).finally(() => {
    isLoadingConfig.value = false
  })
}

const loadConfigs = async () => {
  try {
    const res = await api.configs.listConfigFiles()
    if (res && res.data) {
      await nextTick()
      configList.value = res.data
    } else {
      configList.value = []
    }
  } catch (error) {
    if (!error.skipToast) {
      toast.error(t('config.loadConfigListFailed', { error: error.message || t('config.unknown') }))
    }
  } finally {
    isLoadingConfigList.value = false
  }
}

const onConfigSwitch = async (profile) => {
  const cfg = configList.value.find(c => c.profile === profile)
  if (cfg) {
    try {
      await loadConfig(cfg.profile)
    } catch (error) {
      toast.error(t('config.loadConfigFailed', { error: error.message || t('config.unknown') }))
    }
  }
}

watch(advancedOpen, (newVal) => {
  if (newVal?.includes('hostInfo')) {
    nextTick(() => {
      setTimeout(() => {
        advancedRenderKeys.value.hostInfo++
      }, 350)
    })
  }
  if (newVal?.includes('connection')) {
    nextTick(() => {
      setTimeout(() => {
        advancedRenderKeys.value.connection++
      }, 350)
    })
  }
  if (newVal?.includes('performance')) {
    nextTick(() => {
      setTimeout(() => {
        advancedRenderKeys.value.performance++
      }, 350)
    })
  }
})

watch(forwardOpen, (newVal) => {
  if (newVal?.includes('forward')) {
    nextTick(() => {
      setTimeout(() => {
        forwardRenderKey.value++
      }, 350)
    })
  }
})

watch(dnsOpen, (newVal) => {
  if (newVal?.includes('dns')) {
    nextTick(() => {
      setTimeout(() => {
        dnsRenderKey.value++
      }, 350)
    })
  }
})

watch(showShareConfigType, async (newVal) => {
  if (newVal) {
    shareQrDataUrl.value = ''
    try {
      const resp = await api.configs.getShareConfigStr(selectedConfig.value)
      const configStr = resp.data
      const svg = await QRCode.toString(configStr, {
        type: 'svg',
        errorCorrectionLevel: 'M',
        margin: 4,
        color: { dark: '#000000', light: '#ffffff' },
      })
      shareQrDataUrl.value = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`
    } catch (err) {
      console.error('Generate QR code failed:', err)
    }
  } else {
    shareQrDataUrl.value = ''
  }
})

const deleteCurrentConfig = async () => {
  const cfg = currentConfigData.value
  if (!cfg || !cfg.profile) return
  isDeletingConfig.value = true
  return new Promise(async(resolve, reject) => {
    try {
      const isRunning = await api.services.status(selectedConfig.value).then(resp => resp.data)
      if (isRunning) {
        const stoping = toast.loading(t('config.serviceStopping'))
        await api.services.stop(selectedConfig.value).then(() => toast.success(t('config.serviceStopped'))).finally(() => {
          stoping.clear()
        })
        // 停止et服务可能本地网络会有波动，导致下一次请求被被阻断
        await new Promise(r => setTimeout(r, 2000));
      }
      await api.configs.delete(cfg.profile)
      toast.success(t('config.configDeleted'))
      await loadConfigs()
      if (configList.value.length > 0) {
        selectedConfig.value = configList.value[0].profile
        await loadConfig(configList.value[0].profile)
      } else {
        selectedConfig.value = ''
      }
      resolve()
    } catch (error) {
      toast.error(t('config.configDeleteFailed', { error: error.message }))
      reject(error)
    } finally {
      isDeletingConfig.value = false
    }
  })
}

const beforeCloseCreateDilog = async (action, done) => {
  try {
    if (action === 'confirm') {
      if (confirmCreateConfig()) {
        done()
      }
    } else if (action === 'cancel') {
      await exitAddMode()
      done()
    }
  } catch {
    done()
  }
}

const onCreateDialogClosed = () => {
}

// 快照初值直接对齐 config 的初始对象，让首帧就判定为"未修改"
const configSnapshot = ref(JSON.stringify(config.value))
const isConfigDirty = computed(() => {
  if (showMode.value !== 0) return true
  if (!configLoaded.value) return false
  return configSnapshot.value !== JSON.stringify(config.value)
})

/**
 * 更多菜单分组。
 *
 * 结构：{ id, items, switchRow? }
 *  - items: 执行动作的菜单项
 *  - switchRow: 可选的状态开关行（当前只有「开机自启」）
 *
 * 为什么把开机自启从工具栏移到这里：
 *   移动端工具栏原本被「开关 + 标签」占掉约 108px，
 *   360px 屏上配置下拉只剩 104px，配置名被压到无法辨认。
 *   移入菜单后下拉恢复到 192px。
 *   状态仍可见——配置下拉里的循环箭头图标用颜色表示自启状态（见 #selected 模板）。
 */
const moreMenuGroups = computed(() => [
  {
    id: 'add',
    items: [
      {
        key: 'wizard',
        label: 'config.wizard.entry',
        icon: mdiShapeSquareRoundedPlus,
        action: () => { quickSetupOpen.value = true; showMoreMenu.value = false; vibrate() }
      },
      {
        key: 'custom',
        label: 'config.editAdd',
        icon: mdiPlus,
        action: () => { showCreateDialog.value = true; showMode.value = 1; showMoreMenu.value = false; vibrate() }
      }
    ]
  },
  {
    id: 'tools',
    items: [
      {
        key: 'networkCheck',
        label: 'config.check.entry',
        icon: mdiStethoscope,
        action: () => { showNetworkCheck.value = true; showMoreMenu.value = false; vibrate() }
      }
    ]
  },
  {
    id: 'props',
    switchRow: {
      // Android 无「开机自启」概念，此处语义是「启动时重连」
      label: platform.value === 'android' ? 'config.androidAutostart' : 'config.autostart',
      // 与配置下拉使用同一图标，帮助用户建立「此图标 = 自启状态」的关联
      icon: mdiAutorenew,
      active: currentConfigAutostart.value,
      loading: changingAutostart.value,
      onChange: (val) => {
        vibrate()
        handleSwitchChange(currentConfigData.value, 'autostart', val)
      }
    },
    items: [
      {
        key: 'rename',
        label: 'config.rename',
        icon: mdiSquareEditOutline,
        loading: isRenaming.value,
        action: () => { startEditName(); showMoreMenu.value = false; vibrate() }
      },
      {
        key: 'share',
        label: 'config.shareNetwork',
        icon: mdiShareOutline,
        action: () => { showShareConfigType.value = true; showMoreMenu.value = false; vibrate() }
      },
      {
        key: 'editFile',
        label: 'config.editFile',
        icon: mdiDrawPen,
        loading: false,
        action: () => { openCodePage(); showMoreMenu.value = false; vibrate() }
      }
    ]
  },
  {
    id: 'danger',
    items: [
      {
        key: 'delete',
        label: 'config.delete',
        icon: mdiTrashCanOutline,
        danger: true,
        loading: isDeletingConfig.value,
        action: () => { showDeleteDialog.value = true; showMoreMenu.value = false; vibrate() }
      }
    ]
  }
])

const confirmCreateConfig = () => {
  if (!newConfigName.value.trim()) {
    toast.warning(t('config.profileNameRequired'))
    return false
  }
  const name = newConfigName.value.trim()
  const profile = name ? `${name}.toml` : ''
  config.value = {}
  config.value._profile = profile
  config.value.dhcp = true,
  config.value.listeners = [],
  config.value.peer = [],
  config.value.proxy_network = [],
  config.value.network_identity = { network_name: '', network_secret: '' },
  config.value.ipv6_public_addr_provider = false,
  config.value.ipv6_public_addr_auto = false,
  config.value.ipv6_public_addr_prefix = '',
  config.value.flags = {
    bind_device: true,
    enable_ipv6: true,
    // proxy_forward_by_system: false,
    enable_encryption: true,
    private_mode: true,
    multi_thread: true,
    latency_first: true,
  }
  configList.value.push({ 'profile': profile, 'name': name, 'autostart': false })
  selectedConfig.value = profile
  newConfigName.value = ''
  return true
}

const startEditName = () => {
  const cfg = currentConfigData.value
  editNameValue.value = cfg.name || ''
  showRenameDialog.value = true
}

const confirmEditName = async (action, done) => {
  if (action === 'cancel') {
    return done()
  }
  if (action !== 'confirm') {
    return
  }
  const newName = editNameValue.value.trim()
  if (!newName) {
    toast.warning(t('config.nameRequired'))
    return
  }
  if (newName === currentConfigData.value.name) {
    showRenameDialog.value = false
    return done()
  }
  isRenaming.value = true
  const loadingToast = toast.loading(t('config.renaming'))
  try {
    const isRunning = await api.services.status(selectedConfig.value).then(resp => resp.data)
    if (isRunning) {
      const stoping = toast.loading(t('config.serviceStopping'))
      await api.services.stop(selectedConfig.value).then(() => toast.success(t('config.serviceStopped'))).finally(() => {
        stoping.clear()
      })
      // 停止et服务可能本地网络会有波动，导致下一次请求被被阻断
      await new Promise(r => setTimeout(r, 2000));
    }
    const res = await api.configs.rename(selectedConfig.value, newName+'.toml').catch(error => {
      toast.error(t('config.configRenameFailed', { error: error.message }))
      throw error
    })
    toast.success(t('config.configRenamed'))
    await loadConfigs()
    selectedConfig.value = res.data.profile
    currentConfigData.value.name = res.data.name
    showRenameDialog.value = false
    if (isRunning) {
      const starting = toast.loading(t('config.serviceStarting'))
      await api.services.start(selectedConfig.value).then(() => toast.success(t('config.serviceStarted')))
      .finally(() => {
        starting.clear()
      })
    }
  } finally {
    isRenaming.value = false
    loadingToast.clear()
    return done()
  }
}

const handleSwitchChange = async (cfg, field, val) => {
  cfg[field] = val
  if (field === 'autostart') {
    try {
      changingAutostart.value = true
      await api.services.autoStart(cfg.profile, val)
      if (platform.value === 'android') {
        toast.success(val ? t('config.autoAndroidStartEnabled') : t('config.autoAndroidStartDisabled'))
      } else {
        toast.success(val ? t('config.autostartEnabled') : t('config.autostartDisabled'))
      }
      await loadConfigs()
    } catch (error) {
      cfg[field] = !val
    } finally {
      changingAutostart.value = false
    }
  }
}

const setupShowMode = async (mode) => {
  return new Promise(async(resolve, reject) => {
    showMode.value = mode
    if (mode === 2) {
      refreshPublicPeerOptions(false, false)
      showCreateDialog.value = true
    }
  }).finally(() => {
    resolve()
  })
}

const exitAddMode = async (showProfile) => {
  showMode.value = 0
  showCreateDialog.value = false
  newConfigName.value = ''
  if (showProfile) {
    await loadConfigs()
    selectedConfig.value = showProfile || selectedConfig.value
    await loadConfig(selectedConfig.value)
  }
}

const getLanIps = () => {
  api.configs.getLanIps().then(data => {
    lanIps.value = data.data
  })
}

const addExitNode = () => {
  if (!customExitNode.value.trim()) {
    toast.warning(t('config.exitNodeRequired'))
    return
  }
  const error = validateIP(customExitNode.value.trim(), t('config.exitNodes'))
  if (error) {
    toast.warning(error)
    return
  }
  if (!config.value.exit_nodes) {
    config.value.exit_nodes = []
  }
  if (config.value.exit_nodes.includes(customExitNode.value.trim())) {
    toast.warning(t('config.exitNodeExists', { name: customExitNode.value.trim() }))
    return
  }
  config.value.exit_nodes.push(customExitNode.value.trim())
  customExitNode.value = ''
}

const addRoute = () => {
  if (!customRoute.value.trim()) {
    toast.warning(t('config.routeRequired'))
    return
  }
  if (!routeRegex.test(customRoute.value.trim())) {
    toast.warning(t('config.invalidRouteFormat'))
    return
  }
  if (!config.value.routes) {
    config.value.routes = []
  }
  if (config.value.routes.includes(customRoute.value.trim())) {
    toast.warning(t('config.routeExists', { name: customRoute.value.trim() }))
    return
  }
  config.value.routes.push(customRoute.value.trim())
  customRoute.value = ''
}

const validatePortForward = () => {
  if (!config.value.port_forward) return null
  const entries = config.value.port_forward
  for (let i = 0; i < entries.length; i++) {
    const item = entries[i]
    if (!item.bind_addr || !item.bind_addr.trim()) {
      return `端口转发[${i + 1}]本地IP端口不能为空`
    }
    const error1 = validateIPPort(item.bind_addr.trim(), `端口转发[${i + 1}]本地IP端口`)
    if (error1) return error1
    if (!item.dst_addr || !item.dst_addr.trim()) {
      return `端口转发[${i + 1}]虚拟网络IP端口不能为空`
    }
    const error2 = validateIPPort(item.dst_addr.trim(), `端口转发[${i + 1}]虚拟网络IP端口`)
    if (error2) return error2
  }
  return null
}

const addPortForward = () => {
  if (!config.value.port_forward) {
    config.value.port_forward = []
  }
  const error = validatePortForward()
  if (error) {
    toast.warning(error)
    return
  }
  config.value.port_forward.push({ proto: 'tcp', bind_addr: '', dst_addr: '' })
}

const removePortForward = (index) => {
  config.value.port_forward.splice(index, 1)
}

// ===== Magic DNS =====
const dnsNameRegex = /^[a-zA-Z0-9._*-]+\.?$/
const dnsRecordNameRegex = /^@$|^\*$|^[a-zA-Z0-9._*-]+$/

const isValidDnsName = (v) => {
  if (!v || v === '.' || /\s/.test(v)) return false
  return dnsNameRegex.test(v)
}

const isValidDnsRecordName = (v) => {
  if (!v || /\s/.test(v)) return false
  return dnsRecordNameRegex.test(v)
}

const ensureDnsZone = () => {
  if (!config.value.dns) {
    config.value.dns = { domain: '', zone: [] }
  }
  if (!config.value.dns.zone) {
    config.value.dns.zone = []
  }
}

const addDnsZone = () => {
  ensureDnsZone()
  const zones = config.value.dns.zone
  for (let i = 0; i < zones.length; i++) {
    const z = zones[i]
    if (!z.origin || !z.origin.trim()) {
      toast.warning(t('config.dnsZoneOriginRequired', { index: i + 1 }))
      return
    }
  }
  config.value.dns.zone.push({ origin: '', ttl: null, records: [] })
}

const removeDnsZone = (index) => {
  config.value.dns.zone.splice(index, 1)
}

const ensureZoneRecords = (zone) => {
  if (!zone.records) {
    zone.records = []
  }
}

const addDnsRecord = (zoneIndex) => {
  ensureDnsZone()
  const zone = config.value.dns.zone[zoneIndex]
  if (!zone) return
  ensureZoneRecords(zone)
  const error = validateDnsRecords(zone, zoneIndex)
  if (error) {
    toast.warning(error)
    return
  }
  zone.records.push({ name: '', type: 'A', ttl: null, value: '' })
}

const removeDnsRecord = (zoneIndex, recordIndex) => {
  const zone = config.value.dns.zone[zoneIndex]
  if (zone && zone.records) {
    zone.records.splice(recordIndex, 1)
  }
}

const validateDnsRecords = (zone, zoneIndex) => {
  const records = zone.records || []
  for (let j = 0; j < records.length; j++) {
    const r = records[j]
    if (!r.name || !r.name.trim()) {
      return t('config.dnsRecordNameRequired', { zone: zoneIndex + 1, index: j + 1 })
    }
    if (!isValidDnsRecordName(r.name.trim())) {
      return t('config.dnsRecordNameInvalid', { zone: zoneIndex + 1, index: j + 1 })
    }
    if (r.value == null || !String(r.value).trim()) {
      return t('config.dnsRecordValueRequired', { zone: zoneIndex + 1, index: j + 1 })
    }
  }
  return null
}

const validateMagicDns = () => {
  if (!config.value.dns) return null
  const domain = (config.value.dns.domain || '').trim()
  if (domain && !isValidDnsName(domain)) {
    return t('config.dnsDomainInvalid')
  }
  const zones = config.value.dns.zone || []
  for (let i = 0; i < zones.length; i++) {
    const z = zones[i]
    if (!z.origin || !z.origin.trim()) {
      return t('config.dnsZoneOriginRequired', { index: i + 1 })
    }
    if (!isValidDnsName(z.origin.trim())) {
      return t('config.dnsZoneOriginInvalid', { index: i + 1 })
    }
    const error = validateDnsRecords(z, i)
    if (error) return error
  }
  return null
}

const normalizeTtl = (v) => {
  if (v == null || v === '') return null
  const n = parseInt(v, 10)
  return isNaN(n) ? null : n
}

const buildDnsForSave = () => {
  const dns = (config.value && config.value.dns) || { domain: '', zone: [] }
  const domain = (dns.domain || '').trim()
  const zone = (dns.zone || [])
    .filter(z => z && (z.origin || '').trim())
    .map(z => {
      const result = { origin: z.origin.trim() }
      const ttl = normalizeTtl(z.ttl)
      if (ttl != null) result.ttl = ttl
      const records = (z.records || [])
        .filter(r => r && (r.name || '').trim() && r.value != null && String(r.value).trim())
        .map(r => {
          const rec = { name: r.name.trim(), type: r.type || 'A', value: String(r.value) }
          const rttl = normalizeTtl(r.ttl)
          if (rttl != null) rec.ttl = rttl
          return rec
        })
      if (records.length) result.records = records
      return result
    })
  return {
    hasContent: !!domain || zone.length > 0,
    data: { domain: domain || null, zone },
  }
}

// 各记录类型的“值”示例（用于动态占位符，帮助用户理解 RDATA 格式）
// 按通用 DNS 惯例给示例，重点让用户看懂「这一栏该填什么」，而非特定实现细节
const dnsRecordValueExamples = {
  A: '10.0.0.1',
  AAAA: 'fd00::10',
  CNAME: 'mydns.test',
  MX: '10 mail.example.test.',
  SRV: '10 5 5060 sip.example.test.',
  TXT: '"v=spf1 -all"',
  NS: 'ns1.example.test.',
  PTR: 'nas.example.test.',
  CAA: '0 issue "letsencrypt.org"',
  SOA: 'ns1.example.test. admin.example.test. 1 3600 600 86400 60',
}

const dnsRecordValuePlaceholder = (type) => {
  return t('config.dnsRecordValueExamplePrefix') + (dnsRecordValueExamples[type] || '10.0.0.1')
}

// 根据 origin + 记录名拼出完整域名，用于实时预览
const dnsRecordFqdn = (zone, record) => {
  const origin = ((zone && zone.origin) || '').trim().replace(/\.+$/, '')
  const name = ((record && record.name) || '').trim()
  if (!name && !origin) return ''
  if (name === '@') return origin || '@'
  if (name.endsWith('.')) return name.replace(/\.+$/, '')
  if (name === '*') return origin ? `*.${origin}` : '*'
  return origin ? `${name}.${origin}` : name
}

const dnsDeleteZoneIndex = ref(null)
const showDnsDeleteConfirm = computed({
  get: () => dnsDeleteZoneIndex.value !== null,
  set: (v) => { if (!v) dnsDeleteZoneIndex.value = null },
})

const requestRemoveDnsZone = (index) => {
  dnsDeleteZoneIndex.value = index
}

const confirmDnsZoneDelete = () => {
  if (dnsDeleteZoneIndex.value == null) return
  removeDnsZone(dnsDeleteZoneIndex.value)
  dnsDeleteZoneIndex.value = null
}

const addDnsExample = () => {
  ensureDnsZone()
  const zones = config.value.dns.zone
  const origin = 'example.test.'
  if (zones.some(z => (z.origin || '').trim() === origin)) {
    toast.warning(t('config.dnsExampleExists'))
    return
  }
  zones.push({
    origin,
    ttl: '60',
    records: [
      // A：把主机名指向虚拟网络内的 IP
      { name: 'nas', type: 'A', ttl: null, value: '10.0.0.1' },
      // CNAME：给同一设备起别名（值是目标域名，不是记录名）
      { name: 'dns', type: 'CNAME', ttl: null, value: 'mydns.test' },
    ],
  })
}

const toolbarScrolled = ref(false)

// 滚动条显隐已由 main.js 的全局监听统一处理，这里只保留工具栏状态
const handleContentScroll = (e) => {
  toolbarScrolled.value = e.target.scrollTop > 4
}

onMounted(async () => {
  resizeHandler = () => {
    isMobile.value = window.innerWidth < 768
  }
  window.addEventListener('resize', resizeHandler)
  // 如果是用户版（非管理员权限），则开启no_tun
  if (isUserEdition()) {
    config.value.flags.no_tun = true
  }
  api.settings.getSysInfo().then(data => {
    platform.value = data.data.platform
    if (platform.value === 'openwrt') loadOpenwrtStatus()
  })
  getLanIps()
  await loadConfigs()
  if (configList.value.length == 0) {
    return
  }
  selectedConfig.value = configList.value[0].profile
  await loadConfig(configList.value[0].profile)
  api.peers.publicPeers({'profile': selectedConfig.value}).then(async data => {
    publicPeerOptions.value = data.data
  })
})

onUnmounted(() => {
  quickSetupOpen.value = false
  if (resizeHandler) {
    window.removeEventListener('resize', resizeHandler)
    resizeHandler = null
  }
})
</script>

<style scoped>
.config-page {
  display: flex;
  flex-direction: column;
  flex: 1 1 0%;
  width: 100%;
  max-width: 1040px;
  margin: 0 auto;
  height: 100%;
  min-width: 0;
  min-height: 0;
  overflow: hidden;
}

.config-else-wrapper {
  flex: 1;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  min-height: 0;
}

.config-skeleton {
  display: flex;
  flex-direction: column;
  height: 100%;
  overflow: hidden;
}

/* ── 工具栏骨架 ── */
.sk-toolbar {
  flex-shrink: 0;
  position: relative;
  /* 与 .config-page-toolbar 对齐：左右 16px 外边距对齐内容区卡片，圆角条带 */
  margin: 0 16px 12px;
  padding: 14px 20px;
  /* 与 PageToolbar 的 min-height 对齐，保证骨架与真实工具栏等高 */
  min-height: var(--toolbar-height, 68px);
  border-radius: 12px;
  background: var(--color-body);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}

.sk-toolbar::after {
  content: '';
  position: absolute;
  left: 0;
  right: 0;
  bottom: 0;
  height: 1px;
  pointer-events: none;
  background: linear-gradient(
    90deg,
    transparent 0,
    var(--color-outline-variant) max(32px, 5%),
    var(--color-outline-variant) calc(100% - max(32px, 5%)),
    transparent 100%
  );
}

.sk-toolbar-right {
  display: flex;
  align-items: center;
  gap: 8px;
}

/* 通用圆角条 */
.sk-pill {
  border-radius: 7px;
  background: rgba(var(--color-on-surface-rgb, 0, 0, 0), 0.05);
  overflow: hidden;
  position: relative;
}

html.dark .sk-pill {
  background: rgba(255, 255, 255, 0.05);
}

.sk-pill-select {
  height: 40px;
  width: 180px;
  border-radius: 8px;
}

.sk-pill-btn {
  height: 40px;
  width: 64px;
  border-radius: 8px;
}

.sk-pill-btn-sm {
  width: 36px;
}

.sk-pill-icon {
  height: 24px;
  width: 24px;
  border-radius: 6px;
  flex-shrink: 0;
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
    rgba(var(--color-primary-rgb, 37, 99, 235), 0.10) 20%,
    rgba(var(--color-primary-rgb, 37, 99, 235), 0.18) 40%,
    rgba(var(--color-primary-rgb, 37, 99, 235), 0.10) 60%,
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

/* ── 内容骨架 ── */
.sk-content {
  flex: 1;
  overflow-y: auto;
  /* 与真实 .content-area 一致：上边距 4px、左右 16px、底部留出底部导航空间 */
  margin-top: 4px;
  padding: 0 16px calc(64px + var(--safe-area-inset-bottom, 0px) + 16px);
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.sk-section {
  padding: 20px;
  border-radius: 16px;
  background: var(--color-surface-container-low);
  box-shadow: var(--card-shadow);
  display: flex;
  flex-direction: column;
  gap: 12px;
  animation: sk-slideUp 0.4s ease both;
}

@keyframes sk-slideUp {
  from { opacity: 0; transform: translateY(6px); }
  to { opacity: 1; transform: translateY(0); }
}

.sk-section-title {
  padding-bottom: 8px;
  border-bottom: 1px solid var(--color-outline-variant);
}

.sk-collapse-title {
  display: flex;
  align-items: center;
  gap: 10px;
  padding-bottom: 4px;
}

.sk-pill-title {
  height: 18px;
  width: 120px;
  border-radius: 9px;
}

.sk-pill-label {
  height: 12px;
  width: 72px;
  border-radius: 6px;
}

.sk-pill-input {
  height: 32px;
  width: 100%;
  border-radius: 8px;
}

.sk-pill-select-input {
  height: 32px;
}

/* 并排输入行 */
.sk-input-row {
  display: flex;
  gap: 12px;
}

.sk-field-half {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

/* chip 多选 */
.sk-chip-select {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.sk-pill-chip {
  height: 40px;
  border-radius: 10px;
}

/* 复选框网格 */
.sk-feature-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(130px, 1fr));
  gap: 8px 16px;
}

.sk-feature-item {
  display: flex;
  align-items: center;
  gap: 8px;
}

.sk-pill-check {
  height: 16px;
  width: 16px;
  border-radius: 4px;
  flex-shrink: 0;
}

.sk-pill-feature-label {
  height: 14px;
  width: 80px;
  border-radius: 7px;
}

.sk-divider {
  height: 1px;
  background: var(--color-outline-variant);
  margin: 4px 0;
}

/* ── 骨架屏遮罩层（切换配置时） ── */
.sk-overlay {
  position: absolute;
  inset: 0;
  z-index: 100;
  background: var(--color-surface);
  opacity: 0.6;
  border-radius: 16px;
  cursor: wait;
}

/* ── 表单骨架（切换配置时） ── */
.sk-config-section {
  margin: 0 16px;
  padding: 18px 20px;
  border-radius: 14px;
  /* 与真实 .config-section 保持同底色，避免骨架期与数据期底色跳变 */
  background: var(--color-surface-container-low);
  box-shadow: var(--card-shadow);
  display: flex;
  flex-direction: column;
  gap: 14px;
  animation: sk-slideUp 0.4s ease both;
}

.sk-config-section + .sk-config-section {
  margin-top: var(--section-gap);
}

.empty-state-full {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  flex: 1;
  gap: 16px;
  padding: 48px 24px;
}

.empty-title {
  font-size: 18px;
  font-weight: 700;
  color: var(--color-text);
  margin: 0;
}

.empty-hint {
  font-size: 14px;
  color: var(--color-text-disabled);
  margin: 0 0 8px;
}

.empty-actions {
  width: 100%;
  max-width: 320px;
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.empty-quick-add,
.empty-custom-add {
  width: 100%;
}

.empty-row {
  display: flex;
  gap: 12px;
}

.empty-row-btn {
  flex: 1;
  min-width: 0;
  width: 160px;
  white-space: nowrap;
}

.empty-custom-add {
  margin-top: 0;
  /*background-color: var(--color-surface-container);*/
}

.config-page-toolbar {
  /* 左右外边距对齐 .content-area 的 16px 内边距，让工具栏与下方卡片左右边缘一致；
     内缩成条带后需要圆角；内边距与卡片 20px 对齐，工具栏内控件与卡片内容对齐 */
  --pt-margin: 0 16px 12px;
  --pt-margin-mobile: 16px 16px 8px;
  --pt-radius: 12px;
  --pt-pad-x: 20px;
  --pt-pad-x-mobile: 16px;
}

.exit-add-btn {
  color: var(--color-on-surface-variant) !important;
  padding-left: 0 !important;
  padding-right: 8px !important;
  gap: 4px;
  flex-shrink: 0;
}

.exit-add-label {
  margin-left: 2px;
}

.save-btn {
  min-width: 72px;
}

.save-btn-idle {
  color: var(--color-on-surface-variant) !important;
  background: var(--color-surface-container) !important;
  box-shadow: none !important;
}

.toolbar-icon-btn {
  width: 40px;
  height: 40px;
  min-width: 40px;
  flex-shrink: 0;
}

.config-switcher {
  min-width: 180px;
  max-width: 260px;
}

/*.config-switcher :deep(.var-select__menu) {*/
/*  background: var(--color-surface-container) !important;*/
/*}*/

.config-option {
  display: flex;
  align-items: center;
  gap: 8px;
}

.config-option span {
  white-space: nowrap;
}

.config-option-dot.running {
  background: var(--color-success);
}

.content-area {
  flex: 1;
  overflow-y: auto;
  padding: 0 16px 10px;
  margin-top: 4px;
  position: relative;
  padding-bottom: calc(64px + var(--safe-area-inset-bottom, 0px) + 16px);
  /* 滚动条已由 App.vue 全局统一（延迟隐藏），此处不再单独定义 */
}

.config-section {
  margin: 0 0 var(--section-gap);
  padding: 20px;
  border-radius: 16px;
  background: var(--color-surface-container-low) !important;
  border: none;
  box-shadow: var(--card-shadow);
}

.merged-section {
  display: flex;
  flex-direction: column;
  padding-bottom: 20px;
  background: var(--color-surface-container-low) !important;
  border: none;
  box-shadow: var(--card-shadow);
}

.section-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 16px;
  flex-wrap: wrap;
}

.section-header-left {
  display: flex;
  align-items: center;
  gap: 12px;
}

.section-header-doc {
  display: flex;
  align-items: center;
  gap: 8px;
}

.section-header-doc a {
  display: flex;
  align-items: center;
  gap: 4px;
  text-decoration: none;
}

.section-header-doc a span {
  font-size: 13px;
  color: var(--color-primary);
}

.section-title {
  font-size: 16px;
  font-weight: 700;
  color: var(--color-text);
}

/* ===== 节点下拉框优化样式 ===== */
.peer-cell {
  padding: 8px 0;
}

.peer-cell-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 12px;
  flex-wrap: wrap;
  gap: 8px;
}

.peer-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-shrink: 0;
}


/* ===== 已选中节点 chip =====
   URI 长度已在 JS 层（ellipsisPeerUri）截断，这里负责布局与高度控制。
   不再依赖 CSS text-overflow——Varlet 的 chip 嵌套每层都是 flex 子项
   且默认 min-width:auto，逐层撑破后只会被外层 overflow:hidden 硬切，
   ellipsis 不生效（详见 ellipsisPeerUri 的注释）。

   ⚠ 高度限制必须加在 .peer-selected 上：
   用了自定义 #selected 插槽后，Varlet 不再渲染 .var-select__chips，
   规则加在那一层完全无效（这是之前"限高失效、全部铺开"的原因）。 */
.peer-select {
  max-width: 100%;
}

.peer-selected {
  display: flex;
  flex-wrap: wrap;
  /* 换行后各行从顶部开始排列，滚动时不会因居中而错位 */
  align-content: flex-start;
  align-items: center;
  gap: 0;
  min-width: 0;
  /* 只显示 1.5 个 chip（每行 24px 高 + 上下 margin 4px = 28px，1.5 行 ≈ 42px），
     露出的半行提示「还有更多」，超出部分滚动查看。
     滚动条样式由 App.vue 全局统一（延迟隐藏）。 */
  max-height: 42px;
  overflow-y: auto;
}

.peer-selected-chip {
  max-width: 100%;
}

/* 移动端已选节点只展示 1 个 chip，其余折叠为 +N 计数 */
.peer-more-count {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  height: 24px;
  padding: 0 8px;
  margin: 2px 0 2px 2px;
  border-radius: 12px;
  background: var(--color-surface-container);
  color: var(--color-text-secondary);
  font-size: 12px;
  font-weight: 600;
  line-height: 1;
}

.peer-select :deep(.var-chip) {
  margin: 2px 4px 2px 0;
}
/* .var-option .var-checkbox--unchecked {
  background: var(--color-text) !important;
  color: var(--color-text) !important;
} */

/* 自定义输入区域 */
.peer-custom-input {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 12px 16px;
  border-bottom: 1px solid var(--color-outline-variant);
  /* background: var(--color-surface-container-high); */
}

.peer-custom-field {
  flex: 1;
}

/* 选项列表容器 */
.peer-options-list {
  max-height: 320px;
  /* overflow-y: auto; */
}

/* 单个选项卡片 */
.peer-option-wrapper {
  padding: 4 !important;
  margin: 0 !important;
  height: auto !important;
  min-height: auto !important;

}

.peer-option-wrapper :deep(.var-option__cover) {
  padding: 0 !important;
}

.peer-card {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  padding: 10px 14px;
  margin: 4px 8px;
  border-radius: 10px;
  transition: all 0.2s ease;
  cursor: pointer;
  border: 1px solid transparent;
}

.peer-card:hover {
  background: var(--color-surface-container-high);
  border-color: var(--color-outline-variant);
}

/* 左侧信息区 */
.peer-info {
  display: flex;
  flex-direction: column;
  gap: 3px;
  flex: 1;
  min-width: 0;
  overflow: hidden;
}

.peer-primary-uri {
  font-size: 15px;
  font-weight: 500;
  color: var(--color-text);
  line-height: 1.4;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.peer-secondary-uri {
  font-size: 12px;
  color: var(--color-text-secondary);
  line-height: 1.3;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* 标签样式 */
.peer-tag {
  display: inline-flex;
  align-items: center;
  padding: 1px 6px;
  margin-right: 4px;
  border-radius: 4px;
  font-size: 11px;
  font-weight: 500;
  line-height: 1.5;
  white-space: nowrap;
}

.relay-tag {
  background: var(--color-info-container);
  color: var(--color-on-info-container);
}

.latency-good {
  background: var(--snackbar-success-background);
  color: var(--color-on-success-container);
}

.latency-normal {
  background: var(--color-info-container);
  color: var(--color-on-info-container);
}

.latency-bad {
  background: var(--color-danger-container);
  color: var(--color-on-danger-container);
}

.unavailable-tag {
  background: var(--color-danger);
  color: var(--color-on-danger);
}

.dynamic-tag {
  background: var(--color-success-container);
  color: var(--color-on-success-container);
}

/* 右侧状态区 */
.peer-status-area {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-shrink: 0;
  margin-top: 2px;
}

.status-dot {
  display: inline-block;
  width: 10px;
  height: 10px;
  border-radius: 50%;
  flex-shrink: 0;
}

.status-online {
  background: var(--color-success);
  box-shadow: 0 0 0 2px rgba(var(--color-success-rgb, 76, 175, 80), 0.2);
}

.status-offline {
  background: var(--color-danger);
  opacity: 0.8;
}

/* 下拉面板滚动条已由 App.vue 全局统一（延迟隐藏） */

/* 选中态优化 */
.peer-option-wrapper :deep(.var-option--selected) .peer-card {
  background: var(--color-primary-container);
  border-color: var(--color-primary);
}

/* ===== 配置面板通用样式 ===== */
.config-section-panel {
  margin-top: var(--section-gap);
  border-radius: 16px;
  overflow: hidden;
  background: var(--color-surface-container-low) !important;
  border: none;
  box-shadow: var(--card-shadow);
}

.config-section + .config-section-panel {
  margin-top: 0;
}

:deep(.panel-section-inner .var-collapse-item) {
  border-radius: 12px;
  overflow: hidden;
  background: transparent !important;
}

:deep(.panel-section-inner .var-collapse-item__header) {
  padding: 12px 16px;
}

:deep(.panel-section-inner .var-divider) {
  margin: 8px 0;
}

.collapse-title {
  display: flex;
  align-items: center;
  gap: 8px;
}

.flags-content {
  display: flex;
  flex-direction: column;
  gap: 24px;
  padding: 8px 0;
}

.section-subtitle {
  font-size: 14px;
  font-weight: 700;
  color: var(--color-text);
  margin-bottom: 12px;
}

.field-hint {
  font-size: 12px;
  color: var(--color-text-secondary);
  margin-top: 4px;
  line-height: 1.4;
}

.check-highlight {
  animation: check-target-pulse 1.8s ease;
  border-radius: 12px;
}

@keyframes check-target-pulse {
  0%, 40% {
    box-shadow: 0 0 0 3px rgba(var(--color-primary-rgb, 37, 99, 235), 0.5);
    background-color: rgba(var(--color-primary-rgb, 37, 99, 235), 0.12);
  }
  100% {
    box-shadow: 0 0 0 3px rgba(var(--color-primary-rgb, 37, 99, 235), 0);
    background-color: transparent;
  }
}

.udp-fec-title {
  display: flex;
  align-items: center;
  gap: 8px;
}

.udp-fec-title :deep(.var-chip) {
  /* 用语义色而非硬编码：亮暗模式各有一套，避免暗色下白底黄字刺眼 */
  background: var(--color-warning-container) !important;
  color: var(--color-on-warning-container) !important;
}

.feature-section {
  margin-bottom: 8px;
}

.feature-grid {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 12px;
}

.feature-item {
  display: flex;
  align-items: center;
  gap: 4px;
}

.help-icon {
  color: var(--color-primary);
  cursor: pointer;
  transition: color 0.2s;
}

.help-icon:hover {
  color: var(--color-info);
}

.input-section {
  display: flex;
  flex-direction: column;
  min-width: 0;
}

.input-row {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 16px;
}

.input-row.single-column {
  grid-template-columns: 1fr;
}

.subgroup-block {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.subgroup-block > .section-subtitle {
  margin-bottom: 0;
}

.forward-content {
  display: flex;
  flex-direction: column;
  gap: 24px;
  padding: 8px 0;
}

.forward-section {
  margin-bottom: 8px;
}

.port-forward-table {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.port-forward-row {
  display: grid;
  grid-template-columns: 100px 1fr 1fr 60px;
  gap: 12px;
  align-items: center;
}

.subnet-proxy-row {
  display: grid;
  grid-template-columns: 1fr 1fr 60px;
  gap: 12px;
  align-items: center;
}

.dns-record-row {
  /* 各列：记录名 / 类型 / 值 / TTL / 操作
     TTL 列原先仅 90px，放不下 placeholder 且数字易被挤压，放宽到 120px；
     同时从值列（1.4fr）回收，值通常较长但仍保有足够空间 */
  grid-template-columns: 1fr 110px 1.3fr 120px 60px;
}

.dns-master-switch {
  gap: 8px;
}

.dns-master-label {
  font-size: 14px;
  color: var(--color-text);
}

.dns-body {
  display: flex;
  flex-direction: column;
  gap: 24px;
  transition: opacity 0.2s;
}

.dns-body-disabled {
  opacity: 0.55;
  pointer-events: none;
}

.dns-zone-section-title .section-subtitle {
  margin-bottom: 0;
}

.dns-zone-list {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.dns-zone-card {
  border-left: 3px solid var(--color-primary);
  background: rgba(var(--color-surface-container-rgb, 226, 236, 250), 0.12);
  border-radius: 12px;
  padding: 12px 14px;
  margin-bottom: 0;
}

.dns-zone-card .port-forward-table {
  margin-top: 24px;
}

.dns-zone-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 12px;
}

.dns-zone-title {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 14px;
  font-weight: 700;
  color: var(--color-text);
  min-width: 0;
}

.dns-zone-origin {
  font-weight: 400;
  color: var(--color-text-secondary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.dns-record-preview {
  grid-column: 1 / -1;
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  color: var(--color-text-secondary);
  padding: 2px 4px 0;
  line-height: 1.5;
}

.dns-record-preview-domain {
  font-weight: 700;
  color: var(--color-primary);
  word-break: break-all;
}

.dns-record-preview-arrow {
  color: var(--color-text-secondary);
}

.dns-record-preview-value {
  color: var(--color-info);
  word-break: break-all;
}

.dns-empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 10px;
  padding: 24px 12px;
  border: 1px dashed var(--color-outline-variant);
  border-radius: 12px;
  text-align: center;
}

.dns-empty-icon {
  opacity: 0.6;
}

.dns-empty-text {
  margin: 0;
  font-size: 13px;
  color: var(--color-text-secondary);
}

.dns-actions {
  display: flex;
  gap: 12px;
  flex-wrap: wrap;
}

.port-forward-header {
  font-size: 13px;
  font-weight: 700;
  color: var(--color-text);
  padding: 0 4px;
}

.port-forward-cell {
  min-width: 0;
}

.port-forward-label {
  display: none;
  font-size: 12px;
  font-weight: 700;
  color: var(--color-text-secondary);
  margin-bottom: 4px;
}

.port-forward-actions {
  display: flex;
  align-items: center;
  justify-content: center;
}

.port-forward-add-row {
  display: flex;
  justify-content: flex-start;
  padding-top: 4px;
}

/* ===== 代码编辑器 ===== */
.code-editor-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 28px 24px 18px;
  background: var(--color-surface-container) !important;
  border-bottom: 1px solid var(--color-outline);
  flex-shrink: 0;
}

.code-editor-header :deep(.var-button--mini) {
  min-width: 24px !important;
  height: 24px !important;
  padding: 0 4px !important;
}

.code-editor-header :deep(.var-button--mini .var-icon) {
  font-size: 16px !important;
}

.editor-title {
  font-size: 16px;
  font-weight: 700;
  color: var(--color-primary);
  letter-spacing: 0.5px;
}

.code-editor-content {
  padding: 0;
  background: #0d1117;
}


/* ===== 内联样式迁移 ===== */
.fast-setting-hint {
  font-size: 13px;
  color: var(--color-warning);
  margin-top: 8px;
}

.fast-setting-mode-hint {
  font-size: 12px;
  color: var(--color-warning);
  margin-top: 8px;
}

.eye-icon {
  cursor: pointer;
  opacity: 0.54;
}

.code-editor-wrapper {
  height: 100%;
  width: 100%;
  display: flex;
  flex-direction: column;
  margin: 0;
  padding: 0;
}

.code-editor-content-area {
  flex: 1;
  min-height: 0;
  overflow: auto;
  margin: 0;
  padding: 0;
}

.code-editor-inner {
  height: 100%;
  width: 100%;
}

.help-content {
  padding: 24px;
  max-width: 100%;
  font-size: 14px;
  margin-top: 10px;
}

.help-paragraph {
  margin: 10px 0;
}

.help-bold {
  font-weight: bold;
}

.help-content :deep(.var-table__main),
.help-content :deep(.var-table) {
  border-radius: 16px 16px 16px 16px !important;
}

.help-content th {
  position: sticky;
  top: 0;
  z-index: 10;
  color: var(--color-text) !important;
  background: var(--color-surface-container) !important;
}

.help-content tr {
  --table-tbody-td-text-color: var(--color-text) !important;
  background: rgba(var(--color-surface-container-rgb, 226, 236, 250), 0.1) !important;
}

/* ===== Deep 覆盖 ===== */
:deep(.var-form) {
  display: flex;
  flex-direction: column;
  /* gap: 16px; */
}

:deep(.var-select__placeholder) {
  color: var(--color-text-disabled);
}

:deep(.var-chip) {
  background: var(--color-primary-container) !important;
  color: var(--color-on-primary-container) !important;
}

:deep(.var-chip__close) {
  color: var(--color-on-primary-container) !important;
}

:deep(.var-checkbox__text) {
  color: var(--color-text);
}

:deep(.var-collapse-item__header) {
  color: var(--color-text);
}

:deep(.var-collapse-item__title) {
  color: var(--color-text);
}

/*:deep(.var-select__menu) {*/
/*  background-color: var(--color-surface-container-low) !important;*/
/*}*/

/* 代码编辑器滚动条：常显（不参与全局延迟隐藏）
   编辑代码时需要明确知道当前位置，滚动条是重要导航元素 */
.code-editor-content {
  scrollbar-width: thin;
  scrollbar-color: var(--color-outline) transparent;
}

.code-editor-content::-webkit-scrollbar {
  width: 10px;
  height: 10px;
}

.code-editor-content::-webkit-scrollbar-track {
  background: rgba(255, 255, 255, 0.05);
  border-radius: 5px;
}

.code-editor-content::-webkit-scrollbar-thumb {
  /* 编辑器背景恒为深色 #0d1117（不随主题变化），
     所以滚动条必须用固定浅色，不能用 --color-outline（暗色主题下是深灰，会看不见） */
  background: rgba(255, 255, 255, 0.22);
  border-radius: 5px;
  border: 2px solid transparent;
  background-clip: padding-box;
}

.code-editor-content::-webkit-scrollbar-thumb:hover {
  background: rgba(255, 255, 255, 0.4);
  background-clip: padding-box;
}

@keyframes spin {
  from { transform: rotate(0deg); }
  to { transform: rotate(360deg); }
}

.is-spinning {
  animation: spin 1s linear infinite;
}

/* ===== 响应式：移动端主布局（页面容器 / 工具栏 / 骨架屏 / 卡片内边距） ===== */
@media (max-width: 767px) {
  .config-page {
    display: flex;
    flex-direction: column;
    height: 100%;
    max-width: none;
    margin: 0;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
    /*padding-bottom: calc(64px + var(--safe-area-inset-bottom, 0px) + 16px);*/
  }

  .config-else-wrapper {
    flex: 1;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    min-width: 0;
    min-height: 0;
  }

  /* 与节点页保持一致：固定 160px。
     不用 flex:1（会吃掉全部剩余空间，配置名短时留大片空白），
     也不用 fit-content（宽度随配置名变化，右侧按钮组位置会抖动）。 */
  .config-switcher {
    min-width: 140px;
    max-width: 140px;
    flex: 0 0 auto;
  }

  /* 骨架屏与真实布局对齐：工具栏内边距/间距、内容区内边距、卡片内边距 */
  .sk-toolbar {
    margin: 16px 16px 8px;
    padding: 10px 16px;
    /* 移动端 PageToolbar 不再固定条带高度，骨架同步取消 */
    min-height: 0;
  }

  .sk-content {
    /* 对齐移动端 .content-area：无上边距，内边距 8px 16px + 底部导航留白 */
    margin-top: 0;
    padding: 8px 16px calc(64px + var(--safe-area-inset-bottom, 0px) + 16px);
    gap: var(--section-gap);
  }

  .sk-section {
    padding: var(--mobile-card-pad, 16px);
    border-radius: var(--mobile-card-radius, 16px);
    box-shadow: none;
  }

  .save-btn {
    min-width: 56px;
    padding: 0 12px;
  }

  .exit-add-label {
    display: none;
  }

  .exit-add-btn {
    padding-right: 4px !important;
  }

  .toolbar-icon-btn {
    width: 36px;
    height: 36px;
    min-width: 36px;
  }

  .content-area {
    padding: 8px var(--mobile-card-pad, 16px);
    margin-top: 0;
    padding-bottom: calc(64px + var(--safe-area-inset-bottom, 0px) + 16px);
  }

  /* 移动端卡片减负：统一 16px 内边距/圆角，弱化阴影 */
  .config-section {
    margin: 0 0 var(--section-gap);
    padding: var(--mobile-card-pad, 16px);
    border-radius: var(--mobile-card-radius, 16px);
    box-shadow: none;
  }

  /* 暗色模式去掉阴影后补一层很淡的边框，保持卡片与画布的层次 */
  html.dark .config-section,
  html.dark .config-section-panel {
    border: 1px solid rgba(var(--color-outline-variant-rgb), 0.55);
  }

  .section-header {
    margin-bottom: 12px;
  }

  .input-row {
    grid-template-columns: 1fr;
  }

  .peer-card {
    padding: 8px 10px;
    margin: 2px 4px;
  }

  .peer-primary-uri {
    font-size: 15px;
  }

  .peer-secondary-uri {
    font-size: 11px;
  }

  .peer-tag {
    font-size: 11px;
    padding: 1px 4px;
  }

  .code-editor-header {
    padding: 20px 16px 14px;
    flex-wrap: wrap;
    gap: 8px;
  }

  .editor-title {
    font-size: 14px;
  }

  /* 端口转发移动端卡片布局 */
  .port-forward-header {
    display: none;
  }

  .config-section-panel {
    margin-top: var(--section-gap);
    border-radius: var(--mobile-card-radius, 16px);
    box-shadow: none;
  }

  .port-forward-row {
    grid-template-columns: 1fr;
    gap: 4px;
    padding: 12px;
    border: 1px solid var(--color-outline-variant);
    border-radius: 12px;
    background: rgba(var(--color-surface-container-rgb, 226, 236, 250), 0.08);
    color: var(--color-text);
  }

  .port-forward-label {
    display: block;
  }

  .port-forward-cell {
    display: flex;
    flex-direction: column;
  }

  .port-forward-actions {
    flex-direction: row;
    justify-content: flex-end;
    padding-top: 4px;
  }
}

/* 移动端端口转发暗色模式 */
html.dark .port-forward-row {
  background: rgba(var(--color-surface-container-rgb, 51, 65, 85), 0.1);
}

/* ===== 响应式：移动端表单密度（特性网格 / 节点状态 / 端口转发） ===== */
@media (max-width: 767px) {
  .feature-grid {
    grid-template-columns: 1fr;
  }
  
  .peer-status-area {
    flex-direction: column;
    align-items: flex-end;
    gap: 4px;
  }

  .port-forward-row {
    padding: 10px;
    border-radius: 10px;
  }

  .port-forward-label {
    font-size: 11px;
  }
}

/* OpenWrt 网络集成 */
.openwrt-hint {
  margin: 4px 0 8px;
  font-size: 12px;
  line-height: 1.5;
  color: var(--color-text-secondary, var(--color-on-surface-variant));
}

.openwrt-warning {
  margin: 6px 0;
  font-size: 12px;
  line-height: 1.5;
  color: var(--color-warning, #f59e0b);
}

.openwrt-access-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.openwrt-access-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 8px 10px;
  border-radius: 8px;
  background: var(--color-surface-container);
}

.openwrt-access-label {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
  font-size: 13px;
  min-width: 0;
}

.openwrt-risk-chip {
  flex-shrink: 0;
}

.share-qr-area {
  display: flex;
  flex-direction: column;
  align-items: center;
  padding: 16px 16px 8px 16px;
}

.share-qr-img {
  width: 280px;
  height: 280px;
  border: 2px solid var(--color-outline);
  border-radius: 12px;
}

.share-qr-hint {
  margin-top: 8px;
  font-size: 12px;
  color: var(--color-text-secondary);
  text-align: center;
}
</style>

<!-- 全局样式 - 解决 Varlet 下拉菜单样式穿透问题 -->
<style>
/* 编辑配置弹窗：底部弹出层必须给定高度，否则内容层会随 TOML 行数
   从 bottom:0 向上生长，超过视口后上半部分永远无法滚动到（顶部被裁掉）。
   圆角、定位、玻璃质感由 App.vue 全局规则负责，这里只声明编辑器专属的高度与深色面 */
.var-popup .var-popup__content.code-editor-popup {
  height: 88%;
  display: flex;
  flex-direction: column;
  background: #0d1117 !important;
}

html.dark .var-popup .var-popup__content.code-editor-popup {
  background: #0d1117 !important;
}

@media (max-width: 767px) {
  .var-popup .var-popup__content.code-editor-popup {
    /* 根容器高度已由 App.vue 锚定为 --app-height；减去顶部留白与状态栏安全区，
       让弹窗顶部落在状态栏下方并保留呼吸空间，底部仍贴边 */
    height: calc(100% - 24px - var(--safe-area-inset-top, env(safe-area-inset-top, 0px)));
  }
}

/* 节点选择下拉菜单样式 */
.var-select-dropdown .peer-option-wrapper {
  padding: 0;
  margin: 0;
}

.var-select-dropdown .var-cell {
  padding: 8px 12px;
  border-bottom: 1px solid var(--color-outline-variant);
}

.var-select-dropdown .var-cell__title {
  font-size: 14px;
  font-weight: 700;
  color: var(--color-text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.var-select-dropdown .var-cell__description {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.var-select-dropdown .peer-info {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.var-select-dropdown .peer-sub-uri {
  font-size: 12px;
  color: var(--color-text-secondary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.var-select-dropdown .peer-tags {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
}

.var-select-dropdown .peer-tag {
  font-size: 11px;
  padding: 2px 8px;
  border-radius: 4px;
  font-weight: 500;
}

.var-select-dropdown .latency-tag {
  background-color: var(--color-primary-container);
  color: var(--color-on-primary-container);
}

.var-select-dropdown .latency-good {
  background-color: var(--color-success);
  color: #fff;
}

.var-select-dropdown .latency-normal {
  background-color: var(--color-warning);
  color: #fff;
}

.var-select-dropdown .latency-bad {
  background-color: var(--color-danger);
  color: #fff;
}

.var-select-dropdown .relay-tag {
  background-color: var(--color-info);
  color: #fff;
}

.var-select-dropdown .dynamic-tag {
  background-color: var(--color-primary);
  color: #fff;
}

.var-select-dropdown .var-cell__extra {
  display: flex;
  align-items: center;
  gap: 6px;
}

.var-select-dropdown .status-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  flex-shrink: 0;
}

.var-select-dropdown .status-online {
  background-color: var(--color-success);
}

.var-select-dropdown .status-offline {
  background-color: var(--color-danger);
}

.var-select-dropdown .peer-status-area {
  display: flex;
  align-items: center;
  gap: 6px;
}

/* 移动端适配 */
@media (max-width: 767px) {
  .var-select-dropdown .var-cell {
    padding: 6px 10px;
  }
  
  .var-select-dropdown .var-cell__title {
    font-size: 13px;
  }
  
  .var-select-dropdown .peer-primary-uri {
    font-size: 13px;
  }
  
  .var-select-dropdown .peer-secondary-uri {
    font-size: 11px;
    gap: 4px;
  }
  
  .var-select-dropdown .peer-tag {
    font-size: 11px;
    padding: 1px 4px;
  }
  
  .var-select-dropdown .var-cell__extra {
    gap: 4px;
  }
  
  .var-select-dropdown .peer-status-area {
    gap: 4px;
  }
}

/* ========== 更多菜单弹出层 ========== */
.more-menu {
  min-width: 185px;
  padding: 6px;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.more-menu-group {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 4px 0;
}

.more-menu-group + .more-menu-group {
  border-top: 1px solid var(--color-outline-variant);
}

.more-menu .var-button {
  display: inline-flex !important;
  justify-content: flex-start;
  padding: 10px 14px;
  font-size: 14px;
  font-weight: 500;
  border-radius: 10px;
  gap: 12px;
  min-height: 44px;
  background: transparent !important;
  border: none !important;
  box-shadow: none !important;
}

.more-menu .var-button:hover {
  background: rgba(128, 128, 128, 0.15) !important;
}

.more-menu .menu-icon {
  width: 20px;
  height: 20px;
  margin-right: 6px;
  flex-shrink: 0;
}

.more-menu .menu-item-btn {
  color: var(--color-on-surface-variant) !important;
}

.more-menu .menu-item-btn:hover {
  color: var(--color-on-surface) !important;
}

.more-menu .delete-btn,
.more-menu .delete-btn:hover {
  color: var(--color-danger) !important;
}

/* 菜单内的开关行：左图标 + 标签 + 右侧 switch。
   与下方「执行动作」的按钮区分：这里不触发菜单关闭，只切换状态。
   尺寸与 .more-menu .var-button 对齐（min-height 44 / padding 10px 14px）。 */
.menu-switch-row {
  display: flex;
  align-items: center;
  gap: 12px;
  min-height: 44px;
  padding: 10px 14px;
  border-radius: 10px;
  color: var(--color-on-surface-variant);
  font-size: 14px;
  font-weight: 500;
}

.menu-switch-label {
  flex: 1 1 auto;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.more-menu-mobile {
  min-width: 160px;
  max-width: calc(100vw - 24px);
  max-height: calc(var(--app-height, 100vh) - 120px);
  overflow-y: auto;
  padding: 4px 0 4px 4px;
  margin-right: 4px;
  gap: 4px;
  overscroll-behavior: contain;
  /* 滚动条样式由 App.vue 全局统一（移动端隐藏） */
}

.more-menu-mobile .more-menu-group {
  padding: 2px 0;
  gap: 0;
}

.more-menu-mobile .var-button {
  min-height: 42px;
  padding: 8px 12px;
  font-size: 14px;
  gap: 10px;
}

/* 移动端开关行跟随菜单项密度 */
.more-menu-mobile .menu-switch-row {
  min-height: 42px;
  padding: 8px 12px;
  gap: 10px;
}

.more-menu-mobile .menu-icon {
  width: 20px;
  height: 20px;
  margin-right: 2px;
}
</style>