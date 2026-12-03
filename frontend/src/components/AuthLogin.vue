<template>
  <var-dialog
    v-model:show="show"
    :close-on-click-overlay="false"
    :close-on-key-escape="false"
    :cancel-button="false"
    :confirm-button-text="retryAfter > 0 ? $t('auth.retryAfter', { seconds: retryAfter }) : $t('auth.login')"
    :confirm-button-text-color="retryAfter > 0 ? 'var(--color-warning)' : undefined"
    :confirm-button-loading="submitting"
    :confirm-button-disabled="retryAfter > 0"
    @before-close="beforeClose"
    width="300px"
  >
    <template #title>
      <span>{{ $t('auth.loginTitle') }}</span>
    </template>
    <div class="auth-login">
      <div class="auth-login__header">
        <p class="auth-login__desc">{{ $t('auth.loginDesc') }}</p>
        <div class="auth-login__forgot" @click="resetDialogRef.open()">{{ $t('auth.forgotPassword') }}</div>
      </div>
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
      <p class="auth-login__error">{{ errorMessage }}</p>
    </div>
  </var-dialog>

  <!-- 忘记密码：重置访问密码（独立组件） -->
  <ResetPasswordDialog ref="resetDialogRef" />
</template>

<script setup>
import { ref, onMounted, onUnmounted } from 'vue'
import { useI18n } from 'vue-i18n'
import SvgIcon from '@jamescoyle/vue-icon'
import { mdiEye, mdiEyeOff } from '@mdi/js'
import api from '../utils/api.js'
import { AUTH_REQUIRED_EVENT } from '../utils/auth.js'
import ResetPasswordDialog from './ResetPasswordDialog.vue'

const { t } = useI18n()

const show = ref(false)
const password = ref('')
const errorMessage = ref('')
const submitting = ref(false)
const showPassword = ref(false)
const retryAfter = ref(0)
let retryTimer = null

const resetDialogRef = ref(null)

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
  if (pwd.length < 4) {
    errorMessage.value = t('auth.passwordTooShort')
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

.auth-login__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 16px;
}

.auth-login__desc {
  margin: 0;
  font-size: 14px;
  color: var(--color-on-surface-variant);
  line-height: 1.6;
  flex: 1;
  min-width: 0;
}

.auth-login__error {
  margin: 8px 0 0;
  font-size: 12px;
  line-height: 18px;
  min-height: 18px;
  color: var(--color-danger);
}

.auth-login__forgot {
  margin: 0;
  font-size: 13px;
  color: var(--color-primary);
  cursor: pointer;
  white-space: nowrap;
  flex-shrink: 0;
}

.eye-icon {
  cursor: pointer;
  opacity: 0.54;
}
</style>