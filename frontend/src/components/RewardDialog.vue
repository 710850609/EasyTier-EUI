<template>
  <var-popup v-model:show="showLocal" :safe-area="true" :safe-area-top="true">
    <var-result :description="$t('settings.about.rewardDesc')">
      <template #image>
        <img src="/images/reward_code.jpg" class="reward-code-img" />
      </template>
      <template #footer>
        <var-button type="primary" @click="showLocal = false">{{ $t('common.close') }}</var-button>
      </template>
    </var-result>
  </var-popup>
</template>

<script setup>
import { computed } from 'vue'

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