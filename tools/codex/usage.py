#!/usr/bin/env python3
"""Read subscription usage through Codex App Server without inference requests."""
import argparse
import datetime as dt
import json
import os
from pathlib import Path
import selectors
import shutil
import subprocess
import sys
import time
from zoneinfo import ZoneInfo

CODES = {"normal": 0, "conservative": 10, "checkpoint": 20, "stop": 30, "unavailable": 40}
UTC = dt.timezone.utc


class MonitorError(Exception):
    """A usage reading cannot authorise work."""


class TransportError(MonitorError):
    """Only a transport failure can allow an explicitly requested cached fallback."""


class BackendError(MonitorError):
    """A backend refusal must never be replaced with a cached reading."""


class RateLimited(BackendError):
    """The backend explicitly refused further usage."""


def number(value, lower, upper):
    if isinstance(value, bool) or not isinstance(value, int):
        raise MonitorError("invalid numeric field")
    if not lower <= value <= upper:
        raise MonitorError("numeric field outside accepted range")
    return value


def stamp(value, zone):
    if value is None:
        return None
    number(value, 0, 253402300799)
    try:
        return dt.datetime.fromtimestamp(value, zone).isoformat()
    except (ValueError, OverflowError, OSError):
        raise MonitorError("invalid reset timestamp") from None


def mode(percent):
    return "stop" if percent >= 90 else "checkpoint" if percent >= 85 else "conservative" if percent >= 75 else "normal"


def normalize(result, timezone="Europe/Rome", now=None):
    # Backend refusal dominates even when another field in the same response is bad.
    if isinstance(result, dict):
        if result.get("ordinaryUsageAllowed") is False:
            raise RateLimited("ordinary usage refused")
        candidates = [result.get("rateLimits")]
        if isinstance(result.get("rateLimitsByLimitId"), dict):
            candidates.extend(result["rateLimitsByLimitId"].values())
        for candidate in candidates:
            if isinstance(candidate, dict) and (candidate.get("spendControlReached") is True or
                    isinstance(candidate.get("rateLimitReachedType"), str) and candidate["rateLimitReachedType"]):
                raise RateLimited("backend usage control reached")
    if not isinstance(result, dict) or not isinstance(result.get("rateLimits"), dict):
        raise MonitorError("missing rateLimits result")
    permission = result.get("ordinaryUsageAllowed")
    if permission is not None and not isinstance(permission, bool):
        raise MonitorError("invalid ordinary usage signal")
    if permission is None:
        raise BackendError("ordinary usage permission unavailable")
    zone = ZoneInfo(timezone)
    now = now or dt.datetime.now(UTC)
    buckets = result.get("rateLimitsByLimitId")
    if buckets is not None and not isinstance(buckets, dict):
        raise MonitorError("invalid additional buckets")
    buckets = dict(buckets or {})
    legacy = result["rateLimits"]
    # Prefer the multi-bucket view, but retain a legacy-only stop signal.
    for bucket in [legacy, *buckets.values()]:
        if not isinstance(bucket, dict):
            raise MonitorError("invalid bucket")
        for field in ("limitId", "limitName", "normalModelSlug"):
            if bucket.get(field) is not None and not isinstance(bucket[field], str):
                raise MonitorError("invalid bucket identifier")
    legacy_id = legacy.get("limitId") or "legacy"
    if legacy_id not in buckets:
        buckets[legacy_id] = legacy
    windows = []
    forced_stop = result.get("ordinaryUsageAllowed") is False
    if result.get("ordinaryUsageAllowed") is not None and not isinstance(result["ordinaryUsageAllowed"], bool):
        raise MonitorError("invalid ordinary usage signal")
    for key, bucket in buckets.items():
        if not isinstance(bucket, dict):
            raise MonitorError("invalid bucket")
        for field in ("spendControlReached",):
            if bucket.get(field) is not None and not isinstance(bucket[field], bool):
                raise MonitorError("invalid spending signal")
        reached = bucket.get("rateLimitReachedType")
        if reached is not None and (not isinstance(reached, str) or reached not in {
            "rate_limit_reached", "workspace_owner_credits_depleted", "workspace_member_credits_depleted",
            "workspace_owner_usage_limit_reached", "workspace_member_usage_limit_reached"}):
            raise MonitorError("invalid rate-limit-reached signal")
        forced_stop |= bool(bucket.get("spendControlReached") or reached)
        for field in ("primary", "secondary"):
            window = bucket.get(field)
            if window is None:
                continue
            if not isinstance(window, dict):
                raise MonitorError("invalid window")
            used = number(window.get("usedPercent"), 0, 100)
            duration = window.get("windowDurationMins")
            if duration is not None:
                number(duration, 1, 1000000000)
            windows.append({"bucket": key, "window_duration_mins": duration,
                            "used_percent": used, "remaining_percent": 100-used,
                            "resets_at": stamp(window.get("resetsAt"), UTC),
                            "resets_at_local": stamp(window.get("resetsAt"), zone)})
        spend = bucket.get("individualLimit")
        if spend is not None:
            if not isinstance(spend, dict):
                raise MonitorError("invalid individual limit")
            if not isinstance(spend.get("limit"), str) or not isinstance(spend.get("used"), str):
                raise MonitorError("invalid individual limit strings")
            number(spend.get("resetsAt"), 0, 253402300799)
            remaining = number(spend.get("remainingPercent"), 0, 100)
            if spend.get("limit") != "unlimited":
                windows.append({"bucket": key, "window_duration_mins": None,
                                "used_percent": 100-remaining, "remaining_percent": remaining,
                                "resets_at": stamp(spend.get("resetsAt"), UTC),
                                "resets_at_local": stamp(spend.get("resetsAt"), zone)})
    # The legacy view can carry a more recent backend stop signal.
    forced_stop |= bool(legacy.get("spendControlReached") or legacy.get("rateLimitReachedType"))
    if not windows and not forced_stop:
        raise MonitorError("no usage windows available")
    def highest(duration):
        found = [w for w in windows if w["window_duration_mins"] == duration]
        return max(found, key=lambda w: w["used_percent"]) if found else None
    return {"source": "codex-app-server", "status": "ok", "checked_at": now.isoformat(),
            "timezone": timezone, "five_hour": highest(300), "seven_day": highest(10080),
            "additional_limits": windows, "backend_stop": forced_stop,
            "recommended_action": "stop" if forced_stop else mode(max(w["used_percent"] for w in windows))}


def receive(stream, request_id, deadline):
    """Match response IDs, discarding notifications without logging their payloads."""
    with selectors.DefaultSelector() as selector:
        selector.register(stream, selectors.EVENT_READ)
        pending = bytearray()
        while True:
            remaining = deadline-time.monotonic()
            if remaining <= 0 or not selector.select(remaining):
                raise TransportError("App Server timeout")
            block = os.read(stream.fileno(), 65536)
            if not block:
                raise TransportError("App Server closed its output")
            pending.extend(block)
            if len(pending) > 4*1024*1024:
                raise MonitorError("oversized protocol response")
            while b'\n' in pending:
                line, _, rest = pending.partition(b'\n')
                pending = bytearray(rest)
                try:
                    message = json.loads(line)
                except (ValueError, UnicodeError):
                    raise MonitorError("malformed JSON-RPC response") from None
                if not isinstance(message, dict):
                    raise MonitorError("invalid JSON-RPC envelope")
                if type(message.get("id")) is not type(request_id) or message["id"] != request_id:
                    continue
                if "error" in message:
                    # Do not expose backend payloads, which may contain private context.
                    error = message["error"]
                    if isinstance(error, dict) and (error.get("code") == 429 or
                            "rate limit" in str(error.get("message", "")).lower() or
                            "rate_limit" in str(error.get("data", "")).lower()):
                        raise RateLimited("App Server reported a rate limit")
                    raise BackendError("App Server returned a backend error")
                if "result" not in message or not isinstance(message["result"], dict):
                    raise MonitorError("missing JSON-RPC result")
                return message["result"]


def query(timeout=30):
    executable = shutil.which("codex")
    if executable is None:
        raise TransportError("Codex executable unavailable")
    deadline = time.monotonic()+timeout
    proc = subprocess.Popen([executable, "app-server", "--listen", "stdio://"],
                            stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                            stderr=subprocess.DEVNULL)
    def send(message):
        proc.stdin.write((json.dumps(message)+"\n").encode())
        proc.stdin.flush()
    try:
        send({"id": 1, "method": "initialize", "params": {"clientInfo": {
            "name": "jsonbro-usage-monitor", "title": "JSONBro Usage Monitor", "version": "0.1.0"}}})
        receive(proc.stdout, 1, deadline)
        send({"method": "initialized"})
        send({"id": 2, "method": "account/rateLimits/read", "params": {}})
        return receive(proc.stdout, 2, deadline)
    finally:
        try:
            proc.stdin.close()
        except OSError:
            pass
        try:
            if proc.poll() is None:
                proc.terminate()
        except ProcessLookupError:
            pass
        try:
            proc.wait(timeout=2)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait(timeout=2)
        finally:
            proc.stdout.close()


def cache_path():
    base = os.environ.get("XDG_CACHE_HOME")
    if not base:
        base = str(Path.home() / ("Library/Caches" if sys.platform == "darwin" else ".cache"))
    return Path(base)/"jsonbro-codex"/"usage.json"


def save_cache(snapshot):
    path = cache_path()
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_suffix(".tmp")
    temporary.write_text(json.dumps(snapshot, separators=(",", ":"))+"\n")
    temporary.chmod(0o600)
    temporary.replace(path)


def cached(snapshot, now=None):
    """A fallback never authorises parallel dispatch, even below five minutes."""
    now = now or dt.datetime.now(UTC)
    try:
        age = (now-dt.datetime.fromisoformat(snapshot["checked_at"])).total_seconds()
        if not 0 <= age <= 600 or snapshot["status"] != "ok":
            raise MonitorError("cached snapshot expired")
        windows = snapshot["additional_limits"]
        if not windows:
            raise MonitorError("cached windows unavailable")
        effective = max(number(w["used_percent"], 0, 100) for w in windows)+5
        action = mode(effective)
        if snapshot.get("backend_stop") or snapshot.get("recommended_action") == "stop":
            action = "stop"
        if age > 300 and CODES[action] < 10:
            action = "conservative"
        return dict(snapshot, source="cached-codex-app-server", cache_age_seconds=age,
                    parallel_dispatch_allowed=False, safety_margin_percent=5,
                    recommended_action=action)
    except (KeyError, TypeError, ValueError):
        raise MonitorError("invalid cached snapshot") from None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--json", action="store_true", help="machine-readable output")
    parser.add_argument("--check", action="store_true", help="return execution-gating exit code")
    parser.add_argument("--allow-cache", action="store_true", help="allow <=10 minute sequential fallback")
    parser.add_argument("--timeout", type=float, default=30)
    parser.add_argument("--timezone", default="Europe/Rome")
    args = parser.parse_args()
    try:
        if not 0 < args.timeout <= 60:
            raise MonitorError("timeout must be in (0,60]")
        snapshot = normalize(query(args.timeout), args.timezone)
        save_cache(snapshot)
    except (MonitorError, OSError, ValueError, KeyError) as error:
        snapshot = {"source": "codex-app-server", "status": "unavailable",
                    "checked_at": dt.datetime.now(UTC).isoformat(),
                    "recommended_action": "stop" if isinstance(error, RateLimited) else "unavailable",
                    "error": type(error).__name__}
        if not isinstance(error, TransportError):
            # Never let a later transport failure resurrect a superseded permission.
            try:
                cache_path().unlink(missing_ok=True)
            except OSError:
                pass
        if args.allow_cache and isinstance(error, TransportError):
            try:
                snapshot = cached(json.loads(cache_path().read_text()))
            except (MonitorError, OSError, ValueError, KeyError):
                pass
    if args.json or args.check:
        print(json.dumps(snapshot, separators=(",", ":")))
    else:
        print("Usage monitor:", snapshot["recommended_action"], "at", snapshot["checked_at"])
        for w in snapshot.get("additional_limits", []):
            print(f"  {w['bucket']} / {w['window_duration_mins']} min: {w['used_percent']}% used, "
                  f"{w['remaining_percent']}% remaining; resets {w['resets_at_local']}")
    return CODES[snapshot["recommended_action"]] if args.check or snapshot["status"] != "ok" else 0


if __name__ == "__main__":
    sys.exit(main())
