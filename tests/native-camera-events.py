#!/usr/bin/env python3
"""Explicit native loopback lifecycle probe; synthetic black frames only.

Run with --native. Requires the installed loopback module/utilities and existing
noninteractive sudo policy. Does not open physical RGB/IR devices or save video.
"""
import ctypes
import errno
import fcntl
import json
import os
from pathlib import Path
import select
import subprocess
import sys
import tempfile
import time

CLIENT_USAGE = 0x10E00001  # private v4l2loopback 0.15.4 ABI, not generic V4L2


class Event(ctypes.Structure):
    _fields_ = [('type', ctypes.c_uint32), ('data', ctypes.c_uint64 * 8),
                ('pending', ctypes.c_uint32), ('sequence', ctypes.c_uint32),
                ('timestamp', ctypes.c_long * 2), ('id', ctypes.c_uint32),
                ('reserved', ctypes.c_uint32 * 8)]


def run():
    assert ctypes.sizeof(Event) == 136, 'probe requires the verified x86_64 ABI'
    sudo = ['sudo', '-n']
    introduced = not Path('/sys/module/v4l2loopback').exists()
    if introduced:
        subprocess.run(sudo + ['modprobe', 'v4l2loopback', 'devices=0'], check=True)
    node = fd = writer = reader = None
    proof = dict(kind='synthetic black virtual frames; physical cameras unopened', counts=[])
    with tempfile.TemporaryFile(mode='w+') as writerlog, tempfile.TemporaryFile(mode='w+') as readerlog:
        try:
            label = f'Blueprint camera probe {os.getpid()}'
            result = subprocess.run(sudo + ['v4l2loopback-ctl', 'add', '-n', label, '-x', '1'],
                                    text=True, capture_output=True, check=True)
            node = Path(result.stdout.strip())
            assert str(node).startswith('/dev/video') and node.is_char_device(), result.stdout
            assert (Path('/sys/class/video4linux') / node.name / 'name').read_text().strip() == label
            subprocess.run(sudo + ['v4l2loopback-ctl', 'set-caps', str(node), 'YU12:640x480@15'],
                           text=True, capture_output=True, check=True)
            for _ in range(30):
                if os.access(node, os.R_OK | os.W_OK):
                    break
                time.sleep(.1)
            fd = os.open(node, os.O_RDWR | os.O_NONBLOCK)
            subscription = (ctypes.c_uint32 * 8)(CLIENT_USAGE, 0, 1, 0, 0, 0, 0, 0)
            fcntl.ioctl(fd, 0x4020565A, subscription)  # VIDIOC_SUBSCRIBE_EVENT
            poller = select.poll()
            poller.register(fd, select.POLLPRI)

            def drain(timeout=0):
                if not poller.poll(timeout):
                    return
                while True:
                    event = Event()
                    try:
                        fcntl.ioctl(fd, 0x80885659, event)  # VIDIOC_DQEVENT
                    except OSError as exc:
                        # Native nonblocking v4l2_event_dequeue returns ENOENT
                        # when its queue is empty, not a missing device.
                        if exc.errno in (errno.ENOENT, errno.EAGAIN):
                            break
                        raise
                    if event.type == CLIENT_USAGE:
                        proof['counts'].append(int(event.data[0] & 0xFFFFFFFF))

            drain(1000)
            assert proof['counts'] == [0], proof
            writer = subprocess.Popen(
                ['ffmpeg', '-nostdin', '-hide_banner', '-loglevel', 'error', '-re',
                 '-f', 'lavfi', '-i', 'color=c=black:s=640x480:r=15',
                 '-pix_fmt', 'yuv420p', '-f', 'v4l2', str(node)],
                stdout=subprocess.DEVNULL, stderr=writerlog)
            time.sleep(.5)
            if writer.poll() is not None:
                writerlog.seek(0)
                raise RuntimeError(writerlog.read())
            drain()
            assert proof['counts'] == [0], proof
            reader = subprocess.Popen(
                ['ffmpeg', '-nostdin', '-hide_banner', '-loglevel', 'error', '-f', 'v4l2',
                 '-framerate', '15', '-video_size', '640x480', '-input_format', 'yuv420p',
                 '-i', str(node), '-frames:v', '5', '-f', 'null', '-'],
                stdout=subprocess.DEVNULL, stderr=readerlog)
            deadline = time.monotonic() + 8
            while time.monotonic() < deadline:
                drain(100)
                if reader.poll() is not None:
                    break
            readerlog.seek(0)
            assert reader.poll() == 0, readerlog.read()
            drain(500)
            assert 1 in proof['counts'] and proof['counts'][-1] == 0, proof
            proof['client_usage_events'] = 'PASS'
        finally:
            for child in (reader, writer):
                if child and child.poll() is None:
                    child.terminate()
                    child.wait(timeout=3)
            if fd is not None:
                os.close(fd)
            if node is not None:
                subprocess.run(sudo + ['v4l2loopback-ctl', 'delete', str(node)],
                               text=True, capture_output=True, check=True)
            if introduced:
                subprocess.run(sudo + ['modprobe', '-r', 'v4l2loopback'], check=True)
            proof['cleanup'] = 'owned device removed; introduced module unloaded'
    print(json.dumps(proof, indent=2))


if __name__ == '__main__':
    if sys.argv[1:] != ['--native']:
        sys.exit('Usage: python tests/native-camera-events.py --native')
    run()
