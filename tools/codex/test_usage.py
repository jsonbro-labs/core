"""Deterministic tests: no live account, inference, or credentials required."""
import copy
import datetime as dt
import io
import json
import os
import sys
import threading
import time
import unittest
from unittest.mock import patch, MagicMock
import usage

NOW = dt.datetime(2026, 12, 6, 12, tzinfo=dt.timezone.utc)


def window(used=10, duration=300, reset=1796590144):
    return dict(usedPercent=used, windowDurationMins=duration, resetsAt=reset)


def response(primary=None, secondary=None):
    return {"ordinaryUsageAllowed": True, "rateLimits": {"primary": primary, "secondary": secondary}}


class Normalization(unittest.TestCase):
    def test_both_windows(self):
        n = usage.normalize(response(window(), window(20, 10080)), now=NOW)
        self.assertEqual(n['five_hour']['remaining_percent'], 90)
        self.assertEqual(n['seven_day']['used_percent'], 20)
        self.assertTrue(n['five_hour']['resets_at_local'].endswith('+01:00'))

    def test_reversed_windows(self):
        n = usage.normalize(response(window(20, 10080), window(10)))
        self.assertEqual(n['five_hour']['used_percent'], 10)
        self.assertEqual(n['seven_day']['used_percent'], 20)

    def test_missing_primary_weekly_only(self):
        n = usage.normalize(response(None, window(20, 10080)))
        self.assertIsNone(n['five_hour'])
        self.assertEqual(n['recommended_action'], 'normal')

    def test_missing_secondary(self):
        self.assertIsNone(usage.normalize(response(window()))['seven_day'])

    def test_no_windows(self):
        with self.assertRaises(usage.MonitorError):
            usage.normalize(response())

    def test_multiple_buckets(self):
        r = response(window())
        r['rateLimitsByLimitId'] = {'model-a': {'primary': window(92)}}
        self.assertEqual(usage.normalize(r)['recommended_action'], 'stop')

    def test_missing_resets(self):
        n = usage.normalize(response(window(reset=None)))
        self.assertIsNone(n['five_hour']['resets_at'])

    def test_unknown_duration_still_gated(self):
        n = usage.normalize(response(window(86, None)))
        self.assertIsNone(n['five_hour'])
        self.assertEqual(n['recommended_action'], 'checkpoint')

    def test_invalid_percentages(self):
        for value in [-1, 101, 1.5, 10**400, float('nan'), float('inf'), True, None, '8']:
            with self.subTest(value=value), self.assertRaises(usage.MonitorError):
                usage.normalize(response(window(value)))

    def test_thresholds(self):
        for used, action in [(0,'normal'), (74,'normal'), (75,'conservative'),
                             (84,'conservative'), (85,'checkpoint'), (89,'checkpoint'),
                             (90,'stop'), (100,'stop')]:
            with self.subTest(used=used):
                self.assertEqual(usage.normalize(response(window(used)))['recommended_action'], action)
                self.assertEqual(usage.normalize(response(None,window(used,10080)))['recommended_action'], action)

    def test_backend_stop_signals(self):
        for field,value in [('spendControlReached',True), ('rateLimitReachedType','rate_limit_reached')]:
            r = response(window())
            r['rateLimits'][field] = value
            with self.assertRaises(usage.RateLimited):
                usage.normalize(r)
        r = response(window())
        r['ordinaryUsageAllowed'] = False
        with self.assertRaises(usage.RateLimited):
            usage.normalize(r)

    def test_spend_limit(self):
        r = response(window())
        r['rateLimits']['individualLimit'] = dict(limit='100',used='91',remainingPercent=9,resetsAt=1796590144)
        self.assertEqual(usage.normalize(r)['recommended_action'], 'stop')
        r['rateLimits']['individualLimit']['limit'] = 'unlimited'
        self.assertEqual(usage.normalize(r)['recommended_action'], 'normal')

    def test_private_fields_not_preserved(self):
        r = response(window())
        r['accountId'] = 'private-account'
        r['rateLimitResetCredits'] = {'credits':[{'id':'private-credit'}]}
        self.assertNotIn('private', json.dumps(usage.normalize(r)))

    def test_invalid_bucket_identifiers(self):
        for value in [[], {}, 1, False]:
            r = response(window())
            r['rateLimits']['limitId'] = value
            with self.subTest(value=value), self.assertRaises(usage.MonitorError):
                usage.normalize(r)

    def test_boolean_id_is_not_request_id(self):
        rd, wr = os.pipe()
        os.write(wr,b'{"id":true,"result":{}}\n')
        os.close(wr)
        with os.fdopen(rd,'rb',buffering=0) as stream, self.assertRaises(usage.MonitorError):
            usage.receive(stream,1,time.monotonic()+1)

    def test_invalid_result(self):
        for r in [None, [], {}, {'rateLimits': []}, {'rateLimits':{}, 'rateLimitsByLimitId':[]}]:
            with self.subTest(r=r), self.assertRaises(usage.MonitorError):
                usage.normalize(r)

    def test_cache_freshness(self):
        n = usage.normalize(response(window(71)), now=NOW)
        for seconds, expected in [(0,'conservative'), (300,'conservative'), (600,'conservative')]:
            c = usage.cached(n, NOW+dt.timedelta(seconds=seconds))
            self.assertEqual(c['recommended_action'], expected)
            self.assertFalse(c['parallel_dispatch_allowed'])
        for seconds in [-1,601]:
            with self.assertRaises(usage.MonitorError):
                usage.cached(n,NOW+dt.timedelta(seconds=seconds))

    def test_cache_retains_stop(self):
        n = usage.normalize(response(window(90)),now=NOW)
        self.assertEqual(usage.cached(n,NOW)['recommended_action'],'stop')


class Protocol(unittest.TestCase):
    def setUp(self):
        self.cache_patch = patch('usage.cache_path')
        self.cache_mock = self.cache_patch.start()
        self.addCleanup(self.cache_patch.stop)

    def read(self, payload, request_id=2):
        rd, wr = os.pipe()
        os.write(wr,payload)
        os.close(wr)
        with os.fdopen(rd,'rb', buffering=0) as stream:
            return usage.receive(stream, request_id,time.monotonic()+1)

    def test_ignores_notifications_and_other_ids(self):
        self.assertEqual(self.read(b'{"method":"hello"}\n{"id":9,"result":{}}\n{"id":2,"result":{"ok":true}}\n'),{'ok':True})

    def test_malformed_json_rpc(self):
        for raw in [b'bad\n',b'[]\n',b'{"id":2}\n',b'{"id":2,"result":null}\n']:
            with self.subTest(raw=raw),self.assertRaises(usage.MonitorError):
                self.read(raw)

    def test_backend_error(self):
        with self.assertRaises(usage.RateLimited):
            self.read(b'{"id":2,"error":{"code":429,"message":"private"}}\n')

    def test_timeout(self):
        rd,wr = os.pipe()
        try:
            with os.fdopen(rd,'rb',buffering=0) as stream:
                with self.assertRaisesRegex(usage.MonitorError,'timeout'):
                    usage.receive(stream,2,time.monotonic()+0.01)
        finally:
            os.close(wr)

    def test_closed_output(self):
        with self.assertRaisesRegex(usage.MonitorError,'closed'):
            self.read(b'')

    def test_cleanup_even_when_stdin_close_fails(self):
        proc = MagicMock()
        proc.poll.return_value = None
        proc.stdin.close.side_effect = BrokenPipeError()
        with patch('usage.shutil.which',return_value='/mock/codex'), patch('usage.subprocess.Popen',return_value=proc), patch('usage.receive',side_effect=[{}, response(window())]):
            usage.query()
        proc.terminate.assert_called_once()
        proc.wait.assert_called_once()
        proc.stdout.close.assert_called_once()

    def test_backend_error_cannot_fallback_to_cache(self):
        n = usage.normalize(response(window()),now=NOW)
        with patch.object(sys,'argv',['usage.py','--check','--allow-cache']), \
             patch('usage.query',side_effect=usage.RateLimited('refused')), \
             patch('usage.cached',return_value=n) as fallback, patch('sys.stdout',new_callable=io.StringIO):
            self.assertEqual(usage.main(),30)
            fallback.assert_not_called()

    def test_backend_unavailable_cannot_fallback(self):
        with patch.object(sys,'argv',['usage.py','--check','--allow-cache']), \
             patch('usage.query',side_effect=usage.BackendError('unavailable')), \
             patch('usage.cached') as fallback, patch('sys.stdout',new_callable=io.StringIO):
            self.assertEqual(usage.main(),40)
            fallback.assert_not_called()

    def test_missing_permission_blocks(self):
        r = response(window())
        for value in [None,1,'true']:
            r['ordinaryUsageAllowed']=value
            with self.assertRaises(usage.MonitorError):
                usage.normalize(r)

    def test_invalid_result_never_clears_refusal_with_cache(self):
        r = response(window('invalid'))
        r['ordinaryUsageAllowed'] = False
        with patch.object(sys,'argv',['usage.py','--check','--allow-cache']), \
             patch('usage.query',return_value=r), patch('usage.cached') as fallback, \
             patch('sys.stdout',new_callable=io.StringIO):
            self.assertEqual(usage.main(),30)
            fallback.assert_not_called()

    def test_unhashable_reached_signal(self):
        r = response(window())
        r['rateLimits']['rateLimitReachedType'] = []
        with self.assertRaises(usage.MonitorError):
            usage.normalize(r)

    def test_missing_executable(self):
        with patch('usage.shutil.which',return_value=None),self.assertRaises(usage.MonitorError):
            usage.query()


if __name__ == '__main__':
    unittest.main()
