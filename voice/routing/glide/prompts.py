"""Verbatim Pass K prompts, labels, and thresholds. No brand names are sent to the model."""

import re

PIVOT_CUES = tuple(re.compile(pattern, re.IGNORECASE) for pattern in (
    r"\bactually\s+no\b", r"\bwait\s+no\b", r"\bscratch\s+that\b",
    r"\bcancel\s+that\b", r"\bforget\s+that\b", r"\bforget\s+it\b",
    r"\bnever\s+mind\b", r"\bon\s+second\s+thought\b", r"\bshouldn['’]t\b",
    r"\bactually\b", r"\bwait\b", r"\bno\b", r"\binstead\b", r"\bcancel\b",
))
FILLER_WORDS = {"ah", "er", "erm", "hmm", "hm", "like", "uh", "uhh", "um", "umm", "well"}
STANDALONE_CANCELS = {
    "never mind", "forget it", "forget that", "scratch that", "cancel", "cancel that",
}
STAGE_CANCELS = {"never mind", "forget it"}

BRANCH_GATE = {
    "change_state": "tier2a_change_state",
    "inspect_state": "tier2b_inspect_state",
    "conversation_or_help": "tier2c_conversation_or_help",
}

SCOPE_QUESTION = (
    "Is the user talking about a computer website/app blocking tool or their screen-time "
    "and focus habits, OR is the message gibberish, unrelated real-world speech, or a "
    "request for an unsupported general-assistant feature?"
)
SCOPE_OPTIONS = {
    "in_scope_blocker_or_habits": (
        "The user is talking about website/app blocking rules, block schedules, block "
        "countdown timers, temporary unblock passes, the app's own floating pill UI "
        "(theme/corner/quiet timer), app voice or spoken-response settings, brief polite "
        "acknowledgments to the assistant, OR expressing anger, frustration, hyperbole, "
        "or venting about screens, laptops, scrolling, or self-control habits."
    ),
    "out_of_scope_or_gibberish": (
        "The message is gibberish, a standalone swear with no topic, a cancelled thought "
        "('never mind'), a real-world physical/phone remark (front door, stove, charger, "
        "envelope, pasta, road speed, blocking a phone number/contact), OR a general "
        "computer/assistant request this blocker does not support (alarms, current time "
        "of day, music, weather, reminders, email, math, laptop volume/brightness)."
    ),
}

SPLIT_QUESTION = (
    "Is this a clear and literal request for a missing feature or operating-system "
    "control, emotional or hyperbolic venting, OR gibberish, a microphone test, or a "
    "cancelled thought?"
)
SPLIT_OPTIONS = {
    "unsupported_feature_request": (
        "A serious, literal request for a feature or operating-system control this "
        "blocker does not support, such as an alarm, current time, music, weather, "
        "reminders, email, math, laptop volume, or a phone/contact task."
    ),
    "emotional_venting_or_hyperbole": (
        "Absurd, figurative, or physically destructive exaggeration or frustration about "
        "devices, screens, apps, or self-control, such as burning or smashing a laptop; "
        "it is not a literal command to change a blocking rule."
    ),
    "gibberish_or_aborted": (
        "Nonsense or garbled speech, standalone curses, microphone tests or sound checks "
        "(such as 'hello test one two'), or a cancelled thought such as 'never mind'."
    ),
}

TIER1_QUESTION = "Which broad outcome best matches the user's request?"
TIER1_OPTIONS = {
    "change_state": "The user is asking to make, alter, remove, or temporarily bypass a blocking setting.",
    "inspect_state": (
        "The user is asking to view or check current rules, limits, blocks, or passes. "
        "Asking why a specific website or app is currently blocked counts as checking live block status."
    ),
    "conversation_or_help": (
        "The user wants an explanation, capability information, coaching, or general "
        "conversation rather than a setting change or status lookup."
    ),
}

GATE_QUESTIONS = {
    "tier2a_change_state": "Which specific request type best matches the user?",
    "tier2b_inspect_state": "Which specific request type best matches the user?",
    "tier2c_conversation_or_help": "Which specific request type best matches the user?",
}

TIER2A_OPTIONS = {
    "create_rule": "Create a new blocking rule, schedule, or usage limit.",
    "edit_rule": "Change an existing rule, including moving or adjusting its start time, end time, or active days.",
    "delete_rule": "Remove an existing blocking rule or limit.",
    "request_pass": "Temporarily bypass a block or request a short pass.",
    "change_ui_setting": (
        "Change the app's own floating pill settings, including theme, corner, quiet "
        "timer, or spoken responses. Do not select for laptop system volume, brightness, "
        "or operating-system settings."
    ),
    "none_of_these": "The request does not fit any of the listed change actions, so route back to the broader choice.",
}
TIER2B_OPTIONS = {
    "check_countdowns": "View active countdowns, ask when a current block ends, or ask how much time remains.",
    "list_rules": "View the user's existing rules or schedules.",
    "check_blocked_status": "Ask whether a site or app is currently blocked or accessible.",
    "check_passes": "View available, active, or used temporary passes.",
    "none_of_these": "The request is not one of these status lookups, so route back to the broader choice.",
}
TIER2C_OPTIONS = {
    "explain_term": "Explain the meaning of a term or feature.",
    "ask_capability": (
        "Answer whether a feature is supported, such as a question starting 'Can you' "
        "or 'Are ... supported', without asking to perform the action now."
    ),
    "coaching_or_venting": "Respond to difficulty, frustration, or a request for practical encouragement.",
    "none_of_these": "The user is not asking for one of these kinds of help, so route back to the broader choice.",
}
TIER2_OPTIONS = {
    "tier2a_change_state": TIER2A_OPTIONS,
    "tier2b_inspect_state": TIER2B_OPTIONS,
    "tier2c_conversation_or_help": TIER2C_OPTIONS,
}

CAPABILITY_QUESTION = (
    "The user phrased this as a question. Are they asking in general what the app is "
    "capable of or supports (with no specific target or change to execute right now), "
    "OR are they politely asking the app to perform a specific change right now?"
)
CAPABILITY_OPTIONS = {
    "perform_specific_change_now": "The user politely asks the app to perform a specific change now, such as blocking a named site.",
    "ask_general_capability": (
        "The user asks generally about supported features or hypothetically whether "
        "something is possible, such as 'Can this app...' or 'Would the app let me...', "
        "without asking it to act now."
    ),
}

LITERAL_GUARD_QUESTION = (
    "Is the user giving a serious, literal command to change a specific blocking rule, "
    "pass, or app setting right now, OR are they exaggerating/using hyperbole (like "
    "locking themselves out of the whole internet forever), venting frustration, or "
    "pleading/bargaining without a concrete rule command?"
)
LITERAL_GUARD_OPTIONS = {
    "literal_specific_command": "The user is seriously and literally asking for a specific blocking rule, pass, or app setting change now.",
    "hyperbole_venting_or_bargaining": "The user is exaggerating, venting frustration, or pleading/bargaining without a concrete rule command.",
}

REVERSAL_QUESTION = (
    "Ignore earlier requests the speaker took back. Judge only the clean final request "
    "after the last self-correction. Is the final intent to cancel/keep things "
    "unchanged, make a change, or ask for read-only information/talk?"
)
REVERSAL_OPTIONS = {
    "final_abort_or_keep_as_is": (
        "Their final decision is to cancel, back out, abort the request, or leave things "
        "blocked/unchanged (e.g., 'never mind', 'forget it', 'no I shouldn't, leave it blocked')."
    ),
    "final_wants_change": (
        "Their final decision at the end is to actively make a change (block a site, "
        "grant a pass, delete/edit a rule, seal or unseal a rule)."
    ),
    "final_wants_info_or_talk": (
        "They cancelled an action or changed direction and their final decision at the "
        "end is to ask a read-only question (like checking remaining time or block "
        "status) or talk/vent."
    ),
}
INFO_ROUTE_QUESTION = (
    "Based ONLY on the user's final decision after self-correction, are they asking for "
    "a read-only lookup of current blocking rules, passes, countdowns, or block status, "
    "OR are they asking for conversation, an explanation, or support?"
)
INFO_ROUTE_OPTIONS = {
    "inspect_state": "The final decision requests a read-only lookup of current rules, passes, remaining time, or block status.",
    "conversation_or_help": "The final decision asks for conversation, an explanation, or support, without a read-only lookup.",
}

CONFIRM_GUARD_QUESTION = (
    "The app is waiting for final confirmation. Is the user explicitly saying YES to "
    "save and apply it right now, or are they hesitating, asking to wait, or declining?"
)
CONFIRM_GUARD_OPTIONS = {
    "explicit_yes_now": (
        "The user clearly approves the complete pending draft now, including direct "
        "confirmations such as 'Confirm the rule', 'Yes, save it', or 'Go ahead'."
    ),
    "hesitate_wait_or_decline": "The user has not approved it now: they are hesitating, asking to wait, changing their mind, or declining.",
}
DRAFT_OPTIONS = {
    "answer_current_stage": (
        "Supply the specific value requested by the current prompt in the open draft; a "
        "live status question such as 'what's blocked right now?' is not an answer to that prompt."
    ),
    "confirm_pending": "Approve the complete pending draft so it can be applied.",
    "modify_previous_slot": "Change a detail already supplied in the open draft.",
    "ask_about_current_stage": (
        "Ask what the current draft step or option means; a question about an unrelated "
        "feature or a live status check is a new unrelated request."
    ),
    "cancel_draft": "Cancel or discard the open draft without applying it.",
    "new_unrelated_request": "Switch to a completely unrelated task, such as checking current status or changing audio settings.",
}

RECENT_SPLIT_QUESTION = (
    "Does the user's message leave the target website, app, or rule unnamed (relying on "
    "words like 'it', 'that', 'that one', 'instead', or 'do that' from the previous "
    "turn), OR does it stand on its own by naming its own topic, site, app, or setting?"
)
RECENT_SPLIT_OPTIONS = {
    "follow_up_on_previous": "The target is unnamed and the message relies on the previous turn, such as 'it', 'that', 'instead', or 'do that'.",
    "new_unrelated_request": "The message names its own topic, site, app, or setting and does not rely on the previous turn.",
}
RECENT_ACTION_GUARD = (
    "Ignore any brief polite opener or acknowledgment like 'thanks', 'got it', or "
    "'that's helpful'. Does the user's actual request or question already name its own "
    "target (such as a specific website, app, rule, or setting), OR is the target "
    "missing and replaced by a pronoun like 'it', 'that', or 'that one'?"
)
RECENT_ACTION_OPTIONS = {
    "action_missing_target": "After ignoring any polite opener, the actual request leaves the website, app, rule, or setting unnamed and relies on a previous-turn pronoun.",
    "action_names_own_target": "The actual request names its own target, such as Reddit, Instagram, a news site, a school portal, or a named rule, even if it starts with thanks or got it.",
}

SEAL_GUARD_QUESTION = (
    "Is the user actively choosing a strict lock or edit-delay method right now, or are "
    "they refusing a lock, changing a rule duration/detail, or asking a question?"
)
SEAL_GUARD_OPTIONS = {
    "actively_choosing_seal_method": "The user explicitly chooses a strict schedule lock or a delay before future edits take effect.",
    "refusing_editing_or_asking": "The user refuses a lock, changes a duration or rule detail, asks a question, or is not actively choosing an enforcement method.",
}
SEAL_POLARITY_GUARD = (
    "Look strictly at whether the user is saying YES or NO. Is the user rejecting, "
    "refusing, or saying NO to locking or delaying changes (such as 'no schedule lock', "
    "'don't lock it', 'skip the seal', 'without a lock'), OR are they positively asking "
    "to turn that lock or delay ON?"
)
SEAL_POLARITY_OPTIONS = {
    "positively_requesting_lock": "The user explicitly says yes to turning a schedule lock or edit-delay method on; mentioning a lock is not enough.",
    "rejecting_or_refusing_lock": (
        "The user says no or not to lock or delay changes. This includes 'no schedule "
        "lock', 'don't use a schedule lock', 'skip the queued delay seal', 'without any "
        "delay or lock', and requests for only a plain block duration."
    ),
}
SEAL_CHOICE_OPTIONS = {
    "sealed": "Require a firm lock that prevents an early bypass or removal.",
    "unsealed": "Choose to leave the new rule editable so it can be changed or bypassed; this is not a request for a temporary pass or a question.",
    "none_of_these": "The user has not chosen either seal state or is asking for something else.",
}
SEAL_METHOD_OPTIONS = {
    "schedule_locked": "Choose to lock this rule until its schedule or timer ends. Only select this when the user is actively choosing this enforcement method.",
    "queued_delay_seal": "Choose a delayed-change seal: future edits take effect after a waiting period. Only select this when the user actively chooses this enforcement method; it does not delay the initial block.",
    "none_of_these": "Choose this when the user asks how a method works, states a plain block duration instead of choosing a seal method, expresses uncertainty, or otherwise does not actively choose an enforcement method.",
}
