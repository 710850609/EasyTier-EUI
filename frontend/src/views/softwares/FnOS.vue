<template>
  <div class="platform-page">
    <var-paper class="download-card" :elevation="0">
      <div class="platform-header">
        <div class="platform-info">
          <h2>
            {{ $t('software.easyTierEui') }}
            <var-badge type="primary">
               <template #value>{{ $t('software.newbieRecommended') }}</template>
            </var-badge>
          </h2>
        </div>
      </div>
      <div class="version-info">
        <var-cell>{{ $t('software.fnOSInstallDesc') }}</var-cell>
        <var-cell class="version-badge-cell">
          <var-link type="primary" underline="none" href="https://github.com/710850609/EasyTier-EUI/releases" target="_blank"><img :src="stableBadgeUrl" style="border-radius: 6px"/></var-link>
        </var-cell>
      </div>
      <div>
        <var-divider />
        <var-space class="eui-download-btn-group" :size="[20, 20]" justify="center">
          <var-button type="primary" size="normal" block @click="downloadEasyTierEui('fnos', 'x86_64')" :loading="downloadingKey === 'fnos-x86_64'">
            <template #default>
              <var-icon name="download"/>
              {{ $t('software.x64Version') }}
            </template>
          </var-button>
          <var-button type="primary" size="normal" block @click="downloadEasyTierEui('fnos', 'aarch64')" :loading="downloadingKey === 'fnos-aarch64'">
            <template #default>
              <var-icon name="download"/>
              {{ $t('software.arm64Version') }}
            </template>
          </var-button>
        </var-space>
        <task-progress v-if="downloadTask" :task="downloadTask" />
      </div>
    </var-paper>
  </div>
</template>

<script setup>
import { api } from '../../utils/api.js'
import { useDownload } from '../../composables/useDownload.js'
import TaskProgress from '../../components/TaskProgress.vue'
import { useI18n } from 'vue-i18n'

const { t } = useI18n()

const stableBadgeUrl = computed(() => {
  const label = encodeURIComponent(t('software.stableLabel'))
  return `https://img.shields.io/github/v/release/710850609/EasyTier-EUI?color=blue&style=flat-square&label=${label}`
})

const { startDownload, task: downloadTask, downloadingKey } = useDownload('eui')

const downloadEasyTierEui = (platform, arch) => {
  if (downloadingKey.value) return
  startDownload(`${platform}-${arch}`, { platform, arch }).catch(err => {
    console.error('下载失败:', err)
  })
}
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

.platform-info p {
  margin: 4px 0 0;
  color: var(--color-on-surface-variant);
}

.version-info {
  margin-top: 20px;
  padding-top: 20px;
  border-top: 1px solid var(--color-outline-variant);
  font-size: 14px;
  color: var(--color-on-surface-variant);
}

/* 下载卡片网格 */
.download-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
  gap: 20px;
  margin-top: 16px;
}

.download-item {
  padding: 20px;
  border-radius: 20px;
  background: var(--color-surface-container) !important;
  border: var(--card-border);
  display: flex;
  flex-direction: column;
}

.item-header {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 0px;
  margin-bottom: 16px;
  color: var(--color-on-surface);
}

.item-title {
  font-weight: 700;
  font-size: 15px;
  text-align: center;
}

.item-actions {
  display: flex;
  gap: 12px;
  margin-top: auto;
}

.item-actions .var-button {
  flex: 1;
  min-width: 90px;
}

.item-actions .var-button :deep(.var-button__content) {
  flex-wrap: nowrap !important;
}

/* 操作说明表格样式 */
.eui-opt-desc-table {
  width: 100%;
  border-collapse: separate;
  border-spacing: 0;
  border-radius: 20px;
  overflow: hidden;
  box-shadow: 0 2px 8px rgba(0, 0, 0, 0.1);
  background: var(--color-surface-container-high);
}

.eui-opt-desc-table :deep(th) {
  background: var(--color-surface-container-high);
  color: var(--color-on-surface) !important;
  font-weight: 700;
  padding: 12px 16px;
  text-align: center;
  border-bottom: 1px solid var(--color-outline-variant);
}

.eui-opt-desc-table :deep(td) {
  padding: 12px 16px;
  border-bottom: 1px solid var(--color-outline-variant);
  background: var(--color-surface-container-high);
  color: var(--color-on-surface);
  text-align: center;
}

.eui-opt-desc-table :deep(tr:last-child td) {
  border-bottom: none;
}

.eui-opt-desc-table :deep(code) {
  background: rgba(var(--color-primary-rgb), 0.15);
  color: var(--color-primary);
  padding: 4px 10px;
  border-radius: 6px;
  font-family: var(--font-mono);
  font-size: 13px;
  font-weight: 500;
}

/* 移动端响应式优化 */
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

  /* 说明正文左对齐便于阅读，仅版本徽标所在行居中 */
  .version-info {
    margin-top: 14px;
    padding-top: 14px;
    font-size: 13px;
    line-height: 1.5;
    text-align: left;
  }

  .version-info :deep(.version-badge-cell) {
    text-align: center;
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
    min-width: 500px;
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

  /* 下载按钮移动端优化 */
  .eui-download-btn-group {
    display: grid !important;
    grid-template-columns: repeat(2, 120px) !important;
    gap: 12px !important;
    width: 100% !important;
  }

  .eui-download-btn-group :deep(.var-button) {
    width: 120px !important; 
  }
}
</style>