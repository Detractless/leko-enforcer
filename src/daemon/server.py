"""Stage 0 / WAE Local Pipeline Daemon HTTP Server on 127.0.0.1:8765."""

from http.server import HTTPServer, ThreadingHTTPServer, BaseHTTPRequestHandler
import json
import os
from pathlib import Path
import sys
import threading
import time
import urllib.parse
import uuid
from datetime import datetime, timezone

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]

if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

try:
    from .pipeline_service import DaemonService
    from .policies.custom_policy_builder import (
        build_v2_policy, CATEGORY_WORDS, SAFETY_REASONS, copy_slot, display_site, display_time, reset_phrase)
except ImportError:
    from src.daemon.pipeline_service import DaemonService
    from src.daemon.policies.custom_policy_builder import (
        build_v2_policy, CATEGORY_WORDS, SAFETY_REASONS, copy_slot, display_site, display_time, reset_phrase)

SERVICE = DaemonService()
SUPPORT = Path.home() / "Library" / "Application Support" / "Leko"
HANDOFF_PATH = Path(os.environ.get("LEKO_BLOCK_HANDOFF_PATH", str(SUPPORT / "block-handoff.json")))
RULES_PATH = SUPPORT / "rules.json"
_handoff_lock = threading.Lock()
_last_handoff = 0.0


def clean_text(value, limit=200):
    text = "".join(ch for ch in str(value or "").strip() if ch.isprintable())
    return text[:limit]


def domain_root(url):
    try:
        host = urllib.parse.urlparse(str(url)).hostname or ""
    except Exception:
        host = ""
    parts = clean_text(host, 253).lower().lstrip(".").split(".")
    return ".".join(parts[-2:]) if len(parts) > 2 else ".".join(parts)


def rule_reason(domain):
    try:
        data = json.loads(RULES_PATH.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return ""
    root = domain_root(domain)
    if not root:
        return ""
    rules = data.get("rules", []) if isinstance(data, dict) else []
    for rule in rules:
        target = rule.get("target") if isinstance(rule, dict) else None
        if not isinstance(target, dict):
            continue
        if target.get("kind") not in ("specific_websites", "topic_detected_websites", "allow_only_websites"):
            continue
        sites = []
        for key in ("sites", "topics", "allowed_sites"):
            value = target.get(key)
            if isinstance(value, list):
                sites.extend(str(item) for item in value)
        for site in sites:
            other = domain_root(site) or clean_text(site).lower()
            if other and (other == root or other in root or root in other):
                for key in ("label", "name", "description"):
                    label = clean_text(rule.get(key))
                    if label:
                        return label
                return "website rule"
    return ""


def emit_block_handoff(url, reason="", *, now=None, speech=""):
    global _last_handoff
    now = time.monotonic() if now is None else float(now)
    with _handoff_lock:
        if now - _last_handoff < 3.0:
            return None
        _last_handoff = now
    payload = {
        "version": 1,
        "event": "block_handoff",
        "domain": clean_text(domain_root(url) if "://" in str(url) else url, 253).lower().lstrip("."),
        "reason": clean_text(reason or rule_reason(url)) or "blocked",
        "speech": clean_text(speech, 300),
        "at": datetime.now(timezone.utc).isoformat(),
        "id": uuid.uuid4().hex,
    }
    try:
        HANDOFF_PATH.parent.mkdir(parents=True, exist_ok=True)
        temp = HANDOFF_PATH.with_name(HANDOFF_PATH.name + "." + uuid.uuid4().hex + ".tmp")
        with temp.open("w", encoding="utf-8") as stream:
            json.dump(payload, stream, ensure_ascii=False, sort_keys=True)
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(str(temp), str(HANDOFF_PATH))
    except OSError:
        return None
    return payload


def format_block_speech(domain, reason="", *, rule=None, mechanic=None, end=None, reset=None,
                        allow_only=False, include_pass=False, pass_status=None):
    rule = dict(rule or {})
    if not rule.get("name") and rule.get("rule_name"):
        rule["name"] = rule["rule_name"]
    site = display_site(domain)
    why = clean_text(reason, 80).lower()
    suffix = ""
    if include_pass and pass_status == "available":
        suffix = " A Pass is available for this rule."
    elif include_pass and pass_status in ("cap_reached", "used_all"):
        suffix = " You've used all the Passes for this rule."
    if any(item in why for item in SAFETY_REASONS) or why.startswith("hard_safety:nsfw"):
        return "This site is blocked by a safety filter."
    if why == "daemon_unavailable" or "timeout" in why:
        return f"{site} is blocked because Leko couldn't check your rules." + suffix
    if mechanic:
        phrase = copy_slot(rule, mechanic)
        reset_clause = f" That limit resets {reset}." if reset else ""
        end_text = display_time(end)
        if mechanic == "time_limit":
            if end_text and not reset:
                return f"{site} is blocked until {end_text} because you've reached {phrase}." + suffix
            return f"{site} is blocked because you've reached {phrase}." + reset_clause + suffix
        if mechanic == "session_limit":
            return f"{site} is blocked because you've used all the visits allowed by {phrase}." + reset_clause + suffix
        if allow_only:
            opening = f"{site} isn't one of your Allow-Only Websites, so "
            if end_text:
                return opening + f"it's blocked until {end_text} by {phrase}." + suffix
            if mechanic == "always_on_schedule":
                return opening + f"{phrase} blocks it." + suffix
            return opening + f"it's blocked while {phrase} is active." + suffix
        if end_text:
            return f"{site} is blocked until {end_text} by {phrase}." + suffix
        if mechanic == "always_on_schedule":
            return f"{site} is blocked by {phrase}." + suffix
        return f"{site} is blocked while {phrase} is active." + suffix
    if why in CATEGORY_WORDS:
        return f"{site} is blocked because it's in the {CATEGORY_WORDS[why]} category." + suffix
    title = clean_text((rule or {}).get("name"))
    if title and title.lower() != "blocked":
        return f"{site} is blocked by your rule called {title}." + suffix
    return f"{site} is blocked." + suffix


def policy_speech(policy):
    for entry in policy.get("blocked", []):
        entry["speech"] = format_block_speech(
            entry.get("domain"), entry.get("rule_name"), rule=entry,
            mechanic=entry.get("mechanic"), end=entry.get("deadline"), reset=entry.get("reset"),
            allow_only=entry.get("allow_only", False))
    return policy


def warmup_daemon(service: DaemonService):
    """Pre-warm LFM3, GLiDE MPS shaders, and VisionEvaluator to avoid cold-start delays."""
    print("[WARMUP] Starting pipeline model warmup...", flush=True)
    t_start = time.time()
    try:
        service.start_llama_server()
        test_summary = service.summarize_lfm3("Warmup test content", "Warmup", "example.com", "/")
        print(f"[WARMUP] LFM3 ready ({round((time.time() - t_start) * 1000, 1)}ms): {test_summary[:45]}...", flush=True)
    except Exception as e:
        print(f"[WARMUP] LFM3 warmup error: {e}", flush=True)

    t_glide = time.time()
    try:
        d_res = service.decision_engine.evaluate("[Warmup] This webpage is a test search engine.")
        print(f"[WARMUP] GLiDE MPS shaders compiled ({round((time.time() - t_glide) * 1000, 1)}ms): verdict={d_res.verdict}", flush=True)
    except Exception as e:
        print(f"[WARMUP] GLiDE warmup error: {e}", flush=True)

    t_vision = time.time()
    try:
        dummy_png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII="
        v_res, _ = service.vision_evaluator.evaluate_sparse_media(dummy_png, 5)
        print(f"[WARMUP] VisionEvaluator ready ({round((time.time() - t_vision) * 1000, 1)}ms): score={v_res}", flush=True)
    except Exception as e:
        print(f"[WARMUP] VisionEvaluator warmup error: {e}", flush=True)

    print(f"[WARMUP] Daemon ready in {round((time.time() - t_start) * 1000, 1)}ms", flush=True)


class DaemonHTTPHandler(BaseHTTPRequestHandler):
    def _send_json(self, status: int, data: dict):
        body = json.dumps(data, ensure_ascii=False).encode("utf-8")
        self.send_response(status)
        self.send_header("content-type", "application/json; charset=utf-8")
        self.send_header("content-length", str(len(body)))
        self.send_header("access-control-allow-origin", "*")
        self.send_header("access-control-allow-headers", "content-type, x-wae-bridge")
        self.end_headers()
        self.wfile.write(body)

    def do_OPTIONS(self):
        self.send_response(204)
        self.send_header("access-control-allow-origin", "*")
        self.send_header("access-control-allow-methods", "GET, POST, OPTIONS")
        self.send_header("access-control-allow-headers", "content-type, x-wae-bridge")
        self.end_headers()

    def do_GET(self):
        if self.path in ("/health", "/api/status"):
            self._send_json(200, {"status": "ok", "service": "wae-daemon", "port": 8765})
        elif self.path == "/api/policy":
            self._send_json(200, policy_speech(build_v2_policy()))
        elif self.path == "/api/policy-version":
            self._send_json(200, {"version": build_v2_policy()["version"]})
        elif self.path == "/api/policy-events":
            self.send_response(200)
            self.send_header("content-type", "text/event-stream")
            self.send_header("cache-control", "no-cache")
            self.send_header("access-control-allow-origin", "*")
            self.end_headers()
            last = ""
            for _ in range(60):
                version = build_v2_policy()["version"]
                if version != last:
                    self.wfile.write(f"event: version\ndata: {version}\n\n".encode("utf-8"))
                    self.wfile.flush()
                    last = version
                time.sleep(1)
        elif self.path == "/api/history":
            history = []
            hist_file = Path(os.environ.get("WAE_RUNTIME_DIR", str(ROOT / "data/runtime"))) / "evaluations.jsonl"
            if hist_file.exists():
                for line in hist_file.read_text(encoding="utf-8").splitlines():
                    if line.strip():
                        try:
                            history.append(json.loads(line))
                        except Exception:
                            pass
            self._send_json(200, {"count": len(history), "history": history[-50:]})
        elif self.path == "/bridge/next":
            self.send_response(204)
            self.end_headers()
        else:
            self._send_json(404, {"error": "not_found", "path": self.path})

    def do_POST(self):
        clen = int(self.headers.get("content-length", 0))
        raw_body = self.rfile.read(clen).decode("utf-8") if clen > 0 else "{}"
        try:
            req = json.loads(raw_body)
        except Exception:
            return self._send_json(400, {"error": "invalid_json"})

        if self.path == "/api/evaluate":
            url = req.get("url", "https://example.com")
            html = req.get("html", "")
            title = req.get("title", "")
            text = req.get("text")
            dom_method = req.get("dom_method")
            image_b64 = req.get("image_b64")
            force_evaluate = bool(req.get("force_evaluate", False))
            is_test = bool(req.get("is_test", False))
            chunks = req.get("chunks")
            total_extracted = int(req.get("total_extracted", 0))
            print(f"[EVAL REQUEST] url: {url} | title: {title[:40]} | method={dom_method} | chunks={len(chunks) if chunks else 0}", flush=True)
            res = SERVICE.evaluate_page(url, html, title, image_b64, force_evaluate=force_evaluate, is_test=is_test, text=text, dom_method=dom_method, chunks=chunks, total_extracted=total_extracted)
            print(f"[EVAL RESULT] verdict: {res.get('verdict')} | policy: {res.get('policy_triggered')} ({res.get('latency_ms')}ms)", flush=True)
            if res.get("verdict") == "BLOCK" and not is_test:
                reason = res.get("policy_triggered") or "blocked"
                speech = format_block_speech(url, reason)
                emit_block_handoff(url, reason, speech=speech)
            self._send_json(200, res)
        elif self.path == "/api/block-handoff":
            domain = clean_text(req.get("domain") or "", 253).lower().lstrip(".")
            if not domain:
                return self._send_json(400, {"error": "domain_required"})
            policy = build_v2_policy()
            entry = next((item for item in policy["blocked"] if item["domain"] == domain or
                          (item["domain"] != "*" and domain.endswith("." + item["domain"]))), None)
            entry = entry or {}
            reason = str(req.get("reason") or entry.get("rule_name") or "blocked")
            speech = format_block_speech(domain, reason, rule=entry, mechanic=entry.get("mechanic"),
                                         end=entry.get("deadline"), reset=entry.get("reset"),
                                         allow_only=entry.get("allow_only", False),
                                         include_pass=bool(req.get("include_pass")),
                                         pass_status=req.get("pass_status"))
            handoff = emit_block_handoff(domain, reason, speech=speech)
            self._send_json(200, {"ok": bool(handoff), "id": (handoff or {}).get("id")})
        elif self.path == "/api/evaluate-chunks":
            chunks = req.get("chunks", [])
            total_extracted = int(req.get("total_extracted", len(chunks)))
            c_res = SERVICE.chunk_evaluator.evaluate_chunks(chunks, total_extracted=total_extracted)
            self._send_json(200, {
                "flagged_ids": c_res.flagged_ids, "flagged_count": c_res.flagged_count,
                "flag_ratio": c_res.flag_ratio, "escalate_to_block": c_res.escalate_to_block,
                "details": c_res.details
            })
        elif self.path == "/bridge/hello":
            self._send_json(200, {"ok": True, "bridge": 3, "service": "wae-stage0"})
        elif self.path == "/bridge/result":
            self._send_json(200, {"ok": True})
        else:
            self._send_json(404, {"error": "not_found", "path": self.path})

    def log_message(self, format, *args):
        pass


def create_server(host: str = "127.0.0.1", port: int = 8765) -> HTTPServer:
    return ThreadingHTTPServer((host, port), DaemonHTTPHandler)


if __name__ == "__main__":
    warmup_daemon(SERVICE)
    server = create_server()
    print("Starting WAE daemon on http://127.0.0.1:8765...", flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        print("\nStopping daemon...", flush=True)
    finally:
        SERVICE.stop_llama_server()
