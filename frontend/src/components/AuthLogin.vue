<template>
  <var-dialog
    v-model:show="show"
    :close-on-click-overlay="false"
    :close-on-key-escape="false"
    :cancel-button="false"
    :confirm-button-text="$t('auth.login')"
    :confirm-button-loading="submitting"
    :confirm-button-disabled="retryAfter > 0"
    @before-close="beforeClose"
  >
    <template #title>
      <span>{{ $t('auth.loginTitle') }}</span>
    </template>
    <div class="auth-login">
      <p class="auth-login__desc">{{ $t('auth.loginDesc') }}</p>
      <var-input
        v-model="password"
        :type="showPassword ? 'text' : 'password'"
        size="small"
        variant="outlined"
        :placeholder="$t('auth.passwordPlaceholder')"
        @keyup.enter="onEnter"
      >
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
      <p v-if="errorMessage" class="auth-login__error">{{ errorMessage }}</p>
      <p v-if="retryAfter > 0" class="auth-login__countdown">{{ $t('auth.retryAfter', { seconds: retryAfter }) }}</p>
    </div>
  </var-dialog>
</template>

<script setup>
import { ref, onMounted, onUnmounted } from 'vue'
import { useI18n } from 'vue-i18n'
import SvgIcon from '@jamescoyle/vue-icon'
import { mdiEye, mdiEyeOff } from '@mdi/js'
import api from '../utils/api.js'
import { AUTH_REQUIRED_EVENT } from '../utils/auth.js'

const { t } = useI18n()

const show = ref(false)
const password = ref('')
const errorMessage = ref('')
const submitting = ref(false)
const showPassword = ref(false)
const retryAfter = ref(0)
let retryTimer = null

const stopCountdown = () => {
  if (retryTimer) {
    clearInterval(retryTimer)
    retryTimer = null
  }
  retryAfter.value = 0
}

const startCountdown = (seconds) => {
  stopCountdown()
  const secs = Math.max(0, Math.ceil(Number(seconds) || 0))
  retryAfter.value = secs
  if (secs > 0) {
    retryTimer = setInterval(() => {
      retryAfter.value -= 1
      if (retryAfter.value <= 0) {
        stopCountdown()
      }
    }, 1000)
  }
}

const showLogin = () => {
  password.value = ''
  errorMessage.value = ''
  showPassword.value = false
  stopCountdown()
  show.value = true
}

const onAuthRequired = () => {
  showLogin()
}

const submitLogin = async () => {
  if (submitting.value || retryAfter.value > 0) {
    return false
  }
  const pwd = password.value || ''
  if (!pwd) {
    errorMessage.value = t('auth.passwordRequired')
    return false
  }
  errorMessage.value = ''
  submitting.value = true
  try {
    // 令牌由后端通过 HttpOnly Cookie 下发，登录成功即返回
    await api.auth.login(pwd)
    return true
  } catch (e) {
    errorMessage.value = (e && e.message) || t('auth.loginFailed')
    // 后端通过 Retry-After 头告知限流等待时长，据此展示倒计时
    startCountdown(e && e.retryAfter ? e.retryAfter : 0)
    return false
  } finally {
    submitting.value = false
  }
}

const beforeClose = async (action, done) => {
  if (action !== 'confirm') {
    return done()
  }
  const ok = await submitLogin()
  if (ok) {
    show.value = false
    done()
    // 登录成功后刷新页面，使用新令牌重新加载数据
    window.location.reload()
  }
  // 登录失败时不调用 done()，保持弹窗打开
}

const onEnter = async () => {
  const ok = await submitLogin()
  if (ok) {
    show.value = false
    window.location.reload()
  }
}

onMounted(() => {
  window.addEventListener(AUTH_REQUIRED_EVENT, onAuthRequired)
})

onUnmounted(() => {
  window.removeEventListener(AUTH_REQUIRED_EVENT, onAuthRequired)
  stopCountdown()
})
</script>

<style scoped>
.auth-login {
  padding: 4px 0;
}

.auth-login__desc {
  margin: 0 0 16px;
  font-size: 14px;
  color: var(--color-on-surface-variant);
  line-height: 1.6;
}

.auth-login__error {
  margin: 8px 0 0;
  font-size: 12px;
  color: var(--color-danger);
}

.auth-login__countdown {
  margin: 8px 0 0;
  font-size: 12px;
  color: var(--color-warning);
}

.eye-icon {
  cursor: pointer;
  opacity: 0.54;
}
</style>