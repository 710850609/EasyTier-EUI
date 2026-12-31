import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'
import basicSsl from '@vitejs/plugin-basic-ssl'
import { resolve } from 'path'
import Components from 'unplugin-vue-components/vite'
import AutoImport from 'unplugin-auto-import/vite'
import { VarletUIResolver } from 'unplugin-vue-components/resolvers'
import { createHtmlPlugin } from 'vite-plugin-html'

// 开发代理使用的飞牛令牌（仅 dev server 本地代理，不进入生产构建）
const fnosToken = 'k/8Qbvscxmlur9xYlceJUssSS7ho0AM7CN4r/qM6p9U='

export default defineConfig(({ mode }) => {
  return ({
    // 生产构建统一使用相对资源路径：同一份 dist 可挂在任意 base_uri 下，
    // 运行时 API 前缀由 src/utils/api.js 根据当前 index.html 路径推导。
    // 开发模式通过 server.proxy 代理 /api 与 /cgi。
    base: './',
    plugins: [
      basicSsl(),
      vue(),
      // 自动导入 Vue 相关 API
      AutoImport({
        imports: [
          'vue'
        ],
        dts: 'src/auto-imports.d.ts'
      }),
      // 自动导入组件
      Components({
        resolvers: [VarletUIResolver()],
        dts: 'src/components.d.ts'
      }),
      // HTML 压缩
      createHtmlPlugin({
        minify: true,
        inject: {
          data: {}
        }
      })
    ],
    define: {
      // 兼容旧代码可能引用 __API_BASE__；api.js 运行时按 index.html 路径推导。
      __API_BASE__: JSON.stringify('/api')
    },
    resolve: {
      alias: {
        '@': resolve(__dirname, 'src')
      }
    },
    build: {
      rollupOptions: {
        output: {
          // 代码分割：只分离第三方库，业务代码合并
          manualChunks: {
            // 第三方库单独打包（变化少，长期缓存）
            'vendor': ['vue', '@varlet/ui', '@varlet/touch-emulator']
          },
          // 其他所有代码自动合并到 index.js
          // 入口文件
          entryFileNames: 'assets/[name]-[hash].js',
          // chunk 文件（只有 vendor）
          chunkFileNames: 'assets/[name]-[hash].js',
          // CSS 文件
          assetFileNames: (assetInfo) => {
            const info = assetInfo.name.split('.')
            const ext = info[info.length - 1]
            if (/\.(css)$/i.test(assetInfo.name)) {
              return 'assets/[name]-[hash][extname]'
            }
            return 'assets/[name]-[hash][extname]'
          }
        }
      },
      // 压缩配置
      minify: 'terser',
      terserOptions: {
        compress: {
          drop_console: true,
          drop_debugger: true
        }
      },
      // CSS 代码分割
      cssCodeSplit: true
    },
    server: {
      port: 5173,
      host: "0.0.0.0",
      watch: {
        usePolling: true,
        interval: 1000
      },
      proxy: {
        '/api': {
          target: 'http://localhost:5666/cgi/ThirdParty/EasyTier-EUI/index.cgi',
          changeOrigin: true,
          secure: false,
        },
        '/cgi': {
          target: 'http://localhost:5666/cgi/ThirdParty/EasyTier-EUI/index.cgi',
          changeOrigin: true,
          secure: false,
          configure: (proxy, options) => {
            proxy.on('proxyReq', (proxyReq, req, res) => {
              // 仅在请求未携带鉴权头时注入飞牛令牌，避免覆盖前端的访问令牌
              if (!proxyReq.getHeader('authorization')) {
                proxyReq.setHeader('authorization', `trim ${fnosToken}`)
              }
              console.log('Proxying to:', options.target + req.url)
            })
            proxy.on('error', (err, req, res) => {
              console.log('Proxy error:', err)
            })
          },
        },
      },
    }
  })
})