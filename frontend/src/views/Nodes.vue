<template>
  <div class="nodes-page" :class="{ 'card-mode': isMobile && useMobileList, 'single-node-type': isSingleNodeType }">
    <!-- 页面工具栏 -->
    <PageToolbar :scrolled="toolbarScrolled">
      <template #leading>
        <var-select
          variant="outlined"
          class="config-select"
          size="small"
          v-model="selectedConfig"
          @change="handleConfigChange"
          :placeholder="$t('nodes.selectConfig')"
        >
          <template #selected>
            <div class="config-option">
              <svg-icon size="16" type="mdi" :path="mdiCircle" :color="serviceRunning ? 'var(--color-success)' : 'var(--color-text-disabled)'"></svg-icon>
              <span>{{ truncateText(selectedConfig?.replace('.toml', '')) }}</span>
            </div>
          </template>
          <var-option
            v-for="cfg in configList"
            :key="cfg.profile"
            :label="cfg.name"
            :value="cfg.profile"
          >
            <div class="config-option">
              <svg-icon size="16" type="mdi" :path="mdiCircle" :color="cfg.running ? 'var(--color-success)' : 'var(--color-text-disabled)'"></svg-icon>
              <span>{{ truncateText(cfg.name) }}</span>
            </div>
          </var-option>
        </var-select>
      </template>

      <template #actions>
        <var-button
          text
          class="toolbar-text-btn"
          :title="$t('nodes.log')"
          :aria-label="$t('nodes.log')"
          @click="showLogViewer = true"
        >
          <svg-icon type="mdi" :path="mdiTextBoxSearchOutline" size="18"></svg-icon>
          <span class="toolbar-btn-label">{{ $t('nodes.log') }}</span>
        </var-button>
        <var-loading type="circle" v-if="serviceOperating" />
        <var-button
          type="primary"
          size="normal"
          auto-loading
          class="service-btn"
          @click="startService"
          v-if="selectedConfig && !serviceRunning && !serviceOperating"
        >
          {{ $t('nodes.start') }}
        </var-button>
        <var-button
          type="danger"
          size="normal"
          auto-loading
          class="service-btn"
          @click="showStopConfirm = true; vibrate()"
          v-if="serviceRunning && !serviceOperating"
        >
          {{ $t('nodes.stop') }}
        </var-button>
      </template>
    </PageToolbar>

    <!-- 数据表格 -->
    <var-paper class="table-container" :elevation="0">
      <div class="list-header">
        <div class="list-stats">
          <span class="stat-item">
            <svg-icon type="mdi" :path="mdiServerOutline" size="14" class="stat-icon" />
            <span class="stat-label">{{ $t('nodes.normalNodes') }}</span>
            <span class="stat-value">{{ normalNodes.length }}</span>
          </span>
          <span class="stat-sep"></span>
          <span class="stat-item">
            <svg-icon type="mdi" :path="mdiCloudOutline" size="14" class="stat-icon" />
            <span class="stat-label">{{ $t('nodes.serverNodes') }}</span>
            <span class="stat-value">{{ serverNodes.length }}</span>
          </span>
        </div>
        <var-button
          text
          round
          class="toolbar-icon-btn"
          @click="showFilterMenu = true; vibrate()"
        >
          <svg-icon type="mdi" :path="mdiTune" size="20" color="var(--color-on-surface-variant)"></svg-icon>
        </var-button>
      </div>
      <div class="table-wrapper" ref="tableWrapper">
        <!-- 骨架屏 - PC 表格骨架 -->
        <div v-if="loadingSkeleton && !useMobileList" class="skeleton-container skeleton-pc">
          <div class="sk-pc-header">
            <div class="sk-pill sk-pill-hdr" v-for="n in Math.min(visibleColumns.length, 6)" :key="'h'+n">
              <div class="sk-breathe"></div>
            </div>
          </div>
          <div class="sk-pc-body">
            <div v-for="row in 6" :key="row" class="sk-pc-row" :style="{ animationDelay: `${row * 0.05}s` }">
              <div class="sk-pc-cell" v-for="n in Math.min(visibleColumns.length, 6)" :key="n">
                <div class="sk-pill" :style="{ width: skeletonWidths[(n - 1) % skeletonWidths.length] }">
                  <div class="sk-breathe"></div>
                </div>
              </div>
            </div>
          </div>
        </div>
        <!-- 骨架屏 - 移动端卡片骨架 -->
        <div v-else-if="loadingSkeleton && useMobileList" class="skeleton-container skeleton-mobile">
          <div v-for="card in 5" :key="card" class="sk-card" :style="{ animationDelay: `${card * 0.08}s` }">
            <!-- <div class="sk-card-top">
              <div class="sk-card-title"><div class="sk-breathe"></div></div>
            </div> -->
            <div class="sk-card-meta">
              <div class="sk-chip sk-chip-sm"><div class="sk-breathe"></div></div>
              <div class="sk-chip sk-chip-md"><div class="sk-breathe"></div></div>
            </div>
            <div class="sk-card-chips">
              <div class="sk-chip sk-chip-sm"><div class="sk-breathe"></div></div>
              <div class="sk-chip sk-chip-md"><div class="sk-breathe"></div></div>
              <div class="sk-chip sk-chip-lg"><div class="sk-breathe"></div></div>
            </div>
          </div>
        </div>
        
        <!-- 实际表格 - PC模式 -->
        <table v-else-if="!isMobile || !useMobileList" class="data-table" :class="{ 'mobile-hidden': isMobile && useMobileList }">
          <thead class="fixed-header">
            <tr>
              <th 
                v-for="(col, index) in visibleColumns" 
                :key="col.key"
                :class="{ 'fixed-col': index === 0 }"
              >
                {{ col.label }}
              </th>
            </tr>
          </thead>
          <tbody>
            <tr v-if="topSpacerHeight > 0" aria-hidden="true">
              <td :colspan="visibleColumns.length" :style="{ height: topSpacerHeight + 'px', padding: 0, border: 'none' }"></td>
            </tr>
            <template v-for="node in virtualFilteredNodes" :key="node.id" >
            <tr :class="{ 'has-info': (showRelayPath && node.relay_path && node.relay_path.length && expandedRelayNodes.has(node.id)) || (showProxyInfo && node.proxy_cidrs && node.proxy_cidrs.length && expandedProxyNodes.has(node.id)) }">
              <td 
                v-for="(col, index) in visibleColumns" 
                :key="col.key"
                :class="{ 'fixed-col': index === 0 }"
              >
                <template v-if="col.key === 'cost'">
                  <span 
                    v-if="node.relay_path && node.relay_path.length"
                    class="relay-toggle" 
                    @click="toggleRelay(node.id)"
                  >
                    <var-badge 
                      :type="node.cost === 'Local' ? 'info' : (node.cost === 'p2p' ? 'success' : 'primary')" 
                      :value="parseNode(node, col.key)"
                    />
                    <span class="relay-arrow">{{ expandedRelayNodes.has(node.id) ? '▾' : '▸' }}</span>
                  </span>
                  <var-badge 
                    v-else
                    :type="node.cost === 'Local' ? 'info' : (node.cost === 'p2p' ? 'success' : 'primary')" 
                    :value="parseNode(node, col.key)"
                  />
                </template>
                <template v-else-if="col.key === 'ipv4'">
                  <div class="ipv4-cell">
                    <span class="cell-text" @click="handleClickCell(node, col.key)">{{ parseNode(node, col.key) }}</span>
                    <span
                      v-if="showProxyInfo && node.proxy_cidrs && node.proxy_cidrs.length"
                      class="proxy-toggle"
                      @click="toggleProxy(node.id)"
                    >
                      <svg-icon size="12" type="mdi" :path="mdiArrowDecisionOutline" />
                      <span class="proxy-count">{{ node.proxy_cidrs.length }}</span>
                      <span class="proxy-arrow">{{ expandedProxyNodes.has(node.id) ? '▾' : '▸' }}</span>
                    </span>
                  </div>
                </template>
                <template v-else-if="col.key === 'lat_ms'">
                  <span class="cell-text" :class="{ 'lat-medium': node.lat_ms >= 60 && node.lat_ms <= 150, 'lat-high': node.lat_ms > 150 }" @click="handleClickCell(node, col.key)">{{ parseNode(node, col.key) }}</span>
                </template>
                <template v-else-if="col.key === 'loss_rate'">                  
                  <span class="cell-text" :class="{ 'loss-medium': parseFloat(node.loss_rate) > 0 && parseFloat(node.loss_rate) <= 1, 'loss-high': parseFloat(node.loss_rate) > 1 }">
                    {{ parseNode(node, 'loss_rate') }}
                  </span>
                </template>
                <template v-else-if="['cidr', 'version'].includes(col.key)">
                  <span class="cell-text cell-text-long">
                    {{ parseNode(node, col.key) }}
                  </span>
                </template>
                <template v-else>
                  <help-tip v-if="col.key === 'hostname'" trigger="hover" :content="parseNode(node, col.key) + (node['peer_uri'] ? '\n' + node['peer_uri'] : '')">
                    <span class="cell-text" @click="handleClickCell(node, col.key)">{{ parseNode(node, col.key) }}</span>
                  </help-tip>
                  <help-tip v-else-if="['tunnel_proto'].includes(col.key)" trigger="hover" :content="parseNode(node, col.key)">
                    <span class="cell-text" @click="handleClickCell(node, col.key)">{{ parseNode(node, col.key) }}</span>
                  </help-tip>
                  <span v-else class="cell-text" @click="handleClickCell(node, col.key)">{{ parseNode(node, col.key) }}</span>
                </template>
              </td>
            </tr>
            <tr v-if="(showRelayPath && node.relay_path && node.relay_path.length && expandedRelayNodes.has(node.id)) || (showProxyInfo && node.proxy_cidrs && node.proxy_cidrs.length && expandedProxyNodes.has(node.id))" class="info-row">
              <td></td>
              <td :colspan="visibleColumns.length - 1">
                <div class="info-section">
                  <div v-if="showRelayPath && node.relay_path && node.relay_path.length && expandedRelayNodes.has(node.id)" class="relay-section">
                    <div class="relay-section-header">
                      <span class="relay-section-title">{{ $t('nodes.nextRelayHop') }}</span>
                      <span class="relay-connector">→</span>
                      <help-tip trigger="hover" :content="node.relay_path[0]?.hostname || ''">
                        <span class="relay-hop-name">{{ node.relay_path[0]?.hostname || '?' }}</span>
                      </help-tip>
                      <help-tip v-if="node.relay_path[0]?.remote_addrs?.length" trigger="hover" :content="node.relay_path[0].remote_addrs[0]">
                        <span class="relay-hop-url relay-hop-url-single">{{ formatRelayUrl(node.relay_path[0].remote_addrs[0]) }}</span>
                      </help-tip>
                    </div>
                  </div>
                  <div v-if="showProxyInfo && node.proxy_cidrs && node.proxy_cidrs.length && expandedProxyNodes.has(node.id)" class="proxy-section">
                    <div class="proxy-section-header">
                      <span class="proxy-section-title"><svg-icon type="mdi" :path="mdiVectorLink" size="10"></svg-icon> {{ $t('nodes.proxyInfo') }}</span>
                      <span v-if="node.proxy_info && node.proxy_info.length" class="proxy-section-summary">
                        {{ node.proxy_info.length }} {{ $t('nodes.proxyActive') }}
                      </span>
                      <span v-else class="proxy-section-summary">
                        0 {{ $t('nodes.proxyActive') }}
                      </span>
                    </div>
                    <div class="proxy-cidr-list">
                      <div class="proxy-cidr-row" v-for="cidr in node.proxy_cidrs" :key="cidr">
                        <span
                          class="proxy-status-dot"
                          :class="node.proxy_info && node.proxy_info.some(p => proxyIpMatchesCidr(p.proxy_ip, cidr)) ? 'dot-active' : 'dot-inactive'"
                        ></span>
                        <span class="proxy-cidr-ip" @click="handleClickCell({ipv4: cidr}, 'ipv4')">{{ cidr }}</span>
                        <span class="proxy-cidr-ports">
                          <template v-if="node.proxy_info && node.proxy_info.some(p => proxyIpMatchesCidr(p.proxy_ip, cidr))">
                            <template v-for="(p, pi) in node.proxy_info.filter(p => proxyIpMatchesCidr(p.proxy_ip, cidr))" :key="pi">
                              <span class="proxy-ip-text" @click="handleClickCell({ipv4: p.proxy_ip}, 'ipv4')">{{ p.proxy_ip }}</span>
                              <span
                                v-for="(t, ti) in p.transport_type"
                                :key="pi + '-' + ti"
                                class="proxy-port-tag"
                              >{{ t }}</span>
                            </template>
                          </template>
                          <span v-else class="proxy-no-traffic">-</span>
                        </span>
                      </div>
                    </div>
                  </div>
                </div>
              </td>
            </tr>
          </template>
            <tr v-if="bottomSpacerHeight > 0" aria-hidden="true">
              <td :colspan="visibleColumns.length" :style="{ height: bottomSpacerHeight + 'px', padding: 0, border: 'none' }"></td>
            </tr>
          </tbody>
        </table>

        <!-- 移动端卡片列表 -->
        <div v-else class="mobile-node-list">
          <div 
            v-for="node in filteredNodes" 
            :key="node.id" 
            class="node-card"
            :class="{ 'node-server': node.type === 'server' }"
          >
            <div class="node-card-header">
              <div class="node-ip-row">
                <svg-icon
                  type="mdi"
                  :path="node.type === 'server' ? mdiCloudOutline : mdiServerOutline"
                  size="16"
                  class="node-type-icon"
                />
                <span class="node-ip" @click="handleClickCell(node, 'ipv4')">{{ node.ipv4 || node.hostname || '' }}</span>
                <span
                  v-if="showProxyInfo && node.proxy_cidrs && node.proxy_cidrs.length"
                  class="proxy-toggle proxy-toggle-mobile"
                  @click="toggleProxy(node.id)"
                >
                  <svg-icon size="12" type="mdi" :path="mdiArrowDecisionOutline" />
                  <span class="proxy-count">{{ node.proxy_cidrs.length }}</span>
                  <span class="proxy-arrow">{{ expandedProxyNodes.has(node.id) ? '▾' : '▸' }}</span>
                </span>
                <span v-if="visibleColumnsMap.hostname && node.hostname && node.ipv4" class="info-chip host-chip">
                  {{ node.hostname }}
                </span>
              </div>
            </div>
            <div class="node-card-info">
              <span 
                v-if="visibleColumnsMap.cost && node.relay_path && node.relay_path.length"
                class="relay-toggle" 
                @click="toggleRelay(node.id)"
              >
                <var-badge 
                  :type="node.cost === 'Local' ? 'info' : (node.cost === 'p2p' ? 'success' : 'primary')" 
                  :value="parseNode(node, 'cost')"
                />
                <span class="relay-arrow">{{ expandedRelayNodes.has(node.id) ? '▾' : '▸' }}</span>
              </span>
              <var-badge 
                v-else-if="visibleColumnsMap.cost"
                :type="node.cost === 'Local' ? 'info' : (node.cost === 'p2p' ? 'success' : 'primary')" 
                :value="parseNode(node, 'cost')"
              />
              <span v-if="visibleColumnsMap.lat_ms && node.lat_ms !== undefined && node.lat_ms !== '-'" class="info-chip metric-chip" :class="{ 'lat-medium': node.lat_ms >= 60 && node.lat_ms <= 150, 'lat-high': node.lat_ms > 150 }">
                {{ parseNode(node, 'lat_ms') }}
              </span>
              <span v-if="visibleColumnsMap.loss_rate && node.loss_rate !== undefined && node.loss_rate !== '-'" class="info-chip metric-chip" :class="{ 'loss-medium': parseFloat(node.loss_rate) > 0 && parseFloat(node.loss_rate) <= 1, 'loss-high': parseFloat(node.loss_rate) > 1 }">
                {{ $t('nodes.packetLoss') }} {{ parseNode(node, 'loss_rate') }}
              </span>
              <span v-if="visibleColumnsMap.tunnel_proto && node.tunnel_proto && node.tunnel_proto !== '-'" class="info-chip proto-chip">
                {{ node.tunnel_proto }}
              </span>
              <div v-if="node.relay_path && node.relay_path.length && expandedRelayNodes.has(node.id)" class="relay-path-mobile">
                <div class="relay-section relay-section-mobile">
                  <div class="relay-section-header">
                    <span class="relay-section-title">{{ $t('nodes.nextRelayHop') }}</span>
                  </div>
                  <div class="relay-hop relay-hop-single">
                    <span class="relay-connector">→</span>
                    <span class="relay-hop-name">{{ node.relay_path[0]?.hostname || '?' }}</span>
                  </div>
                  <div v-if="node.relay_path[0]?.remote_addrs?.length" class="relay-hop-url-line">
                    <help-tip trigger="hover" :content="node.relay_path[0].remote_addrs[0]">
                      <span class="relay-hop-url">{{ formatRelayUrl(node.relay_path[0].remote_addrs[0]) }}</span>
                    </help-tip>
                  </div>
                </div>
              </div>
              <div v-if="showProxyInfo && node.proxy_cidrs && node.proxy_cidrs.length && expandedProxyNodes.has(node.id)" class="proxy-section-mobile">
                <div class="proxy-mobile-header">
                  <span class="proxy-mobile-title"><svg-icon type="mdi" :path="mdiVectorLink" size="10"></svg-icon> {{ $t('nodes.proxyInfo') }} ({{ node.proxy_cidrs.length }})</span>
                  <span class="proxy-mobile-summary">
                    {{ (node.proxy_info || []).length }} {{ $t('nodes.proxyActive') }}
                  </span>
                </div>
                <div class="proxy-mobile-item" v-for="cidr in node.proxy_cidrs" :key="cidr">
                  <span
                    class="proxy-status-dot"
                    :class="node.proxy_info && node.proxy_info.some(p => proxyIpMatchesCidr(p.proxy_ip, cidr)) ? 'dot-active' : 'dot-inactive'"
                  ></span>
                  <span class="proxy-mobile-cidr" @click="handleClickCell({ipv4: cidr}, 'ipv4')">{{ cidr }}</span>
                  <span class="proxy-mobile-ports">
                    <template v-if="node.proxy_info && node.proxy_info.some(p => proxyIpMatchesCidr(p.proxy_ip, cidr))">
                      <template v-for="(p, pi) in node.proxy_info.filter(p => proxyIpMatchesCidr(p.proxy_ip, cidr))" :key="pi">
                        <span class="proxy-mobile-ip" @click="handleClickCell({ipv4: p.proxy_ip}, 'ipv4')">{{ p.proxy_ip }}</span>
                        <span
                          v-for="(t, ti) in p.transport_type"
                          :key="pi + '-' + ti"
                          class="proxy-port-tag proxy-port-tag-mobile"
                        >{{ t }}</span>
                      </template>
                    </template>
                    <span v-else class="proxy-no-traffic proxy-no-traffic-mobile">{{ $t('nodes.proxyNoTraffic') }}</span>
                  </span>
                </div>
              </div>
            </div>
            <div v-if="visibleColumnsMap.nat_type || visibleColumnsMap.rx_bytes || visibleColumnsMap.tx_bytes" class="node-card-meta">
              <span v-if="visibleColumnsMap.nat_type && node.nat_type" class="info-chip nat-chip">
                {{ parseNode(node, 'nat_type') }}
              </span>
              <span v-if="visibleColumnsMap.rx_bytes && node.rx_bytes !== undefined && node.rx_bytes !== '-'" class="traffic-item download">
                <svg-icon size="14" type="mdi" :path="mdilArrowDown" color="var(--color-text-secondary)"></svg-icon>
                {{ parseNode(node, 'rx_bytes') }}
              </span>
              <span v-if="visibleColumnsMap.tx_bytes && node.tx_bytes !== undefined && node.tx_bytes !== '-'" class="traffic-item upload">
                <svg-icon size="14" type="mdi" :path="mdilArrowUp" color="var(--color-text-secondary)"></svg-icon>
                {{ parseNode(node, 'tx_bytes') }}
              </span>
            </div>
            <!-- 底部信息行：版本、网段、服务节点地址统一左对齐排布。
                 主机名不在此重复（有 ipv4 时在标题行右侧 chip，无 ipv4 时由 .node-ip 兜底）。
                 peer_uri 形如 tcp://1.2.3.4:11010，较长时自行换行，不再右对齐悬空。 -->
            <div
              v-if="(visibleColumnsMap.version && node.version) || (visibleColumnsMap.cidr && node.cidr) || (visibleColumnsMap.hostname && node.peer_uri)"
              class="node-card-footer"
            >
              <span v-if="visibleColumnsMap.version && node.version" class="version-text">v{{ node.version }}</span>
              <span v-if="visibleColumnsMap.cidr && node.cidr" class="info-chip cidr-chip">{{ node.cidr }}</span>
              <span v-if="visibleColumnsMap.hostname && node.peer_uri" class="info-chip host-chip peer-uri-chip">{{ node.peer_uri }}</span>
            </div>
          </div>
          <div v-if="filteredNodes.length === 0" class="empty-state">
            <var-icon name="file-document-outline" size="48" color="var(--color-text-disabled)" />
            <p class="empty-title">{{ $t('nodes.no_nodes') }}</p>
            <p class="empty-hint">{{ emptyHint }}</p>
            <var-button
              v-if="canStartFromEmpty"
              type="primary"
              size="small"
              auto-loading
              @click="startService"
            >
              {{ $t('nodes.start') }}
            </var-button>
          </div>
        </div>

        <!-- 桌面表格空状态 -->
        <div
          v-if="(!isMobile || !useMobileList) && !loadingSkeleton && filteredNodes.length === 0"
          class="empty-state empty-state--table"
        >
          <var-icon name="file-document-outline" size="56" color="var(--color-text-disabled)" />
          <p class="empty-title">{{ $t('nodes.no_nodes') }}</p>
          <p class="empty-hint">{{ emptyHint }}</p>
          <var-button
            v-if="canStartFromEmpty"
            type="primary"
            size="small"
            auto-loading
            @click="startService"
          >
            {{ $t('nodes.start') }}
          </var-button>
        </div>
      </div>
    </var-paper>

    <!-- 弹窗 表格设置面板 -->
    <var-popup v-model:show="showFilterMenu" :position="isMobile ? 'bottom' : 'right'">
      <var-paper class="settings-panel">
        <div class="panel-header">
          <span class="panel-title">{{ $t('nodes.tableSettings') }}</span>
          <var-button text round class="panel-close-btn" @click="showFilterMenu = false">
            <var-icon name="close" size="20" />
          </var-button>
        </div>
        <div class="panel-body">
          <!-- 显示列 -->
          <div class="settings-section">
            <div class="section-title">{{ $t('nodes.dataSelect') }}</div>
            <!-- 快捷预设：一键切换常用组合，避免逐项勾选 -->
            <div class="preset-group" role="radiogroup" :aria-label="$t('nodes.dataSelect')">
              <button
                v-for="option in presetOptions"
                :key="option.value"
                type="button"
                role="radio"
                class="preset-item"
                :class="{ active: activePreset === option.value }"
                :aria-checked="activePreset === option.value"
                @click="applyPreset(option.value)"
              >{{ $t(option.label) }}</button>
            </div>
            <div class="checkbox-grid">
              <var-checkbox
                v-for="col in allColumns"
                :key="col.key"
                :model-value="selectedColumns.includes(col.key)"
                :disabled="col.key === 'ipv4'"
                @change="(val) => toggleColumn(col.key, val)"
              >
                {{ col.label }}
              </var-checkbox>
              <var-checkbox v-model="showRelayPath">
                {{ $t('nodes.relayPath') }}
              </var-checkbox>
              <var-checkbox v-model="showProxyInfo">
                {{ $t('nodes.proxyInfo') }}
              </var-checkbox>
            </div>
          </div>

          <var-divider />

          <!-- 节点类型 -->
          <div class="settings-section">
            <div class="section-title">{{ $t('nodes.nodeType') }}</div>
            <var-checkbox-group v-model="selectedNodeTypes" direction="horizontal">
              <var-checkbox checked-value="normal">
                <div class="type-option">
                  <svg-icon type="mdi" :path="mdiServerOutline" size="18" class="type-option-icon" />
                  <span>{{ $t('nodes.normalNodes') }}</span>
                </div>
              </var-checkbox>
              <var-checkbox checked-value="server">
                <div class="type-option">
                  <svg-icon type="mdi" :path="mdiCloudOutline" size="18" class="type-option-icon" />
                  <span>{{ $t('nodes.serverNodes') }}</span>
                </div>
              </var-checkbox>
            </var-checkbox-group>
          </div>

          <var-divider />

          <!-- 刷新速度 -->
          <div class="settings-section">
            <div class="section-title">{{ $t('nodes.refreshSpeed') }}</div>
            <var-select variant="outlined" :placeholder="$t('nodes.refreshSpeedPlaceholder')" v-model="refreshStep" size="small" blur-color="var(--field-decorator-focus-color)">
              <var-option v-for="item in refreshStepList" :label="item.label" :value="item.key" />
            </var-select>
          </div>

          <var-divider />

          <!-- 显示模式 - 移动端时显示 -->
          <div v-if="isMobile" class="settings-section">
            <div class="section-title">{{ $t('nodes.displayMode') }}</div>
            <div class="switch-row">
              <span>{{ $t('nodes.mobileCardList') }}</span>
              <var-checkbox :model-value="useMobileList" @change="toggleMobileList" />
            </div>
          </div>

          <var-divider v-if="isMobile" />

          <!-- 重置 -->
          <div class="settings-section reset-section">
            <var-button text block @click="resetSettings">
              {{ $t('nodes.resetDefault') }}
            </var-button>
          </div>
        </div>
      </var-paper>
    </var-popup>

    <!-- 日志查看器 -->
    <LogViewer v-model:show="showLogViewer" />

    <!-- 停止服务确认弹窗 -->
    <var-dialog
      v-model:show="showStopConfirm"
      :title="$t('nodes.stop') + '【' + truncateText(selectedConfig?.replace('.toml', '')) + '】'"
      :confirm-button-text="$t('nodes.stop')"
      :cancel-button-text="$t('common.cancel')"
      @confirm="doStopService"
    >
      <p class="stop-confirm-text">{{ $t('nodes.confirmStopDesc') }}</p>
    </var-dialog>

    <!-- 快速设置提示弹窗 -->
    <var-dialog v-model:show="showFastSettingTip" :close-on-click-overlay="false"
      @confirm="openConfigView(true)" @cancel="openConfigView(false)"
      :confirmButtonText="$t('nodes.need')" :cancelButtonText="$t('nodes.noNeed')">
      <template #title>
        <var-icon name="information" color="#2979ff" />
        <span style="color: var(--color-primary)" >{{ $t('nodes.noConfig') }}</span>
      </template>
      <var-cell :title="$t('nodes.needQuickSetup')" description="" />
    </var-dialog>
    
  </div>
</template>

<script setup>
import { ref, reactive, computed, watch, onMounted, onUnmounted, inject } from 'vue'
import { useI18n } from 'vue-i18n'
import { copyToClipboard } from '../utils/clipboard.js'
import { vibrate } from '../utils/haptic.js'
import { api, cancelAllRequests } from '../utils/api.js'
import toast from '../components/toast.js'
import { Poller } from '../utils/poller.js'
import { NODES_SETTINGS_PC_KEY, NODES_SETTINGS_MOBILE_KEY } from '../config/storage-keys.js'
import { mdiCircle, mdiArrowDecisionOutline, mdiVectorLink, mdiTextBoxSearchOutline, mdiTune, mdiCloudOutline, mdiServerOutline } from '@mdi/js'
import { mdilArrowDown, mdilArrowUp } from '@mdi/light-js'
import SvgIcon from '@jamescoyle/vue-icon'
import LogViewer from '../components/LogViewer.vue'
import HelpTip from '../components/HelpTip.vue'
import PageToolbar from '../components/PageToolbar.vue'

const { t } = useI18n()

const segmenter = typeof Intl !== 'undefined' && typeof Intl.Segmenter === 'function'
  ? new Intl.Segmenter(undefined, { granularity: 'grapheme' })
  : null

const truncateText = (str) => {
  if (!str) return ''
  // 移动端取 8（= 4 个中文字），与配置页一致；PC 端容器 200px，取 12（= 6 个中文字）
  const maxWidth = isMobile.value ? 6 : 12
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

// 注入菜单切换方法和快速设置模式
const setActiveMenu = inject('setActiveMenu')
const fastSettingMode = inject('fastSettingMode')
const showFastSettingTip = ref(false)
const isFirstLoadConfigs = ref(true)

const showFilterMenu = ref(false)
const showLogViewer = ref(false)
const showStopConfirm = ref(false)
const dataLoading = ref(false)
const isUnmounted = ref(false)
// 加载骨架屏
const loadingSkeleton = ref(true)

// PC 模式默认选中的列
const PC_DEFAULT_COLUMNS = ['ipv4', 'hostname', 'cost', 'lat_ms', 'loss_rate', 'tunnel_proto', 'rx_bytes', 'tx_bytes', 'nat_type']
// 移动端模式默认选中的列
const MOBILE_DEFAULT_COLUMNS = ['ipv4', 'hostname', 'cost', 'lat_ms', 'loss_rate', 'tunnel_proto', 'rx_bytes', 'tx_bytes', 'nat_type']

// 全部可用列的 key（与下方 allColumns 保持同步），供「详细」预设使用
const ALL_COLUMN_KEYS = [
  'ipv4', 'hostname', 'cost', 'lat_ms', 'loss_rate', 'tunnel_proto',
  'rx_bytes', 'tx_bytes', 'nat_type', 'cidr', 'version',
]

/**
 * 数据项快捷预设
 * - 简洁：只保留判断节点连通性最关键的字段，适合小屏或节点较多时快速扫视
 * - 适中：当前默认（全部常用列），信息完整但不过载
 * - 详细：勾选全部列，用于排查问题或需要完整信息时
 *
 * 注意：ipv4 是首列且不可取消（表格/卡片都依赖它定位节点），
 * 所以所有预设都隐式包含 ipv4，不在列表里重复声明。
 * showRelayPath / showProxyInfo 是独立开关，也纳入预设以便一键切换。
 */
const COLUMN_PRESETS = {
  simple: {
    // 主机名、穿透方式、延迟、丢包率
    columns: ['ipv4', 'hostname', 'cost', 'lat_ms', 'loss_rate'],
    // 子网代理、中继节点
    relayPath: true,
    proxyInfo: true,
  },
  standard: {
    columns: [...PC_DEFAULT_COLUMNS],
    relayPath: true,
    proxyInfo: true,
  },
  detailed: {
    columns: [...ALL_COLUMN_KEYS],
    relayPath: true,
    proxyInfo: true,
  },
}

// 数据项预设选项（用于快捷分组按钮）
const presetOptions = [
  { value: 'simple', label: 'nodes.presetSimple' },
  { value: 'standard', label: 'nodes.presetStandard' },
  { value: 'detailed', label: 'nodes.presetDetailed' },
]

// 根据当前屏幕宽度判断是否为移动端
const isMobile = ref(window.innerWidth < 768)

// 根据当前屏幕宽度获取默认列
const getDefaultColumns = () => {
  return isMobile.value ? [...MOBILE_DEFAULT_COLUMNS] : [...PC_DEFAULT_COLUMNS]
}

// 默认选中的列（根据屏幕宽度初始化）
const selectedColumns = ref(getDefaultColumns())
// 默认选中的节点类型
const selectedNodeTypes = ref(['normal'])
// 是否显示中继路径
const showRelayPath = ref(true)

// 是否显示代理信息
const showProxyInfo = ref(true)
// 刷新速度
const refreshStep = ref(3)
// 移动端列表模式（仅移动端有效，PC 端强制为 false）
const useMobileList = ref(isMobile.value)
// 标记设置是否已加载，防止 watchEffect 在初始化时覆盖用户保存的值
const settingsLoaded = ref(false)

// 节点数据
const allNodes = ref([])

const configList = ref([])
const selectedConfig = ref('')
const serviceRunning = ref(false)
const serviceOperating = ref(false)
const pendingAction = ref('')
const expandedRelayNodes = ref(new Set())
const expandedProxyNodes = ref(new Set())

const toggleRelay = (nodeId) => {
  const s = expandedRelayNodes.value
  if (s.has(nodeId)) {
    s.delete(nodeId)
  } else {
    s.add(nodeId)
  }
  expandedRelayNodes.value = new Set(s)
}

const toggleProxy = (nodeId) => {
  const s = expandedProxyNodes.value
  if (s.has(nodeId)) {
    s.delete(nodeId)
  } else {
    s.add(nodeId)
  }
  expandedProxyNodes.value = new Set(s)
}

const _ipV4ToInt = (ip) => {
  const parts = ip.split('.').map(Number)
  if (parts.length !== 4 || parts.some(n => isNaN(n) || n < 0 || n > 255)) return -1
  return ((parts[0] << 24) | (parts[1] << 16) | (parts[2] << 8) | parts[3]) >>> 0
}

const proxyIpMatchesCidr = (proxyIp, cidrOrIp) => {
  if (!proxyIp || !cidrOrIp) return false
  const ip = _ipV4ToInt(proxyIp)
  if (ip < 0) return false
  const slash = cidrOrIp.indexOf('/')
  if (slash < 0) {
    return proxyIp === cidrOrIp || proxyIp.startsWith(cidrOrIp + '.')
  }
  const network = cidrOrIp.substring(0, slash)
  const prefix = parseInt(cidrOrIp.substring(slash + 1), 10)
  if (isNaN(prefix) || prefix < 0 || prefix > 32) return false
  const netInt = _ipV4ToInt(network)
  if (netInt < 0) return false
  const mask = prefix === 0 ? 0 : (0xffffffff << (32 - prefix)) >>> 0
  return (ip & mask) === (netInt & mask)
}

const relayLatencyClass = (latMs) => {
  const val = parseFloat(latMs)
  if (isNaN(val) || val <= 0) return ''
  if (val < 60) return 'lat-low'
  if (val <= 150) return 'lat-medium'
  return 'lat-high'
}

const formatRelayUrl = (url) => {
  if (!url) return ''
  return url
}

// 获取当前模式对应的存储 key
const getSettingsKey = () => {
  return isMobile.value ? NODES_SETTINGS_MOBILE_KEY : NODES_SETTINGS_PC_KEY
}

// 从 localStorage 加载设置
const loadSettings = () => {
  const raw = localStorage.getItem(getSettingsKey())
  let settings = {}
  try {
    settings = JSON.parse(raw) || {}
  } catch (e) {
    console.error('加载设置失败:', e)
  }

  selectedColumns.value = settings.columns || getDefaultColumns()
  selectedNodeTypes.value = settings.nodeTypes || ['normal']
  showRelayPath.value = settings.relayPath ?? true
  showProxyInfo.value = settings.proxyInfo ?? true
  refreshStep.value = settings.refreshStep || 3
  useMobileList.value = isMobile.value ? (settings.cardList ?? isMobile.value) : false
  settingsLoaded.value = true
}

// 统一保存到 localStorage（一个 watchEffect 自动追踪所有依赖）
watchEffect(() => {
  if (!settingsLoaded.value) return
  const settings = {
    columns: selectedColumns.value,
    nodeTypes: selectedNodeTypes.value,
    relayPath: showRelayPath.value,
    proxyInfo: showProxyInfo.value,
    refreshStep: refreshStep.value,
  }
  if (isMobile.value) {
    settings.cardList = useMobileList.value
  }
  localStorage.setItem(getSettingsKey(), JSON.stringify(settings))
})

// 创建节点列表轮询器实例
const nodesPoller = new Poller({
  interval: refreshStep.value * 1000,
  immediate: false,
  onError: (error) => console.error('获取节点列表失败:', error)
})

// 创建配置状态轮询器实例（每10秒刷新一次）
const configStatusPoller = new Poller({
  interval: refreshStep.value * 1000,
  immediate: false,
  onError: (error) => console.error('获取配置状态失败:', error)
})

// 监听刷新间隔变化，更新轮询器
watch(refreshStep, (newVal) => {
  nodesPoller.setInterval(newVal * 1000)
  configStatusPoller.setInterval(newVal * 1000)
})

const refreshStepList = [
  { key: 1, label: `1${t('nodes.second')}` },
  { key: 2, label: `2${t('nodes.second')}` },
  { key: 3, label: `3${t('nodes.second')}` },
  { key: 4, label: `4${t('nodes.second')}` },
  { key: 5, label: `5${t('nodes.second')}` },
  { key: 10, label: `10${t('nodes.second')}` },
]
// 所有可用列
const allColumns = computed(() => [
  { key: "ipv4", label: "IPv4" },
  { key: "hostname", label: t('nodes.columns.hostname') },
  { key: "cost", label: t('nodes.columns.cost') },
  { key: "lat_ms", label: t('nodes.columns.lat_ms') },
  { key: "loss_rate", label: t('nodes.columns.loss_rate') },
  { key: "tunnel_proto", label: t('nodes.columns.tunnel_proto') },
  { key: "rx_bytes", label: t('nodes.columns.rx_bytes') },
  { key: "tx_bytes", label: t('nodes.columns.tx_bytes') },
  { key: "nat_type", label: t('nodes.columns.nat_type') },
  { key: "cidr", label: t('nodes.columns.cidr') },
  { key: "version", label: t('nodes.columns.version') },
  // { key: "id", label: "id" },
])

// 可见列
const visibleColumns = computed(() => {
  return allColumns.value.filter(col => selectedColumns.value.includes(col.key))
})

// 列可见性映射表，用于移动端卡片快速判断
const visibleColumnsMap = computed(() => {
  const map = {}
  allColumns.value.forEach(col => {
    map[col.key] = selectedColumns.value.includes(col.key)
  })
  return map
})

const normalNodes = computed(() => allNodes.value.filter(n => n.type === 'normal'))
const serverNodes = computed(() => allNodes.value.filter(n => n.type === 'server'))

// 当前只选中了一种节点类型：此时所有卡片色条一致，失去区分意义
const isSingleNodeType = computed(() => selectedNodeTypes.value.length === 1)

// 根据选择的节点类型筛选数据
const filteredNodes = computed(() => {
  return allNodes.value.filter(node => selectedNodeTypes.value.includes(node.type))
})

// 空状态提示：区分未选配置 / 服务未启动 / 已启动等待节点 / 筛选后为空
const emptyHint = computed(() => {
  if (!selectedConfig.value) return t('nodes.emptyNoConfig')
  if (allNodes.value.length > 0 && filteredNodes.value.length === 0) return t('nodes.emptyFiltered')
  if (!serviceRunning.value) return t('nodes.emptyServiceStopped')
  return t('nodes.emptyServiceRunning')
})

const canStartFromEmpty = computed(() => (
  !!selectedConfig.value && !serviceRunning.value && !serviceOperating.value
))

// 切换移动端列表模式
const toggleMobileList = (val) => {
  useMobileList.value = val
}

// 重置为默认设置（「适中」预设）
const resetSettings = () => {
  applyPreset('standard')
  selectedNodeTypes.value = ['normal']
  refreshStep.value = 3
  if (isMobile.value) {
    useMobileList.value = isMobile.value
  }
}

const toggleColumn = (key, val) => {
  const arr = [...selectedColumns.value]
  if (val) {
    if (!arr.includes(key)) arr.push(key)
  } else {
    const idx = arr.indexOf(key)
    if (idx > -1) arr.splice(idx, 1)
  }
  selectedColumns.value = arr
}

/** 应用数据项预设 */
const applyPreset = (presetKey) => {
  const preset = COLUMN_PRESETS[presetKey]
  if (!preset) return
  selectedColumns.value = [...preset.columns]
  showRelayPath.value = preset.relayPath
  showProxyInfo.value = preset.proxyInfo
}

/**
 * 当前选中的预设（用于高亮）。
 * 返回 'simple' / 'standard' / 'detailed'，若用户手动改过列则返回 ''（自定义）。
 * 比较时忽略顺序，且把 ipv4 视为隐式包含。
 */
const activePreset = computed(() => {
  const normalize = (cols) => {
    const set = new Set(cols)
    set.add('ipv4')
    return [...set].sort().join(',')
  }
  const currentCols = normalize(selectedColumns.value)
  for (const [key, preset] of Object.entries(COLUMN_PRESETS)) {
    const sameCols = currentCols === normalize(preset.columns)
    const sameToggles = showRelayPath.value === preset.relayPath
      && showProxyInfo.value === preset.proxyInfo
    if (sameCols && sameToggles) return key
  }
  return ''
})

// 防止重复点击
let isCopying = false

const handleClickCell = async (node, key) => {
  if (key === 'ipv4' && node[key]) {
    if (isCopying) return
    
    isCopying = true
    try {
      const success = await copyToClipboard(node[key])
      if (success) {
        toast.success(`${t('nodes.copySuccess')}: ${node[key]}`)
      } else {
        toast.error(t('nodes.copyFailed'))
      }
    } catch (error) {
      console.error(t('nodes.copyFailed'), error)
      toast.error(t('nodes.copyFailed'))
    } finally {
      // 延迟重置，防止快速连续点击
      setTimeout(() => {
        isCopying = false
      }, 500)
    }
  }
}

const parseNode = (node, key) => {
  switch (key) {
  case 'cost':
    return parseCost(node)
  case 'nat_type':
    return parseNatType(node)
  case 'lat_ms':
    return node.lat_ms === '-' ? '' : node.lat_ms + ' ms'
  default:
    return node[key] === '-' ? '' : node[key]
  }
}

const parseCost = (node) => {
  if (node.cost === 'p2p') {
    return t('nodes.costDirect')
  } else if (node.cost === 'Local') {
    return t('nodes.costLocal')
  } else if (node.cost.startsWith('relay')) {
    return node.cost.replace('relay', t('nodes.costRelay'))
  } else {
    return node.cost
  }
}

const parseNatType = (node) => {
  if (node.nat_type === 'FullCone') {
    return 'Nat1'
  } else if (node.nat_type === 'Restricted') {
    return 'Nat2'
  } else if (node.nat_type === 'PortRestricted') {
    return 'Nat3'
  } else if (node.nat_type === 'Symmetric') {
    return 'Nat4'
  } else if (node.nat_type === 'SymmetricEasyInc') {
    return t('nodes.natSymInc')
  } else if (node.nat_type === 'SymmetricEasyDec') {
    return t('nodes.natSymDec')
  } else if (node.nat_type === 'SymUdpFirewall') {
    return t('nodes.natSymUdp')
  } else if (['NoPAT', 'NoPat'].includes(node.nat_type)) {
    return t('nodes.natNoPat')
  } else if (node.nat_type === 'OpenInternet') {
    return t('nodes.natOpen')
  } else if (node.nat_type === 'Unknown') {
    return t('nodes.natUnknown')
  } else {
    return node.nat_type
  }
}

// 骨架屏宽度 - 固定值，避免 Math.random() 导致重复渲染
const skeletonWidths = ['60%', '80%', '45%', '72%', '55%', '90%', '68%', '48%', '75%', '52%', '85%', '40%']

// ========== 虚拟滚动（PC 表格模式） ==========
const VIRTUAL_ROW_HEIGHT = 42
const VIRTUAL_BUFFER = 6
const VIRTUAL_THRESHOLD = 50

const visibleStart = ref(0)
const visibleCount = ref(20)

const virtualFilteredNodes = computed(() => {
  const nodes = filteredNodes.value
  if (nodes.length <= VIRTUAL_THRESHOLD || (isMobile.value && useMobileList.value)) return nodes
  const start = Math.max(0, visibleStart.value - VIRTUAL_BUFFER)
  const end = Math.min(nodes.length, visibleStart.value + visibleCount.value + VIRTUAL_BUFFER)
  return nodes.slice(start, end)
})

const virtualStartIndex = computed(() => {
  const nodes = filteredNodes.value
  if (nodes.length <= VIRTUAL_THRESHOLD || (isMobile.value && useMobileList.value)) return 0
  return Math.max(0, visibleStart.value - VIRTUAL_BUFFER)
})

const topSpacerHeight = computed(() => {
  return virtualStartIndex.value * VIRTUAL_ROW_HEIGHT
})

const bottomSpacerHeight = computed(() => {
  const nodes = filteredNodes.value
  if (nodes.length <= VIRTUAL_THRESHOLD || (isMobile.value && useMobileList.value)) return 0
  const renderedEnd = virtualStartIndex.value + virtualFilteredNodes.value.length
  return Math.max(0, (nodes.length - renderedEnd) * VIRTUAL_ROW_HEIGHT)
})

const handleTableScroll = () => {
  if (!tableWrapper.value) return
  toolbarScrolled.value = tableWrapper.value.scrollTop > 4
  if (isMobile.value && useMobileList.value) return
  const scrollTop = tableWrapper.value.scrollTop
  visibleStart.value = Math.floor(scrollTop / VIRTUAL_ROW_HEIGHT)
  visibleCount.value = Math.ceil(tableWrapper.value.clientHeight / VIRTUAL_ROW_HEIGHT) + 2
}

let tableScrollHandler = null
let resizeHandler = null
const tableWrapper = ref(null)
const toolbarScrolled = ref(false)

const fetchNodes = async () => {
  if (dataLoading.value) return
  dataLoading.value = true
  try {
    const params = {}
    if (selectedConfig.value) {
      params.profile = selectedConfig.value
    }
    if (showRelayPath.value) {
      params.relay_path = true
    }
    if (showProxyInfo.value) {
      params.proxy_info = true
    }
    const data = await api.monitor.getList(params);
    if (isUnmounted.value) return
    let peersData = []
    if (Array.isArray(data)) {
      peersData = data
    } else if (data && Array.isArray(data.data)) {
      peersData = data.data
    } else {
      console.error('Unexpected response format:', data)
    }
    peersData.sort((a, b) => {
      if (a.cost === 'Local' && b.cost !== 'Local') return -1
      if (a.cost !== 'Local' && b.cost === 'Local') return 1
      const hasIpA = a.ipv4 && a.ipv4.trim() !== ''
      const hasIpB = b.ipv4 && b.ipv4.trim() !== ''
      if (hasIpA && !hasIpB) return -1
      if (!hasIpA && hasIpB) return 1
      const ipCmp = a.ipv4.localeCompare(b.ipv4, undefined, { numeric: true })
      if (ipCmp !== 0) return ipCmp
      return (a.hostname || '').localeCompare(b.hostname || '')
    })
    allNodes.value = peersData
    peersData.forEach(peer => {
      if (peer.hostname.startsWith('PublicServer_')) {
        peer.type = 'server'
        peer.hostname = peer.hostname.replace('PublicServer_', '')
      } else {
        peer.type = 'normal'
      }
    })
  } catch (error) {
    if (isUnmounted.value) return
    console.error(t('nodes.loadConfigFailed'), error)
  } finally {
    dataLoading.value = false
  }
}

const openConfigView = (isFastConfig) => {
  fastSettingMode.value = isFastConfig ? true : false
  setActiveMenu?.('config')
}

const restartService = () => {
  return new Promise((resolve, reject) => {
    try {
      api.services.restart(selectedConfig.value).then((resp) => {
        const data = resp.data || {}
        if (data.rollback) {
          toast.warning(t('config.rollbackRestored') + (data.error ? `: ${data.error}` : ''))
        } else if (!data.success) {
          toast.error(data.error || t('nodes.serviceRestartFailed'))
        } else {
          toast.success(t('nodes.serviceRestartSuccess'))
        }
        resolve()
      }).catch(e => reject(e))
    } catch (error) {
      toast.error(t('nodes.serviceRestartFailed') + ': ' + error.message)
      reject(error)
    }
  })
}

const loadConfigs = async () => {
  try {
    const res = await api.configs.listConfigStatus()
    configList.value = res.data || []
    if (isFirstLoadConfigs.value && configList.value.length > 0 && !selectedConfig.value) {
      isFirstLoadConfigs.value = false
      selectedConfig.value = configList.value.filter(e => e.running || false)?.[0]?.profile
      if (!selectedConfig.value) {
        selectedConfig.value = configList.value[0].profile
      }
    }
    updateServiceStatus()
    return true
  } catch (error) {
    console.error(t('nodes.loadConfigListFailed'), error)
    throw error
  }
}

const updateServiceStatus = () => {
  const cfg = configList.value.find(c => c.profile === selectedConfig.value)
  serviceRunning.value = cfg ? cfg.running : false
}

const handleConfigChange = async () => {
  updateServiceStatus()
  allNodes.value = []
  // 重置虚拟滚动位置
  visibleStart.value = 0
  if (tableWrapper.value) {
    tableWrapper.value.scrollTop = 0
  }
  nodesPoller.stop()
  cancelAllRequests()
  if (serviceRunning.value) {
    loadingSkeleton.value = true
    dataLoading.value = false
    const skStart = Date.now()
    await fetchNodes()
    if (isUnmounted.value) return
    const minSkTime = 400
    const elapsed = Date.now() - skStart
    if (elapsed < minSkTime) {
      await new Promise(r => setTimeout(r, minSkTime - elapsed))
    }
    if (isUnmounted.value) return
    loadingSkeleton.value = false
  }
  if (isUnmounted.value) return
  nodesPoller.start(fetchNodes)
}

const startService = async () => {
  if (serviceOperating.value) return
  vibrate()
  serviceOperating.value = true
  pendingAction.value = 'start'
  try {
    allNodes.value = []
    await api.services.start(selectedConfig.value)
    toast.success(t('nodes.serviceStartSuccess'))
    serviceRunning.value = true
    const cfg = configList.value.find(c => c.profile === selectedConfig.value)
    if (cfg) cfg.running = true
    fetchNodes()
  // } catch (error) {
  //   toast.error('服务启动失败: ' + error.message)
  } finally {
    serviceOperating.value = false
    pendingAction.value = ''
  }
}

const doStopService = async () => {
  showStopConfirm.value = false
  await stopService()
}

const stopService = async () => {
  if (serviceOperating.value) return
  vibrate()
  serviceOperating.value = true
  pendingAction.value = 'stop'
  try {
    await api.services.stop(selectedConfig.value)
    toast.success(t('nodes.serviceStopped'))
    allNodes.value = []
    serviceRunning.value = false
    const cfg = configList.value.find(c => c.profile === selectedConfig.value)
    if (cfg) cfg.running = false
  } catch (error) {
    toast.error(t('nodes.serviceStopFailed') + ': ' + error.message)
  } finally {
    serviceOperating.value = false
    pendingAction.value = ''
  }
}

// 实际项目中这里调用 HTTP API
onMounted(async () => {
  loadSettings()
  try {
    await loadConfigs()
  } catch (error) {
    if (isUnmounted.value) return
    if (!error.skipToast) {
      toast.error(t('nodes.loadConfigListFailed'))
    }
    return
  }
  if (isUnmounted.value) return
  // 屏幕大小变化时，更新模式并重新加载对应设置
  let resizeTimer = null
  resizeHandler = () => {
    clearTimeout(resizeTimer)
    resizeTimer = setTimeout(() => {
      const newIsMobile = window.innerWidth < 768
      if (newIsMobile !== isMobile.value) {
        isMobile.value = newIsMobile
        // PC 强制表格，移动端按用户设置
        useMobileList.value = newIsMobile ? (() => {
          const raw = localStorage.getItem(NODES_SETTINGS_MOBILE_KEY)
          let settings = {}
          try { settings = JSON.parse(raw) || {} } catch {}
          return settings.cardList ?? newIsMobile
        })() : false
        // 重新加载对应模式的设置
        loadSettings()
      }
    }, 200)
  }
  window.addEventListener('resize', resizeHandler)
  // 绑定滚动事件用于虚拟滚动
  if (tableWrapper.value) {
    tableScrollHandler = handleTableScroll
    tableWrapper.value.addEventListener('scroll', handleTableScroll, { passive: true })
    visibleCount.value = Math.ceil(tableWrapper.value.clientHeight / VIRTUAL_ROW_HEIGHT) + 2
  }
  try {
    if (!selectedConfig.value) {
      // showFastSettingTip.value = true
      // 没有选择配置，直接跳配置页面
      toast.success(t('nodes.noConfigGoCreate'))
      setTimeout(() => {
        setActiveMenu?.('config')
      }, 250)
      return;
    }
  } catch (error) {
    console.error(t('nodes.loadConfigStatusFailed'), error)
    return
  }
  try {
    const skStart = Date.now()
    await fetchNodes()
    if (isUnmounted.value) return
    const minSkTime = 400
    const elapsed = Date.now() - skStart
    if (elapsed < minSkTime) {
      await new Promise(r => setTimeout(r, minSkTime - elapsed))
    }
    if (isUnmounted.value) return
    loadingSkeleton.value = false
    configStatusPoller.start(loadConfigs)
    nodesPoller.start(fetchNodes)
  } catch (error) {
    console.error(t('nodes.loadNodeListFailed'), error)
  }
})

// 页面销毁时清除定时器和取消请求
onUnmounted(() => {
  isUnmounted.value = true
  nodesPoller.stop()
  configStatusPoller.stop()
  cancelAllRequests()
  if (tableWrapper.value && tableScrollHandler) {
    tableWrapper.value.removeEventListener('scroll', tableScrollHandler)
  }
  if (resizeHandler) {
    window.removeEventListener('resize', resizeHandler)
    resizeHandler = null
  }
})

</script>

<style scoped>
.nodes-page {
  padding: 16px;
  flex: 1 1 0%;
  height: 100%;
  min-width: 0;
  min-height: 0;
  overflow: hidden;
  display: flex;
  flex-direction: column;
}

/* 工具栏与下方表格卡片左右对齐：左右不抵消 .nodes-page 的 16px 内边距，内缩后加圆角；
   顶部保留 -16px 抵消页面内边距，让底部分割线仍与侧边栏 logo 区底线对齐 */
.page-toolbar {
  --pt-margin: -16px 0 12px;
  --pt-radius: 12px;
}

.nodes-page.card-mode {
  padding-bottom: 16px;
}

.nodes-page.card-mode .table-container {
  flex: 1 1 0%;
  background: transparent !important;
  border: none;
  box-shadow: none;
}

.nodes-page.card-mode .mobile-node-list {
  padding-bottom: 8px;
}

.nodes-page.card-mode .list-header {
  background: transparent;
  padding: 4px 8px 8px 14px;
}

.nodes-page.card-mode .list-header::after {
  display: none;
}


.config-select {
  min-width: 200px;
  max-width: 200px;
}

.config-option {
  display: flex;
  align-items: center;
  justify-content: left;
  width: 100%;
  min-width: 0;
  gap: 8px;
}

.config-option span {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  min-width: 0;
}

.list-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 4px 12px 4px 16px;
  background: var(--color-surface-container-high);
  flex-shrink: 0;
  position: relative;
}

/* 统计条与表头同色，用渐变线做分组提示而非硬分割 */
.list-header::after {
  content: '';
  position: absolute;
  left: 0;
  right: 0;
  bottom: 0;
  height: 1px;
  background: var(--divider-gradient);
  pointer-events: none;
}

.list-stats {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.stat-item {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  white-space: nowrap;
}

/* 类型图标与卡片内保持一致，同时充当图例：
   让用户能把「服务器 / 云」图形和节点类型对应起来 */
.stat-icon {
  flex-shrink: 0;
  color: var(--color-on-surface-variant);
  opacity: 0.75;
}

.stat-label {
  color: var(--color-on-surface-variant);
  font-size: 12px;
}

.stat-value {
  font-size: 13px;
  font-weight: 700;
  color: var(--color-on-surface);
  font-variant-numeric: tabular-nums;
}

.stat-sep {
  width: 1px;
  height: 12px;
  background: var(--color-outline-variant);
  flex-shrink: 0;
}

.toolbar-icon-btn {
  width: 36px;
  height: 36px;
  min-width: 36px;
  flex-shrink: 0;
}

.toolbar-text-btn {
  height: 40px;
  min-width: 40px;
  padding: 0 10px;
  gap: 6px;
  color: var(--color-on-surface-variant);
  flex-shrink: 0;
}

.toolbar-btn-label {
  font-size: 13px;
  line-height: 1;
  white-space: nowrap;
}

.service-btn {
  min-width: 72px;
}

.stop-confirm-text {
  color: var(--color-on-surface-variant);
  font-size: 14px;
  margin: 0;
  line-height: 1.5;
}

/* ========== 设置面板 ========== */
.settings-panel {
  display: flex;
  flex-direction: column;
  height: 100%;
  overflow: hidden;
  background: var(--color-surface-container-highest);
}

.settings-panel .panel-header {
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 16px 20px 12px;
  flex-shrink: 0;
  position: relative;
}

.settings-panel .panel-title {
  font-size: 17px;
  font-weight: 700;
  color: var(--color-on-surface);
}

.settings-panel .panel-close-btn {
  position: absolute;
  right: 12px;
}

.settings-panel .panel-body {
  flex: 1;
  overflow-y: auto;
  padding: 0 20px 20px;
}

.settings-section {
  padding: 8px 8px;
}

.section-title {
  font-size: 16px;
  font-weight: 700;
  color: var(--color-on-surface);
  margin-bottom: 12px;
}

/* ---------- 数据项快捷预设 ----------
   视觉沿用原稿的柔和蓝灰分段控件：
     · 槽底 surface-container-high（浅蓝灰），选中 primary-container（浅蓝）
     · 尺寸回到原稿 3px / 6px 18px / 13px
   在「不糊」上只做两处轻量强化，避免上一版实心蓝 + 硬描边带来的生硬感：
     · 槽底用 1px 内阴影代替外露描边 —— 既有"凹槽"的边界，又不割裂整体
     · 选中项加一圈低透明 primary 内描边 + 极浅投影 —— 让浅蓝选块从槽底浮起，
       补足 #dbeafe 与 #e3e4ee 在毛玻璃上 ΔL* 仅 1.4 的对比（亮暗两种主题通用） */
.preset-group {
  display: inline-flex;
  padding: 3px;
  margin-bottom: 12px;
  border-radius: 10px;
  background: var(--color-surface-container-high);
  box-shadow: inset 0 1px 2px rgba(15, 23, 42, 0.06);
  gap: 2px;
}

.preset-item {
  padding: 6px 18px;
  border: none;
  border-radius: 8px;
  background: transparent;
  color: var(--color-on-surface-variant);
  font-size: 13px;
  font-weight: 500;
  cursor: pointer;
  transition: background 0.18s ease, color 0.18s ease, box-shadow 0.18s ease;
  white-space: nowrap;
}

.preset-item:hover {
  color: var(--color-on-surface);
}

.preset-item.active {
  background: var(--color-primary-container);
  color: var(--color-on-primary-container);
  font-weight: 700;
  box-shadow:
    inset 0 0 0 1px rgba(var(--color-primary-rgb), 0.28),
    0 1px 2px rgba(var(--color-primary-rgb), 0.14);
}

.preset-item:focus-visible {
  outline: 2px solid var(--color-primary);
  outline-offset: 2px;
}

.checkbox-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 4px 8px;
}

.checkbox-grid :deep(.var-checkbox) {
  margin: 0;
}

.reset-section {
  padding-top: 4px;
}

.reset-section .var-button {
  color: var(--color-on-surface-variant);
  font-size: 13px;
  background: var(--color-surface-container-highest);
  border-radius: 8px;
  margin-top: 4px;
}
.reset-section .var-button:hover {
  background: var(--color-surface-container-high);
}

.switch-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 14px;
  color: var(--color-text);
}

/* PC 端右侧面板宽度 */
@media (min-width: 768px) {
  .settings-panel {
    width: 320px;
  }
}

/* 移动端底部面板 */
@media (max-width: 767px) {
  .settings-panel {
    max-height: 70vh;
    border-radius: 16px 16px 0 0;
  }

  .settings-panel .panel-header {
    padding: 12px 16px 10px;
  }

  .settings-panel .panel-body {
    padding: 16px 16px 20px;
  }

  .section-title {
    font-size: 15px;
  }

  .checkbox-grid {
    gap: 2px 6px;
  }
}

.type-option {
  display: flex;
  align-items: center;
  gap: 8px;
  color: var(--color-text);
}

/* 类型图标跟随主题色，与服务节点卡片色条保持同一视觉语言 */
.type-option-icon {
  color: var(--color-primary);
  flex-shrink: 0;
}

.table-container {
  border-radius: 12px;
  overflow: hidden;
  flex: 1 1 0%;
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--color-surface-container-low) !important;
  border: var(--card-border);
  box-shadow: var(--card-shadow);
  /*margin-bottom: var(--safe-area-inset-bottom, 0px);*/
}

.table-wrapper {
  overflow: auto;
  flex: 1 1 0%;
  min-width: 0;
  min-height: 0;
  position: relative;
  overscroll-behavior: contain;
  -webkit-overflow-scrolling: touch;
}

/* PC 端加宽滚动条命中区域：滚动条本身撑大便于鼠标拖拽，
   thumb 再用透明边框内缩，可见粗细保持克制，不破坏表格扁平观感 */
@media (min-width: 768px) {
  .table-wrapper::-webkit-scrollbar {
    width: 8px;
    height: 10px;
  }

  .table-wrapper::-webkit-scrollbar-track {
    background: transparent;
  }

  .table-wrapper::-webkit-scrollbar-thumb {
    background: var(--color-outline);
    background-clip: padding-box;
    border: 2px solid transparent;
    border-radius: 5px;
  }

  .table-wrapper::-webkit-scrollbar-thumb:hover {
    background: var(--color-on-surface-variant);
    background-clip: padding-box;
  }
}

@media (max-width: 767px) {

  /* 底部导航悬浮在页面之上，留白必须放在滚动内容内部，
     否则最后一行会被导航遮住 */
  .nodes-page {
    padding-bottom: 16px;
  }

  .table-wrapper {
    padding-bottom: calc(64px + var(--safe-area-inset-bottom, 0px) + 8px);
  }

  /* 表格模式：容器撑满剩余高度，滚动收敛到 .table-wrapper 内部，
     避免整页（含工具栏/底部导航）被撑高后一起滚动 */
  .table-container {
    flex: 1 1 0%;
    min-width: 0;
  }

  .page-toolbar {
    --pt-margin-mobile: 0 0 12px;
  }

  .config-select {
    min-width: 140px;
    max-width: 140px;
    flex: 1 1 auto;
  }

  .list-header {
    padding: 4px 8px 4px 12px;
  }

  .service-btn {
    min-width: 64px;
  }

  .toolbar-icon-btn {
    width: 36px;
    height: 36px;
    min-width: 36px;
  }

  .toolbar-text-btn {
    height: 36px;
    padding: 0 8px;
    gap: 4px;
  }

  .toolbar-btn-label {
    font-size: 12px;
  }

  .mobile-hidden {
    display: none !important;
  }
}

.data-table {
  width: 100%;
  border-collapse: separate;
  border-spacing: 0;
  min-width: 800px;
}

/* 首行固定 - 所有表头统一样式，使用 surface-container-high 背景以形成可感知的层级抬升 */
.fixed-header th {
  position: sticky;
  top: 0;
  background: var(--color-surface-container-high);
  z-index: 20;
}

/* 首行首列交叉点 - 与首行其他单元格样式一致 */
.fixed-header th.fixed-col {
  position: sticky;
  top: 0;
  left: 0;
  z-index: 25;
  background: var(--color-surface-container-high);
}

/* 首列固定 */
.fixed-col {
  position: sticky;
  left: 0;
  background: var(--color-surface-container-high);
  z-index: 10;
}

th {
  padding: 12px 16px;
  text-align: left;
  font-weight: 700;
  color: var(--color-on-surface);
  border-bottom: 1px solid var(--color-outline-variant);
  white-space: nowrap;
}

td {
  padding: 12px 16px;
  border-bottom: 1px solid var(--color-outline-variant);
  color: var(--color-on-surface-variant);
  background: var(--color-surface) !important;
}

.cell-text {
  display: block;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  max-width: 120px;
}

.cell-text-long {
  max-width: 220px;
}

.cell-text.lat-medium {
  color: #f9a825;
}

.cell-text.lat-high {
  color: var(--color-danger);
}

.cell-text.loss-medium {
  color: var(--color-warning);
}

.cell-text.loss-high {
  color: var(--color-danger);
}

.relay-toggle {
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  gap: 2px;
  user-select: none;
  white-space: nowrap;
}

.relay-toggle:hover {
  opacity: 0.8;
}

.relay-arrow {
  font-size: 15px;
  color: var(--color-text-tertiary, #999);
}

.info-row td {
  border: none;
  border-bottom: 1px solid var(--color-outline-variant);
  padding: 4px 12px 6px 12px;
  background: var(--color-surface-container-low, #f5f5f5);
}

.info-section {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.relay-section,
.proxy-section {
  border: 1px solid var(--color-outline-variant, #e0e0e0);
  border-radius: 8px;
  padding: 8px 12px;
  background: var(--color-surface-container, #fafafa);
}

.relay-section-header {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 11px;
  color: var(--color-text-secondary, #666);
}

.relay-section-title {
  font-size: 11px;
  font-weight: 700;
  color: var(--color-text-secondary, #666);
  text-transform: uppercase;
  letter-spacing: 0.5px;
  flex-shrink: 0;
}

.relay-section-mobile {
  padding: 8px 10px;
  margin-top: 6px;
  background: var(--color-surface-container, #fafafa);
  border: 1px solid var(--color-outline-variant, #e0e0e0);
  border-radius: 8px;
}

.has-info td {
  border-bottom: none;
}

.relay-hop {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 11px;
  line-height: 1.6;
  color: var(--color-text-secondary, #666);
}

.relay-connector {
  width: 14px;
  text-align: center;
  color: var(--color-text-tertiary, #bbb);
  flex-shrink: 0;
}

.relay-hop-name {
  font-weight: 500;
  color: var(--color-text-primary, #333);
  min-width: 0;
}

.relay-hop-latency {
  display: inline-flex;
  align-items: center;
  padding: 0 5px;
  border-radius: 4px;
  font-size: 11px;
  font-weight: 700;
  line-height: 1.6;
  white-space: nowrap;
  flex-shrink: 0;
  background: rgba(76, 175, 80, 0.1);
  color: #388e3c;
}

.relay-hop-latency.lat-low {
  background: rgba(76, 175, 80, 0.1);
  color: #388e3c;
}

.relay-hop-latency.lat-medium {
  background: rgba(255, 152, 0, 0.1);
  color: #e65100;
}

.relay-hop-latency.lat-high {
  background: rgba(244, 67, 54, 0.1);
  color: #c62828;
}

.relay-hop-url {
  font-family: var(--font-mono);
  font-size: 11px;
  color: var(--color-text-tertiary, #999);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  max-width: 180px;
  flex-shrink: 1;
}

html.dark .info-row td {
  background: rgba(255, 255, 255, 0.03);
}

html.dark .relay-section,
html.dark .proxy-section {
  background: rgba(255, 255, 255, 0.04);
  border-color: #444;
}

html.dark .relay-section-title {
  color: #aaa;
}

html.dark .relay-section-mobile {
  background: rgba(255, 255, 255, 0.04);
  border-color: #444;
}

html.dark .proxy-section-mobile {
  background: rgba(255, 255, 255, 0.04);
  border-color: #444;
}

html.dark .relay-hop-name {
  color: #ddd;
}

html.dark .relay-hop-latency.lat-low {
  background: rgba(76, 175, 80, 0.15);
  color: #81c784;
}

html.dark .relay-hop-latency.lat-medium {
  background: rgba(255, 152, 0, 0.15);
  color: #ffb74d;
}

html.dark .relay-hop-latency.lat-high {
  background: rgba(244, 67, 54, 0.15);
  color: #ef9a9a;
}

html.dark .relay-hop-url {
  color: #777;
}

html.dark .relay-connector {
  color: #555;
}

html.dark .cell-text.lat-medium {
  color: #ffd54f;
}

html.dark .cell-text.lat-high {
  color: #ff6b6b;
}

html.dark .cell-text.loss-medium {
  color: var(--color-warning);
}

html.dark .cell-text.loss-high {
  color: var(--color-danger);
}

.ipv4-cell {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}

.proxy-toggle {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  padding: 1px 5px;
  border-radius: 10px;
  background: rgba(156, 39, 176, 0.1);
  color: var(--color-secondary, #9c27b0);
  font-size: 11px;
  font-weight: 700;
  cursor: pointer;
  transition: background 0.15s;
  white-space: nowrap;
}

.proxy-toggle:hover {
  background: rgba(156, 39, 176, 0.2);
}

.proxy-count {
  font-size: 11px;
}

.proxy-arrow {
  font-size: 11px;
  color: var(--color-text-tertiary, #999);
  margin-left: 1px;
}

.proxy-toggle-mobile {
  padding: 1px 4px;
  margin-left: 4px;
}

.relay-hop-single {
  font-size: 12px;
  gap: 8px;
}

.relay-hop-url-single {
  max-width: 200px;
}

.proxy-section-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 6px;
  padding-bottom: 4px;
  border-bottom: 1px solid var(--color-outline-variant, #eee);
}

.proxy-section-title {
  font-size: 11px;
  font-weight: 700;
  color: var(--color-text-primary, #333);
}

.proxy-section-summary {
  font-size: 11px;
  color: var(--color-text-secondary, #666);
}

.proxy-cidr-list {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.proxy-cidr-row {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 3px 6px;
  border-radius: 4px;
  font-size: 11px;
  line-height: 1.6;
  transition: background 0.1s;
}

.proxy-cidr-row:hover {
  background: var(--color-surface-container-high, #f0f0f0);
}

.proxy-status-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  flex-shrink: 0;
}

.proxy-status-dot.dot-active {
  background: #4caf50;
  box-shadow: 0 0 4px rgba(76, 175, 80, 0.5);
}

.proxy-status-dot.dot-inactive {
  background: #ccc;
}

.proxy-cidr-ip {
  flex: 0 0 160px;
  font-family: var(--font-mono);
  color: var(--color-text-primary, #333);
  cursor: pointer;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.proxy-cidr-ports {
  flex: 1;
  display: flex;
  flex-wrap: wrap;
  gap: 3px;
  align-items: center;
  min-width: 0;
}

.proxy-port-tag {
  display: inline-flex;
  align-items: center;
  padding: 1px 6px;
  border-radius: 3px;
  font-size: 11px;
  font-weight: 700;
  font-family: var(--font-mono);
  background: rgba(156, 39, 176, 0.12);
  color: var(--color-secondary, #9c27b0);
  cursor: pointer;
  transition: background 0.1s;
  white-space: nowrap;
}

.proxy-port-tag:hover {
  background: rgba(156, 39, 176, 0.25);
}

.proxy-ip-text {
  display: inline-block;
  font-family: var(--font-mono);
  font-size: 11px;
  color: var(--color-primary, #1976d2);
  cursor: pointer;
  padding: 0 4px 0 2px;
  white-space: nowrap;
}

.proxy-ip-text:hover {
  text-decoration: underline;
}

.proxy-no-traffic {
  font-size: 11px;
  color: var(--color-text-tertiary, #bbb);
  font-style: italic;
}

.proxy-section-mobile {
  width: 100%;
  padding: 8px 10px;
  margin-top: 6px;
  background: var(--color-surface-container, #fafafa);
  border: 1px solid var(--color-outline-variant, #e0e0e0);
  border-radius: 8px;
}

.proxy-mobile-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 8px;
}

.proxy-mobile-title {
  font-size: 12px;
  font-weight: 700;
  color: var(--color-text-primary, #333);
}

.proxy-mobile-summary {
  font-size: 11px;
  color: var(--color-text-secondary, #666);
}

.proxy-mobile-item {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 5px 6px;
  border-radius: 4px;
  font-size: 12px;
}

.proxy-mobile-cidr {
  flex: 0 0 auto;
  font-family: var(--font-mono);
  color: var(--color-text-primary, #333);
  cursor: pointer;
}

.proxy-mobile-ip {
  font-family: var(--font-mono);
  font-size: 11px;
  color: var(--color-primary, #1976d2);
  cursor: pointer;
  padding: 0 3px;
}

.proxy-mobile-ip:hover {
  text-decoration: underline;
}

.proxy-mobile-ports {
  flex: 1;
  display: flex;
  flex-wrap: wrap;
  gap: 3px;
  align-items: center;
  justify-content: flex-end;
}

.proxy-port-tag-mobile {
  padding: 1px 5px;
  font-size: 11px;
}

.proxy-no-traffic-mobile {
  font-size: 11px;
  color: var(--color-text-tertiary, #bbb);
}

html.dark .ipv4-cell .proxy-toggle {
  background: rgba(186, 104, 200, 0.15);
  color: #ba68c8;
}

html.dark .ipv4-cell .proxy-toggle:hover {
  background: rgba(186, 104, 200, 0.28);
}

html.dark .proxy-section-title {
  color: #eee;
}

html.dark .proxy-section-summary {
  color: #aaa;
}

html.dark .proxy-cidr-row {
  background: rgba(255, 255, 255, 0.04);
}

html.dark .proxy-cidr-row:hover {
  background: rgba(255, 255, 255, 0.08);
}

html.dark .proxy-cidr-ip,
html.dark .proxy-mobile-cidr {
  color: #ddd;
}

html.dark .proxy-port-tag {
  background: rgba(186, 104, 200, 0.18);
  color: #ce93d8;
}

html.dark .proxy-port-tag:hover {
  background: rgba(186, 104, 200, 0.32);
}

html.dark .proxy-ip-text {
  color: #64b5f6;
}

html.dark .proxy-mobile-ip {
  color: #64b5f6;
}

html.dark .proxy-status-dot.dot-active {
  box-shadow: 0 0 5px rgba(129, 199, 132, 0.6);
}

html.dark .proxy-status-dot.dot-inactive {
  background: #555;
}

html.dark .proxy-no-traffic,
html.dark .proxy-no-traffic-mobile {
  color: #666;
}

html.dark .proxy-mobile-title {
  color: #eee;
}

html.dark .proxy-mobile-summary {
  color: #aaa;
}

tr:hover td {
  background: var(--color-surface-container-high);
}

/* 虚拟滚动占位行不显示 hover 效果 */
tr[aria-hidden="true"] td {
  background: transparent !important;
  border-bottom: none !important;
}

tr[aria-hidden="true"]:hover td {
  background: transparent !important;
}

/* ========== 骨架屏 ========== */
.skeleton-container {
  overflow: hidden;
  min-height: 200px;
}

.skeleton-pc {
  padding: 0;
}

/* PC 头部：padding / 背景 / 分割线与真实表头 .fixed-header th 完全一致，
   并去掉上下外边距，使色带紧贴统计栏底部分割线，不留白边 */
.sk-pc-header {
  display: flex;
  gap: 10px;
  padding: 12px 16px;
  border-bottom: 1px solid var(--color-outline-variant);
  background: var(--color-surface-container-high);
}

.sk-pill-hdr {
  height: 16px;
  width: 100%;
  max-width: 100px;
  border-radius: 7px;
  background: rgba(var(--color-on-surface-rgb, 0, 0, 0), 0.06);
  opacity: 0.7;
}

html.dark .sk-pill-hdr {
  background: rgba(255, 255, 255, 0.06);
  opacity: 0.5;
}

/* PC 行：底色与真实数据行 td 的 --color-surface 一致 */
.sk-pc-body {
  display: flex;
  flex-direction: column;
  background: var(--color-surface);
}

.sk-pc-row {
  display: flex;
  gap: 10px;
  padding: 12px 16px;
  /* 与真实数据行 td 的分割线一致 */
  border-bottom: 1px solid var(--color-outline-variant);
  animation: sk-slideUp 0.45s ease both;
}

.sk-pc-cell {
  flex: 1;
  min-width: 0;
  display: flex;
  align-items: center;
}

/* 通用圆角条 */
.sk-pill {
  height: 16px;
  border-radius: 7px;
  background: rgba(var(--color-on-surface-rgb, 0, 0, 0), 0.05);
  overflow: hidden;
  position: relative;
  max-width: 100%;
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

@keyframes sk-slideUp {
  from { opacity: 0; transform: translateY(6px); }
  to { opacity: 1; transform: translateY(0); }
}

/* ========== 移动端卡片骨架 ========== */
.skeleton-mobile {
  padding: 8px 4px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.sk-card {
  background: rgba(var(--color-on-surface-rgb, 0, 0, 0), 0.02);
  border-radius: 14px;
  padding: 14px 16px;
  border-left: 4px solid rgba(var(--color-on-surface-rgb, 0, 0, 0), 0.06);
  display: flex;
  flex-direction: column;
  gap: 10px;
  animation: sk-slideUp 0.45s ease both;
  overflow: hidden;
}

html.dark .sk-card {
  background: rgba(255, 255, 255, 0.02);
  border-left-color: rgba(255, 255, 255, 0.06);
}

.sk-card-top {
  display: flex;
  align-items: center;
  gap: 10px;
}

.sk-icon {
  width: 36px;
  height: 36px;
  border-radius: 50%;
  background: rgba(var(--color-on-surface-rgb, 0, 0, 0), 0.06);
  flex-shrink: 0;
  overflow: hidden;
  position: relative;
}

html.dark .sk-icon {
  background: rgba(255, 255, 255, 0.06);
}

.sk-card-title {
  flex: 1;
  height: 15px;
  border-radius: 8px;
  background: rgba(var(--color-on-surface-rgb, 0, 0, 0), 0.05);
  overflow: hidden;
  position: relative;
  max-width: 55%;
}

html.dark .sk-card-title {
  background: rgba(255, 255, 255, 0.05);
}

.sk-card-chips,
.sk-card-meta {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.sk-chip {
  height: 18px;
  border-radius: 6px;
  background: rgba(var(--color-on-surface-rgb, 0, 0, 0), 0.05);
  overflow: hidden;
  position: relative;
}

html.dark .sk-chip {
  background: rgba(255, 255, 255, 0.05);
}

.sk-chip-sm { width: 52px; }
.sk-chip-md { width: 76px; }
.sk-chip-lg { width: 100px; }

@media (min-width: 768px) {
  .skeleton-mobile {
    display: none !important;
  }
}

/* ========== 移动端卡片列表样式（全尺寸可用） ========== */
.mobile-node-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 2px 0;
}

.node-card {
  background: var(--color-surface-container-low);
  border-radius: 12px;
  padding: 10px 14px 12px;
  transition: background 0.2s ease, box-shadow 0.2s ease;
  border: none;
  /* 左侧类型标记用 inset 阴影实现：
     相比 border-left，inset 不占布局宽度，圆角处能自然贴合，
     且切换 padding 时不会出现内容位移。
     普通节点不画标记；服务节点用一条弱化的标记。
     类型主要靠卡片内的云/服务器图标表达，这条标记只作为
     余光扫视长列表时的边缘暗示，因此刻意做得很轻（2px / 30%）。 */
  box-shadow: var(--card-shadow);
  overflow: hidden;
}

.node-card.node-server {
  box-shadow:
    inset 2px 0 0 0 rgba(var(--color-primary-rgb, 37, 99, 235), 0.3),
    var(--card-shadow);
}

/* 只选中一种节点类型时，所有卡片一致，标记失去区分意义，
   反而多出一道视觉噪音 —— 此时隐藏标记，让卡片更干净。 */
.nodes-page.card-mode.single-node-type .node-card {
  box-shadow: var(--card-shadow);
}

.node-card:active {
  background: var(--color-surface-container);
}

.node-card-header {
  margin-bottom: 6px;
}

/* 类型图标：普通/服务节点共用同一套弱化主题色，靠图形区分类型 */
.node-type-icon {
  flex-shrink: 0;
  color: var(--color-primary);
  opacity: 0.7;
}

.node-ip-row {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.node-ip {
  font-size: 15px;
  font-weight: 700;
  color: var(--color-on-surface);
  flex: 1 1 auto;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.node-card-info {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
  margin-top: 6px;
}

.node-card-info .info-chip,
.node-card-info .traffic-item {
  flex-shrink: 0;
  font-size: 11px;
  padding: 2px 8px;
}

.relay-path-mobile {
  width: 100%;
  padding-top: 4px;
  border-top: 1px dashed var(--color-outline-variant);
}

.relay-path-mobile .relay-hop {
  font-size: 11px;
  line-height: 1.5;
  padding-top: 2px;
  padding-bottom: 2px;
  gap: 4px;
}

.relay-path-mobile .relay-connector {
  width: 10px;
}

.relay-path-mobile .relay-hop:has(.relay-hop-line) {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 2px;
  padding-left: 20px;
}

.relay-path-mobile .relay-hop-line {
  display: flex;
  align-items: center;
  gap: 4px;
}

.relay-path-mobile .relay-hop-url-line {
  display: flex;
  padding-left: 1px;
  gap: 4px;
  color: var(--color-text-tertiary, #999);
  font-size: 11px;
}

.relay-path-mobile .relay-hop-url-line::before {
  content: '│';
  flex-shrink: 0;
}

.relay-path-mobile .relay-hop-url {
  max-width: 280px;
}

.info-chip {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  padding: 2px 8px;
  border-radius: 5px;
  font-size: 11px;
  font-weight: 500;
  background: rgba(92, 107, 192, 0.08);
  color: #5c6bc0;
  white-space: nowrap;
  flex-shrink: 0;
}

.info-chip.host-chip {
  background: rgba(0, 150, 136, 0.08);
  color: #00897b;
}

.info-chip.nat-chip {
  background: rgba(41, 121, 255, 0.08);
  color: var(--color-primary);
}

.info-chip.cidr-chip {
  background: rgba(76, 175, 80, 0.08);
  color: var(--color-success);
}

.info-chip.loss-medium {
  background: rgba(var(--color-warning-rgb, 234, 88, 12), 0.12);
  color: var(--color-warning);
  font-weight: 700;
}

.info-chip.loss-high {
  background: rgba(var(--color-danger-rgb, 239, 68, 68), 0.12);
  color: var(--color-danger);
  font-weight: 700;
}

.info-chip.lat-medium {
  background: rgba(255, 167, 38, 0.12);
  color: #f57c00;
  font-weight: 700;
}

.info-chip.lat-high {
  background: rgba(239, 83, 80, 0.12);
  color: #d32f2f;
  font-weight: 700;
}

.info-chip.metric-chip {
  font-size: 12px;
  padding: 3px 10px;
  border-radius: 6px;
}

html.dark .info-chip {
  background: rgba(255, 255, 255, 0.08);
  color: rgba(255, 255, 255, 0.8);
}

html.dark .info-chip.loss-medium {
  background: rgba(var(--color-warning-rgb, 251, 191, 36), 0.25);
  color: var(--color-warning);
  font-weight: 700;
}

html.dark .info-chip.loss-high {
  background: rgba(var(--color-danger-rgb, 248, 113, 113), 0.25);
  color: var(--color-danger);
  font-weight: 700;
}

html.dark .info-chip.lat-medium {
  background: rgba(255, 193, 7, 0.25);
  color: #ffd54f;
  font-weight: 700;
}

html.dark .info-chip.lat-high {
  background: rgba(255, 82, 82, 0.25);
  color: #ff6b6b;
  font-weight: 700;
}

html.dark .info-chip.nat-chip {
  background: rgba(41, 121, 255, 0.18);
  color: #6ea8fe;
}

html.dark .info-chip.cidr-chip {
  background: rgba(76, 175, 80, 0.18);
  color: #81c784;
}

html.dark .info-chip.host-chip {
  background: rgba(0, 150, 136, 0.22);
  color: #4db6ac;
}

.traffic-item {
  display: flex;
  align-items: center;
  gap: 3px;
  font-size: 11px;
  font-weight: 500;
  color: var(--color-on-surface-variant);
  white-space: nowrap;
  flex-shrink: 0;
}

html.dark .traffic-item {
  color: rgba(255, 255, 255, 0.7);
}

.node-card-meta {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-top: 6px;
  padding-top: 6px;
  border-top: 1px solid var(--color-outline-variant);
  overflow: hidden;
}

/* 底部信息行：版本 / 网段 / 服务节点地址
   允许换行，长地址不会被裁切；与上方内容左对齐，避免出现悬空的右对齐 chip */
.node-card-footer {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px 8px;
  margin-top: 6px;
}

/* peer_uri 可能很长（tcp://host:port），允许在容器内换行 */
.peer-uri-chip {
  max-width: 100%;
  overflow-wrap: anywhere;
}

.version-text {
  font-size: 11px;
  color: var(--color-text-disabled);
  font-weight: 400;
}

.empty-state {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  padding: 56px 20px;
  color: var(--color-text-disabled);
  gap: 10px;
}

.empty-state p {
  margin: 0;
  font-size: 14px;
}

.empty-title {
  color: var(--color-text-secondary);
}

.empty-hint {
  max-width: 280px;
  text-align: center;
  font-size: 12px !important;
  line-height: 1.5;
  color: var(--color-text-disabled);
}

.empty-state--table {
  padding: 72px 20px;
}

.empty-state .var-button {
  margin-top: 4px;
}

/* ===== 移动端节点卡片减负（放在文件末尾，覆盖基础样式） ===== */
@media (max-width: 767px) {
  .mobile-node-list {
    gap: var(--mobile-row-gap, 12px);
  }

  .node-card {
    padding: 12px var(--mobile-card-pad, 16px);
    border-radius: var(--mobile-card-radius, 16px);
    box-shadow: none;
  }

  .node-card.node-server {
    box-shadow: inset 2px 0 0 0 rgba(var(--color-primary-rgb, 37, 99, 235), 0.3);
  }

  .nodes-page.card-mode.single-node-type .node-card {
    box-shadow: none;
  }

  html.dark .node-card {
    border: 1px solid rgba(var(--color-outline-variant-rgb), 0.55);
  }

  /* 次要标签统一中性色，不再用多种彩色 pill；异常指标仍保留告警色 */
  .node-card .info-chip,
  .node-card .info-chip.host-chip,
  .node-card .info-chip.nat-chip,
  .node-card .info-chip.cidr-chip {
    background: var(--color-surface-container);
    color: var(--color-text-secondary);
  }

  html.dark .node-card .info-chip,
  html.dark .node-card .info-chip.host-chip,
  html.dark .node-card .info-chip.nat-chip,
  html.dark .node-card .info-chip.cidr-chip {
    background: rgba(255, 255, 255, 0.08);
    color: rgba(255, 255, 255, 0.72);
  }

  /* 延迟 / 丢包 / 协议改为轻量文本，不再每项一个彩色 pill */
  .node-card .info-chip.metric-chip,
  .node-card .info-chip.proto-chip {
    background: transparent;
    color: var(--color-text-secondary);
    padding: 2px 0;
    border-radius: 0;
    font-size: 12px;
  }

  html.dark .node-card .info-chip.metric-chip,
  html.dark .node-card .info-chip.proto-chip {
    background: transparent;
    color: rgba(255, 255, 255, 0.72);
  }

  .node-card-info > .metric-chip:not(:first-child)::before,
  .node-card-info > .proto-chip:not(:first-child)::before {
    content: '·';
    margin-right: 6px;
    color: var(--color-text-disabled);
    font-weight: 400;
  }

  .node-card .info-chip.lat-medium,
  html.dark .node-card .info-chip.lat-medium {
    background: rgba(var(--color-warning-rgb, 234, 88, 12), 0.12);
    color: var(--color-warning);
    font-weight: 700;
    padding: 2px 6px;
    border-radius: 5px;
  }

  /* 告警指标自身已有背景胶囊，不再显示前置分隔点（否则点与文字之间会留空） */
  .node-card .info-chip.lat-medium::before,
  .node-card .info-chip.lat-high::before,
  .node-card .info-chip.loss-medium::before,
  .node-card .info-chip.loss-high::before {
    display: none;
  }

  .node-card .info-chip.lat-high,
  html.dark .node-card .info-chip.lat-high {
    background: rgba(var(--color-danger-rgb, 239, 68, 68), 0.12);
    color: var(--color-danger);
    font-weight: 700;
    padding: 2px 6px;
    border-radius: 5px;
  }

  .node-card .info-chip.loss-medium,
  html.dark .node-card .info-chip.loss-medium {
    background: rgba(var(--color-warning-rgb, 234, 88, 12), 0.12);
    color: var(--color-warning);
    font-weight: 700;
    padding: 2px 6px;
    border-radius: 5px;
  }

  .node-card .info-chip.loss-high,
  html.dark .node-card .info-chip.loss-high {
    background: rgba(var(--color-danger-rgb, 239, 68, 68), 0.12);
    color: var(--color-danger);
    font-weight: 700;
    padding: 2px 6px;
    border-radius: 5px;
  }

  .node-card-meta {
    border-top-color: rgba(var(--color-outline-variant-rgb), 0.45);
  }

  .node-card-meta .traffic-item {
    color: var(--color-text-secondary);
  }
}

/* 超窄屏：工具栏日志收成图标，配置选择器收窄，避免挤压主按钮 */
@media (max-width: 360px) {
  .toolbar-btn-label {
    display: none;
  }

  .toolbar-text-btn {
    width: 36px;
    padding: 0;
    justify-content: center;
  }

  .service-btn {
    min-width: 56px;
  }
}

</style>