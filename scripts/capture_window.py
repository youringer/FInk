# -*- coding: utf-8 -*-
"""PrintWindow 抓指定进程窗口（不依赖桌面合成），保存 PNG"""
import ctypes, sys, subprocess
from ctypes import wintypes
from PIL import Image

u = ctypes.windll.user32; g = ctypes.windll.gdi32; k = ctypes.windll.kernel32

class PE(ctypes.Structure):
    _fields_ = [('dwSize', wintypes.DWORD), ('cntUsage', wintypes.DWORD),
        ('th32ProcessID', wintypes.DWORD), ('th32DefaultHeapID', ctypes.POINTER(ctypes.c_ulong)),
        ('th32ModuleID', wintypes.DWORD), ('cntThreads', wintypes.DWORD),
        ('th32ParentProcessID', wintypes.DWORD), ('pcPriClassBase', ctypes.c_long),
        ('dwFlags', wintypes.DWORD), ('szExeFile', ctypes.c_char * 260)]
class BITMAPINFOHEADER(ctypes.Structure):
    _fields_ = [('biSize', wintypes.DWORD), ('biWidth', wintypes.LONG), ('biHeight', wintypes.LONG),
        ('biPlanes', wintypes.WORD), ('biBitCount', wintypes.WORD), ('biCompression', wintypes.DWORD),
        ('biSizeImage', wintypes.DWORD), ('biXPelsPerMeter', wintypes.LONG),
        ('biYPelsPerMeter', wintypes.LONG), ('biClrUsed', wintypes.DWORD), ('biClrImportant', wintypes.DWORD)]
class BITMAPINFO(ctypes.Structure):
    _fields_ = [('bmiHeader', BITMAPINFOHEADER), ('bmiColors', wintypes.DWORD * 3)]

def find_fink_window():
    snap = k.CreateToolhelp32Snapshot(0x2, 0); pe = PE(); pe.dwSize = ctypes.sizeof(PE); pids = []
    if k.Process32First(snap, ctypes.byref(pe)):
        while True:
            if b'fink-app' in pe.szExeFile.lower(): pids.append(pe.th32ProcessID)
            if not k.Process32Next(snap, ctypes.byref(pe)): break
    found = []
    EP = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def cb(h, l):
        p = wintypes.DWORD(); u.GetWindowThreadProcessId(h, ctypes.byref(p))
        if p.value in pids and u.IsWindowVisible(h):
            r = wintypes.RECT(); u.GetWindowRect(h, ctypes.byref(r))
            if (r.right-r.left) > 60 and (r.bottom-r.top) > 60: found.append((h, r.right-r.left, r.bottom-r.top))
        return True
    u.EnumWindows(EP(cb), 0)
    return found

def capture(hwnd, w, h, path, flags=2):
    hdc = u.GetDC(0); mem = g.CreateCompatibleDC(hdc); bmp = g.CreateCompatibleBitmap(hdc, w, h)
    g.SelectObject(mem, bmp)
    ok = u.PrintWindow(hwnd, mem, flags)
    bi = BITMAPINFO(); bi.bmiHeader.biSize = ctypes.sizeof(BITMAPINFOHEADER)
    bi.bmiHeader.biWidth = w; bi.bmiHeader.biHeight = -h
    bi.bmiHeader.biPlanes = 1; bi.bmiHeader.biBitCount = 32; bi.bmiHeader.biCompression = 0
    buf = ctypes.create_string_buffer(w*h*4)
    g.GetDIBits(mem, bmp, 0, h, buf, ctypes.byref(bi), 0)
    img = Image.frombuffer('RGB', (w, h), buf, 'raw', 'BGRX', 0, 1)
    img.save(path)
    g.DeleteObject(bmp); g.DeleteDC(mem); u.ReleaseDC(0, hdc)
    print(f'PrintWindow ok={ok} saved {path} {w}x{h}')

if __name__ == '__main__':
    found = find_fink_window()
    if not found: sys.exit('no fink window')
    idx = int(sys.argv[2]) if len(sys.argv) > 2 else 0
    if idx >= len(found): sys.exit(f'no window index {idx}, found {len(found)}')
    hwnd, w, h = found[idx]
    out = sys.argv[1] if len(sys.argv) > 1 else 'E:/FInk/tmp/window.png'
    capture(hwnd, w, h, out)
    print(f'window[{idx}] of {len(found)}')
