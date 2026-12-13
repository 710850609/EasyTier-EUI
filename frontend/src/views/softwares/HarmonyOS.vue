<template>
  <div class="platform-page">
    <var-paper class="download-card" :elevation="0">
      <div class="platform-header">
        <div class="platform-info">
          <h2>{{ $t('software.harmonyosVersion') }}</h2>
        </div>
      </div>
      <div class="version-info">
        <var-cell>
          <p>{{ $t('software.harmonyosInstallDesc') }}</p>
          <p>{{ $t('software.startNetwork') }}</p>
        </var-cell>
        <var-cell>
          {{ $t('software.visitForHelp') }}
          <var-link type="primary" href="https://easytier.cn/guide/gui/easytier-harmonyos.html" target="_blank" underline="none">
            {{ $t('software.easyTierWebsite') }}
          </var-link>
        </var-cell>
      </div>
      <div>
        <var-divider />
        <var-space :size="[20, 20]" justify="center">
          <var-button type="primary" size="normal" block @click="copyAndOpenLink" auto-loading>
            <template #default>
              <var-icon name="share"/>
              {{ $t('software.goToHarmonyOSStore') }}
            </template>
          </var-button>
        </var-space>
      </div>
    </var-paper>
  </div>
</template>

<script setup>
import { copyToClipboard } from '../../utils/clipboard.js'

const copyAndOpenLink = () => {
  const link = 'https://appgallery.huawei.com/app/detail?id=top.frankhan.easytier&channelId=SHARE&source=appshare'
  copyToClipboard(link);
  window.open(link, '_blank');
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

@media (max-width: 767px) {
  .platform-page {
    padding-bottom: calc(64px + var(--safe-area-inset-bottom, 0px));
  }
}
</style>