<template>
  <div class="platform-page">
    <!-- 易组网 -->
    <var-paper class="download-card" :elevation="0">
      <div class="platform-header">
        <div class="platform-info">
          <h2>{{ $t('software.easyTierEui') }}</h2>
        </div>
      </div>
      <div class="version-info">
        <var-cell>
          <p>{{ $t('software.euiAndroidInstallDesc') }}</p>
        </var-cell>
        <var-space :size="[20, 20]" justify="center">
          <a class="shield-badge" href="https://github.com/710850609/EasyTier-EUI/releases" target="_blank">
            <span class="badge-label">{{ $t('software.stable') }}</span>
            <span class="badge-value">{{ euiLatestReleaseVersion || '--' }}</span>
          </a>
        </var-space>
      </div>
      <var-divider />

      <div class="download-grid">
        <var-paper class="download-item" :elevation="0">
          <div class="item-header">
            <var-icon name="package" size="24" />
            <span class="item-title">arm64
            <var-badge type="primary">
               <template #value>{{ $t('software.commonModel') }}</template>
            </var-badge>
            </span>
          </div>
          <div class="item-actions">
            <var-button type="primary" size="normal" @click="downloadEui('aarch64')" :loading="downloadingKey === 'android-aarch64'" auto-loading>
              <var-icon name="download"/>
              {{ $t('software.stable') }}
            </var-button>
          </div>
        </var-paper>
<!--        <var-paper class="download-item" :elevation="0">-->
<!--          <div class="item-header">-->
<!--            <var-icon name="package" size="24" />-->
<!--            <span class="item-title">arm-->
<!--            <var-badge type="primary">-->
<!--               <template #value>{{ $t('software.oldModel') }}</template>-->
<!--            </var-badge>-->
<!--            </span>-->
<!--          </div>-->
<!--          <div class="item-actions">-->
<!--            <var-button type="primary" size="normal" @click="downloadEui('armv7')" :loading="downloadingKey === 'android-armv7'" auto-loading>-->
<!--              <var-icon name="download"/>-->
<!--              {{ $t('software.stable') }}-->
<!--            </var-button>-->
<!--          </div>-->
<!--        </var-paper>-->
        <var-paper class="download-item" :elevation="0">
          <div class="item-header">
            <var-icon name="package" size="24" />
            <span class="item-title">x86_64</span>
          </div>
          <div class="item-actions">
            <var-button type="primary" size="normal" @click="downloadEui('x86_64')" :loading="downloadingKey === 'android-x86_64'" auto-loading>
              <var-icon name="download"/>
              {{ $t('software.stable') }}
            </var-button>
          </div>
        </var-paper>
<!--        <var-paper class="download-item" :elevation="0">-->
<!--          <div class="item-header">-->
<!--            <var-icon name="package" size="24" />-->
<!--            <span class="item-title">x86</span>-->
<!--          </div>-->
<!--          <div class="item-actions">-->
<!--            <var-button type="primary" size="normal" @click="downloadEui('x86')" :loading="downloadingKey === 'android-x86'" auto-loading>-->
<!--              <var-icon name="download"/>-->
<!--              {{ $t('software.stable') }}-->
<!--            </var-button>-->
<!--          </div>-->
<!--        </var-paper>-->
      </div>
      <task-progress v-if="downloadTask" :task="downloadTask" />
    </var-paper>

    <!-- 官方 -->
    <var-paper class="download-card" :elevation="0">
      <div class="platform-header">
        <div class="platform-info">
          <h2>
            {{ $t('software.androidVersion') }}
            <var-badge type="primary">
               <template #value>{{ $t('software.official') }}</template>
            </var-badge>
          </h2>
        </div>
      </div>
      <div class="version-info">
        <var-cell>
          <p>{{ $t('software.androidInstallDesc') }}</p>
          <p>{{ $t('software.startNetwork') }}</p>
        </var-cell>
        <var-cell>
          {{ $t('software.visitForHelp') }}
          <var-link type="primary" href="https://easytier.cn/" target="_blank" underline="none">
            {{ $t('software.easyTierWebsite') }}
          </var-link>
        </var-cell>
        <var-space :size="[20, 20]" justify="center">
          <a class="shield-badge" href="https://github.com/EasyTier/EasyTier/releases" target="_blank">
            <span class="badge-label">{{ $t('software.prerelease') }}</span>
            <span class="badge-value">{{ prereleaseVersion || '--' }}</span>
          </a>
          <a class="shield-badge" href="https://github.com/EasyTier/EasyTier/releases" target="_blank">
            <span class="badge-label">{{ $t('software.stable') }}</span>
            <span class="badge-value">{{ latestReleaseVersion || '--' }}</span>
          </a>
        </var-space>
      </div>
      <var-divider />

      <div class="download-grid">
        <var-paper class="download-item" :elevation="0">
          <div class="item-header">
            <var-icon name="package" size="24" />
            <span class="item-title">arm64
            <var-badge type="primary">
               <template #value>{{ $t('software.commonModel') }}</template>
            </var-badge>
            </span>
          </div>
          <div class="item-actions">
            <var-button type="primary" size="normal" @click="download('arm64', true)" auto-loading>
              <var-icon name="download"/>
              {{ $t('software.prerelease') }}
            </var-button>
            <var-button type="primary" size="normal" @click="download('arm64', false)" auto-loading>
              <var-icon name="download"/>
              {{ $t('software.stable') }}
            </var-button>
          </div>
        </var-paper>
      <!-- </div>
      <div class="download-grid"> -->
        <var-paper class="download-item" :elevation="0">
          <div class="item-header">
            <var-icon name="package" size="24" />
            <span class="item-title">arm
            <var-badge type="primary">
               <template #value>{{ $t('software.oldModel') }}</template>
            </var-badge>
            </span>
          </div>
          <div class="item-actions">
            <var-button type="primary" size="normal" @click="download('arm', true)" auto-loading>
              <var-icon name="download"/>
              {{ $t('software.prerelease') }}
            </var-button>
            <var-button type="primary" size="normal" @click="download('arm', false)" auto-loading>
              <var-icon name="download"/>
              {{ $t('software.stable') }}
            </var-button>
          </div>
        </var-paper>
      </div>
      <div class="download-grid">
        <var-paper class="download-item" :elevation="0">
          <div class="item-header">
            <var-icon name="package" size="24" />
            <span class="item-title">x86_64</span>
          </div>
          <div class="item-actions">
            <var-button type="primary" size="normal" @click="download('x86_64', true)" auto-loading>
              <var-icon name="download"/>
              {{ $t('software.prerelease') }}
            </var-button>
            <var-button type="primary" size="normal" @click="download('x86_64', false)" auto-loading>
              <var-icon name="download"/>
              {{ $t('software.stable') }}
            </var-button>
          </div>
        </var-paper>
      <!-- </div>
      <div class="download-grid"> -->
        <var-paper class="download-item" :elevation="0">
          <div class="item-header">
            <var-icon name="package" size="24" />
            <span class="item-title">x86</span>
          </div>
          <div class="item-actions">
            <var-button type="primary" size="normal" @click="download('x86', true)" auto-loading>
              <var-icon name="download"/>
              {{ $t('software.prerelease') }}
            </var-button>
            <var-button type="primary" size="normal" @click="download('x86', false)" auto-loading>
              <var-icon name="download"/>
              {{ $t('software.stable') }}
            </var-button>
          </div>
        </var-paper>
      </div>
    </var-paper>
  </div>
</template>

<script setup>
import { ref, onMounted } from 'vue'
import { getAcceleratedDownloadUrl } from '../../utils/github.js'
import { openDownloadUrl } from '../../utils/download.js'
import { api } from '../../utils/api.js'
import { useDownload } from '../../composables/useDownload.js'
import TaskProgress from '../../components/TaskProgress.vue'

const prereleaseVersion = ref('')
const latestReleaseVersion = ref('')
const euiLatestReleaseVersion = ref('')

const { startDownload, task: downloadTask, downloadingKey } = useDownload('eui')

onMounted(() => {
  api.etApp.getAppInfo().then((resp) => {
    const data = resp.data
    prereleaseVersion.value = data.prerelease?.version || ''
    latestReleaseVersion.value = data.release?.version || ''
  })
  api.etEui.getReleaseInfo({refresh: 'true'}).then((resp) => {
    const data = resp.data
    euiLatestReleaseVersion.value = data.latest_release?.version || ''
  })
})

const download = async (arch, prerelease) => {
  const resp = await api.etApp.getDownloadUrl({type:'apk', arch, prerelease})
  const url = await getAcceleratedDownloadUrl(resp.data)
  openDownloadUrl(url)
}

const downloadEui = (arch) => {
  startDownload(`android-${arch}`, { platform: 'android', arch, profile: '' }).catch(err => {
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
  padding: 0 8px;
  background: #555;
  color: #fff;
}
.badge-value {
  padding: 0 8px;
  background: #007ec6;
  color: #fff;
}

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
}
</style>