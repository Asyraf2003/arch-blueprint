#!/usr/bin/env python3
"""Read-only full RandR LUT hashes; no gamma or display setting is written."""
import ctypes as C
import hashlib
import json


class Resources(C.Structure):
    _fields_ = [('timestamp', C.c_ulong), ('configTimestamp', C.c_ulong),
                ('ncrtc', C.c_int), ('crtcs', C.POINTER(C.c_ulong)),
                ('noutput', C.c_int), ('outputs', C.POINTER(C.c_ulong)),
                ('nmode', C.c_int), ('modes', C.c_void_p)]


class Gamma(C.Structure):
    _fields_ = [('size', C.c_int), ('red', C.POINTER(C.c_ushort)),
                ('green', C.POINTER(C.c_ushort)), ('blue', C.POINTER(C.c_ushort))]


def capture():
    x = C.CDLL('libX11.so.6')
    r = C.CDLL('libXrandr.so.2')
    x.XOpenDisplay.argtypes, x.XOpenDisplay.restype = [C.c_char_p], C.c_void_p
    x.XDefaultRootWindow.argtypes, x.XDefaultRootWindow.restype = [C.c_void_p], C.c_ulong
    x.XCloseDisplay.argtypes = [C.c_void_p]
    r.XRRGetScreenResourcesCurrent.argtypes = [C.c_void_p, C.c_ulong]
    r.XRRGetScreenResourcesCurrent.restype = C.POINTER(Resources)
    r.XRRGetCrtcGamma.argtypes = [C.c_void_p, C.c_ulong]
    r.XRRGetCrtcGamma.restype = C.POINTER(Gamma)
    r.XRRFreeGamma.argtypes = [C.POINTER(Gamma)]
    r.XRRFreeScreenResources.argtypes = [C.POINTER(Resources)]
    display = x.XOpenDisplay(None)
    if not display:
        raise RuntimeError('UNAVAILABLE: X11 display cannot be opened')
    resources = None
    try:
        resources = r.XRRGetScreenResourcesCurrent(display, x.XDefaultRootWindow(display))
        if not resources:
            raise RuntimeError('UNAVAILABLE: RandR resources unavailable')
        result = {}
        for crtc in resources.contents.crtcs[:resources.contents.ncrtc]:
            gamma = r.XRRGetCrtcGamma(display, crtc)
            if not gamma:
                raise RuntimeError(f'UNAVAILABLE: CRTC {crtc} gamma unreadable')
            try:
                ramp = gamma.contents
                data = b''.join(C.string_at(channel, ramp.size * C.sizeof(C.c_ushort))
                                for channel in (ramp.red, ramp.green, ramp.blue))
                result[str(crtc)] = dict(size=ramp.size, sha256=hashlib.sha256(data).hexdigest())
            finally:
                r.XRRFreeGamma(gamma)
        return result
    finally:
        if resources:
            r.XRRFreeScreenResources(resources)
        x.XCloseDisplay(display)


if __name__ == '__main__':
    print(json.dumps(capture(), sort_keys=True))
