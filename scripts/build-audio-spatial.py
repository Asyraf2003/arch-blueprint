#!/usr/bin/env python3
"""Adapt the installed MIT KEMAR HRTF to EasyEffects true-stereo IR format."""
import argparse
import array
import ctypes as C
import hashlib
import json
import math
from pathlib import Path
import struct
import sys

def build(source,destination):
    lib=C.CDLL('libmysofa.so.1')
    lib.mysofa_open.argtypes=[C.c_char_p,C.c_float,C.POINTER(C.c_int),C.POINTER(C.c_int)]
    lib.mysofa_open.restype=C.c_void_p
    lib.mysofa_getfilter_float.argtypes=[C.c_void_p,*([C.c_float]*3),*([C.POINTER(C.c_float)]*4)]
    lib.mysofa_close.argtypes=[C.c_void_p]
    length=C.c_int();error=C.c_int()
    handle=lib.mysofa_open(str(source).encode(),48000,C.byref(length),C.byref(error))
    if not handle or error.value:raise RuntimeError('libmysofa could not load the installed dataset')
    filters=[];delays=[]
    try:
        for angle in (30,-30):
            left=(C.c_float*length.value)();right=(C.c_float*length.value)();dl=C.c_float();dr=C.c_float()
            lib.mysofa_getfilter_float(handle,math.cos(math.radians(angle)),math.sin(math.radians(angle)),0,
                                      left,right,C.byref(dl),C.byref(dr))
            filters.extend([list(left),list(right)]);delays.extend([dl.value,dr.value])
    finally:lib.mysofa_close(handle)
    # MIT KEMAR stores its ear timing in the measured impulse. Refuse a new
    # dataset with additional delays instead of silently dropping those delays.
    if any(abs(d)>1e-8 for d in delays):raise RuntimeError('dataset exposes separate delays; review conversion')
    if not all(math.isfinite(v) for f in filters for v in f):raise RuntimeError('invalid HRTF samples')
    # EasyEffects four-channel order is LL, LR, RL, RR. These are measured
    # transfer paths from left/right virtual speakers to both ears.
    samples=array.array('f',(filters[c][i] for i in range(length.value) for c in range(4)))
    if sys.byteorder!='little':samples.byteswap()
    data=samples.tobytes()
    wav=struct.pack('<4sI4s4sIHHIIHH4sI',b'RIFF',36+len(data),b'WAVE',b'fmt ',16,3,4,48000,
                    48000*16,16,32,b'data',len(data))+data
    destination.parent.mkdir(parents=True,exist_ok=True);destination.write_bytes(wav)
    return {'dataset':str(source),'source_sha256':hashlib.sha256(source.read_bytes()).hexdigest(),
            'directions_degrees':[30,-30],'rate':48000,'frames':length.value,'channels':['LL','LR','RL','RR'],
            'extra_delays_seconds':delays,'output_sha256':hashlib.sha256(wav).hexdigest(),
            'personalized':False,'reference':'https://github.com/hoene/libmysofa/tree/main/share'}

if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source',type=Path,default=Path('/usr/share/libmysofa/MIT_KEMAR_normal_pinna.sofa'))
    parser.add_argument('--output',type=Path,required=True)
    args=parser.parse_args();result=build(args.source,args.output)
    args.output.with_suffix('.json').write_text(json.dumps(result,indent=2)+'\n')
    print('SPATIAL_IR=PASS; standard KEMAR, no personalized EQ')
