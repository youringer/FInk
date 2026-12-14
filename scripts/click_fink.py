# -*- coding: utf-8 -*-
"""给 FInk 窗口发鼠标点击（测试用），用法: click_fink.py <client_x> <client_y>"""
import ctypes, sys, time
from ctypes import wintypes
u = ctypes.windll.user32; k = ctypes.windll.kernel32

class PE(ctypes.Structure):
    _fields_ = [('dwSize', wintypes.DWORD), ('cntUsage', wintypes.DWORD),
        ('th32ProcessID', wintypes.DWORD), ('th32DefaultHeapID', ctypes.POINTER(ctypes.c_ulong)),
        ('th32ModuleID', wintypes.DWORD), ('cntThreads', wintypes.DWORD),
        ('th32ParentProcessID', wintypes.DWORD), ('pcPriClassBase', ctypes.c_long),
        ('dwFlags', wintypes.DWORD), ('szExeFile', ctypes.c_char * 260)]

snap = k.CreateToolhelp32Snapshot(0x2, 0); pe = PE(); pe.dwSize = ctypes.sizeof(PE); pids = []
if k.Process32First(snap, ctypes.byref(pe)):
    while True:
        if b'fink-app' in pe.szExeFile.lower(): pids.append(pe.th32ProcessID)
        if not k.Process32Next(snap, ctypes.byref(pe)): break
EP = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM); hwnds = []
def cb(h, l):
    p = wintypes.DWORD(); u.GetWindowThreadProcessId(h, ctypes.byref(p))
    if p.value in pids and u.IsWindowVisible(h):
        r = wintypes.RECT(); u.GetWindowRect(h, ctypes.byref(r))
        if r.right-r.left > 60 and r.bottom-r.top > 60: hwnds.append((h, r.right-r.left, r.bottom-r.top))
    return True
u.EnumWindows(EP(cb), 0)
if not hwnds: sys.exit('no fink window')
# 优先选工具栏小窗（宽 < 900 且高 < 200），否则用第一个
toolbars = [w for w in hwnds if w[1] < 900 and w[2] < 200]
h = (toolbars or hwnds)[0][0]
x = int(sys.argv[1]); y = int(sys.argv[2])
u.PostMessageW(h, 0x0201, 1, y << 16 | x)
u.PostMessageW(h, 0x0202, 0, y << 16 | x)
time.sleep(0.5)
print(f'clicked client ({x},{y}) on {hex(h)}')
