"""Check segment boundaries retain every captured sample."""
import unittest

import numpy as np

from voice.stt.dictation.background_dictation import BackgroundDictation


class SegmentTests(unittest.TestCase):
    def test_pause_boundaries_and_all_tail_samples(self):
        samples = np.full(3087, 1200, dtype=np.int16)
        samples[900:1100] = 0
        samples[1900:2100] = 0
        segments = []
        def decode(part):
            segments.append(part.copy())
            return 'words'
        worker = BackgroundDictation(decode, sample_rate=1000, window_s=1)
        for frame in np.array_split(samples, 40):
            self.assertTrue(worker.feed(frame))
        self.assertIsNotNone(worker.finish(len(samples)))
        self.assertGreater(len(segments), 1)
        np.testing.assert_array_equal(np.concatenate(segments), samples.astype(np.float32) / 32768)
