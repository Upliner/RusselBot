//! Locals of the startup script, and `for` blocks and `return` at top
//! level, driven through a bot: what the script declares and hands on,
//! what the operator's blocks go through, and how they are answered.

use super::jane_id;
use crate::bot_tests::movement::seated_with;
use russel_core::bot::testing::{asked, bot_with, collar, command, ok, refused, run_script, says, script_is_over};
use russel_core::bot::Bot;
use russel_core::commands::testing::{Call, FakeGrid};
use russel_core::config::testing::{full, rlv_on, script};
use russel_core::config::Config;
use russel_core::control::Response;
use std::time::Instant;
use uuid::Uuid;

fn john_id() -> Uuid {
    Uuid::from_bytes([0x2b; 16])
}

fn ann_id() -> Uuid {
    Uuid::from_bytes([0x3c; 16])
}

/// A bot seated in `Target` whose startup script is `lines`, run to its
/// end.
fn seated(config: Config, lines: &[String]) -> Bot {
    let mut script = lines.to_vec();
    script.push(String::new());
    let mut bot = seated_with(config, &script).0;
    while run_script(&mut bot) {}
    assert!(script_is_over(&bot));
    bot
}

/// The global `vips` holding these avatars, by their UUIDs, and `more`
/// after it.
fn vips(avatars: &[Uuid], more: &[&str]) -> Vec<String> {
    let mut lines = vec!["global vips type set<Avatar>".to_string()];
    if !avatars.is_empty() {
        let ids: Vec<String> = avatars.iter().map(Uuid::to_string).collect();
        lines.push(format!("global vips add {}", ids.join(" ")));
    }
    lines.extend(more.iter().map(|line| line.to_string()));
    lines
}

/// The instant messages the bot was asked to send since the last look.
fn ims(bot: &mut Bot) -> Vec<(Uuid, String)> {
    let calls = asked(bot);
    let sent = calls.into_iter().filter_map(|call| match call {
        Call::Im(to, text) => Some((to, text)),
        _ => None,
    });
    sent.collect()
}

// ------------------------------------------- locals of the startup script

#[test]
fn a_local_of_the_script_in_a_top_level_for_block() {
    // Scenario "In a top-level for block" of "Locals of the startup
    // script".
    let lines = vips(
        &[jane_id(), john_id()],
        &[
            "local hello type string",
            "local hello set hi",
            "for av in $globals.vips",
            "  im $locals.av $locals.hello",
            "end for",
        ],
    );
    let mut bot = seated(full(), &lines);
    assert_eq!(ims(&mut bot), [(jane_id(), "hi".to_string()), (john_id(), "hi".to_string())]);
    // The script is over, and its locals are gone with it.
    let reason = refused(&mut bot, "for\tav in $globals.vips\\nim $locals.av $locals.hello");
    assert!(
        reason.contains("`$locals.hello`") && reason.contains("no local `hello`"),
        "{reason}"
    );
}

#[test]
fn a_local_of_the_script_handed_to_a_sub() {
    // Scenario "A local of the script" of `subroutines`.
    let lines: Vec<String> = [
        "sub hello who:Avatar",
        "  im $params.who hello",
        "end sub",
        "local boss type Avatar",
        &format!("local boss set {}", jane_id()),
        "call hello $locals.boss",
    ]
    .map(String::from)
    .to_vec();
    let mut bot = seated(full(), &lines);
    assert_eq!(ims(&mut bot), [(jane_id(), "hello".to_string())]);
}

#[test]
fn a_local_of_the_script_is_set_before_the_first_login() {
    // Scenario "A local of the script before the first login" of
    // `startup-script`: the head runs before the bot contacts a server.
    let text = "local vips type set<Avatar>\nlocal vips add \"Jane Doe\"\nhandler greet event im:avatar\n";
    let mut bot = bot_with(
        Config {
            startup: script(text),
            ..full()
        },
        crate::all(&full()),
    );
    bot.set_grid(FakeGrid::default());
    assert!(bot.startup_head(Instant::now()).is_ok());
    // Read in a sub's body, it rejects the config. Scenario "Read in a
    // sub's body".
    let text = "local n type int\nsub show_n\n  say $\"${locals.n}\"\nend sub\n";
    let mut bot = bot_with(
        Config {
            startup: script(text),
            ..full()
        },
        crate::all(&full()),
    );
    bot.set_grid(FakeGrid::default());
    let error = bot.startup_head(Instant::now()).unwrap_err();
    assert_eq!(error.line, 2, "{}", error.reason);
    assert!(
        error.reason.contains("`$locals.n`") && error.reason.contains("no local `n`"),
        "{}",
        error.reason
    );
}

#[test]
fn local_and_return_outside_every_block_on_the_control_socket() {
    // Scenario "On the control socket" of "Local outside a block".
    let mut bot = seated(full(), &[]);
    assert_eq!(refused(&mut bot, "local\tn\ttype\tint"), russel_core::body::LOCAL_OUTSIDE);
    let reason = russel_core::control::Request::decode(b"return").unwrap_err();
    assert_eq!(reason, russel_core::body::RETURN_OUTSIDE);
}

// -------------------------------------------------- for blocks at top level

#[test]
fn a_top_level_for_block_is_answered_when_it_ends() {
    // Scenario "Nothing to go through" of "The answer of a top-level for
    // block".
    let mut bot = seated(full(), &vips(&[], &[]));
    assert_eq!(
        ok(&mut bot, "for\tav in $globals.vips\\nim $locals.av hello"),
        "the for block went through no element"
    );
    assert_eq!(ims(&mut bot), []);
    // Scenario "A local of the block around it" of `if-blocks`.
    let mut bot = seated(full(), &vips(&[jane_id(), john_id()], &[]));
    let answer = command(
        &mut bot,
        &format!(
            "for\tav in $globals.vips\\nif $locals.av == {}\\nim $locals.av hi\\nend if",
            john_id()
        ),
    );
    assert!(matches!(answer, Response::Ok(_)), "{answer:?}");
    assert_eq!(ims(&mut bot), [(john_id(), "hi".to_string())]);
}

#[test]
fn a_top_level_for_block_has_no_event() {
    // Scenario "An event at top level" of "A for block at top level".
    let mut bot = seated(full(), &[]);
    let reason = refused(&mut bot, "for\tk in $ev.permissions\\nsay hi");
    assert!(
        reason.contains("`$ev`") && reason.contains("a `for` block outside a body") && reason.contains("no event"),
        "{reason}"
    );
    let reason = refused(&mut bot, "for\tav in $params.vips\\nsay hi");
    assert!(reason.contains("`$params`"), "{reason}");
}

#[test]
fn return_ends_a_top_level_block_with_its_answers() {
    // Scenario "Answered" of "Return from a top-level block".
    let mut bot = seated(full(), &vips(&[jane_id(), john_id(), ann_id()], &[]));
    let answer = command(&mut bot, "for\tav in $globals.vips\\nim $locals.av hi\\nreturn");
    assert!(matches!(answer, Response::Ok(_)), "{answer:?}");
    assert_eq!(ims(&mut bot), [(jane_id(), "hi".to_string())]);
}

#[test]
fn a_refusal_in_a_top_level_for_block_names_the_element() {
    // The answer of "The answer of a top-level for block" for a refused
    // command: its line and the element it was at.
    let mut bot = seated(rlv_on(), &vips(&[jane_id(), john_id()], &[]));
    says(&mut bot, &collar(), "@tploc=n");
    asked(&mut bot);
    let reason = refused(&mut bot, "for\tav in $globals.vips\\ntp 128 128 25 Club");
    assert!(
        reason.starts_with("line 2 of the block (`av` at element 1 of 2, ") && reason.contains("tploc"),
        "{reason}"
    );
}

// ------------------------------------------- lists handed to a sub

#[test]
fn a_list_argument_at_top_level() {
    // Scenario "Written out" of "A list or a set as an argument", and a
    // global set handed to the sub from the prompt.
    let sub = [
        "sub greet avis:set<Avatar>",
        "  for av in $params.avis",
        "    im $locals.av hi",
        "  end for",
        "end sub",
    ];
    let mut bot = seated(full(), &vips(&[jane_id(), john_id()], &sub));
    let reason = refused(&mut bot, "call\tgreet\tJane Doe");
    assert!(reason.contains("`avis`") && reason.contains("a `$` value"), "{reason}");
    let answer = command(&mut bot, "call\tgreet\t$globals.vips");
    assert!(matches!(answer, Response::Ok(_)), "{answer:?}");
    assert_eq!(ims(&mut bot), [(jane_id(), "hi".to_string()), (john_id(), "hi".to_string())]);
}

#[test]
fn the_readme_s_set_handed_to_a_sub() {
    // The startup script of "Lists and sets handed to a sub" in the
    // README, which `docs/events.md` gives too.
    let events: &str = include_str!("../../../../docs/events.md");
    let block = crate::bot_tests::requests::readme_block("sub greet avis:set<Avatar>\n");
    assert!(
        events.contains(&format!("```\n{}\n```", block.join("\n"))),
        "docs/events.md has another example"
    );
    assert_eq!(block.len(), 8, "{block:?}");
    let lines: Vec<String> = block.iter().map(|line| line.to_string()).collect();
    let mut script = lines.clone();
    script.push(String::new());
    let mut bot = seated_with(full(), &script).0;
    // Each name is looked up on the grid as the IM goes out.
    run_script(&mut bot);
    let mut calls = asked(&mut bot);
    for (id, name) in [(jane_id(), "Jane Doe"), (john_id(), "John Roe")] {
        let query = calls
            .iter()
            .find_map(|call| match call {
                Call::Find(query, asked) if *asked == name.to_lowercase() => Some(*query),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no lookup of {name}: {calls:?}"));
        bot.avatars_found(query, &[(id, name.into())], Instant::now());
        calls = asked(&mut bot);
        assert!(
            calls.contains(&Call::Im(id, "Greetings to our faithful subscriber".to_string())),
            "{calls:?}"
        );
    }
    while run_script(&mut bot) {}
    assert!(script_is_over(&bot));
}

// ---------------------------------------------- granting part of a request

mod grants {
    use crate::bot_tests::autoaccept::{answered, ball, error, jane, script_of, Rig, ANIM, CONTROLS};
    use russel_core::commands::testing::Call;
    use russel_core::control::Request;

    /// Carries out a command whose words are split at blanks.
    fn run(rig: &mut Rig, line: &str) -> String {
        let request = Request::decode(line.replace(' ', "\t").as_bytes()).unwrap();
        let answer = rig.command(request);
        answered(&answer).unwrap_or_else(|| panic!("{line}: {}", error(&answer)))
    }

    fn scripts(action: &str) -> Rig {
        let mut rig = Rig::new();
        run(&mut rig, "handler scripts event request:script");
        run(&mut rig, &format!("handler scripts action {action}"));
        run(&mut rig, "handler scripts enable");
        rig.told();
        rig
    }

    #[test]
    fn one_of_two_kinds_is_granted() {
        // Scenario "One of two" of "Granting part of a request".
        let mut rig = scripts("accept $ev anim");
        rig.janes_asks(ball(), ANIM | CONTROLS);
        assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), ANIM)]);
        assert_eq!(rig.waiting(), [] as [&str; 0]);
        let told = rig.told();
        let line = told
            .iter()
            .find(|line| line.ends_with("not granted: take controls"))
            .unwrap_or_else(|| panic!("{told:?}"));
        assert!(
            line.starts_with("handler scripts: ") && line.contains(": accepted, granted trigger animations; "),
            "{told:?}"
        );
        assert!(line.contains(&jane().to_string()), "{line}");
    }

    #[test]
    fn nothing_left_to_grant_leaves_the_request_waiting() {
        // Scenario "None asked for" of "Nothing left to grant".
        let mut rig = scripts("accept $ev camera");
        rig.janes_asks(ball(), ANIM);
        assert_eq!(rig.calls(), []);
        assert_eq!(rig.waiting().len(), 1);
        let told = rig.told();
        assert!(
            told.iter()
                .any(|line| line.starts_with("handler scripts: ") && line.contains("grants nothing of the request")),
            "{told:?}"
        );
    }
}
