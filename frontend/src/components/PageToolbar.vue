<template>
  <div class="page-toolbar" :class="{ 'is-scrolled': scrolled }">
    <div class="pt-row">
      <div class="pt-group pt-leading" v-if="$slots.leading">
        <slot name="leading" />
      </div>
      <div class="pt-sep" v-if="$slots.leading && $slots.meta" />
      <div class="pt-group pt-meta" v-if="$slots.meta">
        <slot name="meta" />
      </div>
      <div class="pt-spacer" />
      <div class="pt-group pt-actions" v-if="$slots.actions">
        <slot name="actions" />
      </div>
      <div class="pt-group pt-trailing" v-if="$slots.trailing">
        <slot name="trailing" />
      </div>
    </div>
  </div>
</template>

<script setup>
defineProps({
  scrolled: {
    type: Boolean,
    default: false
  }
})
</script>

<style scoped>
.page-toolbar {
  flex-shrink: 0;
  margin: var(--pt-margin, -16px -16px 12px);
  padding: var(--pt-pad-y, 14px) var(--pt-pad-x, 16px);
  border-radius: 0;
  background: var(--color-body);
  border-bottom: 1px solid var(--color-outline-variant);
  min-width: 0;
  z-index: 10;
  transition: box-shadow 0.2s ease, border-color 0.2s ease;
}

.page-toolbar.is-scrolled {
  box-shadow: 0 6px 16px -10px rgba(15, 23, 42, 0.28);
}

:global(html.dark) .page-toolbar.is-scrolled {
  box-shadow: 0 6px 18px -10px rgba(0, 0, 0, 0.75);
}

.pt-row {
  display: flex;
  align-items: center;
  gap: 16px;
}

.pt-group {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.pt-leading {
  flex: 0 1 auto;
}

.pt-meta {
  flex: 0 0 auto;
}

.pt-actions {
  flex: 0 0 auto;
  position: relative;
  z-index: 2;
}

.pt-trailing {
  flex: 0 0 auto;
  position: relative;
  z-index: 2;
}

.pt-spacer {
  flex: 1 1 auto;
  min-width: 0;
}

.pt-sep {
  flex: 0 0 auto;
  width: 1px;
  height: 20px;
  background: var(--color-outline-variant);
}

@media (max-width: 767px) {
  .page-toolbar {
    margin: var(--pt-margin-mobile, 0 0 12px);
    padding: 10px var(--pt-pad-x-mobile, 16px);
  }

  .pt-row {
    flex-wrap: nowrap;
    gap: 8px;
  }

  .pt-sep,
  .pt-spacer {
    display: none;
  }

  .pt-leading {
    flex: 1 1 auto;
    min-width: 0;
  }

  .pt-meta {
    display: none;
  }

  .pt-actions,
  .pt-trailing {
    flex: 0 0 auto;
    margin-left: 0;
  }
}
</style>