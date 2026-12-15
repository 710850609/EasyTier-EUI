<template>
  <div class="platform-page">
    <!-- 易组网 Docker -->
    <var-paper class="download-card" :elevation="0">
      <div class="platform-header">
        <div class="platform-info">
          <h2>
            {{ $t('software.easyTierEui') }}
<!--            <var-badge type="primary">-->
<!--              <template #value>{{ $t('software.newbieRecommended') }}</template>-->
<!--            </var-badge>-->
          </h2>
        </div>
      </div>
      <div class="version-info">
        <var-cell>
          <p>{{ $t('software.dockerIntro') }}</p>
        </var-cell>
<!--        <var-cell>-->
<!--          <var-link type="primary" underline="none" href="https://github.com/710850609/EasyTier-EUI/releases" target="_blank"><img :src="stableBadgeUrl" /></var-link>-->
<!--        </var-cell>-->
        <var-divider />
        <var-cell>
          <p style="margin-bottom: 12px; font-weight: 700;">{{ $t('software.dockerStepTitle') }}</p>
        </var-cell>
        <!-- 步骤卡片 -->
        <div class="docker-steps">
          <var-paper class="step-item" :elevation="0">
            <div class="step-number">1</div>
            <div class="step-content">
              <p class="step-title">{{ $t('software.dockerStep1Title') }}</p>
              <p class="step-desc">{{ $t('software.dockerStep1Desc') }}</p>
              <code class="step-code">wget https://raw.githubusercontent.com/710850609/EasyTier-EUI/main/docker-compose.yml && mkdir -p ./config ./logs && docker compose up -d --pull always</code>
            </div>
          </var-paper>
          <var-paper class="step-item" :elevation="0">
            <div class="step-number">2</div>
            <div class="step-content">
              <p class="step-title">{{ $t('software.dockerStep2Title') }}</p>
              <p class="step-desc">{{ $t('software.dockerStep2Desc') }}</p>
              <code class="step-code">http://{{ $t('software.dockerHostIP') }}:15666</code>
            </div>
          </var-paper>
        </div>
        <var-divider />
        <var-cell>
          <p style="margin-bottom: 8px; font-weight: 700;">{{ $t('software.dockerImageTags') }}</p>
          <p style="font-size: 13px; color: var(--color-on-surface-variant);">{{ $t('software.dockerImageTagsDesc') }}</p>
        </var-cell>
        <div class="eui-opt-desc-table-container">
          <var-table class="eui-opt-desc-table">
            <thead>
              <tr>
                <th align="center">{{ $t('software.dockerTag') }}</th>
                <th align="center">{{ $t('software.dockerArch') }}</th>
                <th align="center">{{ $t('software.dockerDesc') }}</th>
              </tr>
            </thead>
            <tbody>
              <tr>
                <td align="center"><code>latest</code></td>
                <td align="center">amd64 / arm64 / riscv64</td>
                <td align="center">{{ $t('software.dockerLatest') }}</td>
              </tr>
              <tr>
                <td align="center"><code>edge</code></td>
                <td align="center">amd64 / arm64 / riscv64</td>
                <td align="center">{{ $t('software.dockerEdge') }}</td>
              </tr>
              <tr>
                <td align="center"><code>dev</code></td>
                <td align="center">amd64 / arm64 / riscv64</td>
                <td align="center">{{ $t('software.dockerDev') }}</td>
              </tr>
            </tbody>
          </var-table>
        </div>
        <var-divider />
        <var-cell>
          <p style="margin-bottom: 8px; font-weight: 700;">{{ $t('software.dockerComposeTitle') }}</p>
          <p style="font-size: 13px; color: var(--color-on-surface-variant); margin-bottom: 12px;">{{ $t('software.dockerComposeDesc') }}</p>
        </var-cell>
        <div class="compose-code-block">
          <pre><code>services:
  easytier-eui:
    image: ghcr.io/710850609/easytier-eui:latest
    container_name: easytier-eui
    cap_add:
      - NET_ADMIN
      - NET_RAW
    devices:
      - /dev/net/tun:/dev/net/tun
    network_mode: host
    environment:
      - PORT=15666
      - TZ=Asia/Shanghai
    volumes:
      - /etc/machine-id:/etc/machine-id:ro
      - ./config:/app/config
      - ./logs:/app/logs</code></pre>
        </div>
      </div>
    </var-paper>
  </div>
</template>

<script setup>
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

const { t } = useI18n()

const stableBadgeUrl = computed(() => {
  const label = encodeURIComponent(t('software.stableLabel'))
  return `https://img.shields.io/github/v/release/710850609/EasyTier-EUI?color=blue&label=${label}`
})
</script>

<style scoped>
.platform-page {
  padding: var(--page-top-gap) var(--page-gutter) 0;
  max-width: 900px;
  margin: 0 auto;
}

.download-card {
  padding: 24px;
  border-radius: 20px;
  margin-bottom: var(--section-gap);
  text-align: center;
  background: var(--color-surface-container-low) !important;
  border: none;
  box-shadow: var(--card-shadow);
}

.platform-header {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 16px;
  margin-bottom: 24px;
}

.platform-info h2 {
  margin: 0;
  color: var(--color-on-surface);
}

.version-info {
  margin-top: 20px;
  padding-top: 20px;
  border-top: 1px solid var(--color-outline-variant);
  font-size: 14px;
  color: var(--color-on-surface-variant);
}

/* 步骤卡片 */
.docker-steps {
  display: flex;
  flex-direction: column;
  gap: 16px;
  margin: 16px 0;
}

.step-item {
  display: flex;
  align-items: flex-start;
  gap: 16px;
  padding: 20px;
  border-radius: 20px;
  background: var(--color-surface-container) !important;
  border: var(--card-border);
  text-align: left;
}

.step-number {
  flex-shrink: 0;
  width: 36px;
  height: 36px;
  border-radius: 50%;
  background: var(--color-primary);
  color: #fff;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 16px;
  font-weight: 700;
}

.step-content {
  flex: 1;
  min-width: 0;
}

.step-title {
  font-weight: 700;
  font-size: 15px;
  color: var(--color-on-surface);
  margin: 0 0 4px 0;
}

.step-desc {
  font-size: 13px;
  color: var(--color-on-surface-variant);
  margin: 0 0 8px 0;
}

.step-code {
  display: inline-block;
  background: rgba(var(--color-primary-rgb), 0.12);
  color: var(--color-primary);
  padding: 8px 14px;
  border-radius: 8px;
  font-family: var(--font-mono);
  font-size: 13px;
  word-break: break-all;
}

/* compose 代码块 */
.compose-code-block {
  background: var(--color-surface-container) !important;
  border-radius: 20px;
  border: 1px solid var(--color-outline-variant);
  padding: 16px;
  text-align: left;
  overflow-x: auto;
}

.compose-code-block pre {
  margin: 0;
}

.compose-code-block code {
  font-family: var(--font-mono);
  font-size: 12px;
  line-height: 1.6;
  color: var(--color-on-surface);
  white-space: pre;
}

/* 表格样式 */
.eui-opt-desc-table {
  width: 100%;
  border-collapse: separate;
  border-spacing: 0;
  border-radius: 20px;
  overflow: hidden;
  background: var(--color-surface-container) !important;
  border: 1px solid var(--color-outline-variant);
}

.eui-opt-desc-table :deep(th) {
  background: var(--color-surface-container) !important;
  color: var(--color-on-surface);
  font-weight: 700;
  padding: 14px 16px;
  text-align: center;
  border-bottom: 2px solid var(--color-outline-variant);
}

.eui-opt-desc-table :deep(td) {
  padding: 14px 16px;
  border-bottom: 1px solid var(--color-outline-variant);
  background: var(--color-surface-container) !important;
  color: var(--color-on-surface);
  text-align: center;
}

.eui-opt-desc-table :deep(tr:last-child td) {
  border-bottom: none;
}

.eui-opt-desc-table :deep(tr:hover td) {
  background: var(--color-surface-container);
}

.eui-opt-desc-table :deep(code) {
  background: rgba(var(--color-primary-rgb), 0.18);
  color: var(--color-primary);
  padding: 4px 10px;
  border-radius: 6px;
  font-family: var(--font-mono);
  font-size: 13px;
  font-weight: 500;
}

/* 移动端 */
@media (max-width: 767px) {
  .platform-page {
    padding-bottom: calc(64px + var(--safe-area-inset-bottom, 0px));
  }

  /* 移动端卡片减负：统一 16px 内边距/圆角，弱化阴影 */
  .download-card {
    padding: var(--mobile-card-pad, 16px);
    border-radius: var(--mobile-card-radius, 16px);
    box-shadow: none;
  }

  .platform-header {
    margin-bottom: 16px;
  }

  /* 说明文字保持原样完整展示，仅优化移动端阅读排版：左对齐、收紧字号与行距 */
  .version-info {
    margin-top: 14px;
    padding-top: 14px;
    font-size: 13px;
    line-height: 1.5;
    text-align: left;
  }

  .version-info :deep(.var-cell) {
    padding-left: 0;
    padding-right: 0;
  }

  .version-info :deep(.var-divider) {
    margin: 12px 0;
  }

  html.dark .download-card {
    border: 1px solid rgba(var(--color-outline-variant-rgb), 0.55);
  }


  /* 嵌套的下载项压平成列表行，去掉「卡片套卡片」的一层 */
  .download-grid {
    grid-template-columns: 1fr;
    gap: 0;
    margin-top: 12px;
  }

  .download-item {
    padding: 12px 0;
    border: none;
    border-radius: 0;
    background: transparent !important;
    box-shadow: none;
  }

  .download-item + .download-item {
    border-top: 1px solid rgba(var(--color-outline-variant-rgb), 0.45);
  }

  .item-header {
    margin-bottom: 12px;
  }

  .step-item {
    padding: 14px;
    border-radius: 12px;
  }

  .docker-steps {
    gap: var(--mobile-row-gap, 12px);
    margin: 12px 0;
  }

  .eui-opt-desc-table-container {
    overflow-x: auto;
    border-radius: 20px;
  }

  .eui-opt-desc-table {
    min-width: 460px;
    font-size: 12px;
  }

  .eui-opt-desc-table :deep(th),
  .eui-opt-desc-table :deep(td) {
    padding: 8px 10px;
    font-size: 13px;
  }

  .eui-opt-desc-table :deep(code) {
    font-size: 12px;
    padding: 2px 6px;
  }

  /* 步骤区压平成带序号的分隔行，避免外层卡片里再套一层卡片 */
  .docker-steps {
    gap: 0;
    margin: 12px 0;
  }

  .step-item {
    padding: 14px 0;
    gap: 12px;
    border: none;
    border-radius: 0;
    background: transparent !important;
    box-shadow: none;
  }

  .step-item + .step-item {
    border-top: 1px solid rgba(var(--color-outline-variant-rgb), 0.45);
  }

  .step-code {
    display: block;
    max-width: 100%;
    font-size: 11px;
    padding: 8px 10px;
    white-space: nowrap;
    overflow-x: auto;
    word-break: normal;
  }

  .compose-code-block code {
    font-size: 11px;
  }
}
</style>