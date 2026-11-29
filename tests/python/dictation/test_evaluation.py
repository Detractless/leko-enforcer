"""Exercise the comparison report without loading an STT model."""
import unittest
from unittest.mock import Mock, patch

import numpy as np

from voice.stt.dictation.evaluation import evaluate, word_error_rate
from voice.stt.dictation import cpu_benchmark as bench


class EvaluationTests(unittest.TestCase):
    def test_evaluation_records_baseline_and_segmented_results(self):
        report = evaluate(np.zeros(500, dtype=np.float32), 'hello', lambda _: 'hello',
                          lambda text: text, sample_rate=1000, realtime=False)
        self.assertEqual(report['baseline']['word_error_rate'], 0)
        self.assertEqual(report['segmented']['word_error_rate'], 0)
        self.assertFalse(report['segmented']['fallback_required'])
        self.assertGreaterEqual(report['segmented']['post_release_seconds'], 0)
        peak = report['process_peak_rss_platform_units']
        if peak is not None:
            self.assertGreater(peak, 0)
        self.assertEqual(word_error_rate('hello world', 'hello'), 0.5)

    def test_benchmark_scores_the_complete_fallback_recording(self):
        samples = np.full(16000, 8192, dtype=np.int16)
        model = Mock()
        model.generate.return_value = 'hello'
        with patch.object(bench, 'replay', return_value=(None, bench.perf_counter())):
            row = bench.run_turn(model, samples, 'hello world', 'background')
        self.assertTrue(row['fallback'])
        self.assertEqual(row['written_wer'], 0.5)
        np.testing.assert_array_equal(model.generate.call_args.args[0], samples / 32768)

    def test_summary_weights_by_words_and_counts_fallbacks(self):
        def row(delay, words, wer):
            return dict(release_to_text_s=delay, reference_words=words, written_wer=wer,
                        exact_written_match=wer == 0, fallback=wer > 0)
        result = bench.summary([row(1, 2, 0.5), row(3, 8, 0)])
        self.assertEqual(result['written_wer'], 0.1)
        self.assertEqual(result['median_release_s'], 2)
        self.assertEqual(result['p95_release_s'], 3)
        self.assertEqual(result['fallbacks'], 1)
