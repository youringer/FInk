# -*- coding: utf-8 -*-
"""枫墨 FInk 打包脚本（产物全部落在 E 盘）
用法: python scripts/package.py 1.3.4
生成绿色版 zip；若本机装有 Inno Setup 6 则额外调用 ISCC 生成 Setup.exe。
"""
import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
VERSION = sys.argv[1] if len(sys.argv) > 1 else "1.3.4"
RELEASE_PROFILE = "--release" in sys.argv
PROFILE = "release" if RELEASE_PROFILE else "debug"

exe = ROOT / "target" / PROFILE / "fink-app.exe"
if not exe.exists():
    sys.exit(f"未找到 exe（profile={PROFILE}），请先构建: {exe}")

stage = ROOT / "dist" / f"FInk-{VERSION}-x64"
packages = ROOT / "packages"
stage.mkdir(parents=True, exist_ok=True)
packages.mkdir(parents=True, exist_ok=True)

shutil.copy2(exe, stage / "FInk.exe")
shutil.copy2(ROOT / "assets" / "fink.ico", stage / "fink.ico")
shutil.copy2(ROOT / "README.md", stage / "README.md")
license_file = ROOT / "LICENSE"
if license_file.exists():
    shutil.copy2(license_file, stage / "LICENSE")
(stage / "saves").mkdir(exist_ok=True)
(stage / "screenshots").mkdir(exist_ok=True)

(stage / "使用说明.txt").write_text(
    f"枫墨 FInk {VERSION}\n"
    "====================\n"
    "双击 FInk.exe 启动。数据保存在本目录 saves\\ 与 screenshots\\，不写入系统盘。\n\n"
    "- 墨迹存档: saves\\current.fink.json\n"
    "- 截图: screenshots\\\n"
    "- 设置: settings.json（首次保存设置后生成）\n\n"
    "仓库: https://github.com/youringer/FInk\n",
    encoding="utf-8",
)

zip_path = packages / f"FInk-{VERSION}-x64.zip"
if zip_path.exists():
    zip_path.unlink()
shutil.make_archive(str(zip_path.with_suffix("")), "zip", root_dir=stage.parent, base_dir=stage.name)
print(f"绿色版已生成: {zip_path} ({zip_path.stat().st_size} bytes)")

def _find_iscc():
    """查找 Inno Setup 6 编译器：常见路径 + 注册表 InstallLocation。"""
    candidates = [
        Path(os.environ.get("ProgramFiles(x86)", "C:/Program Files (x86)")) / "Inno Setup 6" / "ISCC.exe",
        Path(os.environ.get("ProgramFiles", "C:/Program Files")) / "Inno Setup 6" / "ISCC.exe",
        Path("D:/Program Files (x86)/Inno Setup 6/ISCC.exe"),
        Path("D:/Program Files/Inno Setup 6/ISCC.exe"),
        Path(os.environ.get("LOCALAPPDATA", "")) / "Programs" / "Inno Setup 6" / "ISCC.exe",
    ]
    # 注册表卸载项里记录真实 InstallLocation（可能装在非标准盘）
    try:
        import winreg
        for hive in (winreg.HKEY_LOCAL_MACHINE, winreg.HKEY_CURRENT_USER):
            for sub in (r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
                        r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"):
                try:
                    key = winreg.OpenKey(hive, sub)
                except OSError:
                    continue
                i = 0
                while True:
                    try:
                        name = winreg.EnumKey(key, i)
                    except OSError:
                        break
                    i += 1
                    try:
                        child = winreg.OpenKey(key, name)
                        display, _ = winreg.QueryValueEx(child, "DisplayName")
                        if "Inno Setup" in str(display):
                            loc, _ = winreg.QueryValueEx(child, "InstallLocation")
                            if loc:
                                candidates.append(Path(loc) / "ISCC.exe")
                    except OSError:
                        pass
    except ImportError:
        pass
    for c in candidates:
        if c.exists():
            return c
    return None

iscc = _find_iscc()

if iscc:
    iss = ROOT / "installer" / "FInk.iss"
    if iss.exists():
        res = subprocess.run([str(iscc), f"/DMyVersion={VERSION}", str(iss)])
        if res.returncode != 0:
            sys.exit(f"Inno Setup 编译失败（返回码 {res.returncode}）")
        print("安装包已生成")
else:
    print("本机无 Inno Setup 6，跳过 Setup.exe（绿色版可用）")

print("\npackages 目录:")
for p in sorted(packages.iterdir()):
    print(f"  {p.name}  {p.stat().st_size} bytes")
