#!/usr/bin/env python3
"""Read-only, version-pinned examination of the operator's ASUS capture.

No ASUS executable is run or redistributed. RVAs below apply only to the exact
1.0.21.0 executable identified by the preserved capture's SHA256SUMS.txt.
"""
import argparse
import configparser
import hashlib
import json
from pathlib import Path
import struct


SHIFTER_SHA256 = '017ecf78ea961946df4c90c12a3f2a28ae8c714c1e0454f8175823e1e09efb60'


class EvidenceError(ValueError):
    pass


class PE:
    def __init__(self, data):
        self.data = data
        if data[:2] != b'MZ':
            raise EvidenceError('Not a PE executable')
        pe = struct.unpack_from('<I', data, 0x3c)[0]
        if data[pe:pe + 4] != b'PE\0\0':
            raise EvidenceError('Invalid PE header')
        optional = pe + 24
        if struct.unpack_from('<H', data, optional)[0] != 0x20b:
            raise EvidenceError('Expected PE32+')
        self.base = struct.unpack_from('<Q', data, optional + 24)[0]
        count = struct.unpack_from('<H', data, pe + 6)[0]
        table = optional + struct.unpack_from('<H', data, pe + 20)[0]
        self.sections = []
        for index in range(count):
            offset = table + index * 40
            size, rva, raw_size, raw = struct.unpack_from('<IIII', data, offset + 8)
            self.sections.append((rva, size, raw, raw_size))
        self.imports = {}
        imports_rva, _ = struct.unpack_from('<II', data, optional + 112 + 8)
        descriptor = imports_rva
        while True:
            lookup, _, _, name, iat = struct.unpack('<IIIII', self.read(descriptor, 20))
            if not any((lookup, name, iat)):
                break
            index = 0
            while True:
                entry = struct.unpack('<Q', self.read((lookup or iat) + 8 * index, 8))[0]
                if not entry:
                    break
                if not entry & (1 << 63):
                    self.imports[iat + index * 8] = self.cstring(entry + 2)
                index += 1
            descriptor += 20

    def read(self, rva, length):
        for start, _, raw, raw_size in self.sections:
            if start <= rva and rva + length <= start + raw_size:
                result = self.data[raw + rva - start:raw + rva - start + length]
                if len(result) == length:
                    return result
        raise EvidenceError(f'RVA 0x{rva:x} is outside captured bytes')

    def cstring(self, rva):
        result = bytearray()
        for index in range(256):
            byte = self.read(rva + index, 1)
            if byte == b'\0':
                return result.decode('ascii')
            result.extend(byte)
        raise EvidenceError('Unterminated import name')

    def expect(self, rva, hex_bytes):
        expected = bytes.fromhex(hex_bytes)
        if self.read(rva, len(expected)) != expected:
            raise EvidenceError(f'Instruction anchor differs at RVA 0x{rva:x}')

    def rip_target(self, rva, displacement_offset, instruction_size):
        displacement = struct.unpack('<i', self.read(rva + displacement_offset, 4))[0]
        return rva + instruction_size + displacement

    def expect_import(self, rva, name):
        self.expect(rva, 'ff15')
        target = self.rip_target(rva, 2, 6)
        if self.imports.get(target) != name:
            raise EvidenceError(f'Call at RVA 0x{rva:x} does not resolve to {name}')
        return {'call_rva': hex(rva), 'iat_rva': hex(target), 'import': name}


def analyze(binary, config=None):
    data = Path(binary).read_bytes()
    digest = hashlib.sha256(data).hexdigest()
    if digest != SHIFTER_SHA256:
        raise EvidenceError('Unknown binary hash; do not apply these version-specific deductions')
    pe = PE(data)
    key = 'ShiftInterval\0'.encode('utf-16-le')
    if pe.read(0x55ed0, len(key)) != key:
        raise EvidenceError('ShiftInterval string anchor differs')
    pe.expect(0xdaed, '488d15dc830400')
    if pe.rip_target(0xdaed, 3, 7) != 0x55ed0:
        raise EvidenceError('Configuration read uses a different key')
    config_call = pe.expect_import(0xdafb, 'GetPrivateProfileIntW')
    pe.expect(0xdb07, '898650020000')  # store return value in manager +0x250
    pe.expect(0xddb1, '44698650020000e8030000')
    multiplier = struct.unpack('<I', pe.read(0xddb8, 4))[0]
    timer_call = pe.expect_import(0xddc8, 'SetTimer')
    pe.expect(0xd8a7, '44698d50020000e8030000')
    wait_call = pe.expect_import(0xd8bf, 'WaitForMultipleObjects')
    pe.expect(0xbd09, 'c705bd9e0500c8000000')
    default_interval = struct.unpack('<I', pe.read(0xbd0f, 4))[0]
    pe.expect(0xbd43, 'c705d39e050001000000')
    pe.expect(0xbd71, 'c705cd9e050001000000')
    pe.expect(0xd54c, '4c8d350d9a0400')
    table_rva = pe.rip_target(0xd54c, 3, 7)
    pe.expect(0xd779, '438b3cee478b74ee04')
    offsets = [list(struct.unpack('<ii', pe.read(table_rva + index * 8, 8)))
               for index in range(9)]
    move_call = pe.expect_import(0xd841, 'SetWindowPos')
    captured_interval = None
    config_digest = None
    if config is not None:
        raw = Path(config).read_bytes()
        config_digest = hashlib.sha256(raw).hexdigest()
        parser = configparser.ConfigParser(interpolation=None, strict=True)
        parser.read_string(raw.decode('utf-8-sig'))
        captured_interval = parser.getint('SystemInfo', 'ShiftInterval')
        if captured_interval <= 0:
            raise EvidenceError('Captured interval must be positive')
    return {
        'schema': 1, 'kind': 'STATIC_BINARY_EVIDENCE', 'version': '1.0.21.0',
        'binary_sha256': digest, 'config_sha256': config_digest,
        'default_interval_seconds': default_interval,
        'captured_interval_seconds': captured_interval,
        'windows_wait_multiplier': multiplier,
        'captured_timer_milliseconds': (captured_interval * multiplier
                                        if captured_interval is not None else None),
        'wallpaper_radius_px': struct.unpack('<I', pe.read(0xbd49, 4))[0],
        'desktop_icon_radius_px': struct.unpack('<I', pe.read(0xbd77, 4))[0],
        'fse_offset_table_rva': hex(table_rva), 'fse_offsets_px': offsets,
        'anchors': [config_call, timer_call, wait_call, move_call],
        'scope': 'Wallpaper, desktop icons, and allowlisted shell/Xbox/Armoury windows; '
                 'not evidence of shifting every application or the physical panel',
        'limits': ['Static paths, not a Windows runtime trace',
                   'No conclusion about independent panel/firmware protection',
                   'No measured reduction in burn-in or panel wear'],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('--config', type=Path)
    args = parser.parse_args()
    try:
        print(json.dumps(analyze(args.binary, args.config), indent=2))
    except (OSError, ValueError, struct.error, configparser.Error) as error:
        parser.exit(1, f'EVIDENCE_UNAVAILABLE: {error}\n')


if __name__ == '__main__':
    main()
