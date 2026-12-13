//! The teacher reply checker: what a learned reply line may say. Each named test prints its name
//! when it passes.

use leko_voice::playbook::entry::parse_book;
use leko_voice::playbook::teacher_check::{check_line, Reject};

fn said(text: &str) -> Vec<String> {
    vec![text.to_string()]
}

/// "a reply may name what the user said or what leko sees and never describe an outside app"
#[test]
fn a_reply_may_name_what_the_user_said_or_what_leko_sees_and_never_describe_an_outside_app() {
    let notion = said("do you see notion");
    // What Leko sees, using the name the user said.
    assert_eq!(check_line("I don't see Notion on this Mac.", &notion, &[]), Ok(()));
    assert_eq!(check_line("It's {local_time}.", &[], &[]), Ok(()));
    assert_eq!(check_line("It's {local_day}. {rule_time_left}.", &[], &[]), Ok(()));
    // A description of an outside app is refused, whatever the name.
    assert_eq!(check_line("Notion is a note-taking app.", &notion, &[]), Err(Reject::OutsideApp));
    assert_eq!(check_line("Notion lets you take notes in the browser.", &notion, &[]), Err(Reject::OutsideApp));
    // A name the user did not say is not allowed.
    assert_eq!(check_line("I don't see Slack on this Mac.", &notion, &[]), Err(Reject::UnknownWord("slack".to_string())));

    // Length, URLs, markdown and values.
    assert_eq!(check_line("Hello. Hi. Sure.", &[], &[]), Err(Reject::TooLong));
    assert_eq!(check_line("Try it at notion.com.", &notion, &[]), Err(Reject::Url));
    assert_eq!(check_line("See https://notion.so for it.", &notion, &[]), Err(Reject::Url));
    assert_eq!(check_line("**Hello** there.", &[], &[]), Err(Reject::Markdown));
    assert_eq!(check_line("It's {secret}.", &[], &[]), Err(Reject::UnknownValue("secret".to_string())));

    // A reply never says Maeve changed something.
    assert!(matches!(check_line("I've blocked Notion.", &notion, &[]), Err(Reject::ChangeClaim(_))));
    assert!(matches!(check_line("Maeve turned that on.", &[], &[]), Err(Reject::ChangeClaim(_))));
    assert!(matches!(check_line("I set it for you.", &[], &[]), Err(Reject::ChangeClaim(_))));

    // Numbers come from the user's words only; the closed list and extra words widen the rest.
    assert_eq!(check_line("It's 4817.", &[], &[]), Err(Reject::UnknownWord("4817".to_string())));
    assert_eq!(check_line("It's 4817.", &said("what happens at 4817"), &[]), Ok(()));
    let bananas = ["bananas".to_string()];
    assert_eq!(check_line("Bananas.", &[], &[]), Err(Reject::UnknownWord("bananas".to_string())));
    assert_eq!(check_line("Bananas.", &[], &bananas), Ok(()));

    // The same checker gates template loading: the failing line is dropped and the rest stay.
    let file = "v = 2\n[[entry]]\nid = \"a\"\npatterns = [\"do you see notion\"]\ntemplates = [\"I don't see Notion on this Mac.\", \"Notion is a note-taking app.\"]\n";
    let book = parse_book(file, &[]).expect("the file reads");
    let entry = book.entries().next().expect("one entry");
    assert_eq!(entry.lines, vec!["I don't see Notion on this Mac.".to_string()]);
    assert_eq!(entry.templates.len(), 2, "the dropped line stays in the file");
    println!("a reply may name what the user said or what leko sees and never describe an outside app: ok");
}
