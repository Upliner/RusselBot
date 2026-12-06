//! Group chat driven through a bot with the handlers of
//! `russel_handlers::all` on a stand-in for the simulator: a handler
//! that answers what is said in a group, what its line makes of the
//! group's chat session, of a group the avatar has left and of RLV, and
//! the `sent:group` event of what the bot says. The README's examples
//! are among the scripts.

use super::requests::{line, readme_block};
use super::{acted, group_line, handling, in_builders, jane_id, janes, pair};
use russel_core::bot::testing::{asked, collar, group_records, hear, ok, pass, recorded, refused, requests_due, says};
use russel_core::bot::Bot;
use russel_core::commands;
use russel_core::commands::testing::Call;
use russel_core::config::testing::{full, rlv_on};
use russel_core::groups::testing::{dancers, member};
use russel_protocol::session::SessionEvent;
use std::time::{Duration, Instant};
use uuid::Uuid;

/// A script of the startup script: the lines of `handlers`, each with
/// `handler ` in front.
fn script(handlers: &[&str]) -> String {
    let lines: Vec<String> = handlers.iter().map(|line| format!("handler {line}")).collect();
    lines.join("\n")
}

/// A bot with these handlers, on a simulator that takes everything, the
/// avatar in `Builders`, where nobody has spoken since the login.
fn in_a_group(config: russel_core::config::Config, handlers: &[&str]) -> (Bot, Uuid) {
    let mut bot = handling(config, &script(handlers));
    let builders = in_builders(&mut bot);
    bot.take_handler_lines();
    (bot, builders)
}

/// What the avatar said in groups since the last look, and what else
/// the simulator was asked for.
fn said(bot: &mut Bot) -> Vec<Call> {
    asked(bot)
}

fn in_group(group: Uuid, text: &str) -> Call {
    Call::GroupChat(group, text.to_string())
}

/// The grid answers for the chat session of `group`.
fn session(bot: &mut Bot, group: Uuid, refusal: Option<&str>) {
    let answer = SessionEvent::GroupSession {
        group,
        ok: refusal.is_none(),
        error: refusal.unwrap_or_default().to_string(),
    };
    hear(bot, answer);
}

/// A live notice of `group` with this text, `Subject|Body`.
fn notice(group: Uuid, text: &str, sent_at: Option<u32>) -> SessionEvent {
    let mut bucket = russel_core::grouplog::testing::bucket(None);
    bucket[2..18].copy_from_slice(group.as_bytes());
    SessionEvent::GroupNotice {
        group,
        sender: Some(jane_id()),
        name: "Jane Doe".into(),
        text: text.into(),
        bucket,
        sent_at,
    }
}

/// The handler `help` of the scenarios of "Group chat in an action".
const HELP: [&str; 4] = [
    "help event group:chat",
    "help filter add $ev.text == !help",
    "help action group chat $ev.group I answer !help",
    "help enable",
];

/// A handler for `im:avatar` that says a line in `Builders` and then
/// tells the sender so.
const TELL: [&str; 3] = [
    "tell event im:avatar",
    "tell action \"\n  group chat Builders hello\n  im $ev.sender done\n\"",
    "tell enable",
];

#[test]
fn group_messages_are_for_the_handler_command() {
    // Scenario "Group messages are for the handler command" of "Event
    // names".
    let lines = [
        "x event group:notice",
        "x action handler x pause reset",
        "x enable",
        "y event group",
        "y action handler y pause reset",
        "y enable",
    ];
    let (mut bot, builders) = in_a_group(full(), &lines);
    assert_eq!(
        ok(&mut bot, "handler\tz\tevent\tgroup:chat"),
        "handler z: made, disabled, for group:chat"
    );
    assert_eq!(
        ok(&mut bot, "handler\tout\tevent\tsent:group"),
        "handler out: made, disabled, for sent:group"
    );
    // `x` is handed group notices only, and `y` the lines of chat as well.
    hear(&mut bot, notice(builders, "Meeting|Tonight at eight", None));
    assert_eq!(acted(&mut bot), ["x on group:notice", "y on group:notice"]);
    hear(&mut bot, group_line(builders, "anyone around?"));
    assert_eq!(acted(&mut bot), ["y on group:chat"]);
    // Scenario "Not an event yet".
    let reason = refused(&mut bot, "handler\tm\tevent\tsession:logout");
    assert!(reason.starts_with("`session:logout` is no event; the events are "), "{reason}");
    for name in ["`group`", "`group:chat`", "`group:notice`", "`sent:group`"] {
        assert!(reason.contains(name), "{name}: {reason}");
    }
}

#[test]
fn an_answer_in_the_group() {
    // Scenario "An answer in the group" of "Group chat in an action".
    let (mut bot, builders) = in_a_group(full(), &HELP);
    hear(&mut bot, group_line(builders, "!help"));
    assert_eq!(said(&mut bot), [in_group(builders, "I answer !help")]);
    assert_eq!(bot.take_handler_lines(), ["handler help: acting on group:chat"]);
    // What is not asked for is not answered, and every line is in the
    // message log, the avatar's own as `chat_out`.
    hear(&mut bot, group_line(builders, "hello"));
    assert_eq!(said(&mut bot), []);
    assert_eq!(
        group_records(&mut bot),
        [pair("chat", "!help"), pair("chat_out", "I answer !help"), pair("chat", "hello")]
    );
    // Nothing of it is an instant message.
    assert_eq!(recorded(&mut bot), []);
}

#[test]
fn a_handler_answers() {
    // Scenario "A handler answers" of `group-chat`, "Group messages
    // never disturb the bot": the bot answers a group message through a
    // handler the operator made and enabled, and by nothing else.
    let lines = ["greet event group:chat", "greet action group chat $ev.group welcome"];
    let (mut bot, builders) = in_a_group(full(), &lines);
    hear(&mut bot, group_line(builders, "hello"));
    assert_eq!(said(&mut bot), []);
    ok(&mut bot, "handler\tgreet\tenable");
    hear(&mut bot, group_line(builders, "hello"));
    assert_eq!(said(&mut bot), [in_group(builders, "welcome")]);
    // With the handler disabled it says nothing.
    ok(&mut bot, "handler\tgreet\tdisable");
    hear(&mut bot, group_line(builders, "hello"));
    hear(&mut bot, notice(builders, "Meeting|Tonight", None));
    assert_eq!(said(&mut bot), []);
    // A line that looks like a command is one for no handler.
    hear(&mut bot, group_line(builders, "say hello"));
    assert_eq!(said(&mut bot), []);
}

#[test]
fn a_group_written_out_is_read_when_the_action_is_carried_out() {
    // Scenario "A group written out" of "The group of an action's group
    // chat", by a name of two words.
    let lines = [
        "tell event im:avatar",
        "tell action group chat \"Night Owls\" $ev.sender.name wrote: $ev.text",
        "tell enable",
    ];
    let mut bot = handling(full(), &script(&lines));
    let owls = Uuid::from_bytes([0x0E; 16]);
    hear(&mut bot, SessionEvent::Groups(vec![member(owls, "Night Owls", 0, true)]));
    hear(&mut bot, group_line(owls, "first"));
    hear(&mut bot, janes("hi"));
    assert_eq!(said(&mut bot), [in_group(owls, "Jane Doe wrote: hi")]);
    // Scenario "A text that looks like a group": said in `Builders`, and
    // nothing in `Dancers`.
    let lines = ["help event group:chat", "help action group chat $ev.group $ev.text", "help enable"];
    let mut bot = handling(full(), &script(&lines));
    let builders = russel_core::groups::testing::builders();
    let both = vec![member(builders, "Builders", 0, true), member(dancers(), "Dancers", 0, false)];
    hear(&mut bot, SessionEvent::Groups(both));
    hear(&mut bot, group_line(builders, "Dancers hello"));
    assert_eq!(said(&mut bot), [in_group(builders, "Dancers hello")]);
}

#[test]
fn a_group_the_avatar_has_left() {
    // Scenario "A group the avatar has left" of "The group of an
    // action's group chat": nothing is said, the action has failed, and
    // the operator log names the handler and `Builders`.
    let (mut bot, builders) = in_a_group(full(), &TELL);
    hear(&mut bot, group_line(builders, "first"));
    hear(&mut bot, SessionEvent::Groups(Vec::new()));
    commands::take_refusals();
    hear(&mut bot, janes("hi"));
    assert_eq!(said(&mut bot), []);
    assert_eq!(
        bot.take_handler_lines(),
        [
            "handler tell: acting on im:avatar",
            "handler tell: group chat Builders hello refused: the avatar is in no group named \"Builders\""
        ]
    );
    // The handlers write the refusal: the bot has no line of its own.
    assert_eq!(commands::take_refusals(), [] as [String; 0]);
    // The action has failed: no pause started.
    assert!(ok(&mut bot, "handler\ttell\tshow").contains("running: 0\n"));
}

#[test]
fn first_line_after_login() {
    // Scenario "First line after login" of "An action waits for a
    // group's session": the bot enters the session, says `hello`, and
    // only then sends the instant message.
    let (mut bot, builders) = in_a_group(full(), &TELL);
    hear(&mut bot, janes("hi"));
    assert_eq!(said(&mut bot), [Call::StartSession(builders)]);
    // The action waits for the command's answer, and a second firing
    // behind it.
    hear(&mut bot, janes("hi again"));
    pass(&mut bot, Instant::now());
    assert_eq!(said(&mut bot), []);
    assert_eq!(bot.take_handler_lines(), ["handler tell: acting on im:avatar"]);
    session(&mut bot, builders, None);
    let calls = said(&mut bot);
    assert_eq!(calls[0], in_group(builders, "hello"));
    assert_eq!(calls[1], Call::AutoIm(jane_id(), "done".to_string()));
    // The second firing finds the session entered.
    assert_eq!(
        calls[2..],
        [in_group(builders, "hello"), Call::AutoIm(jane_id(), "done".to_string())]
    );
    assert_eq!(bot.take_handler_lines(), ["handler tell: acting on im:avatar"]);
}

#[test]
fn session_refused() {
    // Scenario "Session refused" of "An action waits for a group's
    // session": nothing is said, no instant message is sent, the action
    // has failed, and the operator log names the handler and the grid's
    // reason.
    let (mut bot, builders) = in_a_group(full(), &TELL);
    hear(&mut bot, janes("hi"));
    assert_eq!(said(&mut bot), [Call::StartSession(builders)]);
    bot.take_handler_lines();
    session(&mut bot, builders, Some("You are not a member"));
    pass(&mut bot, Instant::now());
    assert_eq!(said(&mut bot), []);
    let lines = bot.take_handler_lines();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].starts_with("handler tell: group chat Builders hello refused: nothing said in "),
        "{lines:?}"
    );
    assert!(lines[0].ends_with("the grid did not let the avatar into its chat session: You are not a member"));
    // A session the grid does not open in time is a refused command too.
    hear(&mut bot, janes("hi"));
    assert_eq!(said(&mut bot), [Call::StartSession(builders)]);
    bot.take_handler_lines();
    let later = Instant::now() + Duration::from_secs(11);
    requests_due(&mut bot, later);
    pass(&mut bot, later);
    assert_eq!(said(&mut bot), []);
    let lines = bot.take_handler_lines();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].starts_with("handler tell: group chat Builders hello refused: "),
        "{lines:?}"
    );
    assert!(lines[0].ends_with("within 10 s"), "{lines:?}");
    assert_eq!(group_records(&mut bot), []);
}

#[test]
fn held_back_by_rlv() {
    // Scenario "Held back by RLV" of "An action's group chat and RLV".
    let lines = ["help event group:chat", "help action group chat $ev.group hello", "help enable"];
    let (mut bot, builders) = in_a_group(rlv_on(), &lines);
    says(&mut bot, &collar(), "@sendim=n");
    commands::take_refusals();
    hear(&mut bot, group_line(builders, "hi"));
    assert_eq!(said(&mut bot), []);
    let lines = bot.take_handler_lines();
    assert_eq!(lines[0], "handler help: acting on group:chat");
    assert_eq!(
        lines[1],
        format!(
            "handler help: group chat Builders <{builders}> hello refused: nothing said in \"Builders\" <{builders}>: \
             sendim, held by Collar <{}>",
            collar().id
        )
    );
    assert_eq!(lines.len(), 2);
    // The README quotes that line, but for the UUIDs.
    let dotted = lines[1]
        .replace(&builders.to_string(), "...")
        .replace(&collar().id.to_string(), "...");
    let readme: &str = include_str!("../../../../README.md");
    assert!(readme.contains(&format!("\n{dotted}\n")), "the README does not quote: {dotted}");
    // The handlers write the refusal: the bot has no line of its own.
    assert_eq!(commands::take_refusals(), [] as [String; 0]);
    // It is never the command an override lets through, which stays.
    ok(&mut bot, "rlv\tmode\toverride");
    hear(&mut bot, group_line(builders, "hi"));
    assert_eq!(said(&mut bot), []);
    assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: override"));
    ok(&mut bot, "rlv\tmode\ton");
    // Scenario "A group excepted".
    says(&mut bot, &collar(), "@sendim:Builders=add");
    hear(&mut bot, group_line(builders, "hi"));
    assert_eq!(said(&mut bot), [in_group(builders, "hello")]);
}

#[test]
fn line_of_a_handler() {
    // Scenario "Line of a handler" of "Sent group chat events": one
    // `sent:group` event with `by` as `handler`, and for the operator's
    // line one with `by` as `operator`.
    let lines = [
        "greet event group:chat",
        "greet action group chat $ev.group hello",
        "greet enable",
        "mine event sent:group",
        "mine filter add $ev.by == handler",
        "mine filter add $ev.auto == false",
        "mine filter add $ev.to.name == Builders",
        "mine action handler mine pause reset",
        "mine enable",
        "yours event sent",
        "yours filter add $ev.by == operator",
        "yours filter add $ev.to.kind == group",
        "yours action handler yours pause reset",
        "yours enable",
    ];
    let (mut bot, builders) = in_a_group(full(), &lines);
    hear(&mut bot, group_line(builders, "hi"));
    assert_eq!(acted(&mut bot), ["greet on group:chat", "mine on sent:group"]);
    assert_eq!(said(&mut bot), [in_group(builders, "hello")]);
    ok(&mut bot, "group\tchat\tBuilders\thello there");
    assert_eq!(acted(&mut bot), ["yours on sent:group"]);
    // A refused line is no event.
    refused(&mut bot, "group\tchat\tDancers\thello");
    assert_eq!(acted(&mut bot), [] as [String; 0]);
}

#[test]
fn the_avatars_own_line_comes_back() {
    // Scenario "The avatar's own line comes back" of "Group messages
    // that fire no event": a handler for `group:chat` that speaks acts
    // once. Its own line is a `sent:group` event and no `group:chat`
    // event: the session drops what the grid delivers back of it.
    let lines = [
        "greet event group:chat",
        "greet action group chat $ev.group hello",
        "greet enable",
        "all event group",
        "all action handler all pause reset",
        "all enable",
    ];
    let (mut bot, builders) = in_a_group(full(), &lines);
    hear(&mut bot, group_line(builders, "hi"));
    pass(&mut bot, Instant::now());
    assert_eq!(acted(&mut bot), ["greet on group:chat", "all on group:chat"]);
    assert_eq!(said(&mut bot), [in_group(builders, "hello")]);
    assert_eq!(group_records(&mut bot), [pair("chat", "hi"), pair("chat_out", "hello")]);
    // What the operator says is heard by neither.
    ok(&mut bot, "group\tchat\tBuilders\thello all");
    pass(&mut bot, Instant::now());
    assert_eq!(acted(&mut bot), [] as [String; 0]);
    assert_eq!(said(&mut bot), [in_group(builders, "hello all")]);
}

#[test]
fn a_line_rlv_blocks_reaches_no_handler() {
    let lines = ["help event group", "help action group chat $ev.group hello", "help enable"];
    let (mut bot, builders) = in_a_group(rlv_on(), &lines);
    says(&mut bot, &collar(), "@recvim=n");
    hear(&mut bot, group_line(builders, "hi"));
    assert_eq!(acted(&mut bot), [] as [String; 0]);
    assert_eq!(said(&mut bot), []);
    assert_eq!(group_records(&mut bot), [pair("chat", "(blocked by RLV: recvim)")]);
    // A notice is never blocked, and an excepted group is heard again.
    hear(&mut bot, notice(builders, "Meeting|Tonight", None));
    assert_eq!(acted(&mut bot), ["help on group:notice"]);
    says(&mut bot, &collar(), "@recvim:Builders=add");
    hear(&mut bot, group_line(builders, "hi"));
    assert_eq!(acted(&mut bot), ["help on group:chat"]);
}

#[test]
fn the_readmes_handlers_for_group_chat_do_what_the_readme_says() {
    let readme: &str = include_str!("../../../../README.md");
    let quoted = |written: &str| {
        assert!(readme.contains(&format!("\n{written}\n")), "the README does not quote: {written}");
    };
    // The handler that answers `!help` in a group.
    let lines = readme_block("startup = '''\nhandler help event group:chat\n");
    assert_eq!(lines.len(), 7, "{lines:?}");
    let mut bot = handling(full(), &lines.join("\n"));
    let builders = in_builders(&mut bot);
    bot.take_handler_lines();
    hear(&mut bot, group_line(builders, "!help"));
    assert_eq!(said(&mut bot), [in_group(builders, "I answer !help")]);
    for written in bot.take_handler_lines() {
        quoted(&written);
    }
    // Once a minute in each group.
    hear(&mut bot, group_line(builders, "!help"));
    hear(&mut bot, group_line(builders, "hello"));
    assert_eq!(said(&mut bot), []);
    // The handler that passes live notices on by instant message.
    let lines = readme_block("startup = '''\nhandler notices event group:notice\n");
    assert_eq!(lines.len(), 4, "{lines:?}");
    let mut bot = handling(full(), &lines.join("\n"));
    let builders = in_builders(&mut bot);
    bot.take_handler_lines();
    hear(&mut bot, notice(builders, "Meeting|Tonight at eight", None));
    let query = match &asked(&mut bot)[..] {
        [Call::Find(query, name)] if name == "jane doe" => *query,
        other => panic!("{other:?}"),
    };
    bot.avatars_found(query, &[(jane_id(), "Jane Doe".into())], Instant::now());
    assert_eq!(
        said(&mut bot),
        [Call::AutoIm(jane_id(), "Builders has a notice: Meeting".to_string())]
    );
    // A stored notice is not passed on, and one without a subject gives
    // its firing up.
    let stored = u32::try_from(russel_core::bot::wall_clock()).unwrap() - 3600;
    hear(&mut bot, notice(builders, "Meeting|Last week", Some(stored)));
    bot.take_handler_lines();
    hear(&mut bot, notice(builders, "Tonight at eight", None));
    assert_eq!(said(&mut bot), []);
    let lines = bot.take_handler_lines();
    assert_eq!(
        lines,
        [
            "handler notices: acting on group:notice",
            "handler notices: gave up on group:notice: `$ev.subject` is absent"
        ]
    );
    quoted(&lines[1]);
    // The tests on a sent line, and the two actions, are ones `enable`
    // takes.
    let tests = readme_block("handler count filter add $ev.to.name == Builders\n");
    assert_eq!(tests.len(), 2, "{tests:?}");
    let actions = readme_block("handler tell action group chat \"Night Owls\" $ev.sender.name wrote: $ev.text\n");
    assert_eq!(actions.len(), 2, "{actions:?}");
    for text in ["handler count event sent:group", "handler count action handler count pause reset"] {
        ok(&mut bot, &line(text));
    }
    for text in ["handler tell event im:avatar", "handler parrot event group:chat"] {
        ok(&mut bot, &line(text));
    }
    for text in tests.iter().chain(&actions) {
        ok(&mut bot, &line(text));
    }
    for name in ["count", "tell", "parrot"] {
        ok(&mut bot, &line(&format!("handler {name} enable")));
    }
    // `parrot` says what was said, in the group it was said in.
    hear(&mut bot, group_line(builders, "Dancers hello"));
    assert_eq!(said(&mut bot), [in_group(builders, "Dancers hello")]);
    // The refusals the README quotes, but for the UUIDs.
    quoted(
        "handler help: group chat Builders <...> hello refused: nothing said in \"Builders\" <...>: sendim, held by Collar \
         <...>",
    );
    quoted("handler tell: group chat Builders hello refused: the avatar is in no group named \"Builders\"");
    // And what it says under "Upgrading" of a handler for `sent`.
    for text in [
        "handler old event sent",
        "handler old action handler old pause reset",
        "handler old pause key $ev.to",
    ] {
        ok(&mut bot, &line(text));
    }
    let reason = refused(&mut bot, &line("handler old enable"));
    assert!(reason.contains("`Avatar | Group`"), "{reason}");
    assert!(readme.contains("with `Avatar | Group` in the error"));
    ok(&mut bot, &line("handler old pause key $ev.to.Avatar"));
    ok(&mut bot, &line("handler old enable"));
}
