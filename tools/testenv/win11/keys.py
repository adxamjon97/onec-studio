#!/usr/bin/env python3
"""Клавиши в виртуальную Windows через монитор QEMU (без VNC): keys.py key <комбинация>… | keys.py type <текст>
Раскладка в Windows должна быть английской (текст набирается сканкодами)."""
import socket, subprocess, sys, time

SHIFT = {'!': '1', '@': '2', '#': '3', '$': '4', '%': '5', '^': '6', '&': '7', '*': '8', '(': '9', ')': '0',
         '_': 'minus', '+': 'equal', ':': 'semicolon', '"': 'apostrophe', '<': 'comma', '>': 'dot', '?': 'slash',
         '|': 'backslash', '{': 'bracket_left', '}': 'bracket_right', '~': 'grave_accent'}
PLAIN = {' ': 'spc', '-': 'minus', '=': 'equal', ';': 'semicolon', "'": 'apostrophe', ',': 'comma', '.': 'dot',
         '/': 'slash', '\\': 'backslash', '[': 'bracket_left', ']': 'bracket_right', '`': 'grave_accent', '\n': 'ret'}

def key_of(c):
    if c.isascii() and c.isalnum():
        return f'shift-{c.lower()}' if c.isupper() else c
    if c in SHIFT:
        return 'shift-' + SHIFT[c]
    return PLAIN[c]

def send(keys):
    cmds = ''.join(f'sendkey {k}\n' for k in keys)
    py = ("import socket,sys,time;s=socket.socket(socket.AF_UNIX);s.connect('/run/shm/monitor.sock');"
          "[ (s.send((l+'\\n').encode()), time.sleep(0.06)) for l in sys.stdin.read().splitlines() ];time.sleep(0.3)")
    subprocess.run(['docker', 'exec', '-i', 'studio-win11', 'python3', '-c', py], input=cmds.encode(), check=True)

if __name__ == '__main__':
    mode, rest = sys.argv[1], sys.argv[2:]
    send(rest if mode == 'key' else [key_of(c) for c in ' '.join(rest)])
