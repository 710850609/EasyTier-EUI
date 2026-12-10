import { ref, computed, watch, onMounted, onBeforeUnmount } from 'vue'
import { createPopper } from '@popperjs/core'

const HOVER_QUERY = '(hover: hover) and (pointer: fine)'

export function useFloating(options) {
  const open = ref(false)
  const triggerRef = ref(null)
  const popupRef = ref(null)
  let popperInstance = null

  const canHover = ref(true)
  let hoverMediaQuery = null

  const effectiveTrigger = computed(() =>
    options.trigger === 'hover' && !canHover.value ? 'click' : options.trigger
  )

  function buildPopperOptions() {
    return {
      placement: options.placement,
      strategy: options.strategy || 'absolute',
      modifiers: [
        { name: 'offset', options: { offset: [options.offsetX || 0, options.offset || 0] } },
        { name: 'flip', options: { padding: 8 } },
        { name: 'preventOverflow', options: { padding: 8, altAxis: true } }
      ]
    }
  }

  function close() {
    open.value = false
  }

  function openPopup() {
    if (open.value) return
    if (popperInstance) popperInstance.update()
    open.value = true
  }

  function toggle() {
    if (open.value) {
      close()
    } else {
      openPopup()
    }
  }

  function refresh() {
    if (popperInstance) popperInstance.update()
  }

  function onClick() {
    if (effectiveTrigger.value !== 'click') return
    toggle()
  }

  function onKeydownTrigger() {
    if (effectiveTrigger.value !== 'click') return
    toggle()
  }

  let hoverTimer = null

  function clearHoverTimer() {
    if (hoverTimer) {
      clearTimeout(hoverTimer)
      hoverTimer = null
    }
  }

  function onTriggerEnter() {
    if (effectiveTrigger.value !== 'hover') return
    clearHoverTimer()
    openPopup()
  }

  function onTriggerLeave() {
    if (effectiveTrigger.value !== 'hover') return
    clearHoverTimer()
    hoverTimer = setTimeout(() => {
      open.value = false
    }, 120)
  }

  function onPopupEnter() {
    if (effectiveTrigger.value !== 'hover') return
    clearHoverTimer()
  }

  function onPopupLeave() {
    if (effectiveTrigger.value !== 'hover') return
    clearHoverTimer()
    open.value = false
  }

  function onDocumentClick(event) {
    if (!open.value) return
    const trigger = triggerRef.value
    const popup = popupRef.value
    if (trigger && trigger.contains(event.target)) return
    if (popup && popup.contains(event.target)) return
    close()
  }

  function onDocumentKeydown(event) {
    if (event.key === 'Escape') close()
  }

  function updateHoverCapability() {
    canHover.value = window.matchMedia(HOVER_QUERY).matches
  }

  onMounted(() => {
    popperInstance = createPopper(triggerRef.value, popupRef.value, buildPopperOptions())
    document.addEventListener('click', onDocumentClick, true)
    document.addEventListener('keydown', onDocumentKeydown)

    hoverMediaQuery = window.matchMedia(HOVER_QUERY)
    updateHoverCapability()
    if (hoverMediaQuery.addEventListener) {
      hoverMediaQuery.addEventListener('change', updateHoverCapability)
    } else if (hoverMediaQuery.addListener) {
      hoverMediaQuery.addListener(updateHoverCapability)
    }
  })

  onBeforeUnmount(() => {
    document.removeEventListener('click', onDocumentClick, true)
    document.removeEventListener('keydown', onDocumentKeydown)
    clearHoverTimer()
    if (hoverMediaQuery) {
      if (hoverMediaQuery.removeEventListener) {
        hoverMediaQuery.removeEventListener('change', updateHoverCapability)
      } else if (hoverMediaQuery.removeListener) {
        hoverMediaQuery.removeListener(updateHoverCapability)
      }
      hoverMediaQuery = null
    }
    if (popperInstance) {
      popperInstance.destroy()
      popperInstance = null
    }
  })

  watch(
    () => [options.placement, options.strategy, options.offset, options.offsetX],
    () => {
      if (popperInstance) popperInstance.setOptions(buildPopperOptions())
    }
  )

  return {
    open,
    triggerRef,
    popupRef,
    close,
    openPopup,
    toggle,
    refresh,
    onClick,
    onKeydownTrigger,
    onTriggerEnter,
    onTriggerLeave,
    onPopupEnter,
    onPopupLeave
  }
}