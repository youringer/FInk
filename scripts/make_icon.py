# -*- coding: utf-8 -*-
"""枫墨 FInk 应用图标生成器（纯 Pillow）

设计：半透明深墨圆角方底 + 朱砂色连笔字
      上半：F 与 i 一笔连写成一个字形（回锋、竖、中横顺势带出 i）
      下半：n 与 k 连笔书写
      整体构成 "Fink" 签名，笔锋起粗收细。

输出：fink-icon.svg / fink-icon-512.png / fink.ico(6 尺寸)
"""
from PIL import Image, ImageDraw
from pathlib import Path
import math

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "assets"
ASSETS.mkdir(exist_ok=True)

INK = (31, 36, 48, 208)        # 半透明墨黑底
CINNABAR = (192, 57, 43, 255)  # 朱砂


def stroke(d, pts, w0, w1, color=CINNABAR):
    """沿连续点列一笔写成：起笔 w0、收笔 w1，圆头线段模拟毛笔连笔。"""
    dense = []
    for i in range(len(pts) - 1):
        ax, ay = pts[i]
        bx, by = pts[i + 1]
        seg = max(2, int(math.hypot(bx - ax, by - ay) / 2))
        for k in range(seg):
            t = k / seg
            dense.append((ax + (bx - ax) * t, ay + (by - ay) * t))
    dense.append(pts[-1])

    n = len(dense)
    for i in range(n - 1):
        t = i / (n - 1)
        w = max((w0 + (w1 - w0) * (t ** 1.5)), 1.0)
        d.line([dense[i], dense[i + 1]], fill=color, width=int(w))
        r = w / 2
        cx, cy = dense[i + 1]
        d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=color)


# Fi 连笔：一笔画成（上横→回锋→竖→中横→顺势上挑连到 i 竖）
FI = [
    (112, 128), (238, 116),   # F 上横，右上扬
    (120, 146), (116, 292),   # 回锋 + F 长竖
    (120, 204), (208, 196),   # F 中横
    (256, 226), (294, 182),   # 连笔过渡，上挑到 i
    (298, 286),               # i 竖，收笔
]
I_DOT = (296, 158)

# nk 连笔（分两笔，避免回描交叉）：n 一笔，k 一笔
NK_N = [
    (116, 326), (116, 424),                       # n 左竖
    (120, 376), (158, 340), (204, 342), (228, 376), (228, 424),  # n 拱 + 右竖
]
NK_K = [
    (266, 306), (266, 424),                       # k 竖
    (272, 372), (336, 314),                       # k 上斜
]
NK_K2 = [
    (274, 372), (348, 420),                       # k 下斜
]


def rounded_icon(size: int) -> Image.Image:
    S = 4
    W = size * S
    img = Image.new("RGBA", (W, W), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)

    r = int(W * 0.22)
    d.rounded_rectangle([0, 0, W - 1, W - 1], radius=r, fill=INK)

    def P(x, y):
        return (W * x / 512.0, W * y / 512.0)

    def L(coords):
        return [P(x, y) for x, y in coords]

    # Fi 一笔
    stroke(d, L(FI), W * 0.031, W * 0.007)
    # i 的点
    dot = P(*I_DOT)
    dr = W * 0.019
    d.ellipse([dot[0]-dr, dot[1]-dr, dot[0]+dr, dot[1]+dr], fill=CINNABAR)
    # nk：n 一笔、k 竖+上斜一笔、下斜一笔
    stroke(d, L(NK_N), W * 0.029, W * 0.007)
    stroke(d, L(NK_K), W * 0.027, W * 0.007)
    stroke(d, L(NK_K2), W * 0.024, W * 0.007)

    return img.resize((size, size), Image.Resampling.LANCZOS)


def main():
    rounded_icon(512).save(ASSETS / "fink-icon-512.png")

    sizes = [16, 32, 48, 64, 128, 256]
    rounded_icon(256).save(ASSETS / "fink.ico", format="ICO",
                           sizes=[(s, s) for s in sizes])

    def path(coords, close=False):
        seg = " ".join(f"{x} {y}" for x, y in coords)
        return f'<path d="M{seg}" fill="none" stroke="#c0392b" stroke-width="26" stroke-linecap="round" stroke-linejoin="round"/>'

    svg = f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="512" height="512">
  <rect x="0" y="0" width="512" height="512" rx="112" fill="#1f2430" fill-opacity="0.82"/>
  {path(FI)}
  <circle cx="{I_DOT[0]}" cy="{I_DOT[1]}" r="15" fill="#c0392b"/>
    {path(NK_N)}
    {path(NK_K)}
    {path(NK_K2)}
</svg>
"""
    (ASSETS / "fink-icon.svg").write_text(svg, encoding="utf-8")

    # 同步一份到官网资源目录（部署的是 web/）
    web_assets = ROOT / "web" / "assets"
    web_assets.mkdir(parents=True, exist_ok=True)
    for name in ["fink-icon.svg", "fink-icon-512.png", "fink.ico"]:
        (web_assets / name).write_bytes((ASSETS / name).read_bytes())

    print("图标已生成：")
    for p in [ASSETS / "fink-icon.svg", ASSETS / "fink-icon-512.png", ASSETS / "fink.ico"]:
        print("  ", p, p.stat().st_size, "bytes")


if __name__ == "__main__":
    main()
