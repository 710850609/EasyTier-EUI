<template>
  <var-popup v-model:show="showLocal" :safe-area="true" :safe-area-top="true">
    <var-result :description="$t('settings.about.rewardDesc')">
      <template #image>
        <img :src="rewardCodeSrc" class="reward-code-img" />
      </template>
      <template #footer>
        <var-button type="primary" @click="showLocal = false">{{ $t('common.close') }}</var-button>
      </template>
    </var-result>
  </var-popup>
</template>

<script setup>
import { computed } from 'vue'

// public/images 下资源随 dist 复制；按 Vite 的 BASE_URL('./') 拼接，
// 以 index.html 所在目录为基准，适配任意挂载前缀。
const rewardCodeSrc = `${import.meta.env.BASE_URL}images/reward_code.jpg`

const props = defineProps({
  show: Boolean
})

const emit = defineEmits(['update:show'])

const showLocal = computed({
  get: () => props.show,
  set: (val) => emit('update:show', val)
})
</script>

<style scoped>
.reward-code-img {
  width: 50%;
  height: 50%;
  border-radius: 50%;
  object-fit: cover;
}
</style>