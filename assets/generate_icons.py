#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
基于 e_logo_v2.png 生成各平台桌面应用图标
- Windows: icon.ico（多尺寸：16/32/48/256）
- macOS:   icon.icns（多尺寸：16/32/64/128/256/512/1024）
- Linux:   icon.png（256x256）
- Web:     icon.svg（矢量描摹，可无限缩放）
- fnOS:    icon_fnos.png（256x256 圆角底板图标）并同步到飞牛应用目录
"""

import io
import os
import struct
import sys
from pathlib import Path

ASSETS_DIR = Path(__file__).parent.absolute()
ROOT_DIR = ASSETS_DIR.parent
LOGO_DIR = ASSETS_DIR / 'logo'
SOURCE_LOGO = LOGO_DIR / 'e_logo_v2.png'
TAURI_ICONS_DIR = ROOT_DIR / 'rust' / 'apps' / 'eui-desktop' / 'src-tauri' / 'icons'

ICON_SIZES = {
    'ico': [
        (256, 256), (128, 128), (64, 64), (48, 48), (40, 40),
        (32, 32), (24, 24), (20, 20), (16, 16),
    ],
    'icns': [(1024, 1024), (512, 512), (256, 256), (128, 128), (64, 64), (32, 32), (16, 16)],
    'png': [(256, 256)],
}

# macOS 托盘模板图标：单色黑 + alpha，18pt（Tauri tray-icon 最大 22pt）
TRAY_TEMPLATE_SIZE = 18

# fnOS 应用图标规范（与系统图标一致）：
# 图标满铺 256x256 画布（无内边距），四角为连续曲率 squircle：
# 近似超椭圆（224px 基准下半径 60、指数 2.2），与 fnOS 参考图标轮廓吻合。
FNOS_ICON_SIZE = 256
FNOS_PROFILE_BASE = 224
FNOS_CORNER_RADIUS = 60
FNOS_CORNER_EXPONENT = 2.2
FNOS_TILE_TOP_COLOR = (255, 255, 255)
FNOS_TILE_BOTTOM_COLOR = (236, 241, 247)
FNOS_LOGO_COLOR = (30, 144, 255)
FNOS_LOGO_HEIGHT_RATIO = 0.72
FNOS_LOGO_OFFSET_X = 2  # 光学微调：圆心在背景中心基础上略微偏右（256 画布像素）
FNOS_TARGETS = [
    ROOT_DIR / 'EasyTier-EUI' / 'ICON.PNG',
    ROOT_DIR / 'EasyTier-EUI' / 'ICON_256.PNG',
    ROOT_DIR / 'EasyTier-EUI.User' / 'ICON.PNG',
    ROOT_DIR / 'EasyTier-EUI.User' / 'ICON_256.PNG',
]


def _get_resample():
    try:
        from PIL.Image import Resampling
        return Resampling.LANCZOS
    except (ImportError, AttributeError):
        pass
    try:
        from PIL import Image
        return Image.LANCZOS
    except AttributeError:
        pass
    return 1


def ensure_pillow():
    try:
        from PIL import Image
        return Image
    except ImportError:
        print('Pillow 未安装，正在安装...')
        import subprocess
        subprocess.check_call([sys.executable, '-m', 'pip', 'install', 'Pillow'])
        from PIL import Image
        return Image


def ensure_vtracer():
    try:
        import vtracer
        return vtracer
    except ImportError:
        print('vtracer 未安装，正在安装...')
        import subprocess
        subprocess.check_call([sys.executable, '-m', 'pip', 'install', 'vtracer'])
        import vtracer
        return vtracer


def generate_ico(img, output_path):
    sizes = ICON_SIZES['ico']
    img.save(str(output_path), format='ICO', sizes=sizes)
    print(f'  [Windows] icon.ico 已生成: {output_path}  ({len(sizes)} 个尺寸)')


def generate_icns(img, output_path):
    """写标准 ICNS：含 icp4/5/6（16/32/64）与 ic07-ic14（128-1024 / Retina）。"""
    resample = _get_resample()
    sizes = ICON_SIZES['icns']
    streams = {}
    for w, h in sizes:
        resized = img.resize((w, h), resample)
        if resized.mode != 'RGBA':
            resized = resized.convert('RGBA')
        buf = io.BytesIO()
        resized.save(buf, format='PNG')
        streams[w] = buf.getvalue()
    entries = [
        (b'icp4', 16), (b'icp5', 32), (b'icp6', 64),
        (b'ic07', 128), (b'ic08', 256), (b'ic09', 512), (b'ic10', 1024),
        (b'ic11', 32), (b'ic12', 64), (b'ic13', 256), (b'ic14', 512),
    ]
    toc_len = 8 + len(entries) * 8
    total = 8 + toc_len + sum(8 + len(streams[size]) for _, size in entries)
    out = bytearray()
    out += b'icns' + struct.pack('>I', total)
    out += b'TOC ' + struct.pack('>I', toc_len)
    for typ, size in entries:
        out += typ + struct.pack('>I', 8 + len(streams[size]))
    for typ, size in entries:
        out += typ + struct.pack('>I', 8 + len(streams[size])) + streams[size]
    Path(output_path).write_bytes(bytes(out))
    print(f'  [macOS]  icon.icns 已生成: {output_path}  ({len(entries)} 个尺寸/chunk)')


def generate_png(img, output_path):
    resample = _get_resample()
    w, h = ICON_SIZES['png'][0]
    resized = img.resize((w, h), resample)
    resized.save(str(output_path), format='PNG')
    print(f'  [Linux]  icon.png 已生成: {output_path}  ({w}x{h})')


def generate_svg(output_path):
    vtracer = ensure_vtracer()
    config = vtracer.Config(
        clustering='color-cluster',
        hierarchical='stacked',
        mode='spline',
        filter_speckle=4,
        color_precision=6,
        layer_difference=16,
        corner_threshold=60,
        length_threshold=4.0,
        max_iterations=10,
        splice_threshold=45,
        path_precision=2,
    )
    vtracer.convert_file(str(SOURCE_LOGO), str(output_path), config=config)
    print(f'  [Web]    icon.svg 已生成: {output_path}  (矢量描摹)')


def _fnos_tile_mask(size, scale=4):
    """生成与 fnOS 系统图标一致的满铺圆角蒙版（平滑超椭圆曲线）。"""
    from PIL import Image, ImageDraw

    side = size * scale
    base = FNOS_PROFILE_BASE
    factor = float(side) / base
    radius = FNOS_CORNER_RADIUS
    exponent = FNOS_CORNER_EXPONENT
    steps = 240

    curve = []
    for i in range(steps + 1):
        y = radius * i / steps
        ratio = (radius - y) / radius
        x = radius - radius * (1.0 - ratio ** exponent) ** (1.0 / exponent)
        curve.append((x, y))

    top_left = list(reversed(curve))  # (0, radius) -> (radius, 0)
    top_right = [(base - x, y) for x, y in curve]
    bottom_right = [(base - x, base - y) for x, y in reversed(curve)]
    bottom_left = [(x, base - y) for x, y in curve]

    points = [
        (round(x * factor), round(y * factor))
        for x, y in top_left + top_right + bottom_right + bottom_left
    ]

    mask = Image.new('L', (side, side), 0)
    ImageDraw.Draw(mask).polygon(points, fill=255)
    return mask


def _fnos_vertical_gradient(size, top_color, bottom_color, scale=4):
    """生成自上而下的双色渐变（无混色，仅同色相明暗过渡）。"""
    from PIL import Image

    small = 256
    grad = Image.new('RGB', (small, small))
    pixels = grad.load()
    for y in range(small):
        ratio = y / (small - 1)
        color = tuple(
            int(round(top_color[c] + (bottom_color[c] - top_color[c]) * ratio))
            for c in range(3)
        )
        for x in range(small):
            pixels[x, y] = color
    return grad.resize((size * scale, size * scale), _get_resample())


def generate_fnos_icon(source_img, output_path, targets=None):
    from PIL import Image

    scale = 4
    side = FNOS_ICON_SIZE * scale
    resample = _get_resample()

    mask = _fnos_tile_mask(FNOS_ICON_SIZE, scale)

    canvas = Image.new('RGBA', (side, side), (0, 0, 0, 0))

    # 白色渐变底板（满铺圆角）
    tile = _fnos_vertical_gradient(
        FNOS_ICON_SIZE, FNOS_TILE_TOP_COLOR, FNOS_TILE_BOTTOM_COLOR, scale
    ).convert('RGBA')
    tile.putalpha(mask)
    canvas.alpha_composite(tile)

    # 蓝色 logo：裁剪透明边距后按高度比例缩放；
    # 对齐原图中心（即 C 形圆环的圆心），而不是墨迹包围盒中心。
    logo = source_img.convert('RGBA')
    bbox = logo.getchannel('A').getbbox() or (0, 0, logo.size[0], logo.size[1])
    cropped = logo.crop(bbox)
    colored = Image.new('RGBA', cropped.size, FNOS_LOGO_COLOR + (0,))
    colored.putalpha(cropped.getchannel('A'))

    tile_px = FNOS_ICON_SIZE * scale
    crop_w, crop_h = cropped.size
    logo_h = int(round(tile_px * FNOS_LOGO_HEIGHT_RATIO))
    logo_w = int(round(logo_h * crop_w / float(crop_h)))
    src_w, src_h = logo.size
    logo = colored.resize((logo_w, logo_h), resample)

    anchor_x = (src_w / 2.0 - bbox[0]) * (logo_w / float(crop_w))
    anchor_y = (src_h / 2.0 - bbox[1]) * (logo_h / float(crop_h))
    logo_x = int(round(FNOS_ICON_SIZE * scale / 2.0 - anchor_x)) + FNOS_LOGO_OFFSET_X * scale
    logo_y = int(round(FNOS_ICON_SIZE * scale / 2.0 - anchor_y))
    canvas.alpha_composite(logo, (logo_x, logo_y))

    icon = canvas.resize((FNOS_ICON_SIZE, FNOS_ICON_SIZE), resample)
    icon.save(str(output_path), format='PNG')
    print(f'  [fnOS]   icon_fnos.png 已生成: {output_path}  ({FNOS_ICON_SIZE}x{FNOS_ICON_SIZE})')

    for target in targets or []:
        if target.parent.exists():
            icon.save(str(target), format='PNG')
            print(f'  [fnOS]   已同步: {target}')


def center_logo(img):
    """按 alpha 包围盒把 logo 居中到原画布，避免源图左偏导致图标偏心。"""
    from PIL import Image

    bbox = img.getchannel('A').getbbox()
    if not bbox:
        return img
    cropped = img.crop(bbox)
    out = Image.new('RGBA', img.size, (0, 0, 0, 0))
    out.alpha_composite(
        cropped,
        ((img.width - cropped.width) // 2, (img.height - cropped.height) // 2),
    )
    return out


def generate_tray_template(img, output_paths, size=TRAY_TEMPLATE_SIZE):
    """生成 macOS 单色模板托盘图标（纯黑 + 原 alpha），自动适配深浅色菜单栏。"""
    from PIL import Image

    resample = _get_resample()
    bbox = img.getchannel('A').getbbox()
    if not bbox:
        raise ValueError('logo alpha bbox is empty')
    cropped = img.crop(bbox)
    inner = max(1, size - 2)
    scale = min(float(inner) / cropped.width, float(inner) / cropped.height)
    nw = max(1, int(round(cropped.width * scale)))
    nh = max(1, int(round(cropped.height * scale)))
    alpha = cropped.getchannel('A').resize((nw, nh), resample)
    canvas = Image.new('RGBA', (size, size), (0, 0, 0, 0))
    glyph = Image.new('RGBA', (nw, nh), (0, 0, 0, 255))
    glyph.putalpha(alpha)
    canvas.alpha_composite(glyph, ((size - nw) // 2, (size - nh) // 2))
    for path in output_paths:
        path = Path(path)
        path.parent.mkdir(parents=True, exist_ok=True)
        canvas.save(str(path), format='PNG')
        print(f'  [macOS]  tray template 已生成: {path}  ({size}x{size})')


def generate_tauri_icons(img, icon_dir, resample):
    icon_dir = Path(icon_dir)
    icon_dir.mkdir(parents=True, exist_ok=True)
    for size, name in [(32, '32x32.png'), (128, '128x128.png'), (256, '128x128@2x.png')]:
        resized = img.resize((size, size), resample)
        if resized.mode != 'RGBA':
            resized = resized.convert('RGBA')
        resized.save(str(icon_dir / name), format='PNG')
    generate_ico(img, icon_dir / 'icon.ico')
    generate_icns(img, icon_dir / 'icon.icns')


def main():
    if not SOURCE_LOGO.exists():
        print(f'错误: 源图标不存在: {SOURCE_LOGO}')
        sys.exit(1)

    Image = ensure_pillow()

    img = Image.open(str(SOURCE_LOGO))
    if img.mode != 'RGBA':
        img = img.convert('RGBA')
    print(f'源图标: {SOURCE_LOGO}  ({img.size[0]}x{img.size[1]})')

    centered = center_logo(img)
    generate_ico(centered, ASSETS_DIR / 'icon.ico')
    generate_icns(centered, ASSETS_DIR / 'icon.icns')
    generate_png(centered, ASSETS_DIR / 'icon.png')
    generate_tauri_icons(centered, TAURI_ICONS_DIR, _get_resample())
    generate_tray_template(
        centered,
        [ASSETS_DIR / 'tray_icon.png', TAURI_ICONS_DIR / 'tray_icon.png'],
    )
    generate_fnos_icon(img, ASSETS_DIR / 'icon_fnos.png', FNOS_TARGETS)
    generate_svg(ASSETS_DIR / 'icon.svg')

    print('\n全部图标生成完成!')


if __name__ == '__main__':
    main()