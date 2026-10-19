#!/usr/bin/env python3
"""Feed public WAVs in real time to the decoder only, never native capture/UI.

Usage: offline-caption-replay.py MANIFEST BEFORE_SOURCE OUTPUT_JSON
Reuses the manifest's first two same-language samples and their pinned hashes.
Both decoder versions read the installed pinned model, without changing it.
"""
import hashlib
import importlib.machinery
import importlib.util
import json
from pathlib import Path
import sys
import threading
import time
import wave


def load(name, source):
    loader = importlib.machinery.SourceFileLoader(name, str(source))
    module = importlib.util.module_from_spec(importlib.util.spec_from_loader(name, loader))
    loader.exec_module(module)
    return module


def replay(cap, pcm):
    assert hashlib.sha256(cap.MODEL.read_bytes()).hexdigest() == cap.MODEL_SHA
    engine = object.__new__(cap.Engine)  # Engine() would activate pw-record.
    engine.ring = cap.Ring()
    engine.halt = threading.Event()
    engine.lock = threading.Lock()
    engine.error = engine.asr = engine.capture = None
    updates = []
    started = time.monotonic()
    def publish(text, status):
        updates.append(dict(at=time.monotonic()-started, text=text, status=status))
    engine.publish = publish
    def feed():
        block_bytes = cap.RATE * 2 // 10
        cursor = 0
        while not engine.halt.wait(.1):
            block = pcm[cursor:cursor+block_bytes]
            engine.ring.append(block or b'\0' * block_bytes)
            cursor += block_bytes
    engine.reader = threading.Thread(target=feed)
    engine.decoder = threading.Thread(target=engine.decode)
    engine.reader.start()
    engine.decoder.start()
    try:
        engine.halt.wait(len(pcm)/(cap.RATE*2)+3)
    finally:
        engine.close()
    assert engine.error is None, engine.error
    assert updates and engine.asr is None
    return dict(first=cap.FIRST, step=cap.STEP, args=cap.asr_args(), updates=updates,
                feed_seconds=len(pcm)/(cap.RATE*2)+3,
                cleanup='PASS', capture=False, display=False)


def main():
    manifest_path, before_source, output = map(Path, sys.argv[1:])
    manifest = json.loads(manifest_path.read_text())
    assert manifest['license'] and manifest['revision']
    audio = []
    language = manifest['fixtures'][0]['lang']
    for fixture in [f for f in manifest['fixtures'] if f['lang'] == language][:2]:
        path = manifest_path.parent / fixture['file']
        assert hashlib.sha256(path.read_bytes()).hexdigest() == fixture['pcm_sha256']
        with wave.open(str(path)) as stream:
            assert (stream.getframerate(), stream.getnchannels(), stream.getsampwidth()) == (16000, 1, 2)
            audio.append(stream.readframes(stream.getnframes()))
    pcm = b'\0' * 32000
    pcm = audio[0] + pcm + audio[1]
    current = Path(__file__).resolve().parents[1]/'desired/host/zenbook/bin/zenbook-captions'
    results = {}
    for name, source in (('before', before_source), ('after', current)):
        results[name] = replay(load('replay_'+name, source), pcm)
        output.write_text(json.dumps(results, indent=2))
        output.chmod(0o600)
        print(name, 'first text', round(results[name]['updates'][0]['at'], 3),
              'updates', len(results[name]['updates']), 'cleanup PASS', flush=True)


if __name__ == '__main__':
    main()
