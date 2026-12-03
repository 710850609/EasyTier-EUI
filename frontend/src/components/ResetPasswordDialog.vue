<template>
  <var-dialog
    v-model:show="show"
    :close-on-click-overlay="false"
    :cancel-button="!done"
    :cancel-button-text="$t('common.cancel')"
    :confirm-button-text="done ? $t('common.close') : $t('auth.reset')"
    :confirm-button-loading="loading"
    @before-close="beforeClose"
  >
    <template #title>
      <span>{{ $t('auth.resetPasswordTitle') }}</span>
    </template>
    <div class="reset-password">
      <p class="reset-password__desc">{{ $t('auth.resetPasswordDesc') }}</p>
      <p v-if="error" class="reset-password__error">{{ error }}</p>
      <p v-if="passwordFilePath" class="reset-password__file" @click="copyFilePath">{{ $t('auth.resetPasswordFile', { path: passwordFilePath }) }}</p>
    </div>
  </var-dialog>
</template>

<script setup>
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import api from '../utils/api.js'
import { copyToClipboard } from '../utils/clipboard.js'
import { toast } from './toast.js'

const { t } = useI18n()

const show = ref(false)
const loading = ref(false)
const done = ref(false)
const error = ref('')
const passwordFilePath = ref('')

const open = () => {
  loading.value = false
  done.value = false
  error.value = ''
  passwordFilePath.value = ''
  show.value = true
}

const copyFilePath = async () => {
  const path = passwordFilePath.value
  if (!path) return
  try {
    await copyToClipboard(path)
    toast.success(t('auth.copySuccess'))
  } catch (e) {
    toast.error(t('auth.copyFailed'))
  }
}

const beforeClose = async (action, close) => {
  if (action !== 'confirm') {
    // 取消：直接关闭
    return close()
  }
  if (done.value) {
    // 重置完成后确认按钮变为「关闭」，点击直接关闭
    return close()
  }
  if (loading.value) {
    // 防重：请求进行中忽略重复点击
    return
  }
  loading.value = true
  error.value = ''
  try {
    const resp = await api.auth.resetPassword()
    const data = resp && resp.data ? resp.data : null
    passwordFilePath.value = (data && data.password_file) || ''
    done.value = true
  } catch (e) {
    error.value = (e && e.message) || t('auth.resetFailed')
  } finally {
    loading.value = false
  }
  // 重置成功后不关闭弹窗，展示密码文件路径
}

defineExpose({ open })
</script>

<style scoped>
.reset-password {
  padding: 4px 0;
}

.reset-password__desc {
  margin: 0 0 12px;
  font-size: 14px;
  color: var(--color-on-surface-variant);
  line-height: 1.6;
  white-space: pre-line;
}

.reset-password__error {
  margin: 0 0 12px;
  font-size: 12px;
  color: var(--color-danger);
}

.reset-password__file {
  margin: 0;
  font-size: 13px;
  color: var(--color-primary);
  word-break: break-all;
  line-height: 1.6;
  cursor: pointer;
}
</style>