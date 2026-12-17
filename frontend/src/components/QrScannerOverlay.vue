<template>
  <div
    v-if="show"
    class="qr-overlay"
    @touchstart="onQrTouchStart"
    @touchmove="onQrTouchMove"
    @touchend="onQrTouchEnd"
    @touchcancel="onQrTouchEnd"
  >
    <video
      id="qr-reader"
      class="qr-scan-video"
      :class="{ 'qr-camera-ready': cameraReady }"
      :style="{ transform: qrHardwareZoom ? 'scale(1)' : `scale(${qrZoomScale})` }"
    ></video>
    <div v-if="!cameraReady" class="qr-loading">
      <var-loading type="circle" color="var(--color-primary)" size="large" />
      <p class="qr-loading-text">{{ t('config.cameraLoading') }}</p>
    </div>
    <div class="qr-mask-cutout"></div>
    <div v-if="cameraReady" class="qr-scan-line"></div>
    <div class="qr-overlay-header">
      <var-button text round class="qr-back-btn" @click="cancelScan">
        <var-icon name="chevron-left" size="30" />
        {{ t('common.cancel') }}
      </var-button>
      <var-button
        v-if="qrCameraList.length > 1"
        text
        round
        class="qr-camera-btn"
        :loading="qrSwitchingCamera"
        @click="switchQrCamera"
      >
        <svg-icon
          v-if="!qrSwitchingCamera"
          type="mdi"
          :size="26"
          :path="mdiCameraSwitchOutline"
        ></svg-icon>
      </var-button>
    </div>
    <var-button
      v-if="flashAvailable"
      text
      round
      class="qr-flash-btn"
      @click="toggleFlash"
    >
      <svg-icon type="mdi" :size="40" :path="flashOn ? mdiFlashlight : mdiFlashlightOff"></svg-icon>
    </var-button>
    <p class="qr-scan-hint">{{ t('config.scanHint') }}</p>
    <p class="qr-scan-zoom-hint">{{ t('config.scanZoomHint') }}</p>
  </div>
</template>

<script setup>
import { ref, watch, nextTick, onUnmounted } from 'vue'
import { useI18n } from 'vue-i18n'
import QrScanner from 'qr-scanner'
import SvgIcon from '@jamescoyle/vue-icon'
import { mdiFlashlight, mdiFlashlightOff, mdiCameraSwitchOutline } from '@mdi/js'
import toast from './toast.js'
import { vibrate } from '../utils/haptic.js'

const props = defineProps({
  show: { type: Boolean, default: false },
})

const emit = defineEmits(['update:show', 'scanned'])
const { t } = useI18n()

const isScanning = ref(false)
const cameraReady = ref(false)
const qrScanner = ref(null)
const flashAvailable = ref(false)
const flashOn = ref(false)
const qrZoomScale = ref(1)
const qrHardwareZoom = ref(false)
const qrZoomMax = ref(4)
const qrCameraList = ref([])
const qrCameraIndex = ref(0)
const qrSwitchingCamera = ref(false)
const qrZoomRange = { min: 1, max: 1 }
let qrPinchStartDistance = 0
let qrPinchStartScale = 1
let qrZoomTarget = null
let qrZoomLoopActive = false

const qrTouchDistance = (touches) => {
  if (!touches || touches.length < 2) return 0
  const a = touches[0]
  const b = touches[1]
  return Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY)
}

const qrVideoTrack = () => {
  const stream = qrScanner.value?.$video?.srcObject
  if (!stream || typeof stream.getVideoTracks !== 'function') return null
  return stream.getVideoTracks()[0] || null
}

// 读取驱动支持的 zoom 范围；不支持则退回 CSS 缩放 + 裁剪解码区域
const qrRefreshZoomCapabilities = () => {
  qrHardwareZoom.value = false
  qrZoomMax.value = 4
  try {
    const zoom = qrVideoTrack()?.getCapabilities?.()?.zoom
    console.info('[QR] zoom capability:', zoom || 'unsupported')
    if (!zoom || typeof zoom.max !== 'number') return
    const base = typeof zoom.min === 'number' && zoom.min > 0 ? zoom.min : 1
    if (zoom.max <= base) return
    qrZoomRange.min = base
    qrZoomRange.max = zoom.max
    const maxRatio = zoom.max / base
    if (maxRatio <= 1.1) return
    qrZoomMax.value = Math.min(4, maxRatio)
    qrHardwareZoom.value = true
  } catch {
    // getCapabilities 不被支持时保持 CSS 缩放
  }
}

const qrCalculateScanRegion = (video) => {
  const width = video.videoWidth || 0
  const height = video.videoHeight || 0
  const smallest = Math.min(width, height)
  if (!smallest) {
    return { x: 0, y: 0, width: 1, height: 1, downScaledWidth: 1, downScaledHeight: 1 }
  }
  const zoom = qrHardwareZoom.value ? 1 : Math.max(1, qrZoomScale.value)
  const size = Math.min(smallest, Math.max(32, Math.round((2 / 3) * smallest / zoom)))
  const canvasSize = Math.min(800, Math.max(400, size))
  return {
    x: Math.round((width - size) / 2),
    y: Math.round((height - size) / 2),
    width: size,
    height: size,
    downScaledWidth: canvasSize,
    downScaledHeight: canvasSize
  }
}

const qrUpdateScanRegion = () => {
  const scanner = qrScanner.value
  const video = scanner?.$video
  if (!scanner || !video) return
  scanner._scanRegion = qrCalculateScanRegion(video)
}

const qrApplyHardwareZoom = async () => {
  if (!qrHardwareZoom.value) return
  qrZoomTarget = qrZoomScale.value
  if (qrZoomLoopActive) return
  qrZoomLoopActive = true
  try {
    while (qrZoomTarget !== null) {
      const scale = qrZoomTarget
      qrZoomTarget = null
      const track = qrVideoTrack()
      if (!track) break
      const target = Math.min(qrZoomRange.max, Math.max(qrZoomRange.min, qrZoomRange.min * scale))
      try {
        await track.applyConstraints({ advanced: [{ zoom: target }] })
      } catch {
        qrHardwareZoom.value = false
        qrZoomMax.value = 4
        qrUpdateScanRegion()
        break
      }
      const applied = track.getSettings?.()?.zoom
      if (typeof applied === 'number' && Math.abs(applied - target) > 0.3) {
        qrHardwareZoom.value = false
        qrZoomMax.value = 4
        qrUpdateScanRegion()
        break
      }
    }
  } finally {
    qrZoomLoopActive = false
  }
}

const onQrTouchStart = (e) => {
  if (e.touches.length === 2) {
    qrPinchStartDistance = qrTouchDistance(e.touches)
    qrPinchStartScale = qrZoomScale.value
  }
}

const onQrTouchMove = (e) => {
  if (e.touches.length !== 2) return
  e.preventDefault()
  const distance = qrTouchDistance(e.touches)
  if (qrPinchStartDistance <= 0) return
  const scale = qrPinchStartScale * (distance / qrPinchStartDistance)
  qrZoomScale.value = Math.min(qrZoomMax.value, Math.max(1, scale))
  if (qrHardwareZoom.value) {
    qrApplyHardwareZoom()
  } else {
    qrUpdateScanRegion()
  }
}

const onQrTouchEnd = (e) => {
  if (e.touches.length < 2) {
    qrPinchStartDistance = 0
  }
}

const QR_FRONT_CAMERA_RE = /front|facetime|user|前置|前面/i
const QR_BACK_CAMERA_RE = /back|rear|environment|wide|ultra|tele|main|后置|背面/i

const qrEnumerateCameras = async () => {
  if (!navigator.mediaDevices?.enumerateDevices) return []
  const devices = await navigator.mediaDevices.enumerateDevices()
  return devices
    .filter((device) => device.kind === 'videoinput')
    .map((device, index) => {
      let facing = ''
      try {
        const raw = device.getCapabilities?.().facingMode
        facing = (Array.isArray(raw) ? raw[0] : raw) || ''
      } catch {
        // 部分实现不提供 InputDeviceInfo.getCapabilities
      }
      return {
        id: device.deviceId,
        label: device.label || `Camera ${index + 1}`,
        facing,
      }
    })
}

const qrIsRearCamera = (camera) => {
  if (camera.facing) return camera.facing === 'environment'
  return QR_BACK_CAMERA_RE.test(camera.label) && !QR_FRONT_CAMERA_RE.test(camera.label)
}

const qrLoadCameras = async () => {
  qrCameraList.value = []
  qrCameraIndex.value = 0
  try {
    const cameras = await qrEnumerateCameras()
    console.info('[QR] cameras:', cameras.map((c) => `${c.label}[${c.facing || 'unknown'}]`).join(', '))
    const rear = cameras.filter(qrIsRearCamera)
    console.info('[QR] rear cameras:', rear.length, rear.length > 1 ? '(switch entry shown)' : '(no switch entry)')
    if (rear.length < 2) return
    qrCameraList.value = rear.map(({ id, label }) => ({ id, label }))
    const currentId = qrVideoTrack()?.getSettings?.().deviceId
    const index = rear.findIndex((c) => c.id === currentId)
    qrCameraIndex.value = index >= 0 ? index : 0
  } catch (err) {
    console.warn('List cameras failed:', err)
  }
}

const switchQrCamera = async () => {
  const scanner = qrScanner.value
  if (!scanner || qrCameraList.value.length < 2 || qrSwitchingCamera.value) return
  vibrate()
  let nextIndex = (qrCameraIndex.value + 1) % qrCameraList.value.length
  const currentId = qrVideoTrack()?.getSettings?.().deviceId
  if (qrCameraList.value[nextIndex]?.id === currentId) {
    nextIndex = (nextIndex + 1) % qrCameraList.value.length
  }
  qrSwitchingCamera.value = true
  cameraReady.value = false
  try {
    qrZoomScale.value = 1
    await scanner.setCamera(qrCameraList.value[nextIndex].id)
    qrCameraIndex.value = nextIndex
    qrRefreshZoomCapabilities()
    qrUpdateScanRegion()
    flashAvailable.value = await scanner.hasFlash()
    flashOn.value = scanner.isFlashOn()
  } catch (err) {
    console.error('Switch camera failed:', err)
    toast.error(t('config.scanFailed'))
  } finally {
    qrSwitchingCamera.value = false
    cameraReady.value = true
  }
}

const QR_ANDROID = /Android/i.test(navigator.userAgent)

const qrAcquireHighResStream = async (deviceId) => {
  if (!QR_ANDROID) return null
  const base = deviceId
    ? { deviceId: { exact: deviceId } }
    : { facingMode: { ideal: 'environment' } }
  const attempts = [
    { ...base, width: { ideal: 3840 }, height: { ideal: 2160 } },
    { ...base, width: { ideal: 1920 }, height: { ideal: 1080 } },
    base,
  ]
  for (const video of attempts) {
    try {
      return await navigator.mediaDevices.getUserMedia({ audio: false, video })
    } catch {
      // 分辨率不被支持时继续降一档
    }
  }
  return null
}

const qrLogStreamInfo = () => {
  const settings = qrVideoTrack()?.getSettings?.() || {}
  if (settings.width) {
    console.info('[QR] stream:', `${settings.width}x${settings.height}@${settings.frameRate || '?'}`)
  }
}

const stopQrScanner = () => {
  cameraReady.value = false
  flashAvailable.value = false
  flashOn.value = false
  qrZoomScale.value = 1
  qrHardwareZoom.value = false
  qrZoomMax.value = 4
  qrPinchStartDistance = 0
  qrPinchStartScale = 1
  qrZoomTarget = null
  qrCameraList.value = []
  qrCameraIndex.value = 0
  qrSwitchingCamera.value = false
  isScanning.value = false
  if (qrScanner.value) {
    const scanner = qrScanner.value
    qrScanner.value = null
    try {
      scanner.stop()
      scanner.destroy()
    } catch {
      // ignore
    }
  }
}

const onQrScanSuccess = (decodedText) => {
  stopQrScanner()
  emit('scanned', decodedText)
  emit('update:show', false)
}

const cancelScan = () => {
  stopQrScanner()
  emit('update:show', false)
}

const toggleFlash = async () => {
  if (qrScanner.value) {
    try {
      await qrScanner.value.toggleFlash()
      flashOn.value = qrScanner.value.isFlashOn()
      qrRefreshZoomCapabilities()
      if (qrHardwareZoom.value) {
        qrApplyHardwareZoom()
      } else {
        qrUpdateScanRegion()
      }
    } catch {
      // ignore
    }
  }
}

const startScan = async () => {
  if (isScanning.value) return
  try {
    const hasCamera = await QrScanner.hasCamera()
    if (!hasCamera) {
      toast.error(t('config.cameraNotSupported'))
      emit('update:show', false)
      return
    }
    isScanning.value = true
    await nextTick()
    const videoEl = document.getElementById('qr-reader')
    if (!videoEl) {
      isScanning.value = false
      emit('update:show', false)
      return
    }
    const highResStream = await qrAcquireHighResStream()
    if (highResStream) {
      videoEl.srcObject = highResStream
    }
    const scanner = new QrScanner(
      videoEl,
      (result) => onQrScanSuccess(result.data),
      {
        maxScansPerSecond: 5,
        preferredCamera: 'environment',
        calculateScanRegion: qrCalculateScanRegion,
      }
    )
    qrScanner.value = scanner
    await scanner.start()
    cameraReady.value = true
    qrLogStreamInfo()
    qrRefreshZoomCapabilities()
    qrUpdateScanRegion()
    try {
      flashAvailable.value = await scanner.hasFlash()
    } catch {
      flashAvailable.value = false
    }
    flashOn.value = scanner.isFlashOn()
    await qrLoadCameras()
  } catch (err) {
    console.error('QR scan error:', err)
    stopQrScanner()
    emit('update:show', false)
    if (err?.name === 'NotAllowedError' || err?.name === 'PermissionDeniedError') {
      toast.error(t('config.cameraPermissionDenied'))
    } else if (err?.name === 'NotFoundError') {
      toast.error(t('config.cameraNotSupported'))
    } else {
      toast.error(t('config.scanFailed'))
    }
  }
}

watch(
  () => props.show,
  (val) => {
    if (val) startScan()
    else stopQrScanner()
  },
  { immediate: true }
)

onUnmounted(() => {
  stopQrScanner()
})
</script>

<style scoped>
.qr-overlay {
  position: fixed;
  inset: 0;
  z-index: 9999;
  background: #000;
  touch-action: none;
}

.qr-scan-video {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
  opacity: 0;
  transition: opacity 0.3s ease;
  transform-origin: center center;
  will-change: transform;
}

.qr-scan-video.qr-camera-ready {
  opacity: 1;
}

.qr-loading {
  position: absolute;
  inset: 0;
  z-index: 2;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  background: #000;
}

.qr-loading-text {
  margin-top: 16px;
  font-size: 14px;
  color: rgba(255, 255, 255, 0.6);
}

.qr-mask-cutout {
  position: absolute;
  top: 50%;
  left: 50%;
  width: 260px;
  height: 260px;
  transform: translate(-50%, -50%);
  box-shadow: 0 0 0 9999px rgba(0, 0, 0, 0.5);
  border: 1px solid rgba(255, 255, 255, 0.15);
  border-radius: 12px;
  z-index: 1;
  pointer-events: none;
}

.qr-scan-line {
  position: absolute;
  left: 50%;
  width: 240px;
  height: 2px;
  transform: translateX(-50%);
  background: linear-gradient(90deg, transparent, rgba(64, 158, 255, 0.9), transparent);
  z-index: 2;
  pointer-events: none;
  animation: qr-scan-line 2.5s ease-in-out infinite;
}

@keyframes qr-scan-line {
  0%   { top: calc(50% - 130px); }
  50%  { top: calc(50% + 130px); }
  100% { top: calc(50% - 130px); }
}

.qr-overlay-header {
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  z-index: 3;
  padding: calc(12px + var(--safe-area-inset-top, env(safe-area-inset-top, 0px))) 16px 12px;
  display: flex;
  align-items: center;
}

.qr-back-btn {
  color: #fff !important;
  font-size: 18px !important;
}

.qr-camera-btn {
  margin-left: auto;
  color: #fff !important;
}

.qr-flash-btn {
  position: absolute;
  top: calc(50% + 160px);
  left: 50%;
  transform: translateX(-50%);
  z-index: 3;
  color: #fff !important;
}

.qr-scan-hint {
  position: absolute;
  bottom: calc(80px + env(safe-area-inset-bottom, 0px));
  left: 0;
  right: 0;
  z-index: 3;
  font-size: 14px;
  color: rgba(255, 255, 255, 0.6);
  text-align: center;
}

.qr-scan-zoom-hint {
  position: absolute;
  bottom: calc(56px + env(safe-area-inset-bottom, 0px));
  left: 0;
  right: 0;
  z-index: 3;
  font-size: 12px;
  color: rgba(255, 255, 255, 0.45);
  text-align: center;
}
</style>
