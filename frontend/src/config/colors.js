/**
 * 配色配置文件
 * 电光蓝主题 - 现代清爽，适配年轻人审美
 * @see https://www.varletjs.com/#/zh-CN/themes
 */

// 电光蓝 - 亮色主题
export const freshLightTheme = {
  // 主色调 - 电光蓝，Apple/Stripe 风格
  '--color-primary': '#2563eb',
  '--color-primary-rgb': '37, 99, 235',
  '--color-on-primary': '#ffffff',
  '--color-primary-container': '#dbeafe',
  '--color-on-primary-container': '#1e40af',

  // 信息色 - 天空蓝
  '--color-info': '#0ea5e9',
  '--color-info-rgb': '14, 165, 233',
  '--color-on-info': '#ffffff',
  '--color-info-container': '#e0f2fe',
  '--color-on-info-container': '#075985',

  // 成功色 - 薄荷绿
  '--color-success': '#10b981',
  '--color-success-rgb': '16, 185, 129',
  '--color-on-success': '#ffffff',
  '--color-success-container': '#d1fae5',
  '--color-on-success-container': '#065f46',

  // 警告色 - 活力橙
  '--color-warning': '#ea580c',
  '--color-warning-rgb': '234, 88, 12',
  '--color-on-warning': '#ffffff',
  '--color-warning-container': '#ffedd5',
  '--color-on-warning-container': '#9a3412',

  // 错误色 - 活力红
  '--color-danger': '#ef4444',
  '--color-danger-rgb': '239, 68, 68',
  '--color-on-danger': '#ffffff',
  '--color-danger-container': '#fee2e2',
  '--color-on-danger-container': '#b91c1c',

  // 禁用状态
  '--color-disabled': '#e2e8f0',
  '--color-text-disabled': '#94a3b8',

  // 背景色 - 淡蓝带轻微紫调（H≈225-236°），层级越深紫调越明显
  // 色相从 body 225° 递进到 highest 236°，形成「蓝→蓝紫」的微妙过渡；
  // 饱和度控制在 20-24%（原为 42-57%，偏青蓝且发脏）。
  // 相邻层 ΔL* 均 ≥3.5，保证肉眼可分辨（原 card→container 仅 2.9，几乎看不出）
  '--color-body': '#f4f5f8',
  '--color-surface': '#ffffff',
  '--color-surface-rgb': '255, 255, 255',
  '--color-surface-container': '#eeeff4',
  '--color-surface-container-rgb': '238, 239, 244',
  '--color-surface-container-low': '#ffffff',
  '--color-surface-container-high': '#e3e4ee',
  '--color-surface-container-highest': '#d8d9e7',

  // 工具栏底色：比页面底略深一档（ΔL*≈2），使工具条与内容区可分辨。
  // 不用 --color-surface-container：它在暗色下比 body 亮太多（ΔL*≈9），工具条会过于突出。
  '--color-toolbar': '#eeeff4',

  // 文字色（更清晰的对比度）
  '--color-text': '#1e293b',
  '--color-text-secondary': '#64748b',
  '--color-on-surface': '#1e293b',
  '--color-on-surface-rgb': '30, 41, 59',
  '--color-on-surface-variant': '#475569',
  '--collapse-text-color': 'var(--color-text)',

  // 反色
  '--color-inverse-surface': '#11263d',

  // 边框和轮廓（与容器层级呼应，柔和过渡）
  '--color-outline': '#b6c4d4',
  '--color-outline-variant': '#cddcee',
  '--color-outline-variant-rgb': '205, 220, 238',

  // Checkbox 样式
  '--checkbox-unchecked-color': '#94a3b8',

  // Toast 样式
  // 注意：Toast 已改为自建组件（components/ToastHost.vue），底色/边框/阴影都在该组件内定义，
  // 这里的 --snackbar-* 变量已不再被任何样式引用，仅保留以免其它地方（如三方组件）兜底取值
  '--snackbar-background': '#dde7f5',
  '--snackbar-color': '#1e293b',
  '--snackbar-info-background': '#b3d5ed',
  '--snackbar-success-background': '#07c160',
  '--snackbar-success-color': '#ffffff',

  // Dialog 样式
  '--dialog-title-color': '#2563eb',
  '--result-background': '#fff',
  '--result-description-color': 'var(--color-text)',
}

// 电光靛蓝 - 暗色主题（年轻活力风格）
export const freshDarkTheme = {
  // 主色调 - 亮电光蓝，更有活力
  '--color-primary': '#60a5fa',
  '--color-primary-rgb': '96, 165, 250',
  '--color-on-primary': '#0c1929',
  '--color-primary-container': '#1e3a5f',
  '--color-on-primary-container': '#bfdbfe',

  // 信息色 - 亮天青
  '--color-info': '#38bdf8',
  '--color-info-rgb': '56, 189, 248',
  '--color-on-info': '#0c1929',
  '--color-info-container': '#164e63',
  '--color-on-info-container': '#cffafe',

  // 成功色 - 亮翡翠绿
  '--color-success': '#34d399',
  '--color-success-rgb': '52, 211, 153',
  '--color-on-success': '#022c22',
  '--color-success-container': '#064e3b',
  '--color-on-success-container': '#a7f3d0',

  // 警告色 - 亮琥珀
  '--color-warning': '#fbbf24',
  '--color-warning-rgb': '251, 191, 36',
  '--color-on-warning': '#451a03',
  '--color-warning-container': '#78350f',
  '--color-on-warning-container': '#fde68a',

  // 错误色 - 亮珊瑚红
  '--color-danger': '#f87171',
  '--color-danger-rgb': '248, 113, 113',
  '--color-on-danger': '#450a0a',
  '--color-danger-container': '#7f1d1d',
  '--color-on-danger-container': '#fecaca',

  // 禁用状态
  '--color-disabled': '#1e293b',
  '--color-text-disabled': '#475569',

  // 背景色 - 深蓝带轻微紫调，body 抬离纯黑（L* 3.3→4.7）
  // 原 #090c12 亮度仅 3.3，在 OLED 上卡片与背景糊成一块；
  // 抬到 #0e1017 后卡片边界清晰，同时保持深色观感。
  // 色相 227°→235° 递进，层级越深紫调越明显，与亮色主题一致。
  '--color-body': '#0e1017',
  '--color-surface': '#171925',
  '--color-surface-rgb': '23, 25, 37',
  '--color-surface-container': '#212333',
  '--color-surface-container-rgb': '33, 35, 51',
  '--color-surface-container-low': '#181b27',
  '--color-surface-container-high': '#282b3e',
  '--color-surface-container-highest': '#31334a',

  // 工具栏底色：比 body 略亮一档（ΔL*≈2.6），但仍比卡片暗，避免抢走内容焦点
  '--color-toolbar': '#13161f',

  // 文字色 - 更高对比度
  '--color-text': '#f1f5f9',
  '--color-text-secondary': '#94a3b8',
  '--color-on-surface': '#f1f5f9',
  '--color-on-surface-rgb': '241, 245, 249',
  '--color-on-surface-variant': '#94a3b8',
  '--collapse-text-color': 'var(--color-text)',

  // 反色
  '--color-inverse-surface': '#f1f5f9',

  // 边框和轮廓
  '--color-outline': '#3a465b',
  '--color-outline-variant': '#2b3547',
  '--color-outline-variant-rgb': '43, 53, 71',

  // Checkbox 样式
  '--checkbox-unchecked-color': 'rgba(255, 255, 255, 0.3)',

  // Toast 样式（同亮色：已由 components/ToastHost.vue 接管，此处仅作兜底保留）
  '--snackbar-background': '#1e293b',
  '--snackbar-color': 'rgba(255, 255, 255, 0.9)',
  '--snackbar-info-background': '#1e3a5f',
  '--snackbar-success-background': '#059669',
  '--snackbar-success-color': '#ffffff',

  // Dialog 样式
  '--dialog-title-color': '#60a5fa',
  '--result-background': '#131620',
  '--result-description-color': 'var(--color-text)',
}