#!/usr/bin/env python3
"""Compare native ASR on explicitly supplied public, licensed PCM fixtures.

No playback/capture, display, clipboard, network or live feature activation.
The manifest supplies dataset/revision/license and per-file PCM hashes and text.
Results (including public recognized text) stay in the chosen proof directory.
"""
import argparse
import hashlib
import importlib.machinery
import importlib.util
import json
import math
from pathlib import Path
import re
import statistics
import subprocess
import time
import wave


def words(text):
    return re.findall(r"[^\W_]+", text.casefold())


def distances(reference, hypothesis):
    row = list(range(len(hypothesis) + 1))
    ends = [row[-1]]
    for i, word in enumerate(reference, 1):
        previous, row = row, [i]
        for j, other in enumerate(hypothesis, 1):
            row.append(min(row[-1] + 1, previous[j] + 1,
                           previous[j - 1] + (word != other)))
        ends.append(row[-1])
    return ends


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('manifest', type=Path)
    parser.add_argument('--model', required=True, type=Path)
    parser.add_argument('--model-sha256')
    parser.add_argument('--output', required=True, type=Path)
    parser.add_argument('--profiles', nargs='+', default=['baseline', 'native4'],
                        choices=['baseline', 'baseline4', 'context', 'beam', 'native', 'native4', 'native-beam'])
    parser.add_argument('--seconds', nargs='+', default=['2', '3', '4', 'full'], choices=['2', '3', '4', 'full'])
    args = parser.parse_args()
    loader = importlib.machinery.SourceFileLoader('caption_offline', str(
        Path(__file__).resolve().parents[1] / 'desired/host/zenbook/bin/zenbook-captions'))
    cap = importlib.util.module_from_spec(importlib.util.spec_from_loader(loader.name, loader))
    loader.exec_module(cap)
    assert hashlib.sha256(args.model.read_bytes()).hexdigest() == (args.model_sha256 or cap.MODEL_SHA)
    manifest = json.loads(args.manifest.read_text())
    assert manifest['license'] and manifest['revision'] and manifest['dataset']
    fixtures = []
    for fixture in manifest['fixtures']:
        path = args.manifest.parent / fixture['file']
        assert hashlib.sha256(path.read_bytes()).hexdigest() == fixture['pcm_sha256']
        with wave.open(str(path)) as wav:
            assert (wav.getframerate(), wav.getnchannels(), wav.getsampwidth()) == (16000, 1, 2)
            audio = wav.readframes(wav.getnframes())
        fixtures.append((fixture, audio))
    results = []
    for fixture, audio in fixtures:
        for duration in args.seconds:
            seconds = None if duration == 'full' else int(duration)
            chunk = audio if seconds is None else audio[:seconds * cap.RATE * 2]
            for profile in args.profiles:
                argv = cap.asr_args()
                argv[argv.index('-m') + 1] = str(args.model)
                argv[argv.index('-ac') + 1] = '512'
                argv[argv.index('-bs') + 1] = '1'
                argv[argv.index('-t') + 1] = '2'
                if profile in ('context', 'beam'):
                    # Keep at least 0.64 s padding and round to 64 encoder frames.
                    ctx = math.ceil((len(chunk) / (cap.RATE * 2) * 50 + 32) / 64) * 64
                    argv[argv.index('-ac') + 1] = str(ctx)
                if profile == 'beam':
                    argv[argv.index('-bs') + 1] = '3'
                if profile in ('native', 'native4', 'native-beam'):
                    argv[argv.index('-ac') + 1] = '0'
                if profile in ('native4', 'native-beam', 'baseline4'):
                    argv[argv.index('-t') + 1] = '4'
                if profile == 'native-beam':
                    argv[argv.index('-bs') + 1] = '3'
                started = time.monotonic()
                process = subprocess.run(argv, input=cap.wav_bytes(chunk), capture_output=True, timeout=12)
                elapsed = time.monotonic() - started
                assert process.returncode == 0, process.stderr.decode(errors='replace')[-1000:]
                text = ' '.join(process.stdout.decode().split())
                ref, hyp = words(fixture['reference']), words(text)
                errors = distances(ref, hyp)
                result = dict(file=fixture['file'], lang=fixture['lang'], profile=profile,
                              seconds=seconds, inference_seconds=elapsed, audio_context=int(argv[argv.index('-ac')+1]),
                              text=text, reference_words=len(ref), errors=errors[-1],
                              prefix_errors=min(errors), hypothesis_words=len(hyp))
                results.append(result)
                args.output.write_text(json.dumps(results, indent=2))
                args.output.chmod(0o600)
        print('DONE', fixture['file'], flush=True)
    for profile in args.profiles:
        for lang in ('id', 'en'):
            group = [r for r in results if r['profile'] == profile and r['lang'] == lang and r['seconds'] is None]
            if not group:
                continue
            print(profile, lang, 'full WER', round(sum(r['errors'] for r in group)/sum(r['reference_words'] for r in group), 3),
                  'median inference', round(statistics.median(r['inference_seconds'] for r in group), 3))


if __name__ == '__main__':
    main()
