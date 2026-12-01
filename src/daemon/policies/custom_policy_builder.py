"""Compile a plain-English boundary into a declarative 3-tier GLiDE pack config."""

import hashlib
import json
from pathlib import Path
import re
import sys
import urllib.parse
from typing import Optional

try:
    from .policy_pack_loader import PACKS_DIR
except ImportError:
    from src.daemon.policies.policy_pack_loader import PACKS_DIR

STOPWORDS = {
    "a", "an", "and", "are", "but", "for", "from", "into", "not", "only", "or",
    "that", "the", "their", "this", "to", "with", "you", "your", "just", "about",
    "allow", "block", "site", "sites", "page", "pages", "when", "unless",
}
ALLOW_INTENT = ["tutorial", "guide", "learn", "study", "read", "documentation", "reference", "course"]
BLOCK_INTENT = ["play", "buy", "stream", "download", "watch", "shop", "order", "browse", "sign up"]
ALLOW_OVERRIDES = ["games", "music", "shopping", "food_delivery"]


def slugify(text: str) -> str:
    slug = re.sub(r"[^a-z0-9]+", "-", (text or "").lower()).strip("-")
    return (slug or "policy")[:40].rstrip("-")


def extract_signals(boundary: str, limit: int = 8) -> list:
    tokens = re.findall(r"[a-z][a-z0-9+]{2,}", (boundary or "").lower())
    signals = []
    for token in tokens:
        if token in STOPWORDS or token in signals:
            continue
        signals.append(token)
        if len(signals) >= limit:
            break
    return signals


def build_pack(boundary: str, effect: str, name: Optional[str] = None) -> dict:
    if effect not in ("allow", "block"):
        raise ValueError("effect must be 'allow' or 'block'")
    signals = extract_signals(boundary)
    if not signals:
        raise ValueError("boundary has no usable terms")
    intent_signals = signals + (ALLOW_INTENT if effect == "allow" else BLOCK_INTENT)
    return {
        "id": f"custom_{slugify(boundary)}",
        "name": name or boundary[:80],
        "effect": effect,
        "hard_safety": False,
        "version": 1,
        "overrides": ALLOW_OVERRIDES if effect == "allow" else [],
        "tree": {
            "gate": {
                "node": "gate",
                "instructions": f"Is this page about: {boundary.strip()}?",
                "signals": signals,
                "min_hits": 1,
            },
            "intent": {
                "node": "intent",
                "instructions": f"Confirm the page's purpose matches: {boundary.strip()}.",
                "signals": intent_signals,
                "min_hits": 1,
            },
            "boundary": {
                "node": "boundary",
                "instructions": "Do not override hard safety policies (nsfw, streaming).",
                "exempt_signals": [],
                "veto_on_exempt": False,
            },
        },
    }


def save_pack(cfg: dict, packs_dir: Path = PACKS_DIR) -> Path:
    packs_dir.mkdir(parents=True, exist_ok=True)
    path = packs_dir / f"{cfg['id']}.json"
    path.write_text(json.dumps(cfg, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    return path


SUPPORT = Path.home() / "Library" / "Application Support" / "Leko"
RULES_FILE = SUPPORT / "rules.json"
USAGE_FILE = SUPPORT / "rules.usage-state.json"
PASS_FILE = SUPPORT / "rules.pass-state.json"


_LAST_GOOD_V2_POLICY = {"policy": None}


def load_rule_file(path, default):
    try:
        text = Path(path).read_text(encoding="utf-8")
    except OSError:
        return default
    try:
        data = json.loads(text)
    except ValueError as error:
        raise ValueError(f"invalid JSON in {path}") from error
    return data if isinstance(data, dict) else default


def period_key(moment, period):
    if period == "weekly":
        return moment.strftime("%G-W%V")
    if period == "monthly":
        return moment.strftime("%Y-%m")
    return moment.strftime("%Y-%m-%d")


def time_active(rule, moment):
    schedule = rule.get("schedule") or {}
    based = schedule.get("time_based") or {"kind": "always_on_schedule"}
    kind = based.get("kind")
    if kind == "one_time_schedule":
        try:
            from datetime import datetime
            start = datetime.fromisoformat(str(based.get("start_at", "")).replace("Z", "+00:00"))
            end = datetime.fromisoformat(str(based.get("end_at", "")).replace("Z", "+00:00"))
            return start <= moment <= end
        except ValueError:
            return True
    if kind == "routine_schedule":
        weekday = (moment.weekday() + 1) % 7
        days = based.get("days") or []
        if days and weekday not in [int(day) for day in days if str(day).isdigit()]:
            return False
        minute = moment.hour * 60 + moment.minute
        return any(int(w.get("start_minute", 0)) <= minute <= int(w.get("end_minute", 1440))
                   for w in based.get("windows", []) if isinstance(w, dict))
    return True


def pass_window(rule, pass_state, moment):
    entry = (pass_state.get("passes") or {}).get(rule.get("id")) if isinstance(pass_state, dict) else None
    if not isinstance(entry, dict) or not entry.get("earned_at"):
        return None
    try:
        from datetime import datetime, timedelta
        earned = datetime.fromisoformat(str(entry["earned_at"]).replace("Z", "+00:00"))
    except ValueError:
        return None
    length = ((rule.get("pass") or {}).get("length") or {})
    if length.get("kind") == "rest_of_day_pass":
        end = earned.replace(hour=23, minute=59, second=59)
    else:
        end = earned + timedelta(minutes=int(length.get("minutes", 10)))
    if not (earned <= moment <= end):
        return None
    return end


def limit_exhausted(rule, usage, moment):
    based = (rule.get("schedule") or {}).get("usage_based") or {}
    key = period_key(moment, based.get("period", "daily"))
    entry = (usage.get("rules") or {}).get(rule.get("id"), {}) if isinstance(usage, dict) else {}
    entry = entry.get(key, entry) if isinstance(entry, dict) else {}
    if based.get("kind") == "time_limit":
        used = float(entry.get("active_seconds", 0))
        return used >= float(based.get("minutes", 0)) * 60
    if based.get("kind") == "session_limit":
        sessions = int(entry.get("sessions", 0))
        return sessions >= int(based.get("max_sessions", 0))
    return False


def target_sites(target):
    if not isinstance(target, dict):
        return []
    for key in ("sites", "allowed_sites", "topics"):
        value = target.get(key)
        if isinstance(value, list):
            return [str(item).lower().lstrip(".") for item in value]
    return []


def site_blocked(rule, domain):
    kind = (rule.get("target") or {}).get("kind")
    sites = target_sites(rule.get("target"))
    if kind == "specific_websites":
        return any(site == domain or domain.endswith("." + site) for site in sites)
    if kind == "allow_only_websites":
        return not any(site == domain or domain.endswith("." + site) for site in sites)
    if kind == "topic_detected_websites":
        return True
    return False


SAFETY_REASONS = {"nsfw", "nsfw_visual", "nsfw_chunk_density", "hard_safety:nsfw"}
CATEGORY_WORDS = {
    "streaming": "streaming", "social_media": "social media", "shopping": "shopping",
    "games": "gaming", "gambling": "gambling", "news": "news",
    "food_delivery": "food delivery", "ai_chatbots": "AI chatbot",
    "manga_comics": "manga and comics", "language_arts": "language arts",
    "coding": "coding", "music": "music", "work": "work", "email": "email",
    "math": "math", "education": "education",
}
MECHANICS = {
    "always_on_schedule": "always-on schedule", "one_time_schedule": "one-time schedule",
    "routine_schedule": "routine schedule", "time_limit": "time limit",
    "session_limit": "session limit",
}


def display_site(domain):
    text = str(domain or "")
    if "://" in text:
        text = urllib.parse.urlparse(text).hostname or ""
    host = re.sub(r"[^A-Za-z0-9.-]", "", text)[:253]
    return host.strip(".").lower() or "This site"


def display_time(value):
    if not value:
        return ""
    try:
        from datetime import datetime
        moment = datetime.fromisoformat(str(value).replace("Z", "+00:00"))
        return moment.strftime("%I:%M %p").lstrip("0")
    except ValueError:
        return re.sub(r"\s+", " ", str(value))[:40].strip()


def copy_slot(rule, mechanic):
    term = MECHANICS.get(mechanic, mechanic)
    title = re.sub(r"\s+", " ", str((rule or {}).get("name") or "")).strip()
    if title and title.lower() != "blocked":
        return f"the {term} in your rule called {title}"
    return f"your {term}"


def reset_phrase(period):
    if period == "weekly":
        return "at the start of the week"
    if period == "monthly":
        return "at the start of the month"
    return "at midnight tonight"


def build_v2_policy(rules_file=RULES_FILE, usage_file=USAGE_FILE, pass_file=PASS_FILE, now=None):
    from datetime import datetime, timezone
    moment = now or datetime.now(timezone.utc)
    try:
        store = load_rule_file(rules_file, {"version": 1, "rules": []})
        usage = load_rule_file(usage_file, {})
        passes = load_rule_file(pass_file, {"version": 1, "passes": {}})
    except ValueError:
        if _LAST_GOOD_V2_POLICY["policy"] is not None:
            return _LAST_GOOD_V2_POLICY["policy"]
        store, usage, passes = {"version": 1, "rules": []}, {}, {"version": 1, "passes": {}}
    entries = []
    for rule in store.get("rules", []) if isinstance(store, dict) else []:
        if not isinstance(rule, dict) or not rule.get("enabled", True):
            continue
        if not time_active(rule, moment):
            continue
        end = pass_window(rule, passes, moment)
        state = "pass_active" if end else ("limit_finished" if limit_exhausted(rule, usage, moment) else "blocked")
        if state == "pass_active":
            continue
        sites = target_sites(rule.get("target"))
        kind = (rule.get("target") or {}).get("kind")
        domains = ["*"] if kind == "allow_only_websites" else sites
        deadline = None
        based = (rule.get("schedule") or {}).get("time_based") or {}
        if based.get("kind") == "one_time_schedule":
            deadline = str(based.get("end_at", ""))[:16].replace("T", " ")
        elif based.get("kind") == "routine_schedule":
            minute = moment.hour * 60 + moment.minute
            ends = [int(w.get("end_minute", 0)) for w in based.get("windows", [])
                    if isinstance(w, dict) and int(w.get("end_minute", 0)) > minute]
            if ends:
                soon = min(ends)
                deadline = moment.replace(hour=soon // 60, minute=soon % 60, second=0).isoformat()
        mechanic = based.get("kind")
        usage = (rule.get("schedule") or {}).get("usage_based") or {}
        if state == "limit_finished":
            mechanic = usage.get("kind")
        reset = reset_phrase(usage.get("period", "daily")) if state == "limit_finished" else None
        for domain in domains:
            entries.append({
                "domain": domain, "rule_id": rule.get("id", ""), "rule_name": rule.get("name", ""),
                "state": state, "deadline": deadline, "pass_active": False, "mechanic": mechanic,
                "allow_only": kind == "allow_only_websites", "reset": reset,
            })
    snapshot = {
        "version": hashlib.sha256(json.dumps(entries, sort_keys=True).encode()).hexdigest()[:16],
        "generated_at": moment.isoformat(),
        "allow_only": any((r.get("target") or {}).get("kind") == "allow_only_websites"
                          for r in store.get("rules", []) if isinstance(r, dict)),
        "blocked": entries,
        "allowed": [site for rule in store.get("rules", []) if isinstance(rule, dict)
                    for site in target_sites(rule.get("target"))
                    if (rule.get("target") or {}).get("kind") == "allow_only_websites"],
    }
    _LAST_GOOD_V2_POLICY["policy"] = snapshot
    return snapshot


def main(argv=None) -> int:
    import argparse

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("boundary", help="plain-English boundary, e.g. 'Block impulse shopping sites'")
    parser.add_argument("--effect", choices=("allow", "block"), required=True)
    parser.add_argument("--name", default=None)
    args = parser.parse_args(argv)
    cfg = build_pack(args.boundary, args.effect, args.name)
    path = save_pack(cfg)
    print(json.dumps({"saved": str(path), "id": cfg["id"], "effect": cfg["effect"]}, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
