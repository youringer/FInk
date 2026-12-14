# -*- coding: utf-8 -*-
"""枫墨 FInk 应用图标生成器（纯 Pillow，无需外部渲染器）

设计：深墨对角渐变圆角底
      + 一支斜置的银色笔（笔尖压住墨迹）
      + 一道上扬的朱砂墨迹（起笔墨点、带高光）
      + 右下角一片枫叶
      直观表达「枫墨」与「屏幕书写」。

输出：fink-icon.svg / fink-icon-512.png / fink-*.png / fink.ico(7 尺寸)
      并同步一份到 web/assets/（官网部署目录）。
"""
import math
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "assets"
ASSETS.mkdir(exist_ok=True)

S = 4          # 超采样倍数
BASE = 512     # 设计分辨率

BG_TOP = (43, 51, 66)
BG_MID = (30, 37, 49)
BG_BOT = (21, 26, 35)
INK_DARK = (142, 43, 34)
INK_MID = (209, 68, 48)
INK_LIGHT = (232, 96, 63)
INK_HILITE = (240, 138, 107)
NIB_LIGHT = (242, 245, 249)
NIB_DARK = (154, 167, 184)
ACCENT = (192, 57, 43)


def lerp(a, b, t):
    return tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(3))


def gradient_bg(size):
    """对角渐变：先做垂直渐变再旋转 45°。"""
    diag = int(size * 1.42)
    g = Image.new("RGB", (diag, diag))
    d = ImageDraw.Draw(g)
    for y in range(diag):
        t = y / max(1, diag - 1)
        c = lerp(BG_TOP, BG_MID, t / 0.55) if t < 0.55 else lerp(BG_MID, BG_BOT, (t - 0.55) / 0.45)
        d.line([(0, y), (diag, y)], fill=c)
    g = g.rotate(-45, resample=Image.BICUBIC, expand=False)
    left = (diag - size) // 2
    return g.crop((left, left, left + size, left + size))


def bezier(p0, p1, p2, p3, n=90):
    pts = []
    for i in range(n + 1):
        t = i / n
        u = 1 - t
        pts.append((u**3*p0[0] + 3*u*u*t*p1[0] + 3*u*t*t*p2[0] + t**3*p3[0],
                    u**3*p0[1] + 3*u*u*t*p1[1] + 3*u*t*t*p2[1] + t**3*p3[1]))
    return pts


def rot(pts, deg, cx, cy):
    r = math.radians(deg)
    ca, sa = math.cos(r), math.sin(r)
    return [((x-cx)*ca - (y-cy)*sa + cx, (x-cx)*sa + (y-cy)*ca + cy) for x, y in pts]


def ink_path():
    seg1 = bezier((96, 372), (140, 300), (168, 236), (214, 208))
    seg2 = bezier((214, 208), (252, 186), (276, 214), (306, 196))
    seg3 = bezier((306, 196), (344, 172), (356, 128), (386, 112))
    return seg1 + seg2[1:] + seg3[1:]


def build():
    C = BASE * S
    img = gradient_bg(C).convert("RGBA")

    mask = Image.new("L", (C, C), 0)
    ImageDraw.Draw(mask).rounded_rectangle(
        [16*S, 16*S, (BASE-16)*S, (BASE-16)*S], radius=108*S, fill=255)
    img.putalpha(mask)

    path = [(x * S, y * S) for x, y in ink_path()]

    # 辉光
    glow = Image.new("RGBA", (C, C), (0, 0, 0, 0))
    ImageDraw.Draw(glow).line(path, fill=INK_MID + (150,), width=30*S, joint="curve")
    img = Image.alpha_composite(img, glow.filter(ImageFilter.GaussianBlur(9*S)))

    # 墨迹主体（沿路径渐变）
    ink_layer = Image.new("RGBA", (C, C), (0, 0, 0, 0))
    idr = ImageDraw.Draw(ink_layer)
    for i in range(len(path) - 1):
        t = i / max(1, len(path) - 2)
        c = lerp(INK_DARK, INK_MID, t/0.5) if t < 0.5 else lerp(INK_MID, INK_LIGHT, (t-0.5)/0.5)
        idr.line([path[i], path[i+1]], fill=c + (235,), width=30*S)
    for p in path:
        idr.ellipse([p[0]-15*S, p[1]-15*S, p[0]+15*S, p[1]+15*S], fill=INK_LIGHT + (235,))
    img = Image.alpha_composite(img, ink_layer)

    # 高光
    hl = Image.new("RGBA", (C, C), (0, 0, 0, 0))
    ImageDraw.Draw(hl).line(path, fill=INK_HILITE + (115,), width=7*S, joint="curve")
    img = Image.alpha_composite(img, hl)

    d = ImageDraw.Draw(img)
    d.ellipse([96*S-13*S, 372*S-13*S, 96*S+13*S, 372*S+13*S], fill=INK_MID + (200,))

    # 笔身：笔尖精确落在墨迹起点(96,372)，笔杆朝右上延伸（像刚落下的一笔）
    pen = Image.new("RGBA", (C, C), (0, 0, 0, 0))
    pd = ImageDraw.Draw(pen)
    TIPX, TIPY = 300.0, 318.0          # 笔尖（未平移）
    DX, DY = 104.0 - TIPX, 330.0 - TIPY  # 平移量：把笔尖挪到墨迹起点
    def penpts(pts):
        return [((x + DX) * S, (y + DY) * S) for x, y in rot(pts, 56, TIPX, TIPY)]
    body = penpts([(300,176),(318,204),(318,258),(300,278),(282,258),(282,204)])
    pd.polygon(body, fill=NIB_LIGHT + (255,))
    pd.polygon(penpts([(300,176),(318,204),(318,258),(300,278)]), fill=(255,255,255,72))
    pd.polygon(penpts([(282,258),(318,258),(318,282),(282,282)]), fill=ACCENT + (255,))
    pd.polygon(penpts([(300,278),(313,300),(300,320),(287,300)]), fill=(236,240,246,255))
    pd.polygon(penpts([(300,300),(313,300),(300,320)]), fill=(141,153,168,255))
    img = Image.alpha_composite(img, pen)

    # 枫叶
    leaf = Image.new("RGBA", (C, C), (0, 0, 0, 0))
    ld = ImageDraw.Draw(leaf)
    shape = rot([(0,-56),(16,-17),(51,-22),(29,7),(41,41),(5,27),(-32,44),(-19,7),(-44,-20),(-13,-15)],
                -16, 0, 0)
    shape = [(x+356, y+380) for x, y in shape]
    ld.polygon([(x*S, y*S) for x, y in shape], fill=ACCENT + (242,))
    vein = rot([(0,-56),(0,27)], -16, 0, 0)
    vein = [(x+356, y+380) for x, y in vein]
    ld.line([(x*S, y*S) for x, y in vein], fill=INK_DARK + (180,), width=6*S)
    img = Image.alpha_composite(img, leaf)

    # 内描边
    edge = Image.new("RGBA", (C, C), (0, 0, 0, 0))
    ImageDraw.Draw(edge).rounded_rectangle(
        [16.75*S, 16.75*S, (BASE-16.75)*S, (BASE-16.75)*S],
        radius=107*S, outline=(255,255,255,26), width=2*S)
    img = Image.alpha_composite(img, edge)

    return img.resize((BASE, BASE), Image.Resampling.LANCZOS)


SVG = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="512" height="512" role="img" aria-label="枫墨 FInk">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#2b3342"/><stop offset="0.55" stop-color="#1e2531"/><stop offset="1" stop-color="#151a23"/>
    </linearGradient>
    <linearGradient id="ink" x1="0.08" y1="0.9" x2="0.92" y2="0.1">
      <stop offset="0" stop-color="#8e2b22"/><stop offset="0.4" stop-color="#d14430"/><stop offset="1" stop-color="#e8603f"/>
    </linearGradient>
    <linearGradient id="nib" x1="0" y1="1" x2="1" y2="0">
      <stop offset="0" stop-color="#f2f5f9"/><stop offset="1" stop-color="#9aa7b8"/>
    </linearGradient>
    <filter id="glow" x="-30%" y="-30%" width="160%" height="160%">
      <feGaussianBlur stdDeviation="9" result="b"/><feMerge><feMergeNode in="b"/><feMergeNode in="SourceGraphic"/></feMerge>
    </filter>
  </defs>
  <rect x="16" y="16" width="480" height="480" rx="108" fill="url(#bg)"/>
  <rect x="16.75" y="16.75" width="478.5" height="478.5" rx="107.25" fill="none" stroke="#ffffff" stroke-opacity="0.10" stroke-width="1.5"/>
  <path d="M96 372 C 140 300, 168 236, 214 208 C 252 186, 276 214, 306 196 C 344 172, 356 128, 386 112"
        fill="none" stroke="url(#ink)" stroke-width="30" stroke-linecap="round" filter="url(#glow)" opacity="0.92"/>
  <path d="M96 372 C 140 300, 168 236, 214 208 C 252 186, 276 214, 306 196 C 344 172, 356 128, 386 112"
        fill="none" stroke="#f08a6b" stroke-width="7" stroke-linecap="round" opacity="0.45"/>
  <g transform="rotate(56 300 318) translate(-196 12)">
    <path d="M300 176 L318 204 L318 258 L300 278 L282 258 L282 204 Z" fill="url(#nib)"/>
    <path d="M300 176 L318 204 L318 258 L300 278 Z" fill="#ffffff" opacity="0.28"/>
    <rect x="282" y="258" width="36" height="24" rx="5" fill="#c0392b"/>
    <path d="M300 278 L313 300 L300 320 L287 300 Z" fill="#ecf0f6"/>
    <path d="M300 300 L313 300 L300 320 Z" fill="#8d99a8"/>
  </g>
  <circle cx="96" cy="372" r="13" fill="#d14430" opacity="0.8"/>
  <g transform="translate(356 380) rotate(-16)">
    <path d="M0 -56 L16 -17 L51 -22 L29 7 L41 41 L5 27 L-32 44 L-19 7 L-44 -20 L-13 -15 Z" fill="#c0392b"/>
    <path d="M0 -56 L0 27" stroke="#8e2b22" stroke-width="6" stroke-linecap="round" opacity="0.7"/>
  </g>
</svg>
"""


def main():
    master = build()
    master.save(ASSETS / "fink-icon-512.png")

    sizes = [16, 24, 32, 48, 64, 128, 256]
    for s in sizes:
        master.resize((s, s), Image.Resampling.LANCZOS).save(ASSETS / f"fink-{s}.png")
    master.resize((256, 256), Image.Resampling.LANCZOS).save(
        ASSETS / "fink.ico", format="ICO", sizes=[(s, s) for s in sizes])

    (ASSETS / "fink-icon.svg").write_text(SVG, encoding="utf-8")

    # 同步到官网资源目录
    web_assets = ROOT / "web" / "assets"
    web_assets.mkdir(parents=True, exist_ok=True)
    for name in ["fink-icon.svg", "fink-icon-512.png", "fink.ico"]:
        (web_assets / name).write_bytes((ASSETS / name).read_bytes())
    master.resize((256, 256), Image.Resampling.LANCZOS).save(web_assets / "fink-icon-256.png")
    master.resize((32, 32), Image.Resampling.LANCZOS).save(web_assets / "fink-icon-32.png")

    print("图标已生成：")
    for p in [ASSETS / "fink-icon.svg", ASSETS / "fink-icon-512.png", ASSETS / "fink.ico"]:
        print("  ", p, p.stat().st_size, "bytes")


if __name__ == "__main__":
    main()
