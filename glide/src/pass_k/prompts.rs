pub const PIVOT_CUE_PATTERNS: &[&str] = &[
    r"(?i)\bactually\s+no\b",
    r"(?i)\bwait\s+no\b",
    r"(?i)\bscratch\s+that\b",
    r"(?i)\bcancel\s+that\b",
    r"(?i)\bforget\s+that\b",
    r"(?i)\bforget\s+it\b",
    r"(?i)\bnever\s+mind\b",
    r"(?i)\bon\s+second\s+thought\b",
    r"(?i)\bshouldn['\u{2019}]t\b",
    r"(?i)\bactually\b",
    r"(?i)\bwait\b",
    r"(?i)\bno\b",
    r"(?i)\binstead\b",
    r"(?i)\bcancel\b",
];

pub const FILLER_WORDS: &[&str] = &[
    "ah", "er", "erm", "hmm", "hm", "like", "uh", "uhh", "um", "umm", "well",
];

pub const STANDALONE_CANCELS: &[&str] = &[
    "never mind", "forget it", "forget that", "scratch that", "cancel", "cancel that",
];

pub const STAGE_CANCELS: &[&str] = &["never mind", "forget it"];

pub const SCOPE_QUESTION: &str = "Is the user talking about a computer website/app blocking tool or their screen-time and focus habits, OR is the message gibberish, unrelated real-world speech, or a request for an unsupported general-assistant feature?";

pub const SCOPE_OPTIONS: &[(&str, &str)] = &[
    ("in_scope_blocker_or_habits", "The user is talking about website/app blocking rules, block schedules, block countdown timers, temporary unblock passes, the app's own floating pill UI (theme/corner/quiet timer), app voice or spoken-response settings, brief polite acknowledgments to the assistant, questions about what the assistant or this app can do, questions about what this app's words mean (target, schedule, seal, pass, policy pack, custom rule, Pomodoro), requests for help focusing, concentrating, or not getting distracted, urges or cravings to use a site or app (such as wanting one more video), OR expressing anger, frustration, hyperbole, or venting about screens, laptops, scrolling, or self-control habits."),
    ("out_of_scope_or_gibberish", "The message is gibberish, a standalone swear with no topic, a cancelled thought ('never mind'), a real-world physical/phone remark (front door, stove, charger, envelope, pasta, road speed, blocking a phone number/contact), OR a general computer/assistant request this blocker does not support (alarms, current time of day, music, weather, reminders, email, math, laptop volume/brightness)."),
];

pub const SPLIT_QUESTION: &str = "Is this a clear and literal request for a missing feature or operating-system control, emotional or hyperbolic venting, OR gibberish, a microphone test, or a cancelled thought?";

pub const SPLIT_OPTIONS: &[(&str, &str)] = &[
    ("unsupported_feature_request", "A serious, literal request for a feature or operating-system control this blocker does not support, such as an alarm, current time, music, weather, reminders, email, math, laptop volume, or a phone/contact task."),
    ("emotional_venting_or_hyperbole", "Absurd, figurative, or physically destructive exaggeration or frustration about devices, screens, apps, or self-control, such as burning or smashing a laptop; it is not a literal command to change a blocking rule."),
    ("gibberish_or_aborted", "Nonsense or garbled speech, standalone curses, microphone tests or sound checks (such as 'hello test one two'), or a cancelled thought such as 'never mind'."),
];

pub const TIER1_QUESTION: &str = "Which broad outcome best matches the user's request?";

pub const TIER1_OPTIONS: &[(&str, &str)] = &[
    ("change_state", "The user is asking to make, alter, turn off, remove, or temporarily bypass a blocking setting."),
    ("inspect_state", "The user is asking to view or check current rules, limits, blocks, or passes. Asking why a specific website or app is currently blocked counts as checking live block status."),
    ("conversation_or_help", "The user wants an explanation of a term, capability information, help focusing, coaching about an urge or a feeling, or general conversation rather than a setting change or status lookup."),
];

pub const GATE_QUESTION_TIER2: &str = "Which specific request type best matches the user?";

pub const TIER2A_OPTIONS: &[(&str, &str)] = &[
    ("create_rule", "Create a new blocking rule, schedule, or usage limit."),
    ("edit_rule", "Change an existing rule: turn off, switch off, or pause a block, rule, or schedule (such as 'turn off YouTube', 'turn off blocking for Twitter', or 'turn my Instagram block off'), extend it, or move its start time, end time, or active days."),
    ("delete_rule", "Delete or remove an existing blocking rule or limit for good, using words like delete or remove."),
    ("request_pass", "Temporarily bypass a block or request a short pass."),
    ("change_ui_setting", "Change the app's own floating pill settings, including theme, corner, quiet timer, or spoken responses. Do not select for laptop system volume, brightness, or operating-system settings."),
    ("none_of_these", "The user is not asking this app to make a change (such as a wish, advice someone gave, or what someone else did), or the request does not fit any of the listed change actions, so route back to the broader choice."),
];

pub const TIER2B_OPTIONS: &[(&str, &str)] = &[
    ("check_countdowns", "View active countdowns, ask when a current block ends, or ask how much time remains."),
    ("list_rules", "View the user's existing rules or schedules."),
    ("check_blocked_status", "Ask whether a site or app is currently blocked or accessible."),
    ("check_passes", "View available, active, or used temporary passes."),
    ("none_of_these", "The request is not one of these status lookups, so route back to the broader choice."),
];

pub const TIER2C_OPTIONS: &[(&str, &str)] = &[
    ("explain_term", "Explain what a word or feature of this app means, such as target, schedule, seal, pass, policy pack, custom rule, or Pomodoro."),
    ("ask_capability", "Answer whether a feature is supported, such as a question starting 'Can you' or 'Are ... supported', without asking to perform the action now."),
    ("practical_focus_help", "Give practical help to focus, concentrate, stay on task, or stop getting distracted or procrastinating."),
    ("coaching_or_venting", "Respond to an urge or craving to use a site or app, or to venting, complaining, frustration, guilt, or wishes about screen time and apps."),
    ("none_of_these", "The user is not asking for one of these kinds of help, so route back to the broader choice."),
];

/// Stage 0 runs only when a frame is open. Its state is the frame summary and the latest words,
/// never the chat log.
pub const STAGE0_QUESTION: &str = "Maeve and the user have something open, described after 'Open:'. How do the user's latest words relate to that open item?";

pub const STAGE0_OPTIONS: &[(&str, &str)] = &[
    ("answers_question", "The latest words give what Maeve just asked for about the open item, such as a site name, a length of time (like 'ninety minutes' or 'until lunch'), or a yes."),
    ("changes_current", "The latest words ask to change the open item itself, such as adding or removing a site, making it longer or shorter, or changing when it ends, often with words like it, that, too, or instead."),
    ("new_topic", "The latest words do not answer or change the open item: a question about rules, passes, when a block ends, time left, terms, or what Maeve can do, a request for focus help, a feeling or urge, or a different request."),
];

/// The longest frame summary Stage 0 is given.
pub const FRAME_SUMMARY_CHARS: usize = 160;

pub const CAPABILITY_QUESTION: &str = "The user phrased this as a question. Are they asking in general what the app is capable of or supports (with no specific target or change to execute right now), OR are they politely asking the app to perform a specific change right now?";

pub const CAPABILITY_OPTIONS: &[(&str, &str)] = &[
    ("perform_specific_change_now", "The user politely asks the app to perform a specific change now, such as blocking a named site."),
    ("ask_general_capability", "The user asks generally about supported features or hypothetically whether something is possible, such as 'Can this app...' or 'Would the app let me...', without asking it to act now."),
];

pub const LITERAL_GUARD_QUESTION: &str = "Is the user giving a serious, literal command to change a specific blocking rule, pass, or app setting right now, OR are they exaggerating/using hyperbole (like locking themselves out of the whole internet forever), venting frustration, or pleading/bargaining without a concrete rule command?";

pub const LITERAL_GUARD_OPTIONS: &[(&str, &str)] = &[
    ("literal_specific_command", "The user is seriously and literally asking for a specific blocking rule, pass, or app setting change now."),
    ("hyperbole_venting_or_bargaining", "The user is exaggerating, venting frustration, pleading/bargaining, or telling what someone else did or said, without a concrete rule command for this app now."),
];

pub const REVERSAL_QUESTION: &str = "Ignore earlier requests the speaker took back. Judge only the clean final request after the last self-correction. Is the final intent to cancel/keep things unchanged, make a change, or ask for read-only information/talk?";

pub const REVERSAL_OPTIONS: &[(&str, &str)] = &[
    ("final_abort_or_keep_as_is", "Their final decision is to cancel, back out, abort the request, or leave things blocked/unchanged (e.g., 'never mind', 'forget it', 'no I shouldn't, leave it blocked')."),
    ("final_wants_change", "Their final decision at the end is to actively make a change (block a site, grant a pass, delete/edit a rule, seal or unseal a rule)."),
    ("final_wants_info_or_talk", "They cancelled an action or changed direction and their final decision at the end is to ask a read-only question (like checking remaining time or block status) or talk/vent."),
];

pub const INFO_ROUTE_QUESTION: &str = "Based ONLY on the user's final decision after self-correction, are they asking for a read-only lookup of current blocking rules, passes, countdowns, or block status, OR are they asking for conversation, an explanation, or support?";

pub const INFO_ROUTE_OPTIONS: &[(&str, &str)] = &[
    ("inspect_state", "The final decision requests a read-only lookup of current rules, passes, remaining time, or block status."),
    ("conversation_or_help", "The final decision asks for conversation, an explanation, or support, without a read-only lookup."),
];

pub const CONFIRM_GUARD_QUESTION: &str = "The app is waiting for final confirmation. Is the user explicitly saying YES to save and apply it right now, or are they hesitating, asking to wait, or declining?";

pub const CONFIRM_GUARD_OPTIONS: &[(&str, &str)] = &[
    ("explicit_yes_now", "The user clearly approves the complete pending draft now, including direct confirmations such as 'Confirm the rule', 'Yes, save it', or 'Go ahead'."),
    ("hesitate_wait_or_decline", "The user has not approved it now: they are hesitating, asking to wait, changing their mind, or declining."),
];

pub const DRAFT_OPTIONS: &[(&str, &str)] = &[
    ("answer_current_stage", "Supply the specific value requested by the current prompt in the open draft; a live status question such as 'what's blocked right now?' is not an answer to that prompt."),
    ("confirm_pending", "Approve the complete pending draft so it can be applied."),
    ("modify_previous_slot", "Change a detail already supplied in the open draft."),
    ("ask_about_current_stage", "Ask what the current draft step or option means; a question about an unrelated feature or a live status check is a new unrelated request."),
    ("cancel_draft", "Cancel or discard the open draft without applying it."),
    ("new_unrelated_request", "Switch to a completely unrelated task, such as checking current status or changing audio settings."),
];

pub const RECENT_SPLIT_QUESTION: &str = "Does the user's message leave the target website, app, or rule unnamed (relying on words like 'it', 'that', 'that one', 'instead', or 'do that' from the previous turn), OR does it stand on its own by naming its own topic, site, app, or setting?";

pub const RECENT_SPLIT_OPTIONS: &[(&str, &str)] = &[
    ("follow_up_on_previous", "The target is unnamed and the message relies on the previous turn, such as 'it', 'that', 'instead', or 'do that'."),
    ("new_unrelated_request", "The message names its own topic, site, app, or setting and does not rely on the previous turn."),
];

pub const RECENT_ACTION_GUARD: &str = "Ignore any brief polite opener or acknowledgment like 'thanks', 'got it', or 'that's helpful'. Does the user's actual request or question already name its own target (such as a specific website, app, rule, or setting), OR is the target missing and replaced by a pronoun like 'it', 'that', or 'that one'?";

pub const RECENT_ACTION_OPTIONS: &[(&str, &str)] = &[
    ("action_missing_target", "After ignoring any polite opener, the actual request leaves the website, app, rule, or setting unnamed and relies on a previous-turn pronoun."),
    ("action_names_own_target", "The actual request names its own target, such as Reddit, Instagram, a news site, a school portal, or a named rule, even if it starts with thanks or got it."),
];

pub const SEAL_GUARD_QUESTION: &str = "Is the user actively choosing a strict lock or edit-delay method right now, or are they refusing a lock, changing a rule duration/detail, or asking a question?";

pub const SEAL_GUARD_OPTIONS: &[(&str, &str)] = &[
    ("actively_choosing_seal_method", "The user explicitly chooses a strict schedule lock or a delay before future edits take effect."),
    ("refusing_editing_or_asking", "The user refuses a lock, changes a duration or rule detail, asks a question, or is not actively choosing an enforcement method."),
];

pub const SEAL_POLARITY_GUARD: &str = "Look strictly at whether the user is saying YES or NO. Is the user rejecting, refusing, or saying NO to locking or delaying changes (such as 'no schedule lock', 'don't lock it', 'skip the seal', 'without a lock'), OR are they positively asking to turn that lock or delay ON?";

pub const SEAL_POLARITY_OPTIONS: &[(&str, &str)] = &[
    ("positively_requesting_lock", "The user explicitly says yes to turning a schedule lock or edit-delay method on; mentioning a lock is not enough."),
    ("rejecting_or_refusing_lock", "The user says no or not to lock or delay changes. This includes 'no schedule lock', 'don't use a schedule lock', 'skip the queued delay seal', 'without any delay or lock', and requests for only a plain block duration."),
];

pub const SEAL_CHOICE_OPTIONS: &[(&str, &str)] = &[
    ("sealed", "Require a firm lock that prevents an early bypass or removal."),
    ("unsealed", "Choose to leave the new rule editable so it can be changed or bypassed; this is not a request for a temporary pass or a question."),
    ("none_of_these", "The user has not chosen either seal state or is asking for something else."),
];

pub const SEAL_METHOD_OPTIONS: &[(&str, &str)] = &[
    ("schedule_locked", "Choose to lock this rule until its schedule or timer ends. Only select this when the user is actively choosing this enforcement method."),
    ("queued_delay_seal", "Choose a delayed-change seal: future edits take effect after a waiting period. Only select this when the user actively chooses this enforcement method; it does not delay the initial block."),
    ("none_of_these", "Choose this when the user asks how a method works, states a plain block duration instead of choosing a seal method, expresses uncertainty, or otherwise does not actively choose an enforcement method."),
];

pub fn to_options(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect()
}

pub fn tier2_for_branch(branch: &str) -> Option<(&'static str, &'static [(&'static str, &'static str)])> {
    match branch {
        "change_state" | "tier2a_change_state" => Some((GATE_QUESTION_TIER2, TIER2A_OPTIONS)),
        "inspect_state" | "tier2b_inspect_state" => Some((GATE_QUESTION_TIER2, TIER2B_OPTIONS)),
        "conversation_or_help" | "tier2c_conversation_or_help" => {
            Some((GATE_QUESTION_TIER2, TIER2C_OPTIONS))
        }
        _ => None,
    }
}
