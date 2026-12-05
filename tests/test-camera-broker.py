#!/usr/bin/env python3
"""Broker boundaries without camera capture, module/permission changes or sudo."""
import ctypes
import errno
import importlib.machinery
import importlib.util
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import time
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / 'desired/host/zenbook/bin/zenbook-camera'
loader = importlib.machinery.SourceFileLoader('camera_broker', str(SOURCE))
spec = importlib.util.spec_from_loader(loader.name, loader)
cam = importlib.util.module_from_spec(spec)
loader.exec_module(cam)


class CameraBroker(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix='camera-test-')
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.video = self.root / 'video'
        self.video.mkdir()
        self.props = {}
        self.patch('RECOVERY', self.root / 'recovery/node.json')
        self.add_node('video0', cam.RGB_PATH, '0')
        self.add_node('video1', cam.RGB_PATH, '1')
        self.add_node('video2', cam.RGB_PATH[:-1] + '2', '0')
        self.patch('SYSVIDEO', self.video)

    def patch(self, name, value):
        context = patch.object(cam, name, value)
        self.addCleanup(context.stop)
        return context.start()

    def add_node(self, name, path, index):
        node = self.video / name
        node.mkdir()
        (node / 'index').write_text(index)
        (node / 'name').write_text('UVC camera')
        self.props[str(node)] = dict(ID_PATH=path, ID_VENDOR_ID='3277', ID_MODEL_ID='0055')

    def device_info(self, *args):
        props = self.props[args[-1].removeprefix('--path=')]
        return '\n'.join(f'{key}={value}' for key, value in props.items())

    def test_rgb_discovery_excludes_metadata_and_ir(self):
        self.patch('command', self.device_info)
        self.assertEqual(cam.raw_source(), Path('/dev/video0'))

    def test_rgb_is_identified_by_device_properties_not_video_number(self):
        self.props[str(self.video / 'video0')]['ID_PATH'] = 'other'
        self.add_node('video8', cam.RGB_PATH, '0')
        self.patch('command', self.device_info)
        self.assertEqual(cam.raw_source(), Path('/dev/video8'))

    def test_missing_rgb_does_not_fallback_to_ir(self):
        self.props[str(self.video / 'video0')]['ID_VENDOR_ID'] = 'other'
        self.patch('command', self.device_info)
        with self.assertRaisesRegex(cam.Unavailable, 'IR tidak digunakan'):
            cam.raw_source()

    def test_ambiguous_rgb_is_unavailable(self):
        self.add_node('video8', cam.RGB_PATH, '0')
        self.patch('command', self.device_info)
        with self.assertRaises(cam.Unavailable):
            cam.raw_source()

    def test_event_queue_empty_enoent_is_normal_and_latest_demand_wins(self):
        output = cam.Output.__new__(cam.Output)
        output.fd = 123
        output.poller = Mock()
        output.poller.poll.return_value = [(123, 2)]
        queue = [0, 1]

        def ioctl(_fd, request, event):
            self.assertEqual(request, 0x80885659)
            if not queue:
                raise OSError(errno.ENOENT, 'empty queue')
            event.type = cam.CLIENT_USAGE
            event.data[0] = queue.pop(0)

        with patch.object(cam.fcntl, 'ioctl', side_effect=ioctl):
            self.assertTrue(output.demand(False))
        output.poller.poll.return_value = []
        self.assertFalse(output.demand(False))

    def test_other_ioctl_errors_are_not_hidden_as_idle(self):
        output = cam.Output.__new__(cam.Output)
        output.fd = 123
        output.poller = Mock()
        output.poller.poll.return_value = [(123, 2)]
        with patch.object(cam.fcntl, 'ioctl', side_effect=OSError(errno.EIO, 'device failed')):
            with self.assertRaises(OSError):
                output.demand(False)

    def test_partial_output_write_never_counts_as_success(self):
        output = cam.Output.__new__(cam.Output)
        output.fd = 123
        with patch.object(cam.os, 'write', return_value=3):
            with self.assertRaisesRegex(cam.Unavailable, 'sebagian'):
                output.write(bytearray(b'four'))

    def test_cleanup_never_deletes_replaced_device(self):
        output = cam.Output.__new__(cam.Output)
        output.fd = None
        output.node = Mock()
        output.node.exists.return_value = True
        output.node.stat.return_value = SimpleNamespace(st_rdev=99)
        output.rdev = 98
        command = self.patch('command', Mock())
        with self.assertRaisesRegex(cam.Unavailable, 'device asing'):
            output.close()
        command.assert_not_called()

    def test_foreign_camera_ai_node_is_not_adopted_or_deleted(self):
        (self.video / 'video0/name').write_text(cam.LABEL)
        command = self.patch('command', Mock(return_value=''))
        with self.assertRaisesRegex(cam.Unavailable, 'tanpa ownership'):
            cam.Output()
        self.assertFalse(any('add' in call.args or 'delete' in call.args
                             for call in command.call_args_list))

    def test_model_hash_is_checked_before_model_provider(self):
        model = self.root / 'model.onnx'
        model.write_bytes(b'not the pinned model')
        self.patch('MODEL', model)
        cv = Mock()
        with self.assertRaisesRegex(cam.Unavailable, 'checksum'):
            cam.load_model(cv)
        cv.dnn.readNetFromTFLite.assert_not_called()

    def test_checked_canonical_model_loads_cpu_primitive_without_opencl(self):
        self.patch('MODEL', ROOT / 'desired/host/zenbook/camera/selfie_segmenter_landscape.tflite')
        cv = Mock()
        cv.__version__ = '5.0.0'
        result = cam.load_model(cv)
        self.assertIs(result, cv.dnn.readNetFromTFLite.return_value)
        cv.setNumThreads.assert_called_once_with(2)
        cv.ocl.setUseOpenCL.assert_called_once_with(False)
        cv.dnn.readNetFromTFLite.assert_called_once_with(str(cam.MODEL), cv.dnn.ENGINE_CLASSIC)
        result.setPreferableBackend.assert_called_once_with(cv.dnn.DNN_BACKEND_OPENCV)
        result.setPreferableTarget.assert_called_once_with(cv.dnn.DNN_TARGET_CPU)

    def test_missing_tflite_loader_is_unavailable_before_loading_model(self):
        self.patch('MODEL', ROOT / 'desired/host/zenbook/camera/selfie_segmenter_landscape.tflite')
        cv = Mock()
        del cv.dnn.readNetFromTFLite
        with self.assertRaisesRegex(cam.Unavailable, 'TFLite loader tidak tersedia'):
            cam.load_model(cv)

    def test_opencv4_uses_native_classic_signature(self):
        self.patch('MODEL', ROOT / 'desired/host/zenbook/camera/selfie_segmenter_landscape.tflite')
        cv = Mock()
        cv.__version__ = '4.13.0'
        cam.load_model(cv)
        cv.dnn.readNetFromTFLite.assert_called_once_with(str(cam.MODEL))

    def test_opencv5_without_classic_uses_builtin_cpu_engine(self):
        self.patch('MODEL', ROOT / 'desired/host/zenbook/camera/selfie_segmenter_landscape.tflite')
        cv = Mock()
        cv.__version__ = '5.1.0'
        del cv.dnn.ENGINE_CLASSIC
        result = cam.load_model(cv)
        cv.dnn.readNetFromTFLite.assert_called_once_with(str(cam.MODEL), cv.dnn.ENGINE_OPENCV)
        result.setPreferableBackend.assert_not_called()
        result.setPreferableTarget.assert_not_called()

    def test_opencv5_without_supported_engine_never_falls_back_to_auto(self):
        self.patch('MODEL', ROOT / 'desired/host/zenbook/camera/selfie_segmenter_landscape.tflite')
        cv = Mock()
        cv.__version__ = '5.1.0'
        del cv.dnn.ENGINE_CLASSIC
        del cv.dnn.ENGINE_OPENCV
        with self.assertRaisesRegex(cam.Unavailable, 'CPU engine tidak tersedia'):
            cam.load_model(cv)
        cv.dnn.readNetFromTFLite.assert_not_called()

    def test_missing_edge_filter_is_unavailable_before_model_load(self):
        self.patch('MODEL', ROOT / 'desired/host/zenbook/camera/selfie_segmenter_landscape.tflite')
        cv = Mock()
        cv.ximgproc = SimpleNamespace()
        with self.assertRaisesRegex(cam.Unavailable, 'guided filter tidak tersedia'):
            cam.load_model(cv)
        cv.dnn.readNetFromTFLite.assert_not_called()

    def test_portrait_does_not_spread_foreground_colour_into_background(self):
        import cv2 as cv
        import numpy as np
        frame = np.full((96, 128, 3), (230, 230, 230), np.uint8)
        frame[:, :64] = (0, 0, 200)
        mask = np.zeros((96, 128), np.float32)
        mask[:, :64] = 1
        result = cam.portrait(cv, np, frame, mask)
        # Uniform background right beside a contrasting person must stay
        # neutral, rather than acquiring a red/dark halo from their clothing.
        near_background = result[:, 68:85].astype(int)
        self.assertLessEqual(int(np.max(np.abs(near_background - 230))), 3)
        self.assertLessEqual(int(np.max(np.abs(result[:, :55].astype(int)
                                               - frame[:, :55].astype(int)))), 1)

    def test_portrait_softens_background_without_erasing_its_large_shapes(self):
        import cv2 as cv
        import numpy as np
        x = np.arange(384)
        values = (128 + 90 * np.sin(x * 2 * np.pi / 96)).astype(np.uint8)
        frame = np.repeat(np.tile(values, (216, 1))[:, :, None], 3, axis=2)
        mask = np.zeros((192, 192), np.float32)
        result = cam.portrait(cv, np, frame, mask)
        ratio = float(result[40:-40, 48:-48].std() / frame[40:-40, 48:-48].std())
        self.assertGreater(ratio, .5)
        self.assertLess(ratio, .95)

    def test_blur_preserves_foreground_and_changes_only_background(self):
        try:
            import cv2 as cv
            import numpy as np
        except ImportError:
            self.skipTest('native cv2/numpy not available on this runner')
        frame = np.repeat(((np.indices((48, 64)).sum(axis=0) % 2) * 255)
                          .astype(np.uint8)[:, :, None], 3, axis=2)
        output = np.zeros((1, 1, 144, 256), np.float32)
        net = Mock()
        net.forward.return_value = output
        with patch.object(cam, 'WIDTH', 64), patch.object(cam, 'HEIGHT', 48):
            background = cam.blur(cv, np, net, frame)
            self.assertLess(float(background.var()), float(frame.var()) / 4)
            output[0, 0] = 1
            foreground = cam.blur(cv, np, net, frame)
            self.assertLessEqual(int(np.abs(foreground.astype(int) - frame.astype(int)).max()), 1)
            output[0, 0, 0, 0] = np.nan
            with self.assertRaisesRegex(cam.Unavailable, 'output model tidak valid'):
                cam.blur(cv, np, net, frame)

    def test_owner_pid_starttime_script_and_token_must_all_match(self):
        record = dict(pid=123, start='9', script=cam.SCRIPT, token='token')
        self.patch('identity', Mock(return_value=('9', ['python', cam.SCRIPT, '_watch', 'token'])))
        self.assertTrue(cam.alive(record))
        for key, value in [('start', '10'), ('script', '/other'), ('token', 'other')]:
            self.assertFalse(cam.alive(dict(record, **{key: value})))

    def test_orphan_capture_never_executes(self):
        self.patch('raw_source', Mock(return_value=Path('/dev/video0')))
        with patch.object(cam.ctypes, 'CDLL', return_value=SimpleNamespace(prctl=Mock(return_value=0))), \
                patch.object(cam.os, 'getppid', return_value=12), patch.object(cam.os, 'execv') as execute:
            with self.assertRaisesRegex(cam.Unavailable, 'parent hilang'):
                cam.capture_exec(13, '/dev/video0')
            execute.assert_not_called()

    def test_capture_source_identity_change_never_uses_ir(self):
        self.patch('raw_source', Mock(return_value=Path('/dev/video0')))
        with patch.object(cam.ctypes, 'CDLL', return_value=SimpleNamespace(prctl=Mock(return_value=0))), \
                patch.object(cam.os, 'getppid', return_value=12), patch.object(cam.os, 'execv') as execute:
            with self.assertRaisesRegex(cam.Unavailable, 'source RGB berubah'):
                cam.capture_exec(12, '/dev/video2')
            execute.assert_not_called()

    def test_lost_owner_stop_is_not_reported_as_success(self):
        self.patch('alive', Mock(return_value=False))
        with self.assertRaisesRegex(cam.Unavailable, 'owner kamera hilang'):
            cam.stop(self.root, dict(state='READY'))

    def recovery_marker(self):
        return dict(name='video4', rdev=0, uid=os.getuid(), boot='test-boot',
                    pid=42, start='7', script=cam.SCRIPT)

    def test_reboot_never_applies_old_kernel_node_identity(self):
        cam.save(cam.RECOVERY, self.recovery_marker())
        self.patch('boot_id', Mock(return_value='new-boot'))
        command = self.patch('command', Mock())
        cam.recover_node()
        self.assertFalse(cam.RECOVERY.exists())
        command.assert_not_called()

    def test_live_owner_is_never_taken_over_by_recovery(self):
        cam.save(cam.RECOVERY, self.recovery_marker())
        self.patch('boot_id', Mock(return_value='test-boot'))
        self.patch('identity', Mock(return_value=('7', ['python', cam.SCRIPT])))
        command = self.patch('command', Mock())
        with self.assertRaisesRegex(cam.Unavailable, 'masih hidup'):
            cam.recover_node()
        self.assertTrue(cam.RECOVERY.exists())
        command.assert_not_called()

    def test_other_controller_recovery_record_is_never_acted_on(self):
        cam.save(cam.RECOVERY, dict(self.recovery_marker(), script='/another/controller'))
        command = self.patch('command', Mock())
        with self.assertRaisesRegex(cam.Unavailable, 'bukan milik'):
            cam.recover_node()
        command.assert_not_called()

    def test_known_missing_node_recovery_only_clears_receipt(self):
        self.patch('DEV', self.root / 'dev')
        cam.save(cam.RECOVERY, self.recovery_marker())
        self.patch('boot_id', Mock(return_value='test-boot'))
        self.patch('identity', Mock(return_value=None))
        command = self.patch('command', Mock())
        cam.recover_node()
        self.assertFalse(cam.RECOVERY.exists())
        command.assert_not_called()

    def test_changed_device_number_does_not_delete_foreign_node(self):
        dev = self.root / 'dev'
        dev.mkdir()
        (dev / 'video4').write_bytes(b'')
        self.patch('DEV', dev)
        cam.save(cam.RECOVERY, dict(self.recovery_marker(), rdev=99))
        self.patch('boot_id', Mock(return_value='test-boot'))
        self.patch('identity', Mock(return_value=None))
        command = self.patch('command', Mock())
        with patch.object(Path, 'is_char_device', return_value=True):
            with self.assertRaisesRegex(cam.Unavailable, 'device asing'):
                cam.recover_node()
        command.assert_not_called()
        self.assertTrue(cam.RECOVERY.exists())

    def test_known_dead_node_is_queried_and_removed_before_clearing_undo(self):
        dev = self.root / 'dev'
        dev.mkdir()
        (dev / 'video4').write_bytes(b'')
        node = self.video / 'video4'
        node.mkdir()
        (node / 'name').write_text(cam.LABEL)
        self.patch('DEV', dev)
        cam.save(cam.RECOVERY, self.recovery_marker())
        self.patch('boot_id', Mock(return_value='test-boot'))
        self.patch('identity', Mock(return_value=None))

        def remove(*args):
            if 'delete' in args:
                self.assertEqual(args[-1], str(dev / 'video4'))
                (dev / 'video4').unlink()
            return ''

        command = self.patch('command', Mock(side_effect=remove))
        with patch.object(Path, 'is_char_device', return_value=True):
            cam.recover_node()
        self.assertEqual([call.args[-2] for call in command.call_args_list], ['query', 'delete'])
        self.assertFalse(cam.RECOVERY.exists())

    def test_capture_stop_unblocks_a_full_output_pipe_and_close_is_idempotent(self):
        capture = cam.Capture.__new__(cam.Capture)
        # TERM is deliberately ignored like a producer busy flushing output.
        # Cleanup must close the full pipe before waiting, without SIGKILL.
        code = ('import os, signal\n'
                'signal.signal(signal.SIGTERM, lambda *_: None)\n'
                'os.write(1, b"R")\n'
                'while True: os.write(1, b"x" * 1000000)\n')
        capture.child = subprocess.Popen([sys.executable, '-c', code],
                                         stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        self.addCleanup(lambda: capture.child.poll() is None and capture.child.kill())
        capture.log = tempfile.TemporaryFile(mode='w+')
        self.addCleanup(capture.log.close)
        capture.pidfd = os.pidfd_open(capture.child.pid)
        self.assertEqual(capture.child.stdout.read(1), b'R')
        capture.close()
        self.assertIsNotNone(capture.child.poll())
        # An unrelated new fd can reuse the former pidfd number. A second close
        # must not close that fd accidentally.
        unrelated = os.open('/dev/null', os.O_RDONLY)
        try:
            capture.close()
            os.fstat(unrelated)
        finally:
            os.close(unrelated)

    def test_slow_inference_consumes_latest_frame_instead_of_fifo_backlog(self):
        import numpy as np

        def producer(instance, *_):
            code = ('import os,time\n'
                    'for i in range(200):\n'
                    ' os.write(1, bytes([i])*48)\n'
                    ' time.sleep(.005)\n')
            instance.child = subprocess.Popen([sys.executable, '-c', code],
                                              stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
            instance.pidfd = os.pidfd_open(instance.child.pid)
            instance.log = tempfile.TemporaryFile(mode='w+')
            instance.buffer = bytearray()
            os.set_blocking(instance.child.stdout.fileno(), False)
            instance.poller = cam.select.poll()
            instance.poller.register(instance.child.stdout, cam.select.POLLIN | cam.select.POLLHUP)
            instance.deadline = time.monotonic() + 4

        with patch.object(cam, 'WIDTH', 4), patch.object(cam, 'HEIGHT', 4), \
                patch.object(cam.Capture, '__init__', producer):
            capture = cam.LatestCapture('/fixture', self.root, np)
            try:
                first = capture.frame(np)
                self.assertIsNotNone(first)
                # Deliberately slow the inference consumer, not the producer.
                time.sleep(.12)
                latest, received = capture.frame(np)
                self.assertGreater(int(latest[0, 0, 0]), int(first[0][0, 0, 0]) + 8)
                self.assertGreater(capture.dropped, 8)
                self.assertLess(time.monotonic() - received, .06)
                self.assertEqual(latest.min(), latest.max(), 'no partial/mixed frame')
            finally:
                capture.close()
            self.assertFalse(capture.reader.is_alive())
            capture.close()

    def test_latest_reader_failure_never_returns_a_stale_frame_as_success(self):
        import numpy as np
        capture = cam.LatestCapture.__new__(cam.LatestCapture)
        capture.condition = cam.threading.Condition()
        capture.latest = (np.zeros((2, 2, 3), np.uint8), time.monotonic())
        capture.error = 'fixture capture stopped'
        with self.assertRaisesRegex(cam.Unavailable, 'capture stopped'):
            capture.frame(np)

    def test_invalid_args_never_launch_worker(self):
        with patch.dict(os.environ, XDG_RUNTIME_DIR=str(self.root)), \
                patch.object(cam.subprocess, 'Popen') as launch, patch.object(cam, 'usage'):
            for args in (['status'], ['1'], ['on', 'off']):
                with self.assertRaises(SystemExit) as error:
                    cam.run(args)
                self.assertEqual(error.exception.code, 2)
            launch.assert_not_called()


if __name__ == '__main__':
    unittest.main(verbosity=2)
