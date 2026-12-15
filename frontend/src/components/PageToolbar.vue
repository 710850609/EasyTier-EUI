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
  position: relative;
  /* 分割线两端渐变宽度：窄屏至少 32px，宽屏按 5% 自适应拉长 */
  --pt-divider-fade: max(32px, 5%);
  margin: var(--pt-margin, -16px -16px 12px);
  padding: var(--pt-pad-y, 14px) var(--pt-pad-x, 16px);
  /* 固定条带高度，与侧边栏 logo 区共用同一基准，保证分割线水平对齐 */
  min-height: var(--toolbar-height, 68px);
  display: flex;
  align-items: center;
  border-radius: var(--pt-radius, 0);
  /* 工具栏用 --color-toolbar 而非 --color-body：与内容区拉开 ΔL*≈2-2.6，
     形成「工具条浮在内容之上」的层次。原先两者同色（ΔL*=0），
     视觉上完全连成一片，只靠底部 1px 渐变线区分。
     注意：默认全宽铺满（margin 为负值抵消内容区 padding），此时圆角为 0；
     若某页工具栏内缩显示（如 Config），需同时设置 --pt-radius 避免变成硬边方块。 */
  background: var(--color-toolbar);
  min-width: 0;
  z-index: 10;
  transition: box-shadow 0.2s ease;
}

/* 底部分割线：中段实线，两端各在 --pt-divider-fade 内渐变淡出。
   工具栏背景是全宽铺满的，内边距只作用于内容，因此线一定会比内容宽；
   统一在此处用"实线 + 两端淡出"收口，所有使用该组件的页面自动生效 */
.page-toolbar::after {
  content: '';
  position: absolute;
  left: 0;
  right: 0;
  bottom: 0;
  height: 1px;
  pointer-events: none;
  background: linear-gradient(
    90deg,
    transparent 0,
    var(--color-outline-variant) var(--pt-divider-fade),
    var(--color-outline-variant) calc(100% - var(--pt-divider-fade)),
    transparent 100%
  );
}

.page-toolbar.is-scrolled {
  box-shadow: 0 6px 16px -10px rgba(15, 23, 42, 0.28);
}

:global(html.dark) .page-toolbar.is-scrolled {
  box-shadow: 0 6px 18px -10px rgba(0, 0, 0, 0.75);
}

.pt-row {
  flex: 1 1 auto;
  min-width: 0;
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
    /* 移动端无侧边栏，不需要与 logo 区对齐，恢复自适应高度 */
    min-height: 0;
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