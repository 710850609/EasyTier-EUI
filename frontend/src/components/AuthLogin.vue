<template>
  <var-dialog
    v-model:show="show"
    :close-on-click-overlay="false"
    :close-on-key-escape="false"
    :cancel-button="false"
    :confirm-button-text="$t('auth.login')"
    @before-close="beforeClose"
  >
    <template #title>
      <span>{{ $t('auth.loginTitle') }}</span>
    </template>
    <div class="auth-login">
      <p class="auth-login__desc">{{ $t('auth.loginDesc') }}</p>
      <var-input
        v-model="password"
        type="password"
        size="small"
        variant="outlined"
        :placeholder="$t('auth.passwordPlaceholder')"
        @keyup.enter="onEnter"
      />
      <p v-if="errorMessage" class="auth-login__error">{{ errorMessage }}</p>
    </div>
  </var-dialog>
</template>

<script setup>
import { ref, onMounted, onUnmounted } from 'vue'
import { useI18n } from 'vue-i18n'
import api from '../utils/api.js'
import { AUTH_REQUIRED_EVENT } from '../utils/auth.js'

const { t } = useI18n()

const show = ref(false)
const password = ref('')
const errorMessage = ref('')

const showLogin = () => {
  password.value = ''
  errorMessage.value = ''
  show.value = true
}

const onAuthRequired = () => {
  showLogin()
}

const submitLogin = async () => {
  const pwd = password.value || ''
  if (!pwd) {
    errorMessage.value = t('auth.passwordRequired')
    return false
  }
  errorMessage.value = ''
  try {
    // 令牌由后端通过 HttpOnly Cookie 下发，登录成功即返回
    await api.auth.login(pwd)
    return true
  } catch (e) {
    errorMessage.value = (e && e.message) || t('auth.loginFailed')
    return false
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
</style>