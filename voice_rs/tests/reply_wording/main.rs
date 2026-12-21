//! Wording of replies: greetings, boundaries, counts, times, rule names and plain words.
//! The checks live in the three modules; each named test here runs one and prints its name.

#[path = "../dialogue_spec/scripted_thread.rs"]
#[allow(dead_code)]
mod scripted_thread;

mod counts_and_times;
mod names_and_jargon;
mod turns;

/// "hello is anyone there gets a presence reply and a command after hello still routes"
#[test]
fn hello_is_anyone_there_gets_a_presence_reply_and_a_command_after_hello_still_routes() {
    turns::check_presence();
    println!("hello is anyone there gets a presence reply and a command after hello still routes: ok");
}

/// "unsupported requests get an honest reply and online device and notification ones get their own"
#[test]
fn unsupported_requests_get_an_honest_reply_and_online_device_and_notification_ones_get_their_own() {
    turns::check_unsupported();
    println!("unsupported requests get an honest reply and online device and notification ones get their own: ok");
}

/// "leko app is capitalized and voice limits wording stays in one key"
#[test]
fn leko_app_is_capitalized_and_voice_limits_wording_stays_in_one_key() {
    names_and_jargon::check_leko_app();
    println!("leko app is capitalized and voice limits wording stays in one key: ok");
}

/// "one minute one second and one recorded pass are singular"
#[test]
fn one_minute_one_second_and_one_recorded_pass_are_singular() {
    counts_and_times::check_counts();
    println!("one minute one second and one recorded pass are singular: ok");
}

/// "focus time is spoken in minutes"
#[test]
fn focus_time_is_spoken_in_minutes() {
    counts_and_times::check_focus_time();
    println!("focus time is spoken in minutes: ok");
}

/// "a refused pass is said in plain words"
#[test]
fn a_refused_pass_is_said_in_plain_words() {
    counts_and_times::check_refused_pass();
    println!("a refused pass is said in plain words: ok");
}

/// "a time after midnight says tomorrow"
#[test]
fn a_time_after_midnight_says_tomorrow() {
    counts_and_times::check_tomorrow();
    println!("a time after midnight says tomorrow: ok");
}

/// "a voice made rule is named after its site and old names still match"
#[test]
fn a_voice_made_rule_is_named_after_its_site_and_old_names_still_match() {
    names_and_jargon::check_rule_names();
    println!("a voice made rule is named after its site and old names still match: ok");
}

/// "theme and corner replies have no pill or anchor jargon"
#[test]
fn theme_and_corner_replies_have_no_pill_or_anchor_jargon() {
    names_and_jargon::check_theme_and_corner();
    println!("theme and corner replies have no pill or anchor jargon: ok");
}

/// "replies that already say no change drop the nothing changed tail"
#[test]
fn replies_that_already_say_no_change_drop_the_nothing_changed_tail() {
    names_and_jargon::check_no_change_tail();
    println!("replies that already say no change drop the nothing changed tail: ok");
}
