<template>
  <var-popup
    v-model:show="visible"
    :default-style="false"
    :safe-area="true"
    :safe-area-top="true"
  >
    <var-result type="info">
      <template #image>
        <MarkdownRenderer :content="content" class="markdown-renderer" />
      </template>
      <template #footer>
        <var-button type="primary" class="changelog-close" @click="visible = false">
          {{ $t('common.close') }}
        </var-button>
      </template>
    </var-result>
  </var-popup>
</template>

<script setup>
import MarkdownRenderer from './MarkdownRenderer.vue'

const props = defineProps({
  show: {
    type: Boolean,
    default: false,
  },
  content: {
    type: String,
    default: '',
  },
})

const emit = defineEmits(['update:show'])

const visible = computed({
  get: () => props.show,
  set: (val) => emit('update:show', val),
})
</script>

<style scoped>
.markdown-renderer {
  padding: 16px;
  max-height: 560px;
  overflow-y: auto;
}

.changelog-close {
  margin: 10px;
}
</style>
