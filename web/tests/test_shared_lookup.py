import sys
import unittest
from concurrent.futures import Future, ThreadPoolExecutor
from pathlib import Path
from threading import Event
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import app


class SharedLookupTest(unittest.TestCase):
    def test_identical_lookups_share_work_and_failures_can_retry(self):
        for fail in (False, True):
            key = ("shared-lookup-test", fail)
            waiting = Event()
            calls = []

            class ObservedFuture(Future):
                def result(self, timeout=None):
                    waiting.set()
                    return super().result(timeout)

            def lookup():
                calls.append(1)
                self.assertTrue(waiting.wait(3))
                if fail:
                    raise ValueError("temporary")
                return "song"

            with patch.object(app, "Future", ObservedFuture), ThreadPoolExecutor(2) as pool:
                requests = [pool.submit(app.cached, key, 60, lookup) for _ in range(2)]
                for request in requests:
                    if fail:
                        with self.assertRaisesRegex(ValueError, "temporary"):
                            request.result(5)
                    else:
                        self.assertEqual(request.result(5), "song")
            self.assertEqual(len(calls), 1)
            self.assertEqual(app.cached(key, 60, lambda: "retry"), "retry" if fail else "song")
            app.CACHE.pop(key)
