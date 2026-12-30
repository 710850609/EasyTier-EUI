#!/usr/bin/env node
// 本地联调：用同一份前端 API 请求集验证 FFI 模式（Android 布局）与 Core 模式（进程适配器）。
// 仅用于本地/CI 冒烟，不修改仓库源码；所有运行数据写入系统临时目录并在结束时清理。

import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import zlib from 'node:zlib'
import { spawn, spawnSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..')
const args = process.argv.slice(2)
const getArg = (name, def) => {
  const i = args.indexOf(name)
  return i >= 0 && args[i + 1] ? args[i + 1] : def
}
const hasFlag = (name) => args.includes(name)
const KEEP_TEMP = hasFlag('--keep')

const EUI_BIN = getArg('--eui', path.join(ROOT, 'rust/target/release/eui.exe'))
const MOCK_FFI = getArg('--mock-ffi', path.join(ROOT, 'rust/target/debug/mock_easytier_ffi.dll'))
const REAL_CORE_DIR = getArg('--core-dir', '')
const FFI_LIB = getArg('--ffi-lib', REAL_CORE_DIR ? path.join(REAL_CORE_DIR, 'easytier_ffi.dll') : MOCK_FFI)
const REAL_STACK = Boolean(REAL_CORE_DIR)
const FAKE_CORE = getArg('--fake-core', path.join(ROOT, 'rust/target/debug/fake-easytier-core.exe'))
const FAKE_CLI = getArg('--fake-cli', path.join(ROOT, 'rust/target/debug/fake-easytier-cli.exe'))
const PROBE_PEER = getArg('--probe-peer', '')
const FRONTEND_DIST = getArg('--frontend', path.join(ROOT, 'frontend/dist'))
const modesArg = getArg('--modes', 'ffi,core')
const MODES = modesArg.split(',').map((s) => s.trim()).filter(Boolean)
const BASE_URI = '/cgi/ThirdParty/EasyTier-EUI/index.cgi'
const API_PREFIX = `${BASE_URI}/api`
const VERIFY_PIPE = 'easytier-eui-core-host'

const results = []
const sleep = (ms) => new Promise((r) => setTimeout(r, ms))

function record(mode, id, name, status, detail) {
  results.push({ mode, id, name, status, detail: String(detail ?? '') })
  const icon = status === 'PASS' ? 'PASS' : status === 'PARTIAL' ? 'PART' : 'FAIL'
  console.log(`[${mode}] [${icon}] ${id} ${name}${detail ? ` :: ${detail}` : ''}`)
}

function ensureFile(file, hint) {
  if (!fs.existsSync(file)) throw new Error(`missing ${file}${hint ? ` (${hint})` : ''}`)
}

// 构造最小 stored ZIP（用于离线触发更新解压路径）。
function makeStoredZip(entries) {
  const crcTable = (() => {
    const t = new Uint32Array(256)
    for (let n = 0; n < 256; n++) {
      let c = n
      for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1
      t[n] = c >>> 0
    }
    return t
  })()
  const crc32 = (buf) => {
    let c = 0xffffffff
    for (const b of buf) c = crcTable[(c ^ b) & 0xff] ^ (c >>> 8)
    return (c ^ 0xffffffff) >>> 0
  }
  const locals = []
  const centrals = []
  let offset = 0
  for (const { name, data } of entries) {
    const nameBuf = Buffer.from(name, 'utf8')
    const dataBuf = Buffer.isBuffer(data) ? data : Buffer.from(data)
    const crc = crc32(dataBuf)
    const local = Buffer.alloc(30)
    local.writeUInt32LE(0x04034b50, 0)
    local.writeUInt16LE(20, 4)
    local.writeUInt16LE(0, 6)
    local.writeUInt16LE(0, 8)
    local.writeUInt16LE(0, 10)
    local.writeUInt16LE(0, 12)
    local.writeUInt32LE(crc, 14)
    local.writeUInt32LE(dataBuf.length, 18)
    local.writeUInt32LE(dataBuf.length, 22)
    local.writeUInt16LE(nameBuf.length, 26)
    local.writeUInt16LE(0, 28)
    locals.push(local, nameBuf, dataBuf)
    const central = Buffer.alloc(46)
    central.writeUInt32LE(0x02014b50, 0)
    central.writeUInt16LE(20, 4)
    central.writeUInt16LE(20, 6)
    central.writeUInt16LE(0, 8)
    central.writeUInt16LE(0, 10)
    central.writeUInt16LE(0, 12)
    central.writeUInt16LE(0, 14)
    central.writeUInt32LE(crc, 16)
    central.writeUInt32LE(dataBuf.length, 20)
    central.writeUInt32LE(dataBuf.length, 24)
    central.writeUInt16LE(nameBuf.length, 28)
    central.writeUInt16LE(0, 30)
    central.writeUInt16LE(0, 32)
    central.writeUInt16LE(0, 34)
    central.writeUInt16LE(0, 36)
    central.writeUInt32LE(0, 38)
    central.writeUInt32LE(offset, 42)
    centrals.push(central, nameBuf)
    offset += local.length + nameBuf.length + dataBuf.length
  }
  const centralBuf = Buffer.concat(centrals)
  const eocd = Buffer.alloc(22)
  eocd.writeUInt32LE(0x06054b50, 0)
  eocd.writeUInt16LE(0, 4)
  eocd.writeUInt16LE(0, 6)
  eocd.writeUInt16LE(entries.length, 8)
  eocd.writeUInt16LE(entries.length, 10)
  eocd.writeUInt32LE(centralBuf.length, 12)
  eocd.writeUInt32LE(offset, 16)
  eocd.writeUInt16LE(0, 20)
  return Buffer.concat([...locals, centralBuf, eocd])
}

function writeJson(file, value) {
  fs.mkdirSync(path.dirname(file), { recursive: true })
  fs.writeFileSync(file, JSON.stringify(value, null, 2), 'utf8')
}

function prepareLayout(mode) {
  const tmpRoot = fs.mkdtempSync(path.join(os.tmpdir(), `eui-android-verify-${mode}-`))
  const isFfi = mode === 'ffi'
  const files = isFfi ? path.join(tmpRoot, 'files') : path.join(tmpRoot, 'base')
  const ext = path.join(tmpRoot, 'external')
  const configDir = isFfi ? path.join(ext, 'config') : path.join(files, 'config')
  const dataDir = isFfi ? path.join(files, 'data') : path.join(files, 'data')
  const logDir = isFfi ? path.join(ext, 'logs') : path.join(files, 'logs')
  const coreDir = isFfi ? path.join(files, 'libs') : path.join(files, 'core')
  const frontendDir = isFfi ? path.join(files, 'frontend') : path.join(files, 'data', 'frontend')
  for (const d of [files, configDir, dataDir, logDir, coreDir, frontendDir]) {
    fs.mkdirSync(d, { recursive: true })
  }
  fs.cpSync(FRONTEND_DIST, frontendDir, { recursive: true })

  const env = { ...process.env }
  delete env.ANDROID_ROOT
  delete env.ANDROID_DATA_DIR
  delete env.ANDROID_EXTERNAL_DIR
  delete env.EUI_BASE_DIR
  delete env.EUI_HOME
  delete env.EUI_FFI_LIB
  delete env.EUI_CORE_HOST_ENDPOINT
  if (isFfi) {
    env.ANDROID_ROOT = '/system'
    env.ANDROID_DATA_DIR = files
    env.ANDROID_EXTERNAL_DIR = ext
    env.EUI_FFI_LIB = FFI_LIB
  } else if (REAL_STACK) {
    ensureFile(FFI_LIB)
    env.EUI_BASE_DIR = files
    // 从真实 core 目录复制可执行文件与依赖到隔离临时布局，不修改原目录。
    const names = ['easytier-core.exe', 'easytier-cli.exe', 'Packet.dll', 'wintun.dll', 'WinDivert64.sys']
    for (const n of names) {
      const src = path.join(REAL_CORE_DIR, n)
      if (fs.existsSync(src)) fs.copyFileSync(src, path.join(coreDir, n))
    }
    ensureFile(path.join(coreDir, 'easytier-core.exe'))
    ensureFile(path.join(coreDir, 'easytier-cli.exe'))
  } else {
    env.EUI_BASE_DIR = files
    ensureFile(FAKE_CORE)
    ensureFile(FAKE_CLI)
    fs.copyFileSync(FAKE_CORE, path.join(coreDir, 'easytier-core.exe'))
    fs.copyFileSync(FAKE_CLI, path.join(coreDir, 'easytier-cli.exe'))
    const routeFixture = path.join(ROOT, 'rust/crates/et/eui-et-process/tests/fixtures/cli_route_list.json')
    const proxyFixture = path.join(ROOT, 'rust/crates/et/eui-et-process/tests/fixtures/cli_proxy.json')
    const routeCopy = path.join(coreDir, 'route-list.json')
    const proxyCopy = path.join(coreDir, 'proxy.json')
    const routeData = fs.readFileSync(routeFixture, 'utf8')
    fs.writeFileSync(routeCopy, routeData)
    fs.writeFileSync(proxyCopy, fs.readFileSync(proxyFixture))
    const parsed = JSON.parse(routeData)
    const peerItems = [{
      route: {
        peer_id: 2002,
        hostname: 'eui-peer-alpha',
        cost: 1,
        feature_flag: { avoid_relay_data: true },
        ipv4_addr: { address: { addr: 168427522 }, network_length: 24 },
        stun_info: { udp_nat_type: 1 },
      },
      peer: {
        peer_id: 2002,
        conns: [{
          tunnel: { tunnel_type: 'tcp', remote_addr: { url: 'tcp://198.51.100.10:11010' } },
          stats: { latency_us: 12340, rx_bytes: 1024, tx_bytes: 2048 },
          loss_rate: 0,
        }],
      },
    }]
    // 供 monitor.list 的 peer 命令与 check_peers 的 peer 检查使用（同一结构）
    const peerFile = path.join(coreDir, 'peer-check.json')
    fs.writeFileSync(peerFile, JSON.stringify(peerItems))
    writeJson(path.join(coreDir, 'fake-config.json'), {
      core_mode: 'normal',
      rpc_delay_ms: 0,
      peer_fail_times: 0,
      version_text: 'easytier-core 2.7.0-test',
      route_file: routeCopy,
      proxy_file: proxyCopy,
      peer_success_file: peerFile,
    })
  }

  // 确定性的节点缓存（避免联调依赖 raw.githubusercontent 可用性）。
  const now = Date.now()
  const peerUri = PROBE_PEER || 'tcp://198.51.100.10:11010'
  writeJson(path.join(dataDir, 'peer-txt-meta.json'), {
    downloadTime: now,
    peers: {
      [peerUri]: { status: 1, uri: peerUri, owner: 'verify', dynamic: false },
    },
  })

  // 模拟应用发布缓存（给 Android 软件页/更新按钮提供稳定版本；如需真刷新由后续请求覆盖）。
  const releaseAsset = (key, fileName) => [key, {
    download_url: `https://example.invalid/${fileName}`,
    download_count: 7,
  }]
  const mkAssets = (version) => Object.fromEntries([
    releaseAsset('android-aarch64', `EasyTier-EUI-android-aarch64-${version}.apk`),
    releaseAsset('android-x86_64', `EasyTier-EUI-android-x86_64-${version}.apk`),
    releaseAsset('linux-x86_64', `EasyTier-EUI-linux-x86_64-${version}.tar.gz`),
    releaseAsset('linux-headless-x86_64', `EasyTier-EUI-linux-headless-x86_64-${version}.tar.gz`),
    releaseAsset('windows-x86_64', `EasyTier-EUI-windows-x86_64-${version}.zip`),
    releaseAsset('macos-aarch64', `EasyTier-EUI-macos-arm64-${version}.zip`),
    releaseAsset('macos-x86_64', `EasyTier-EUI-macos-x64-${version}.zip`),
    releaseAsset('fnos-x86_64', `EasyTier-EUI-fnos-x86_64-${version}.fpk`),
  ])
  writeJson(path.join(dataDir, 'eui_release.json'), {
    update_time: now,
    total_download: 12345,
    stars: 6789,
    latest_release: {
      version: 'v9.9.9',
      download_count: 100,
      assets: mkAssets('v9.9.9'),
      changelog: 'verify stable changelog',
    },
    latest_prerelease: {
      version: 'v9.10.0-rc1',
      download_count: 10,
      assets: mkAssets('v9.10.0-rc1'),
      changelog: 'verify prerelease changelog',
    },
  })
  writeJson(path.join(dataDir, 'et_release.json'), {
    update_time: now,
    total_download: 54321,
    versions: [
      {
        version: 'v2.7.9',
        prerelease: false,
        download_count: 100,
        assets: {
          'arm64-apk': { download_url: 'https://example.invalid/app-arm64-release.apk', download_count: 1 },
          'arm-apk': { download_url: 'https://example.invalid/app-arm-release.apk', download_count: 1 },
          'x86_64-apk': { download_url: 'https://example.invalid/app-x86_64-release.apk', download_count: 1 },
          'x86-apk': { download_url: 'https://example.invalid/app-x86-release.apk', download_count: 1 },
        },
        changelog: 'verify catalog changelog',
      },
      {
        version: 'v2.8.0-rc1',
        prerelease: true,
        download_count: 10,
        assets: {},
        changelog: 'verify prerelease catalog changelog',
      },
    ],
  })
  // 预创建下载目标（含当前真实最新版本占位），使下载/更新按钮离线可走完整“已缓存跳过下载”路径。
  const downloadDir = path.join(dataDir, 'download')
  fs.mkdirSync(downloadDir, { recursive: true })
  const dummyZip = makeStoredZip([{ name: 'EasyTier-EUI/verify.txt', data: 'verify\n' }])
  const placeholderFor = (name) => {
    if (name.endsWith('.apk')) return Buffer.from('verify-apk')
    if (name.endsWith('.tar.gz')) return Buffer.from('verify-tar-gz\n')
    if (name.endsWith('.fpk')) return Buffer.from('verify-fpk')
    return dummyZip
  }
  for (const f of [
    'EasyTier-EUI-android-aarch64-v9.9.9.apk',
    'EasyTier-EUI-android-x86_64-v9.9.9.apk',
    'EasyTier-EUI-linux-x86_64-v9.9.9.tar.gz',
    'EasyTier-EUI-linux-headless-x86_64-v9.9.9.tar.gz',
    'EasyTier-EUI-windows-x86_64-v9.9.9.zip',
    'EasyTier-EUI-macos-arm64-v9.9.9.zip',
    'EasyTier-EUI-macos-x64-v9.9.9.zip',
    'EasyTier-EUI-android-aarch64-3.0.020701.apk',
    'EasyTier-EUI-android-x86_64-3.0.020701.apk',
  ]) {
    fs.writeFileSync(path.join(downloadDir, f), placeholderFor(f))
  }
  // 日志目录放一个真实文件，供 download_log 打包。
  fs.writeFileSync(path.join(logDir, 'app_kt.log'), 'verify log line\n')
  return {
    tmpRoot,
    isFfi,
    files,
    ext,
    configDir,
    dataDir,
    logDir,
    coreDir,
    frontendDir,
    env,
    peerUri,
    dummyZip,
    placeholderFor,
    base: isFfi ? files : files,
    downloadDir,
  }
}

function waitForServe(child, timeoutMs = 15000) {
  return new Promise((resolve, reject) => {
    let out = ''
    let settled = false
    const timer = setTimeout(() => {
      if (!settled) {
        settled = true
        reject(new Error(`eui serve start timeout; output: ${out}`))
      }
    }, timeoutMs)
    const onData = (buf) => {
      out += buf.toString('utf8')
      const m = out.match(/listening on ([0-9.]+:\d+)/)
      if (m && !settled) {
        settled = true
        clearTimeout(timer)
        resolve(m[1])
      }
    }
    child.stdout.on('data', onData)
    child.stderr.on('data', (buf) => { out += buf.toString('utf8') })
    child.on('exit', (code) => {
      if (!settled) {
        settled = true
        clearTimeout(timer)
        reject(new Error(`eui serve exited early code=${code}; output: ${out}`))
      }
    })
  })
}

function killChild(child) {
  if (!child || child.exitCode !== null) return
  try { child.kill() } catch {}
}

async function runMode(mode) {
  ensureFile(EUI_BIN)
  if (mode === 'ffi') ensureFile(FFI_LIB)
  const layout = prepareLayout(mode)
  const procs = []
  let coreHost = null
  let serve = null
  const cleanup = () => {
    killChild(serve)
    killChild(coreHost)
    // 仅清理本脚本自建的临时目录（严格前缀校验）。
    const tmpBase = path.resolve(os.tmpdir())
    const target = path.resolve(layout.tmpRoot)
    if (!KEEP_TEMP && target.startsWith(tmpBase + path.sep) && path.basename(target).startsWith(`eui-android-verify-${mode}-`)) {
      try { fs.rmSync(target, { recursive: true, force: true }) } catch {}
    }
  }
  try {
    if (mode === 'ffi') {
      coreHost = spawn(EUI_BIN, ['core-host'], {
        cwd: ROOT,
        env: layout.env,
        windowsHide: true,
        stdio: ['ignore', 'pipe', 'pipe'],
      })
      procs.push(coreHost)
      coreHost.stderr.on('data', (d) => process.stderr.write(`[core-host:${mode}] ${d}`))
      await sleep(1200)
      if (coreHost.exitCode !== null) {
        throw new Error(`core-host exited early code=${coreHost.exitCode}`)
      }
    }
    const serveEnv = {
      ...layout.env,
      EUI_HOST: '127.0.0.1',
      EUI_PORT: '0',
      EUI_BASE_URI: BASE_URI,
    }
    serve = spawn(EUI_BIN, ['serve'], {
      cwd: ROOT,
      env: serveEnv,
      windowsHide: true,
      stdio: ['ignore', 'pipe', 'pipe'],
    })
    procs.push(serve)
    serve.stderr.on('data', (d) => process.stderr.write(`[serve:${mode}] ${d}`))
    const addr = await waitForServe(serve)
    const baseHttp = `http://${addr}`
    console.log(`\n=== mode=${mode} listen=${addr} layout=${layout.tmpRoot} ===`)

    const ctx = { mode, layout, addr, baseHttp, cookie: '', platform: mode === 'ffi' ? 'android' : 'win32' }

    async function api(method, mod, fn, opts = {}) {
      const { query, body, cookie, timeout = 30000, raw, headers = {} } = opts
      let url = `${baseHttp}${API_PREFIX}/${mod}/${fn}`
      if (query) url += `?${new URLSearchParams(query).toString()}`
      const h = { ...headers }
      if (body !== undefined) h['Content-Type'] = 'application/json'
      const ck = cookie !== undefined ? cookie : ctx.cookie
      if (ck) h['Cookie'] = ck
      const init = { method, headers: h, signal: AbortSignal.timeout(timeout) }
      if (body !== undefined) init.body = typeof body === 'string' ? body : JSON.stringify(body)
      const res = await fetch(url, init)
      const setCookies = typeof res.headers.getSetCookie === 'function'
        ? res.headers.getSetCookie()
        : (res.headers.get('set-cookie') ? [res.headers.get('set-cookie')] : [])
      for (const sc of setCookies) {
        const m = sc.match(/eui_token=([^;]*)/)
        if (m) {
          ctx.cookie = m[1] ? `eui_token=${m[1]}` : ''
        }
      }
      const buf = Buffer.from(await res.arrayBuffer())
      const headersObj = Object.fromEntries(res.headers.entries())
      if (raw) return { status: res.status, headers: headersObj, buf }
      const text = buf.toString('utf8')
      let json = null
      try { json = JSON.parse(text) } catch {}
      return { status: res.status, headers: headersObj, text, json, buf }
    }

    async function staticGet(rel) {
      const res = await fetch(`${baseHttp}${BASE_URI}${rel}`, { signal: AbortSignal.timeout(15000) })
      return { status: res.status, text: await res.text() }
    }

    async function check(id, name, fn) {
      try {
        const detail = await fn()
        record(mode, id, name, 'PASS', detail || '')
        return true
      } catch (e) {
        record(mode, id, name, 'FAIL', e?.stack || e?.message || e)
        return false
      }
    }

    function expectOk(r, label = '') {
      if (r.status !== 200) throw new Error(`${label} HTTP ${r.status}: ${r.text?.slice(0, 300)}`)
      if (!r.json || r.json.code !== 0) {
        throw new Error(`${label} code=${r.json?.code} data=${JSON.stringify(r.json?.data)}`)
      }
      return r.json.data
    }
    function expectBizError(r, label = '', allowedStatuses = [200, 400, 401, 429, 500]) {
      if (!allowedStatuses.includes(r.status)) {
        throw new Error(`${label} unexpected HTTP ${r.status}: ${r.text?.slice(0, 300)}`)
      }
      if (r.json && r.json.code === 0) {
        throw new Error(`${label} expected error but got code=0 data=${JSON.stringify(r.json.data)}`)
      }
      return r.json?.data || r.text
    }
    function expectEq(actual, expected, label) {
      if (JSON.stringify(actual) !== JSON.stringify(expected)) {
        throw new Error(`${label}: expected ${JSON.stringify(expected)}, got ${JSON.stringify(actual)}`)
      }
    }

    // ── G: 启动/全局 ───────────────────────────────────────
    await check('G1', '首屏 sys_info 组合字段', async () => {
      const r = await api('GET', 'settings', 'sys_info', {
        query: { keys: 'platform,repo_stars,release_info,build_version,et_version,update_notify_kernel,update_notify_app_level' },
      })
      const data = expectOk(r, 'G1')
      if (data.platform !== ctx.platform) throw new Error(`platform=${data.platform} expected ${ctx.platform}`)
      if (!data.build_version) throw new Error('missing build_version')
      if (!('et_version' in data)) throw new Error('missing et_version')
      if (!('repo_stars' in data) || !('release_info' in data)) throw new Error('missing repo stats keys')
      return `platform=${data.platform} build=${data.build_version} et=${data.et_version}`
    })
    await check('G2', '完整 sys_info 字段', async () => {
      const data = expectOk(await api('GET', 'settings', 'sys_info'), 'G2')
      for (const k of ['build_version', 'install_path', 'platform', 'for_user', 'is_docker', 'log_level', 'et_version', 'et_log_level', 'peer_source_list', 'webview_debug', 'ignore_ssl_errors', 'https_available', 'https_enabled', 'access_password_enabled', 'local_access_auth', 'access_token_ttl', 'is_local']) {
        if (!(k in data)) throw new Error(`missing ${k}`)
      }
      return `https_available=${data.https_available}`
    })
    await check('G3', '静态资源入口与 JS', async () => {
      const index = await staticGet('/')
      if (index.status !== 200 || !index.text.includes('<div id="app"')) throw new Error(`index status=${index.status}`)
      const m = index.text.match(/\/assets\/index-[^"']+\.js/)
      if (!m) throw new Error('index html missing main JS')
      const js = await staticGet(m[0].replace(/^\/assets\//, '/assets/'))
      if (js.status !== 200 || js.text.length < 1000) throw new Error(`js status=${js.status} len=${js.text.length}`)
      return `index=${index.status} js=${m[0]}`
    })

    // ── C: 配置/服务/节点接口 ───────────────────────────────
    const peer = { uri: layout.peerUri }
    const baseCfg = (profile, name = 'verify-net') => {
      const cfg = {
        _profile: profile,
        _new_config: true,
        hostname: '',
        ipv4: '',
        network_identity: { network_name: name, network_secret: 'verify-secret' },
        peer: [peer],
        listeners: ['tcp://0.0.0.0:11010'],
        flags: {
          enable_encryption: true,
          encryption_algorithm: 'aes-gcm',
          data_compress_algo: 1,
          mtu: 1380,
          enable_ipv6: true,
          dev_name: '',
          default_protocol: 'tcp',
        },
      }
      if (REAL_STACK) {
        // 真实内核/FFI 本机调试：禁用 TUN 与监听端口，避免需要管理员权限/占用端口。
        cfg.no_listener = true
        cfg.flags.no_tun = true
      }
      return cfg
    }
    let savedProfile = ''
    await check('C1', '配置页加载列表 list_config_files（空）', async () => {
      const data = expectOk(await api('GET', 'configs', 'list_config_files'), 'C1')
      if (!Array.isArray(data) || data.length !== 0) throw new Error(`expected [], got ${JSON.stringify(data)}`)
      return '[]'
    })
    await check('C4', '解析 TOML parse_toml（错误/正确）', async () => {
      const err = expectBizError(await api('POST', 'configs', 'parse_toml', { body: { toml: '   ' } }), 'C4-empty')
      const toml = '[network_identity]\nnetwork_name = "n"\nnetwork_secret = "s"\n\n[[peer]]\nuri = "tcp://198.51.100.10:11010"\n'
      const data = expectOk(await api('POST', 'configs', 'parse_toml', { body: { toml } }), 'C4-ok')
      if (data.network_identity?.network_name !== 'n') throw new Error('parsed network_name mismatch')
      return `emptyErr=${String(err).slice(0, 24)}`
    })
    await check('C3', '局域网 IP 建议 list_lan_ips', async () => {
      const data = expectOk(await api('GET', 'configs', 'list_lan_ips'), 'C3')
      if (!Array.isArray(data)) throw new Error('expected array')
      return `count=${data.length}`
    })
    await check('C5', '新建配置 configs.save', async () => {
      const data = expectOk(await api('POST', 'configs', 'save', { body: baseCfg('verify.toml') }), 'C5')
      if (!data.profile) throw new Error('missing profile')
      savedProfile = data.profile
      const f = path.join(layout.configDir, savedProfile)
      if (!fs.existsSync(f)) throw new Error(`config file not written: ${f}`)
      return `profile=${savedProfile}`
    })
    await check('C2', '读取配置 configs.get', async () => {
      const data = expectOk(await api('GET', 'configs', 'get', { query: { profile: savedProfile } }), 'C2')
      if (data.network_identity?.network_name !== 'verify-net') throw new Error(`network_name mismatch: ${JSON.stringify(data.network_identity)}`)
      if (data.instance_name !== savedProfile) throw new Error(`instance_name=${data.instance_name}`)
      return `instance_name=${data.instance_name}`
    })
    await check('C6', '开启自启 services.auto_start(true)', async () => {
      if (REAL_STACK && mode === 'core') {
        // 真实 ProcessAdapter 会调用 easytier-cli service install 注册 Windows 服务；调试不污染系统服务。
        return '跳过：真实 core 调试不注册 Windows 系统服务'
      }
      expectOk(await api('POST', 'services', 'auto_start', { body: { profile: savedProfile, enabled: true } }), 'C6')
      const runFile = path.join(layout.dataDir, 'et_run.json')
      if (!fs.existsSync(runFile)) throw new Error('et_run.json missing')
      const run = JSON.parse(fs.readFileSync(runFile, 'utf8'))
      if (run[savedProfile]?.autostart !== true) throw new Error(`autostart not true: ${JSON.stringify(run[savedProfile])}`)
      return `autostart=true`
    })
    await check('C7', '服务状态/启动/停止 services.status/start/stop', async () => {
      const st0 = expectOk(await api('GET', 'services', 'status', { query: { profile: savedProfile } }), 'C7-status0')
      expectEq(st0, false, 'status before start')
      expectOk(await api('POST', 'services', 'start', { body: { profile: savedProfile } }), 'C7-start')
      await sleep(150)
      const st1 = expectOk(await api('GET', 'services', 'status', { query: { profile: savedProfile } }), 'C7-status1')
      expectEq(st1, true, 'status after start')
      // 先留着运行，供 C16/监控查询
      return `status=false→true`
    })
    await check('C16', '监控节点列表 monitor.list（运行中）', async () => {
      let data = expectOk(await api('GET', 'monitor', 'list', { query: { profile: savedProfile, relay_path: 'true', proxy_info: 'true' } }), 'C16')
      if (!Array.isArray(data)) throw new Error('expected array')
      if (PROBE_PEER) {
        // 真实公网节点：等待握手完成并确认节点列表含非零上下行流量（回归「无上传/下载数据」）。
        const deadline = Date.now() + 20000
        while (Date.now() < deadline) {
          const remote = data.find((n) => n && n.cost !== 'Local')
          if (remote && remote.rx_bytes && remote.rx_bytes !== '-' && remote.tx_bytes && remote.tx_bytes !== '-') break
          await sleep(1000)
          data = expectOk(await api('GET', 'monitor', 'list', { query: { profile: savedProfile, relay_path: 'true', proxy_info: 'true' } }), 'C16-retry')
        }
        const remote = data.find((n) => n && n.cost !== 'Local')
        if (!remote) throw new Error(`probe peer node missing: ${JSON.stringify(data)}`)
        if (!remote.rx_bytes || remote.rx_bytes === '-' || !remote.tx_bytes || remote.tx_bytes === '-') {
          throw new Error(`node traffic missing (issue #4): ${JSON.stringify(remote)}`)
        }
        if (!remote.lat_ms || remote.lat_ms === '-') {
          throw new Error(`node latency missing: ${JSON.stringify(remote)}`)
        }
        return `peers=${data.length} remote=${remote.hostname || remote.peer_uri || remote.id} rx=${remote.rx_bytes} tx=${remote.tx_bytes} lat=${remote.lat_ms}`
      }
      if (data.length === 0) {
        const runFile = path.join(layout.dataDir, 'et_run.json')
        const runText = fs.existsSync(runFile) ? fs.readFileSync(runFile, 'utf8') : '(no et_run.json)'
        const cliPath = path.join(layout.coreDir, 'easytier-cli.exe')
        const cli = spawnSync(cliPath, ['-v', '--rpc-portal', '127.0.0.1:12345', 'route', 'list'], { encoding: 'utf8' })
        throw new Error(`expected peers > 0 after start; et_run=${runText}; cli.status=${cli.status} cli.stderr=${cli.stderr} cli.stdout=${(cli.stdout || '').slice(0, 120)}`)
      }
      return `peers=${data.length}`
    })
    await check('C7-stop', '停止服务 services.stop', async () => {
      expectOk(await api('POST', 'services', 'stop', { body: { profile: savedProfile } }), 'C7-stop')
      await sleep(100)
      const st = expectOk(await api('GET', 'services', 'status', { query: { profile: savedProfile } }), 'C7-status2')
      expectEq(st, false, 'status after stop')
      return 'stopped'
    })
    await check('C8', '重启并回滚 services.restart（成功 + 缺失配置）', async () => {
      expectOk(await api('POST', 'services', 'start', { body: { profile: savedProfile } }), 'C8-prepare-start')
      await sleep(100)
      const data = expectOk(await api('POST', 'services', 'restart', { body: { profile: savedProfile } }), 'C8-restart')
      if (data.success !== true) throw new Error(`restart success=${data.success} error=${data.error}`)
      expectOk(await api('POST', 'services', 'stop', { body: { profile: savedProfile } }), 'C8-stop')
      const miss = expectOk(await api('POST', 'services', 'restart', { body: { profile: 'nope.toml' } }), 'C8-missing')
      if (miss.success !== false || !miss.error) throw new Error(`missing config restart resp=${JSON.stringify(miss)}`)
      return `success=true; missing.success=false`
    })
    await check('C9', 'TOML 编辑读取/保存 configs.get_toml/save_toml', async () => {
      const raw = expectOk(await api('GET', 'configs', 'get_toml', { query: { profile: savedProfile } }), 'C9-get')
      if (!raw.includes('verify-net')) throw new Error('toml content mismatch')
      const edited = `${raw}\n# verify-edit\n`
      expectOk(await api('POST', 'configs', 'save_toml', { body: { _profile: savedProfile, toml: edited } }), 'C9-save')
      const raw2 = expectOk(await api('GET', 'configs', 'get_toml', { query: { profile: savedProfile } }), 'C9-get2')
      if (!raw2.includes('# verify-edit')) throw new Error('save_toml did not persist')
      return 'persisted'
    })
    await check('C10', '复制分享配置 get_share_config_str', async () => {
      const data = expectOk(await api('GET', 'configs', 'get_share_config_str', { query: { profile: savedProfile } }), 'C10')
      if (typeof data !== 'string' || !data.includes('dhcp = true') || !data.includes('verify-net')) {
        throw new Error(`unexpected share config: ${String(data).slice(0, 120)}`)
      }
      return `len=${data.length}`
    })
    await check('C11', '下载分享配置 download_share_config', async () => {
      const r = await api('GET', 'configs', 'download_share_config', { query: { profile: savedProfile }, raw: true })
      if (r.status !== 200) throw new Error(`status=${r.status}`)
      const text = r.buf.toString('utf8')
      if (!text.includes('verify-net')) throw new Error('downloaded content mismatch')
      if (!(r.headers['content-disposition'] || '').toLowerCase().includes('toml')) throw new Error(`disposition=${r.headers['content-disposition']}`)
      return `bytes=${r.buf.length}`
    })
    await check('C14', '公共节点 public_peers（缓存）', async () => {
      const data = expectOk(await api('GET', 'peers', 'public_peers', { query: { profile: savedProfile, refresh: 'false' } }), 'C14')
      if (!Array.isArray(data) || data.length === 0) throw new Error('expected non-empty peers')
      if (!data.some((p) => p.uri === layout.peerUri)) throw new Error(`seed peer missing: ${JSON.stringify(data)}`)
      return `peers=${data.length}`
    })
    await check('C15', '初始节点测速 check_peers', async () => {
      const data = expectOk(await api('GET', 'peers', 'check_peers', { query: { profile: savedProfile }, timeout: 30000 }), 'C15')
      if (!Array.isArray(data) || data.length === 0) throw new Error('expected peer results')
      const hit = data.find((p) => p.uri === layout.peerUri)
      if (!hit) throw new Error(`seed peer missing in result: ${JSON.stringify(data)}`)
      if (hit.status !== 1 && !(REAL_STACK && hit.status === 0)) {
        throw new Error(`seed peer status=${hit.status} result=${JSON.stringify(hit)}`)
      }
      if (PROBE_PEER) {
        if (hit.status !== 1) throw new Error(`probe peer unreachable: ${JSON.stringify(hit)}`)
        // 回归真实 pbjson uint64 字符串解析：真实公网延迟应 > 1ms（失败回落 max(1) 得 1）。
        if (!(hit.latency > 1)) throw new Error(`latency parsing regression (issue #3): ${JSON.stringify(hit)}`)
      } else if (!REAL_STACK && !(hit.latency > 1)) {
        // mock 桩延迟 12~15ms，解析失败回落 max(1) 会得到 1。
        throw new Error(`latency parsing regression: ${JSON.stringify(hit)}`)
      }
      return `status=${hit.status} latency=${hit.latency}`
    })
    await check('C13', '重命名配置 configs.rename', async () => {
      expectOk(await api('POST', 'configs', 'save', { body: baseCfg('rename-src.toml', 'rename-net') }), 'C13-save')
      const data = expectOk(await api('POST', 'configs', 'rename', { body: { oldProfile: 'rename-src.toml', newProfile: 'rename-dst.toml' } }), 'C13')
      if (data.profile !== 'rename-dst.toml') throw new Error(`profile=${data.profile}`)
      const list = expectOk(await api('GET', 'configs', 'list_config_files'), 'C13-list')
      const profiles = list.map((x) => (typeof x === 'string' ? x : x.profile))
      if (!profiles.includes('rename-dst.toml') || profiles.includes('rename-src.toml')) throw new Error(`list=${JSON.stringify(list)}`)
      expectOk(await api('POST', 'configs', 'delete', { body: { profile: 'rename-dst.toml' } }), 'C13-del')
      return `profile=rename-dst.toml`
    })
    await check('C17', '网络诊断组合请求', async () => {
      const p = savedProfile
      expectOk(await api('GET', 'configs', 'get', { query: { profile: p } }), 'C17-get')
      const running = expectOk(await api('GET', 'services', 'status', { query: { profile: p } }), 'C17-status')
      if (typeof running !== 'boolean') throw new Error('status not bool')
      expectOk(await api('GET', 'monitor', 'list', { query: { profile: p, relay_path: 'true', proxy_info: 'true' } }), 'C17-monitor')
      expectOk(await api('GET', 'peers', 'public_peers', { query: { profile: p } }), 'C17-peers')
      expectOk(await api('GET', 'settings', 'sys_info'), 'C17-sys')
      return 'all combo endpoints ok'
    })
    await check('C18', '快速组网向导提交链路', async () => {
      const p = 'wizard.toml'
      expectOk(await api('POST', 'configs', 'save', { body: baseCfg(p, 'wizard-net') }), 'C18-save')
      if (!(REAL_STACK && mode === 'core')) {
        expectOk(await api('POST', 'services', 'auto_start', { body: { profile: p, enabled: true } }), 'C18-auto')
      }
      const rr = expectOk(await api('POST', 'services', 'restart', { body: { profile: p } }), 'C18-restart')
      if (rr.success !== true) throw new Error(`restart failed: ${JSON.stringify(rr)}`)
      const list = expectOk(await api('GET', 'configs', 'list_config_files'), 'C18-list')
      const profiles = list.map((x) => (typeof x === 'string' ? x : x.profile))
      if (!profiles.includes(p)) throw new Error('wizard config missing')
      expectOk(await api('GET', 'configs', 'get', { query: { profile: p } }), 'C18-get')
      expectOk(await api('GET', 'peers', 'public_peers', { query: { profile: p } }), 'C18-peers')
      expectOk(await api('POST', 'services', 'stop', { body: { profile: p } }), 'C18-stop')
      expectOk(await api('POST', 'configs', 'delete', { body: { profile: p } }), 'C18-del')
      return 'wizard flow ok'
    })

    // ── N: 节点页 ───────────────────────────────────────────
    await check('N1', '配置状态列表 list_config_status', async () => {
      const data = expectOk(await api('GET', 'configs', 'list_config_status'), 'N1')
      if (!Array.isArray(data)) throw new Error('expected array')
      const item = data.find((e) => e.profile === savedProfile)
      if (!item || typeof item.running !== 'boolean') throw new Error(`missing running field: ${JSON.stringify(data)}`)
      return `configs=${data.length}`
    })
    await check('N2/N3/N4/N5', '节点页启动/节点/停止/重启', async () => {
      expectOk(await api('POST', 'services', 'start', { body: { profile: savedProfile } }), 'N3-start')
      await sleep(120)
      const list = expectOk(await api('GET', 'monitor', 'list', { query: { profile: savedProfile } }), 'N2-list')
      if (!Array.isArray(list) || list.length === 0) throw new Error('monitor list empty')
      const restart = expectOk(await api('POST', 'services', 'restart', { body: { profile: savedProfile } }), 'N5-restart')
      if (restart.success !== true) throw new Error(`restart=${JSON.stringify(restart)}`)
      expectOk(await api('POST', 'services', 'stop', { body: { profile: savedProfile } }), 'N4-stop')
      return `nodes=${list.length} restart=true`
    })

    // ── S: 设置页 ───────────────────────────────────────────
    await check('S1', 'WebView 调试开关', async () => {
      expectOk(await api('POST', 'settings', 'set_webview_debug', { body: { enabled: true } }), 'S1-on')
      const info = expectOk(await api('GET', 'settings', 'sys_info'), 'S1-info')
      if (info.webview_debug !== true) throw new Error('webview_debug not persisted')
      expectOk(await api('POST', 'settings', 'set_webview_debug', { body: { enabled: false } }), 'S1-off')
      return 'persisted'
    })
    await check('S2', '忽略 SSL 错误开关', async () => {
      expectOk(await api('POST', 'settings', 'set_ignore_ssl_errors', { body: { enabled: true } }), 'S2-on')
      const info = expectOk(await api('GET', 'settings', 'sys_info'), 'S2-info')
      if (info.ignore_ssl_errors !== true) throw new Error('ignore_ssl_errors not persisted')
      expectOk(await api('POST', 'settings', 'set_ignore_ssl_errors', { body: { enabled: false } }), 'S2-off')
      return 'persisted'
    })
    await check('S3', '系统托盘开关（API）', async () => {
      expectOk(await api('POST', 'settings', 'set_system_tray_enabled', { body: { enabled: false } }), 'S3-off')
      const info = expectOk(await api('GET', 'settings', 'sys_info'), 'S3-info')
      if (info.system_tray_enabled !== false) throw new Error('system_tray_enabled not persisted')
      expectOk(await api('POST', 'settings', 'set_system_tray_enabled', { body: { enabled: true } }), 'S3-on')
      return 'persisted'
    })
    await check('S4', '内核版本列表 version_list', async () => {
      const data = expectOk(await api('GET', 'et_core', 'version_list', { query: { refresh: 'false' } }), 'S4')
      if (!Array.isArray(data.versions)) throw new Error('versions missing')
      return `versions=${data.versions.length}`
    })
    await check('S5', '内核更新说明 version_changelog', async () => {
      const data = expectOk(await api('GET', 'et_core', 'version_changelog', { query: { version: 'v2.7.9' } }), 'S5')
      if (typeof data !== 'string' || !data.includes('verify catalog')) throw new Error(`unexpected changelog: ${JSON.stringify(data)}`)
      return 'changelog ok'
    })
    await check('S6', '内核安装任务路由/进度（错误路径）', async () => {
      const err = expectBizError(await api('POST', 'et_core', 'install', { body: { version: '' } }), 'S6-empty')
      const progressErr = expectBizError(await api('GET', 'et_core', 'get_install_progress', { query: { install_id: 'no-such-id' } }), 'S6-progress')
      return `empty=${String(err).slice(0, 20)}; missingProgress=bizError`
    })
    await check('S7', '内核日志级别 get/set_log_level', async () => {
      expectOk(await api('GET', 'et_core', 'get_log_level'), 'S7-get')
      expectOk(await api('POST', 'et_core', 'set_log_level', { body: { level: 'debug' } }), 'S7-set')
      return 'ok'
    })
    await check('S8', '内核更新提醒开关', async () => {
      expectOk(await api('POST', 'settings', 'set_update_notify_kernel', { body: { enabled: false } }), 'S8-off')
      expectOk(await api('POST', 'settings', 'set_update_notify_kernel', { body: { enabled: true } }), 'S8-on')
      return 'persisted'
    })
    let releaseInfo = null
    await check('S9', '应用发布信息 get_release_info(refresh=true)', async () => {
      const data = expectOk(await api('GET', 'et_eui', 'get_release_info', { query: { refresh: 'true', no_assets: 'false' }, timeout: 30000 }), 'S9')
      releaseInfo = data
      if (!data.latest_release || typeof data.latest_release !== 'object') throw new Error('latest_release missing')
      // 真实 GitHub 最新资产也先创建占位文件，避免更新按钮触发大文件下载。
      for (const key of ['latest_release', 'latest_prerelease']) {
        const assets = data[key]?.assets || {}
        for (const a of Object.values(assets)) {
          const url = a?.download_url || ''
          const name = url.split('/').pop()
          if (name && !fs.existsSync(path.join(layout.downloadDir, name))) {
            fs.writeFileSync(path.join(layout.downloadDir, name), layout.placeholderFor(name))
          }
        }
      }
      return `release=${data.latest_release?.version || '-'} pre=${data.latest_prerelease?.version || '-'}`
    })
    await check('S10', '应用升级任务 update + get_update_progress', async () => {
      const { update_id: id } = expectOk(await api('POST', 'et_eui', 'update', { body: { ver_tag: 'release' } }), 'S10-start')
      if (!id) throw new Error('missing update_id')
      let progress = null
      for (let i = 0; i < 40; i++) {
        await sleep(150)
        progress = expectOk(await api('GET', 'et_eui', 'get_update_progress', { query: { update_id: id } }), 'S10-progress')
        if (progress.status === 1 || progress.status === 2) break
      }
      if (progress?.status !== 1) throw new Error(`update failed: ${JSON.stringify(progress)}`)
      if (ctx.mode === 'ffi' && !progress.file_path) throw new Error(`android update missing file_path: ${JSON.stringify(progress)}`)
      return `status=1 version=${progress.update_version || '-'} file_path=${progress.file_path || '-'}`
    })
    await check('S11', '应用更新提醒级别', async () => {
      expectOk(await api('POST', 'settings', 'set_update_notify_app_level', { body: { level: 'off' } }), 'S11-off')
      expectOk(await api('POST', 'settings', 'set_update_notify_app_level', { body: { level: 'prerelease' } }), 'S11-pre')
      return 'persisted'
    })
    await check('S12', '释放 eui 配置 release_eui_config', async () => {
      const d1 = expectOk(await api('POST', 'settings', 'release_eui_config'), 'S12-1')
      const d2 = expectOk(await api('POST', 'settings', 'release_eui_config'), 'S12-2')
      if (typeof d1 !== 'string' || typeof d2 !== 'string') throw new Error('expected string messages')
      return `first=${d1.length}c second=${d2.length}c`
    })
    await check('S13', 'HTTPS 开关 set_https_enabled', async () => {
      const d1 = expectOk(await api('POST', 'settings', 'set_https_enabled', { body: { enabled: true } }), 'S13-on')
      if (d1.enabled !== true) throw new Error('enabled not true')
      const info = expectOk(await api('GET', 'settings', 'sys_info'), 'S13-info')
      if (info.https_enabled !== true) throw new Error('https_enabled not persisted')
      const d2 = expectOk(await api('POST', 'settings', 'set_https_enabled', { body: { enabled: false } }), 'S13-off')
      if (d2.enabled !== false) throw new Error('enabled not false')
      return 'on/off ok'
    })
    await check('S14', '重启 Web restart_web', async () => {
      const data = expectOk(await api('POST', 'settings', 'restart_web'), 'S14')
      if (!data || data.status !== 'success') throw new Error(`resp=${JSON.stringify(data)}`)
      return 'status=success'
    })
    await check('S21', 'GitHub 加速检测 github_mirrors', async () => {
      const data = expectOk(await api('GET', 'settings', 'github_mirrors', { query: { refresh: 'false' } }), 'S21')
      if (!Array.isArray(data) || data.length === 0) throw new Error('mirrors empty')
      const bad = data.find((item) => typeof item.url !== 'string' || typeof item.label !== 'string'
        || typeof item.delay !== 'number' || item.delay < 0
        || typeof item.throughput !== 'number' || item.throughput < 0
        || typeof item.supports_api !== 'boolean' || typeof item.supports_range !== 'boolean'
        || item.status !== 'ok')
      if (bad) throw new Error(`mirror fields invalid: ${JSON.stringify(bad)}`)
      return `mirrors=${data.length} delay0=${data[0].delay} throughput0=${data[0].throughput} api0=${data[0].supports_api}`
    })
    await check('S21b', 'GitHub 加速检测 refresh=true', async () => {
      const data = expectOk(await api('GET', 'settings', 'github_mirrors', { query: { refresh: 'true' }, timeout: 90000 }), 'S21b')
      if (!Array.isArray(data) || data.length === 0) throw new Error('mirrors empty after refresh')
      const bad = data.find((item) => typeof item.delay !== 'number' || item.delay < 0
        || typeof item.throughput !== 'number' || item.throughput < 0
        || typeof item.supports_api !== 'boolean' || item.status !== 'ok')
      if (bad) throw new Error(`refresh mirror fields invalid: ${JSON.stringify(bad)}`)
      return `mirrors=${data.length} delay0=${data[0].delay} throughput0=${data[0].throughput}`
    })
    await check('S22', '关于页 sys_info 组合', async () => {
      const data = expectOk(await api('GET', 'settings', 'sys_info', { query: { keys: 'build_version,et_version,release_info,repo_stars' } }), 'S22')
      if (!data.release_info || typeof data.repo_stars?.stars !== 'number') throw new Error(`resp=${JSON.stringify(data)}`)
      return `stars=${data.repo_stars.stars}`
    })
    await check('S23', '关闭应用 shutdown', async () => {
      const data = expectOk(await api('POST', 'settings', 'shutdown'), 'S23')
      if (!data || data.status !== 'success') throw new Error(`resp=${JSON.stringify(data)}`)
      return 'status=success'
    })
    await check('S15', '测试节点源 get/set_eui_peer_source', async () => {
      const before = expectOk(await api('POST', 'peers', 'get_eui_peer_source'), 'S15-get')
      if (!before || typeof before.source !== 'string') throw new Error(`source resp=${JSON.stringify(before)}`)
      expectOk(await api('POST', 'peers', 'set_eui_peer_source', { body: { source: 'test' }, timeout: 30000 }), 'S15-set-test')
      const mid = expectOk(await api('POST', 'peers', 'get_eui_peer_source'), 'S15-get2')
      if (mid.source !== 'test') throw new Error(`source=${mid.source}`)
      expectOk(await api('POST', 'peers', 'set_eui_peer_source', { body: { source: 'stable' }, timeout: 30000 }), 'S15-set-stable')
      return 'source=test→stable'
    })
    await check('S16', '初始节点源 set_peer_source', async () => {
      expectOk(await api('POST', 'peers', 'set_peer_source', { body: { peer_source: ['_eui', layout.peerUri] }, timeout: 30000 }), 'S16')
      const list = expectOk(await api('POST', 'peers', 'get_peer_source'), 'S16-get')
      if (!Array.isArray(list) || !list.includes(layout.peerUri)) throw new Error(`list=${JSON.stringify(list)}`)
      return `sources=${list.length}`
    })
    await check('S17', '应用日志级别 set_log_level', async () => {
      expectOk(await api('POST', 'settings', 'set_log_level', { body: { log_level: 'debug' } }), 'S17')
      const info = expectOk(await api('GET', 'settings', 'sys_info'), 'S17-info')
      if (info.log_level !== 'debug') throw new Error(`log_level=${info.log_level}`)
      expectOk(await api('POST', 'settings', 'set_log_level', { body: { log_level: 'warn' } }), 'S17-back')
      return 'level=debug'
    })
    await check('S18', '清空日志 delete_log', async () => {
      const data = expectOk(await api('POST', 'settings', 'delete_log'), 'S18')
      if (typeof data !== 'string') throw new Error('expected message string')
      return `messageLen=${data.length}`
    })
    await check('S19', '下载日志 download_log', async () => {
      const r = await api('GET', 'settings', 'download_log', { raw: true })
      if (r.status !== 200) throw new Error(`HTTP ${r.status}: ${r.buf.toString('utf8').slice(0, 200)}`)
      if (!(r.headers['content-type'] || '').includes('zip')) throw new Error(`content-type=${r.headers['content-type']}`)
      if (r.buf.length < 4 || r.buf[0] !== 0x50 || r.buf[1] !== 0x4b) throw new Error('not a zip')
      return `bytes=${r.buf.length}`
    })
    await check('S20', '清理缓存 delete_cache', async () => {
      const data = expectOk(await api('POST', 'settings', 'delete_cache'), 'S20')
      if (typeof data !== 'string') throw new Error('expected message string')
      return `messageLen=${data.length}`
    })

    // ── D: 软件下载页与任务 ─────────────────────────────────
    await check('D1', '应用信息 get_app_info', async () => {
      const data = expectOk(await api('GET', 'et_app', 'get_app_info', { timeout: 30000 }), 'D1')
      if (!data.release || !data.prerelease) throw new Error(`resp=${JSON.stringify(data)}`)
      return `release=${data.release.version || '-'} pre=${data.prerelease.version || '-'}`
    })
    await check('D2', '软件页发布信息 get_release_info', async () => {
      const data = expectOk(await api('GET', 'et_eui', 'get_release_info', { query: { refresh: 'true' }, timeout: 30000 }), 'D2')
      if (!data.latest_release) throw new Error('latest_release missing')
      return `latest=${data.latest_release.version || '-'}`
    })
    await check('D3', '安卓 APK 下载地址 get_download_url', async () => {
      const data = expectOk(await api('GET', 'et_app', 'get_download_url', { query: { type: 'apk', arch: 'arm64', prerelease: 'false' } }), 'D3')
      if (typeof data !== 'string' || !data.includes('.apk')) throw new Error(`url=${JSON.stringify(data)}`)
      return `url=${data.split('/').pop()}`
    })
    await check('D4', '下载易组网 APK 任务 + 结果', async () => {
      const info = expectOk(await api('GET', 'et_eui', 'get_release_info', { query: { refresh: 'false' } }), 'D4-prep')
      const ver = info.latest_release?.version || 'unknown'
      fs.mkdirSync(layout.downloadDir, { recursive: true })
      fs.writeFileSync(path.join(layout.downloadDir, `EasyTier-EUI-android-aarch64-${ver}.apk`), Buffer.from('verify-apk'))
      const { download_id: id } = expectOk(await api('POST', 'et_eui', 'download_easytier_eui', { body: { platform: 'android', arch: 'aarch64', profile: '' } }), 'D4-start')
      let prog = null
      for (let i = 0; i < 40; i++) {
        await sleep(100)
        prog = expectOk(await api('GET', 'et_eui', 'get_download_progress', { query: { download_id: id } }), 'D4-progress')
        if (prog.status === 1 || prog.status === 2) break
      }
      if (prog?.status !== 1) throw new Error(`download failed: ${JSON.stringify(prog)}`)
      if ('file_path' in prog) throw new Error('progress should hide file_path')
      const r = await api('GET', 'et_eui', 'download_result', { query: { download_id: id }, raw: true })
      if (r.status !== 200 || r.buf.length === 0) throw new Error(`result status=${r.status} bytes=${r.buf.length}`)
      return `bytes=${r.buf.length} file=${prog.file_name || '-'}`
    })
    await check('D5', 'Linux 桌面 tar.gz 下载任务（兼容旧 platform=linux）', async () => {
      const info = expectOk(await api('GET', 'et_eui', 'get_release_info', { query: { refresh: 'false' } }), 'D5-prep')
      const asset = info.latest_release?.assets?.['linux-x86_64']
      const assetName = asset?.download_url?.split('/').pop() || 'EasyTier-EUI-linux-x86_64-v9.9.9.tar.gz'
      if (!assetName.includes('-linux-x86_64-')) throw new Error(`unexpected linux desktop asset: ${assetName}`)
      fs.mkdirSync(layout.downloadDir, { recursive: true })
      fs.writeFileSync(path.join(layout.downloadDir, assetName), layout.placeholderFor(assetName))
      const { download_id: id } = expectOk(await api('POST', 'et_eui', 'download_easytier_eui', { body: { platform: 'linux', arch: 'x86_64', profile: '' } }), 'D5-start')
      let prog = null
      for (let i = 0; i < 50; i++) {
        await sleep(100)
        prog = expectOk(await api('GET', 'et_eui', 'get_download_progress', { query: { download_id: id } }), 'D5-progress')
        if (prog.status === 1 || prog.status === 2) break
      }
      if (prog?.status !== 1) throw new Error(`linux download failed: ${JSON.stringify(prog)}`)
      if (!String(prog.file_name || assetName).endsWith('.tar.gz')) throw new Error(`unexpected linux file: ${prog.file_name}`)
      return `file=${prog.file_name || '-'}`
    })
    await check('D6', 'Linux 无头 tar.gz 下载任务（旧 platform=linux-musl 兼容）', async () => {
      const info = expectOk(await api('GET', 'et_eui', 'get_release_info', { query: { refresh: 'false' } }), 'D6-prep')
      const asset = info.latest_release?.assets?.['linux-headless-x86_64']
      const assetName = asset?.download_url?.split('/').pop() || 'EasyTier-EUI-linux-headless-x86_64-v9.9.9.tar.gz'
      if (!assetName.includes('-linux-headless-x86_64-')) throw new Error(`unexpected linux headless asset: ${assetName}`)
      fs.mkdirSync(layout.downloadDir, { recursive: true })
      fs.writeFileSync(path.join(layout.downloadDir, assetName), layout.placeholderFor(assetName))
      const { download_id: id } = expectOk(await api('POST', 'et_eui', 'download_easytier_eui', { body: { platform: 'linux-musl', arch: 'x86_64', profile: '' } }), 'D6-start')
      let prog = null
      for (let i = 0; i < 50; i++) {
        await sleep(100)
        prog = expectOk(await api('GET', 'et_eui', 'get_download_progress', { query: { download_id: id } }), 'D6-progress')
        if (prog.status === 1 || prog.status === 2) break
      }
      if (prog?.status !== 1) throw new Error(`linux headless download failed: ${JSON.stringify(prog)}`)
      if (!String(prog.file_name || assetName).includes('-linux-headless-')) throw new Error(`unexpected linux headless file: ${prog.file_name}`)
      return `file=${prog.file_name || '-'}`
    })
    await check('S24', '下载结果错误路径 download_result', async () => {
      const err = expectBizError(await api('GET', 'et_eui', 'download_result', { query: { download_id: 'nope' } }), 'S24')
      return `err=${String(err).slice(0, 24)}`
    })

    // ── T: STUN（Android 菜单隐藏，仅接口契约）───────────────
    await check('T1', 'STUN 列表与 natmap 版本', async () => {
      const list = expectOk(await api('GET', 'stun', 'list_stun'), 'T1-list')
      if (!Array.isArray(list)) throw new Error('list not array')
      const ver = expectOk(await api('GET', 'stun', 'natmap_version'), 'T1-ver')
      if (!ver || typeof ver.exists_natmap !== 'boolean') throw new Error(`ver=${JSON.stringify(ver)}`)
      return `profiles=${list.length} exists=${ver.exists_natmap}`
    })
    let stunId = ''
    await check('T2', 'STUN 保存与删除配置', async () => {
      const saved = expectOk(await api('POST', 'stun', 'save_stun', { body: { id: '', config: andStunBody() } }), 'T2-save')
      if (!saved.id) throw new Error('missing stun id')
      stunId = saved.id
      const list = expectOk(await api('GET', 'stun', 'list_stun'), 'T2-list')
      if (!list.some((x) => x.id === stunId)) throw new Error('saved stun missing')
      const del = expectOk(await api('POST', 'stun', 'delete_stun', { body: { id: stunId } }), 'T2-del')
      if (del.success !== true) throw new Error(`del=${JSON.stringify(del)}`)
      return `id=${stunId}`
    })
    await check('T3', 'STUN 启动/停止（缺 natmap 业务错误）', async () => {
      const saved = expectOk(await api('POST', 'stun', 'save_stun', { body: { id: '', config: andStunBody() } }), 'T3-save')
      stunId = saved.id
      const err = expectBizError(await api('POST', 'stun', 'start_stun', { body: { id: stunId } }), 'T3-start')
      expectOk(await api('POST', 'stun', 'stop_stun', { body: { id: stunId } }), 'T3-stop')
      expectOk(await api('POST', 'stun', 'delete_stun', { body: { id: stunId } }), 'T3-del')
      return `startBizError=${String(err).slice(0, 20)}`
    })
    await check('T4', 'STUN NAT 检测 nat_check', async () => {
      const data = expectOk(await api('GET', 'stun', 'nat_check', { timeout: 60000 }), 'T4')
      if (!data || typeof data.tcp !== 'string' || typeof data.udp !== 'string') throw new Error(`resp=${JSON.stringify(data)}`)
      return `tcp=${data.tcp} udp=${data.udp}`
    })

    // ── 浏览器真实前端触发 + AndroidBridge stub ────────────
    await check('B1/B2browser', '浏览器真实前端触发（导航/配置保存/节点启动/设置/AndroidBridge）', async () => {
      return await browserSmoke(ctx, mode)
    })

    // ── A: 鉴权流程（放在末尾，避免影响前面无鉴权用例）────────
    await check('A1-pre', '未启用密码时登录返回业务提示', async () => {
      const err = expectBizError(await api('POST', 'auth', 'login', { body: { password: 'whatever' } }), 'A1-pre', [200, 401])
      return `err=${String(err).slice(0, 20)}`
    })
    await check('A2/A3/A4/A1/A6/G5', '访问密码与鉴权全链路', async () => {
      // 设置密码
      const sp = await api('POST', 'auth', 'set_password', { body: { password: 'test1234', old_password: '' } })
      const spData = expectOk(sp, 'set_password')
      if (spData.enabled !== true) throw new Error(`set_password enabled=${spData.enabled}`)
      if (!ctx.cookie) throw new Error('set_password did not set cookie')
      // 本地访问认证开启
      const la = expectOk(await api('POST', 'auth', 'set_local_access_auth', { body: { enabled: true } }), 'set_local_auth')
      if (la.enabled !== true) throw new Error('local auth not enabled')
      // 无 cookie 请求应 401
      const noCk = await api('GET', 'settings', 'sys_info', { cookie: '' })
      if (noCk.status !== 401 || noCk.headers['x-auth-required'] !== '1') {
        throw new Error(`expected 401 X-Auth-Required, got ${noCk.status} headers=${JSON.stringify(noCk.headers)}`)
      }
      // 错误密码登录 401
      const bad = await api('POST', 'auth', 'login', { body: { password: 'wrong-password' }, cookie: '' })
      if (bad.status !== 401) throw new Error(`wrong login status=${bad.status}`)
      // 正确密码登录
      const good = await api('POST', 'auth', 'login', { body: { password: 'test1234' }, cookie: '' })
      const gd = expectOk(good, 'login')
      if (typeof gd.expires_in !== 'number') throw new Error('missing expires_in')
      if (!ctx.cookie) throw new Error('login did not set cookie')
      // 带新 cookie 访问受保护接口
      expectOk(await api('GET', 'settings', 'sys_info'), 'after-login')
      // token TTL
      const ttl = expectOk(await api('POST', 'auth', 'set_token_ttl', { body: { seconds: 300 } }), 'set_token_ttl')
      if (ttl.token_ttl !== 300) throw new Error(`ttl=${ttl.token_ttl}`)
      // 下载令牌
      const dt = expectOk(await api('GET', 'auth', 'get_download_token'), 'get_download_token')
      if (!dt.token) throw new Error('missing download token')
      const savedCookie = ctx.cookie
      // 用 token 下载（不依赖 Cookie；临时以 query token 调 download_share_config；使用新配置）
      expectOk(await api('POST', 'configs', 'save', { body: baseCfg('share-auth.toml', 'share-auth') }), 'auth-cfg')
      const dl = await api('GET', 'configs', 'download_share_config', {
        query: { profile: 'share-auth.toml', token: dt.token },
        cookie: '',
        raw: true,
      })
      if (dl.status !== 200 || !dl.buf.toString('utf8').includes('share-auth')) {
        throw new Error(`token download failed status=${dl.status}`)
      }
      // 一次性 token 第二次访问应失败
      const dl2 = await api('GET', 'configs', 'download_share_config', {
        query: { profile: 'share-auth.toml', token: dt.token },
        cookie: '',
      })
      expectBizError(dl2, 'token-reuse', [401, 200])
      ctx.cookie = savedCookie
      // 清除密码（使用当前 cookie；set_password 会清 cookie）
      const clear = expectOk(await api('POST', 'auth', 'set_password', { body: { password: '', old_password: '' } }), 'clear_password')
      if (clear.enabled !== false) throw new Error('clear password failed')
      // 下载令牌在未启用密码时为空串
      const dt2 = expectOk(await api('GET', 'auth', 'get_download_token'), 'get_download_token_after_clear')
      if (dt2.token !== '') throw new Error(`token after clear=${JSON.stringify(dt2)}`)
      expectOk(await api('POST', 'configs', 'delete', { body: { profile: 'share-auth.toml' } }), 'auth-cfg-del')
      ctx.cookie = ''
      // reset_password 在鉴权闸门中豁免，重置后生成新随机密码（用户需用密码文件重新登录）
      const rp = expectOk(await api('POST', 'auth', 'reset_password'), 'reset_password')
      if (!rp.password_file) throw new Error(`missing password_file: ${JSON.stringify(rp)}`)
      return 'set/change/login/localAuth/token/download/clear/reset ok'
    })

    // 清理仍在运行的配置
    try { await api('POST', 'services', 'stop', { body: { profile: savedProfile } }) } catch {}
    try { await api('POST', 'configs', 'delete', { body: { profile: savedProfile } }) } catch {}
  } catch (e) {
    record(mode, 'runner', '联调运行器', 'FAIL', e?.stack || e?.message || e)
  } finally {
    cleanup()
  }
}

async function launchChromePage(targetUrl, opts = {}) {
  const chrome = [
    process.env.CHROME_PATH,
    'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
    'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe',
  ].filter(Boolean).find((p) => fs.existsSync(p))
  if (!chrome) throw new Error('Chrome/Edge not found for browser smoke')
  const port = 9300 + Math.floor(Math.random() * 500)
  const profileDir = fs.mkdtempSync(path.join(os.tmpdir(), 'eui-chrome-'))
  const proc = spawn(chrome, [
    '--headless=new',
    '--disable-gpu',
    '--no-first-run',
    '--no-default-browser-check',
    '--disable-extensions',
    '--disable-background-networking',
    '--disable-sync',
    '--mute-audio',
    `--remote-debugging-port=${port}`,
    `--user-data-dir=${profileDir}`,
    '--window-size=390,844',
    'about:blank',
  ], { windowsHide: true, stdio: 'ignore' })

  let wsUrl = ''
  for (let i = 0; i < 100; i++) {
    try {
      const list = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json()
      const page = list.find((t) => t.type === 'page')
      if (page?.webSocketDebuggerUrl) {
        wsUrl = page.webSocketDebuggerUrl
        break
      }
    } catch {}
    await sleep(100)
  }
  if (!wsUrl) {
    try { proc.kill() } catch {}
    throw new Error('Chrome remote debugging not ready')
  }
  const ws = new WebSocket(wsUrl)
  await new Promise((resolve, reject) => {
    ws.onopen = resolve
    ws.onerror = (e) => reject(new Error(`CDP websocket error: ${e?.message || 'error'}`))
  })
  let seq = 0
  const pending = new Map()
  const listeners = []
  ws.onmessage = (ev) => {
    const msg = JSON.parse(String(ev.data))
    if (msg.id && pending.has(msg.id)) {
      const { resolve, reject } = pending.get(msg.id)
      pending.delete(msg.id)
      if (msg.error) reject(new Error(`${msg.error.message || JSON.stringify(msg.error)}`))
      else resolve(msg.result)
    } else if (msg.method) {
      for (const fn of listeners) fn(msg)
    }
  }
  const send = (method, params = {}) => new Promise((resolve, reject) => {
    const id = ++seq
    pending.set(id, { resolve, reject })
    ws.send(JSON.stringify({ id, method, params }))
  })
  const onEvent = (fn) => listeners.push(fn)
  const evalJs = async (expression) => {
    const res = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true })
    if (res.exceptionDetails) throw new Error(`eval failed: ${res.exceptionDetails.text || JSON.stringify(res.exceptionDetails)}`)
    return res.result?.value
  }
  const close = async () => {
    try { await send('Browser.close') } catch {}
    try { ws.close() } catch {}
    try { proc.kill() } catch {}
    await sleep(100)
    const tmpBase = path.resolve(os.tmpdir())
    const target = path.resolve(profileDir)
    if (target.startsWith(tmpBase + path.sep) && path.basename(target).startsWith('eui-chrome-')) {
      try { fs.rmSync(target, { recursive: true, force: true }) } catch {}
    }
  }
  await send('Page.enable')
  await send('Runtime.enable')
  await send('Network.enable')
  const errors = []
  const apiFailures = []
  const reqUrls = new Map()
  onEvent((msg) => {
    if (msg.method === 'Runtime.exceptionThrown') {
      errors.push(`exception: ${msg.params?.exceptionDetails?.text || ''}`)
    } else if (msg.method === 'Runtime.consoleAPICalled' && msg.params?.type === 'error') {
      const text = (msg.params.args || []).map((a) => a.value ?? a.description ?? '').join(' ')
      errors.push(`console.error: ${text}`)
    } else if (msg.method === 'Network.requestWillBeSent') {
      reqUrls.set(msg.params?.requestId, msg.params?.request?.url || '')
    } else if (msg.method === 'Network.responseReceived') {
      const { url, status } = msg.params?.response || {}
      reqUrls.delete(msg.params?.requestId)
      if (url && url.includes('/api/') && status >= 400) apiFailures.push(`${status} ${url}`)
    } else if (msg.method === 'Network.loadingFailed') {
      const errorText = msg.params?.errorText || ''
      const reqUrl = reqUrls.get(msg.params?.requestId) || ''
      // 切换页面时前端主动 cancelAllRequests() 会中止旧页面轮询（monitor/list 等），属于预期行为。
      if (errorText !== 'net::ERR_ABORTED') {
        errors.push(`network failed: ${errorText} ${reqUrl}`)
      }
    }
  })
  if (opts.mobile) {
    await send('Emulation.setDeviceMetricsOverride', { width: 390, height: 844, deviceScaleFactor: 2, mobile: true })
    await send('Emulation.setUserAgentOverride', { userAgent: 'Mozilla/5.0 (Linux; Android 14) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0 Mobile Safari/537.36' })
  } else {
    await send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 800, deviceScaleFactor: 1, mobile: false })
  }
  const injected = `
    try { localStorage.setItem('eui-language', 'zh') } catch (e) {}
    ${opts.androidBridge ? `
    window.__abCalls = [];
    window.AndroidBridge = {
      getApiBaseUrl() { return location.origin },
      setThemeMode(m) { window.__abCalls.push(['theme', m]) },
      downloadFile(u, n) { window.__abCalls.push(['download', String(u), String(n || '')]) },
      installApk(p) { window.__abCalls.push(['installApk', String(p)]) },
      readClipboard() { return 'verify-clipboard' },
      vibrate(ms) { window.__abCalls.push(['vibrate', ms]) },
      hapticClick() { window.__abCalls.push(['hapticClick']) },
      hapticTick() { window.__abCalls.push(['hapticTick']) },
    };` : ''}
  `
  await send('Page.addScriptToEvaluateOnNewDocument', { source: injected })
  await send('Page.navigate', { url: targetUrl })
  for (let i = 0; i < 120; i++) {
    const ready = await evalJs(`document.readyState === 'complete' && !!document.querySelector('.layout')`).catch(() => false)
    if (ready) break
    await sleep(100)
  }
  await sleep(700)
  return { send, evalJs, close, errors, apiFailures }
}

async function browserSmoke(ctx, mode) {
  const url = `${ctx.baseHttp}${BASE_URI}`
  const page = await launchChromePage(url, { mobile: mode === 'ffi', androidBridge: mode === 'ffi' })
  const waitFor = async (expr, timeout = 8000) => {
    const start = Date.now()
    while (Date.now() - start < timeout) {
      if (await page.evalJs(expr).catch(() => false)) return true
      await sleep(120)
    }
    return false
  }
  const clickByText = async (selector, text) => page.evalJs(`(() => {
    const els = Array.from(document.querySelectorAll(${JSON.stringify(selector)}))
    const el = els.find(e => e.offsetParent !== null && (e.innerText || '').includes(${JSON.stringify(text)}))
    if (!el) return false
    el.click()
    return true
  })()`)
  const clickSelector = async (selector) => page.evalJs(`(() => {
    const els = Array.from(document.querySelectorAll(${JSON.stringify(selector)}))
    const el = els.find(e => !e.disabled && e.offsetParent !== null)
    if (!el) return false
    el.click()
    return true
  })()`)
  const errorToasts = async () => page.evalJs(`Array.from(document.querySelectorAll('.toast-item--error')).map(e => e.innerText).join(' | ')`)
  const errorList = async () => (await errorToasts()) || ''
  const assertNoErrors = async (stage) => {
    const toastErr = await errorList()
    if (toastErr) throw new Error(`${stage}: error toast: ${toastErr}`)
    if (page.apiFailures.length) throw new Error(`${stage}: API failures: ${page.apiFailures.join('; ')}`)
    const consoleErrs = page.errors.filter((e) => !e.includes('favicon') && !e.includes('Failed to load resource'))
    if (consoleErrs.length) throw new Error(`${stage}: console errors: ${consoleErrs.slice(0, 3).join(' | ')}`)
  }
  try {
    const title = await page.evalJs('document.title')
    const loaded = await page.evalJs('!!document.querySelector(".layout")')
    if (!loaded) throw new Error('layout 未挂载')

    // FFI(Android) 使用底部导航；Core(桌面) 使用侧边栏；均按文案点击。
    const navSel = mode === 'ffi' ? '.nav-item' : '.menu-item'
    const clickedConfig = await clickByText(navSel, '配置')
    if (!clickedConfig) throw new Error('未找到“配置”导航')
    if (!(await waitFor(`!!document.querySelector('.config-page')`))) throw new Error('配置页未渲染')
    // 点击保存，使用前端真实 buildConfigPayload 触发 configs.save。
    if (!(await waitFor(`!!document.querySelector('.save-btn')`))) throw new Error('未找到保存按钮')
    await clickSelector('.save-btn')
    await waitFor(`!!document.querySelector('.toast-item--success')`, 5000)
    await sleep(400)
    await assertNoErrors('配置页保存')

    // 节点页：点击启动按钮，触发 services.start + monitor.list。
    const clickedNodes = await clickByText(navSel, '节点')
    if (!clickedNodes) throw new Error('未找到“节点”导航')
    if (!(await waitFor(`!!document.querySelector('.nodes-page')`))) throw new Error('节点页未渲染')
    await sleep(500)
    const startClicked = await page.evalJs(`(() => {
      const el = Array.from(document.querySelectorAll('.service-btn')).find(e => e.offsetParent !== null && !e.disabled)
      if (!el) return false
      el.click()
      return true
    })()`)
    if (!startClicked) throw new Error('未找到节点页启动按钮')
    await sleep(1200)
    await assertNoErrors('节点页启动')

    // 设置页：切换到设置并点击更新提醒档位（set_update_notify_app_level）。
    const clickedSettings = await clickByText(navSel, '设置')
    if (!clickedSettings) throw new Error('未找到“设置”导航')
    if (!(await waitFor(`!!document.querySelector('.settings-page')`))) throw new Error('设置页未渲染')
    const notifyClicked = await page.evalJs(`(() => {
      const el = Array.from(document.querySelectorAll('.notify-level__item')).find(e => e.offsetParent !== null && !e.disabled)
      if (!el) return false
      el.click()
      return true
    })()`)
    if (!notifyClicked) throw new Error('未找到更新提醒档位按钮')
    await sleep(700)
    await assertNoErrors('设置页操作')

    let bridge = 'no AndroidBridge (core/browser)'
    if (mode === 'ffi') {
      const calls = await page.evalJs('JSON.stringify(window.__abCalls || [])')
      if (!calls.includes('hapticClick')) throw new Error(`AndroidBridge hapticClick 未被前端触发: ${calls}`)
      bridge = `AndroidBridge calls=${calls}`
    } else {
      const calls = await page.evalJs('JSON.stringify(window.__abCalls || [])')
      if (calls !== '[]') throw new Error(`core 模式不应注入 AndroidBridge: ${calls}`)
    }
    return `title=${title}; 配置保存/节点启动/设置操作/导航均无错误; ${bridge}`
  } finally {
    await page.close()
  }
}

function andStunBody() {
  return {
    name: 'verify-stun',
    stunConfig: {
      listenProtocol: 'tcp',
      listenPort: '18080',
      bindPort: '',
      stunServer: '',
      httpServer: '',
      keepaliveInterval: '20',
    },
    changeConfig: {},
  }
}

async function main() {
  for (const mode of MODES) {
    if (mode !== 'ffi' && mode !== 'core') {
      console.error(`unsupported mode: ${mode}`)
      continue
    }
    await runMode(mode)
  }
  const summary = { pass: 0, partial: 0, fail: 0 }
  for (const r of results) {
    if (r.status === 'PASS') summary.pass++
    else if (r.status === 'PARTIAL') summary.partial++
    else summary.fail++
  }
  console.log('\n=== SUMMARY ===')
  console.log(`pass=${summary.pass} partial=${summary.partial} fail=${summary.fail}`)
  for (const r of results.filter((x) => x.status === 'FAIL')) {
    console.log(`FAIL [${r.mode}] ${r.id} ${r.name}: ${r.detail.split('\n')[0]}`)
  }
  const out = getArg('--json', '')
  if (out) fs.writeFileSync(out, JSON.stringify({ summary, results }, null, 2), 'utf8')
  process.exit(summary.fail > 0 ? 1 : 0)
}

main().catch((e) => {
  console.error(e)
  process.exit(1)
})
