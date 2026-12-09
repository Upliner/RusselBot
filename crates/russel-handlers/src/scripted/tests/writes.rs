//! An action that writes a variable: the four forms of `handler TARGET
//! param PARAM` and of `global NAME` an action may use, what `enable`
//! asks of them, what a firing keeps, and what a variable an enabled
//! handler writes is held against.

use super::requests::{jane_doe, john_roe, script, tp, ANIM, CONTROLS};
use super::*;
use russel_core::events::NearbyKind;
use russel_core::perms::{self, Ask};

/// The handler `greet` of "Greeted once": for `im:avatar`, with the set
/// `seen` of the avatars it greeted, which it reads and fills; enabled.
fn greeted_once() -> Rig {
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet param seen type set<Avatar>",
        "greet filter add $ev.sender not in $params.seen",
        "greet action \"\nim $ev.sender hello\nhandler this param seen add $ev.sender\n\"",
        "greet enable",
    ]);
    rig
}

/// The elements of the parameter `param` of `handler`, as `show` gives
/// them.
fn held(rig: &mut Rig, handler: &str, param: &str) -> Vec<String> {
    let shown = rig.ok(&format!("{handler} param {param} show"));
    shown.lines().skip(1).map(str::to_string).collect()
}

/// The same for a global.
fn global_held(rig: &mut Rig, name: &str) -> Vec<String> {
    let shown = rig.global_ok(&format!("{name} show"));
    shown.lines().skip(1).map(str::to_string).collect()
}

/// What `enable` answers `name` with, after `lines` made it.
fn enabling(lines: &[&str], name: &str) -> Result<String, String> {
    let mut rig = Rig::new();
    for line in lines {
        match line.strip_prefix("global ") {
            Some(global) => {
                rig.global_ok(global);
            }
            None => {
                rig.ok(line);
            }
        }
    }
    rig.run(&format!("{name} enable"))
}

fn refused(lines: &[&str], name: &str) -> String {
    enabling(lines, name).unwrap_err()
}

// -------------------------------------------------- reading the forms

#[test]
fn the_four_forms_are_read_and_shown_as_written() {
    let mut rig = Rig::new();
    rig.set(&["greet event im:avatar", "greet:seen event sent:im"]);
    for place in [
        "handler this param seen",
        "handler parent param seen",
        "handler greet param seen",
        "global seen",
    ] {
        for form in ["set $ev.to", "add $ev.to jane.doe", "remove \"Jane Doe\"", "clear"] {
            for marks in ["", "try ", "spawn ", "try spawn "] {
                let command = format!("{marks}{place} {form}");
                let answer = rig.ok(&format!("greet:seen action {command}"));
                assert_eq!(answer, format!("handler greet:seen: action: {command}"));
                assert!(rig.ok("greet:seen show").ends_with(&format!("action:\n  {command}")), "{command}");
            }
        }
    }
}

#[test]
fn a_form_that_is_the_operators_is_refused() {
    // Scenario "A form that is the operator's" of "Writing a variable in
    // an action".
    let mut rig = Rig::new();
    rig.set(&["greet event im:avatar", "greet action im $ev.sender hello"]);
    for command in [
        "handler this param seen delete",
        "global last type string",
        "handler this param seen show",
        "global last show",
        "handler greet param seen",
        "global last",
    ] {
        let reason = rig.err(&format!("greet action {command}"));
        for form in ["`set VALUE...`", "`add VALUE...`", "`remove VALUE...`", "`clear`"] {
            assert!(reason.contains(form), "{command}: {reason}");
        }
    }
    assert!(rig.ok("greet show").ends_with("action:\n  im $ev.sender hello"));
    // A value is asked of `set`, `add` and `remove`, and none of `clear`.
    for command in [
        "global last set",
        "global last add",
        "handler this param seen remove",
        "global last clear x",
    ] {
        assert!(rig.run(&format!("greet action {command}")).is_err(), "{command}");
    }
}

#[test]
fn a_parameter_of_another_family_is_refused() {
    // Scenario "A parameter of another family".
    let mut rig = Rig::new();
    rig.set(&["greet event im:avatar", "other event im"]);
    let reason = rig.err("greet action handler other param seen clear");
    assert!(reason.contains("an action reaches its own family only"), "{reason}");
    let reason = rig.err("greet action handler parent param seen clear");
    assert!(reason.contains("`greet` depends on no handler"), "{reason}");
}

#[test]
fn the_globals_listed_by_an_action_are_refused() {
    // Scenario "The globals listed by an action" of "Commands an action
    // may use".
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    let reason = rig.err("greet action global");
    assert!(
        reason.contains("`set VALUE...`, `add VALUE...`, `remove VALUE...` and `clear`") && reason.contains("`global NAME`"),
        "{reason}"
    );
    // A command that is no action's names the writes among the others.
    let reason = rig.err("greet action quit");
    assert!(reason.contains("`global NAME` with the same four forms"), "{reason}");
}

#[test]
fn a_name_that_cannot_be_a_variables_is_refused() {
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    for command in ["global my-list clear", "handler this param a.b clear", "global $x set 1"] {
        let reason = rig.err(&format!("greet action {command}"));
        assert!(reason.contains("cannot be a variable's name"), "{command}: {reason}");
    }
}

#[test]
fn a_value_a_write_reads_is_read_by_the_handler() {
    let mut rig = Rig::new();
    rig.set(&["greet event im:avatar", "greet action handler this param seen add $globals.boss"]);
    let handler = &rig.handlers.list[0];
    assert!(handler.reads(Home::Globals, "boss"));
    assert!(!handler.reads(Home::Params, "seen"));
    assert_eq!(handler.variables(), [(Home::Globals, "boss".to_string())]);
    // So `enable` asks it for a value, and nothing of `seen` but that it
    // exists.
    rig.global_ok("boss type Avatar");
    rig.ok("greet param seen type set<Avatar>");
    let reason = rig.err("greet enable");
    assert!(reason.contains("the global `boss` has no value"), "{reason}");
    rig.global_ok("boss set \"Jane Doe\"");
    rig.ok("greet enable");
}

// ------------------------------------------------ what enable checks

#[test]
fn the_values_an_action_writes_are_checked_by_enable() {
    // Scenario "The avatar of an event".
    let greet = |event: &str, action: &str| {
        enabling(
            &[
                &format!("greet event {event}"),
                "greet param seen type set<Avatar>",
                &format!("greet action {action}"),
            ],
            "greet",
        )
    };
    assert_eq!(
        greet("im:avatar", "handler this param seen add $ev.sender"),
        Ok("handler greet: enabled".to_string())
    );
    // Scenario "A sender that may be an object".
    let reason = greet("im", "handler this param seen add $ev.sender").unwrap_err();
    assert!(reason.contains("`Sender`") && reason.contains("`Avatar`"), "{reason}");
    assert!(
        reason.starts_with("the action of `greet`: `handler this param seen add $ev.sender`: "),
        "{reason}"
    );
    greet("im", "handler this param seen add $ev.sender.Avatar").unwrap();
    // A written word is read as the element, and a list of another
    // element is refused as a value of another type is.
    let reason = greet("im:avatar", "handler this param seen add \"not a name\"").unwrap_err();
    assert!(reason.contains("`not a name`") && reason.contains("`Avatar`"), "{reason}");
    let reason = greet("im:avatar", "handler this param seen add $ev.text").unwrap_err();
    assert!(
        reason.contains("`$ev.text` is a `string`") && reason.contains("`Avatar`"),
        "{reason}"
    );
    let reason = greet("request:script", "handler this param seen add $ev.permissions").unwrap_err();
    assert!(reason.contains("`$ev.permissions`") && reason.contains("`Avatar`"), "{reason}");
    // A value that is none.
    let reason = greet("im:avatar", "handler this param seen add $ev.nothing").unwrap_err();
    assert!(reason.contains("`$ev.nothing`"), "{reason}");
}

#[test]
fn a_value_of_another_type_is_refused_by_enable() {
    // Scenario "A word of another type".
    let reason = refused(
        &[
            "greet event im:avatar",
            "greet param count type int",
            "greet action handler this param count set many",
        ],
        "greet",
    );
    assert!(reason.contains("`many`") && reason.contains("`int`"), "{reason}");
    assert!(reason.contains("`handler this param count set many`"), "{reason}");
    // One value beside a written word.
    let reason = refused(
        &[
            "greet event im:avatar",
            "greet param count type int",
            "greet action handler this param count set 1 $ev.text",
        ],
        "greet",
    );
    assert!(reason.contains("takes one value"), "{reason}");
    // Scenario "Two values for one avatar".
    let reason = refused(
        &[
            "greet event im:avatar",
            "greet param last type Avatar",
            "greet action handler this param last set $ev.sender $ev.sender",
        ],
        "greet",
    );
    assert!(reason.contains("is an `Avatar`, which takes one value"), "{reason}");
    // A `string` takes texts and words; a value that is no text, or none,
    // is refused.
    let text = |action: &str| {
        enabling(
            &[
                "note event im:avatar",
                "note param last type string",
                &format!("note action {action}"),
            ],
            "note",
        )
    };
    text("handler this param last set from $ev.sender.name now").unwrap();
    let reason = text("handler this param last set $ev.sender").unwrap_err();
    assert!(
        reason.contains("`$ev.sender` is an `Avatar`") && reason.contains("`string`"),
        "{reason}"
    );
    let reason = text("handler this param last set $ev.nothing").unwrap_err();
    assert!(reason.contains("`$ev.nothing`"), "{reason}");
    // A `Vector`: three numbers, or one position.
    let position = |action: &str| {
        let mut rig = Rig::new();
        rig.set(&[
            "club event im:avatar",
            "club param back type Vector",
            &format!("club action {action}"),
        ]);
        rig.run("club enable")
    };
    position("handler this param back set 128 128 25").unwrap();
    position("handler this param back set $me.state.position").unwrap();
    let reason = position("handler this param back set 128 128").unwrap_err();
    assert!(reason.contains("a position is three numbers"), "{reason}");
    let reason = position("handler this param back set $me.state.position 1").unwrap_err();
    assert!(reason.contains("takes one value"), "{reason}");
}

#[test]
fn the_variable_has_to_exist_and_be_of_its_kind() {
    // Scenario "No such variable".
    let reason = refused(&["note event im:avatar", "note action global last set $ev.text"], "note");
    assert!(reason.contains("`last`") && reason.contains("`global last type"), "{reason}");
    let reason = refused(
        &["note event im:avatar", "note action handler this param last set $ev.text"],
        "note",
    );
    assert!(
        reason.contains("`last`") && reason.contains("`handler note param last type"),
        "{reason}"
    );
    // Scenario "A value added to a text".
    let reason = refused(
        &[
            "global last type string",
            "note event im:avatar",
            "note action global last add $ev.text",
        ],
        "note",
    );
    assert!(reason.contains("`string`") && reason.contains("`global last set"), "{reason}");
    // Scenario "A text cleared".
    let reason = refused(
        &[
            "note event im:avatar",
            "note param last type string",
            "note action handler this param last clear",
        ],
        "note",
    );
    assert!(reason.contains("`clear` is for a list and a set"), "{reason}");
    assert!(reason.contains("`handler note param last set"), "{reason}");
    // The handler written has to exist when it is enabled.
    let reason = refused(
        &["greet event im:avatar", "greet action handler greet:gone param seen clear"],
        "greet",
    );
    assert!(reason.contains("there is no handler `greet:gone`"), "{reason}");
}

#[test]
fn a_parameter_that_is_only_written_needs_no_value() {
    // Scenario "A parameter that is only written" of "Enabling a
    // handler".
    let answer = enabling(
        &[
            "note event im:avatar",
            "note param last type string",
            "note action handler this param last set $ev.text",
        ],
        "note",
    );
    assert_eq!(answer, Ok("handler note: enabled".to_string()));
}

// ---------------------------------------------------------- firings

#[test]
fn greeted_once_by_its_own_set() {
    // Scenarios "Greeted once" and "Forgotten by the operator".
    let mut rig = greeted_once();
    rig.fire(&janes("hi"));
    rig.later(MINUTE);
    rig.fire(&janes("hi again"));
    assert_eq!(rig.sent(), [pair("greet", "hello")]);
    assert_eq!(held(&mut rig, "greet", "seen"), [jane().to_string()]);
    rig.ok("greet param seen clear");
    rig.fire(&janes("and again"));
    assert_eq!(rig.sent(), [pair("greet", "hello")]);
}

#[test]
fn a_text_every_handler_reads() {
    // Scenario "A text every handler reads".
    let mut rig = Rig::new();
    rig.global_ok("last type string");
    rig.set(&[
        "note event im:avatar",
        "note action global last set $ev.text",
        "note enable",
        "tell event request:tp",
        "tell action \"\naccept $ev\nim $ev.sender $globals.last\n\"",
    ]);
    // `tell` reads it: it needs a value to be enabled.
    rig.fire(&janes("see you at eight"));
    rig.ok("tell enable");
    rig.asked(john_roe(), tp());
    assert_eq!(rig.sent(), [pair("tell", "see you at eight")]);
    assert_eq!(rig.global_ok("last show"), "last\tstring\tsee you at eight");
}

#[test]
fn a_set_of_the_handler_depended_on() {
    // Scenario "A set of the handler depended on".
    let mut rig = greeted_once();
    rig.set(&[
        "greet:seen event sent:im",
        "greet:seen action handler parent param seen add $ev.to",
        "greet:seen enable",
    ]);
    rig.fire(&sent_to_jane("one moment", false, SentBy::Operator));
    assert_eq!(held(&mut rig, "greet", "seen"), [jane().to_string()]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    // A set emptied by an action: scenario "A set emptied by an action".
    rig.set(&[
        "greet:reset event im:avatar",
        "greet:reset filter add $ev.text == \"forget\"",
        "greet:reset action handler greet param seen clear",
        "greet:reset enable",
    ]);
    rig.fire(&janes("forget"));
    assert!(held(&mut rig, "greet", "seen").is_empty());
}

#[test]
fn taken_out_again() {
    // Scenario "Taken out again".
    let mut rig = Rig::new();
    rig.global_ok("here type set<Avatar>");
    rig.global_ok(&format!("here add {} {}", jane(), john()));
    rig.set(&["bye event avatar:left", "bye action global here remove $ev.avatar", "bye enable"]);
    rig.fire(&nearby_event(NearbyKind::Left, jane()));
    assert_eq!(global_held(&mut rig, "here"), [john().to_string()]);
}

#[test]
fn a_text_of_words_and_values() {
    // Scenario "A text of words and values".
    let mut rig = Rig::new();
    rig.set(&[
        "note event im:avatar",
        "note param last type string",
        "note action handler this param last set from $ev.sender.name",
        "note enable",
    ]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.ok("note param last show"), "last\tstring\tfrom Jane Doe");
}

#[test]
fn every_permission_asked_for_and_a_list_set_from_a_list() {
    // Scenarios "Every permission asked for" and "A list set from a
    // list".
    let mut rig = Rig::new();
    rig.global_ok("asked type set<RequestKind>");
    rig.set(&[
        "scripts event request:script",
        "scripts action global asked add $ev.permissions",
        "scripts enable",
    ]);
    rig.asked(jane_doe(), script(ANIM | CONTROLS));
    let mut asked = global_held(&mut rig, "asked");
    asked.sort();
    assert_eq!(asked, ["anim", "controls"]);
    rig.global_ok("asked clear");
    rig.set(&[
        "scripts disable",
        "scripts action global asked set $ev.permissions",
        "scripts enable",
    ]);
    rig.asked(jane_doe(), script(ANIM));
    rig.asked(jane_doe(), script(CONTROLS));
    assert_eq!(global_held(&mut rig, "asked"), ["controls"]);
}

#[test]
fn where_the_avatar_stood() {
    // Scenario "Where the avatar stood".
    let mut rig = Rig::new();
    let at = Some([128.0, 64.0, 22.5]);
    rig.sight.state = Some(events::avatar_state(
        "Blue Lagoon",
        at,
        at,
        false,
        russel_protocol::surroundings::Sitting::Standing,
        "",
    ));
    rig.set(&[
        "club event im:avatar",
        "club param back type Vector",
        "club action \"\nhandler this param back set $me.state.position\ntp 128 128 25 Club\n\"",
        "club enable",
    ]);
    rig.fire(&janes("club"));
    let (_, request, reply) = rig.moving.pop_front().expect("the teleport waits");
    assert_eq!(request, super::movement::tp_in("128 128 25", "Club"));
    let _ = reply.send(Response::Ok(None));
    rig.carry_out();
    assert_eq!(rig.ok("club param back show"), "back\tVector\t128, 64, 22.5");
}

#[test]
fn a_name_in_two_words() {
    // Scenario "A name in two words".
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet param boss type Avatar",
        "greet action handler this param boss set Jane Doe",
        "greet enable",
    ]);
    rig.fire(&janes("hi"));
    let by_action = rig.handlers.list[0].params.clone();
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet param boss type Avatar",
        "greet param boss set Jane Doe",
    ]);
    assert_eq!(rig.handlers.list[0].params, by_action);
    assert_eq!(rig.ok("greet param boss show"), "boss\tAvatar\tjane doe");
}

#[test]
fn what_a_written_value_is_kept_as() {
    // Scenarios "Found by its UUID", "Beside her name" and "Added twice
    // by the action".
    let mut rig = greeted_once();
    rig.ok("greet param seen add \"Jane Doe\"");
    rig.ok("greet disable");
    rig.ok("greet filter clear");
    rig.ok("greet enable");
    rig.fire(&janes("hi"));
    rig.fire(&janes("hi"));
    assert_eq!(held(&mut rig, "greet", "seen"), ["jane doe".to_string(), jane().to_string()]);
    // `in` holds for her with either.
    for kept in ["\"Jane Doe\"", &jane().to_string()] {
        let mut rig = Rig::new();
        rig.set(&[
            "tp event request:tp",
            "tp param seen type set<Avatar>",
            &format!("tp param seen add {kept}"),
            "tp filter add $ev.sender in $params.seen",
            "tp action accept $ev",
            "tp enable",
        ]);
        rig.asked(jane_doe(), tp());
        assert!(rig.acted(), "{kept}");
    }
    assert_eq!(
        rig.ok(&format!("greet param seen remove {}", jane())),
        "handler greet param seen: removed 1 value; it holds 1 value"
    );
    assert_eq!(held(&mut rig, "greet", "seen"), ["jane doe"]);
}

#[test]
fn from_one_variable_to_another() {
    // Scenario "From one variable to another".
    let mut rig = Rig::new();
    rig.global_ok("boss type Avatar");
    rig.global_ok("boss set \"Jane Doe\"");
    rig.set(&[
        "greet event im:avatar",
        "greet param seen type set<Avatar>",
        "greet action handler this param seen add $globals.boss",
        "greet enable",
    ]);
    rig.fire(&johns("hi"));
    assert_eq!(held(&mut rig, "greet", "seen"), ["jane doe"]);
    // Kept by the name, written as it was typed.
    let seen = rig.handlers.list[0].params.get("seen").unwrap();
    assert_eq!(seen.values(), [Value::Name("jane doe".to_string())]);
    assert_eq!(seen.written("jane doe"), "Jane Doe");
}

#[test]
fn a_value_that_does_not_come_gives_the_firing_up() {
    // Scenario "A value that does not come".
    let mut rig = Rig::new();
    rig.set(&[
        "note event im:avatar",
        "note param last type string",
        "note param last set before",
        "note action handler this param last set $ev.sender.display_name",
        "note enable",
    ]);
    rig.fire(&janes("hi"));
    let lookup = rig.asked.pop().expect("the name is looked up");
    rig.sight.looked_up.push((lookup, Err("no answer".to_string())));
    rig.carry_out();
    assert_eq!(rig.ok("note param last show"), "last\tstring\tbefore");
    let log = rig.log();
    assert!(
        log.iter()
            .any(|line| line.starts_with("handler note: gave up on im:avatar") && line.contains("$ev.sender.display_name")),
        "{log:?}"
    );
}

#[test]
fn an_entity_of_an_event_is_kept_by_its_uuid() {
    // An object, a group and an experience, as an avatar is.
    let ball = Uuid::from_bytes([0xBA; 16]);
    let realms = Uuid::from_bytes([0xE1; 16]);
    let builders = Uuid::from_bytes([0xB1; 16]);
    let mut rig = Rig::new();
    for (name, ty) in [("objects", "Object"), ("groups", "Group"), ("experiences", "Experience")] {
        rig.global_ok(&format!("{name} type set<{ty}>"));
    }
    rig.set(&[
        "said event im:object",
        "said action global objects add $ev.sender",
        "said enable",
        "invited event request:group",
        "invited action global groups add $ev.group",
        "invited enable",
        "realm event request:experience",
        "realm action global experiences add $ev.experience",
        "realm enable",
    ]);
    rig.fire(&objects_saying(Some(ball), john(), "hi"));
    rig.invited(builders, true, 0);
    let ask = Ask::Script {
        object: ball,
        item: Uuid::nil(),
        mask: 0x1034,
        experience: Some(perms::Experience {
            id: realms,
            name: Some("Linden Realms".to_string()),
        }),
    };
    rig.asked(super::requests::ball_of(super::requests::janes_own()), ask);
    for (name, uuid) in [("objects", ball), ("groups", builders), ("experiences", realms)] {
        assert_eq!(global_held(&mut rig, name), [uuid.to_string()], "{name}");
        // The operator's `remove` finds it by its UUID.
        assert!(
            rig.global_ok(&format!("{name} remove {uuid}")).contains("removed 1 value"),
            "{name}"
        );
    }
}

#[test]
fn a_value_without_a_uuid_has_the_command_refused() {
    let mut rig = Rig::new();
    rig.global_ok("objects type set<Object>");
    rig.set(&[
        "said event im:object",
        "said action \"\nglobal objects add $ev.sender\nim jane.doe after\n\"",
        "said enable",
    ]);
    rig.fire(&objects_saying(None, john(), "hi"));
    assert!(global_held(&mut rig, "objects").is_empty());
    assert_eq!(rig.count(), 0);
    let log = rig.log();
    assert!(
        log.iter()
            .any(|line| line.starts_with("handler said: global objects add $ev.sender refused: ") && line.contains("no UUID")),
        "{log:?}"
    );
}

#[test]
fn a_value_of_an_event_and_the_same_written_out_are_one_element() {
    // For every type a variable may have that an event carries: the value
    // an action adds and the one the operator adds written out are one
    // element of a set.
    let ball = Uuid::from_bytes([0xBA; 16]);
    let names = russel_protocol::names::Names {
        legacy: "Jane Doe".to_string(),
        display: "Janie".to_string(),
    };
    let cases: Vec<(Type, Value, String)> = vec![
        (Type::String, Value::Text("hi".into()), "hi".into()),
        (Type::Int, Value::Int(-3), "-3".into()),
        (Type::Float, Value::Float(22.5), "22.5".into()),
        (Type::Bool, Value::Bool(true), "true".into()),
        (Type::Uuid, Value::Uuid(ball), ball.to_string()),
        (Type::Duration, Value::Duration(Duration::from_secs(90)), "90s".into()),
        (Type::Amount, Value::Amount(100), "100".into()),
        (Type::Avatar, Value::avatar(jane(), "Jane Doe", Some(&names)), jane().to_string()),
        (
            Type::Object,
            Value::object(Some(ball), "Dance Ball", Value::avatar(jane(), "Jane Doe", None), "Jane Doe", None),
            ball.to_string(),
        ),
        (Type::Group, Value::group(ball, "Builders"), ball.to_string()),
        (Type::Experience, Value::experience(ball, "Linden Realms"), ball.to_string()),
    ];
    // An enum's value is the name of its table, as an event has it: the
    // first name, taken from what `read` lists.
    let enums = events::ELEMENTS.iter().filter_map(|(ty, ..)| {
        let listed = events::read(*ty, "").err()?;
        let name = listed.split("the names are `").nth(1)?.split('`').next()?.to_string();
        Some((*ty, events::read(*ty, &name).ok()?, name))
    });
    let mut checked = Vec::new();
    for (ty, value, written) in cases.into_iter().chain(enums) {
        let mut vars = Vars::default();
        let place = VarPlace::Globals;
        vars.command(place, "v", VarForm::Type(format!("set<{ty}>")), &|_| None).unwrap();
        let kept = Handlers::keep("$ev.x", value, String::new()).unwrap();
        vars.write(place, "v", Change::Add(vec![kept])).unwrap();
        let answer = vars.command(place, "v", VarForm::Add(vec![written.clone()]), &|_| None).unwrap();
        assert_eq!(answer, "global v: nothing added; it holds 1 value", "{ty}: {written}");
        checked.push(ty);
    }
    // Every type of an element is among them.
    for (ty, ..) in events::ELEMENTS.iter() {
        assert!(checked.contains(ty), "{ty}");
    }
}

// ------------------------------------------------- when an action writes

#[test]
fn changed_by_an_action_as_by_the_operator() {
    // Scenario "Changed by an action as by the operator" of "Variables".
    for (ty, held) in [("list<string>", 3), ("set<string>", 1)] {
        let mut rig = Rig::new();
        rig.global_ok(&format!("words type {ty}"));
        rig.set(&["yes event im:avatar", "yes action global words add yes", "yes enable"]);
        rig.fire(&janes("hi"));
        rig.fire(&janes("hi"));
        rig.global_ok("words add yes");
        assert_eq!(global_held(&mut rig, "words").len(), held, "{ty}");
    }
}

#[test]
fn read_by_the_next_command() {
    // Scenario "Read by the next command".
    let mut rig = Rig::new();
    rig.global_ok("last type string");
    rig.global_ok("last set nothing yet");
    rig.set(&[
        "echo event im:avatar",
        "echo action \"\nglobal last set $ev.text\nim $ev.sender $globals.last\n\"",
        "echo enable",
    ]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.sent(), [pair("echo", "hi")]);
}

#[test]
fn two_events_before_the_first_is_acted_on() {
    // Scenario "Two events before the first is acted on": the filter is
    // read as each event arrives.
    let mut rig = greeted_once();
    rig.handlers.fire(&janes("one"), &rig.sight, rig.now);
    rig.handlers.fire(&janes("two"), &rig.sight, rig.now);
    rig.carry_out();
    assert_eq!(rig.count(), 2);
    // With the pause key `$ev.sender` and a pause, once.
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet param seen type set<Avatar>",
        "greet filter add $ev.sender not in $params.seen",
        "greet pause period 1h",
        "greet pause key $ev.sender",
        "greet action \"\nim $ev.sender hello\nhandler this param seen add $ev.sender\n\"",
        "greet enable",
    ]);
    rig.handlers.fire(&janes("one"), &rig.sight, rig.now);
    rig.handlers.fire(&janes("two"), &rig.sight, rig.now);
    rig.carry_out();
    assert_eq!(rig.count(), 1);
}

#[test]
fn a_write_says_nothing_in_the_log() {
    // Scenario "Nothing in the log".
    let mut rig = greeted_once();
    rig.log();
    rig.fire(&janes("hi"));
    assert_eq!(rig.log(), ["handler greet: acting on im:avatar"]);
}

#[test]
fn a_write_after_a_tried_command_and_after_a_refused_one() {
    // Scenario "Under RLV": the message is held back, and `try` lets the
    // write go on.
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet param seen type set<Avatar>",
        "greet action \"\ntry im $ev.sender hello\nhandler this param seen add $ev.sender\n\"",
        "greet enable",
    ]);
    rig.refused = vec!["hello"];
    rig.fire(&janes("hi"));
    assert_eq!(held(&mut rig, "greet", "seen"), [jane().to_string()]);
    // Scenario "After a refused command".
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet param seen type set<Avatar>",
        "greet action \"\nim $ev.sender hello\nhandler this param seen add $ev.sender\n\"",
        "greet enable",
    ]);
    rig.refused = vec!["hello"];
    rig.fire(&janes("hi"));
    assert!(held(&mut rig, "greet", "seen").is_empty());
}

#[test]
fn a_spawned_write_is_carried_out_at_once() {
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet param seen type set<Avatar>",
        "greet action \"\nspawn handler this param seen add $ev.sender\nim $ev.sender hello\n\"",
        "greet enable",
    ]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.sent(), [pair("greet", "hello")]);
    assert_eq!(held(&mut rig, "greet", "seen"), [jane().to_string()]);
}

// ----------------------------------------------------- what is in use

#[test]
fn a_global_an_action_writes_is_in_use() {
    // Scenario "A global an action writes" of "A variable an enabled
    // handler reads".
    let mut rig = Rig::new();
    rig.global_ok("last type string");
    rig.set(&["note event im:avatar", "note action global last set $ev.text", "note enable"]);
    for form in ["delete", "type int"] {
        let reason = rig.global_err(&format!("last {form}"));
        assert!(
            reason.contains("the enabled handler `note` writes the global `last`") && reason.contains("`handler note disable`"),
            "{form}: {reason}"
        );
    }
    // The operator's other forms are carried out.
    rig.global_ok("last set by hand");
    rig.global_ok("last show");
    rig.ok("note disable");
    rig.global_ok("last delete");
}

#[test]
fn a_parameter_written_by_the_family_is_in_use() {
    // By the handler itself, as `this` and by name, and by a dependent
    // handler as `parent` and by name.
    for (writer, command) in [
        ("greet", "handler this param seen add $ev.sender"),
        ("greet", "handler greet param seen add $ev.sender"),
        ("greet:seen", "handler parent param seen add $ev.to"),
        ("greet:seen", "handler greet param seen add $ev.to"),
    ] {
        let mut rig = Rig::new();
        rig.set(&[
            "greet event im:avatar",
            "greet param seen type set<Avatar>",
            "greet action im $ev.sender hello",
            "greet:seen event sent:im",
            "greet:seen action handler parent pause reset",
            &format!("{writer} action {command}"),
            &format!("{writer} enable"),
        ]);
        for form in ["delete", "type set<Group>"] {
            let reason = rig.err(&format!("greet param seen {form}"));
            assert!(
                reason.contains(&format!("the enabled handler `{writer}` writes the parameter `seen` of `greet`"))
                    && reason.contains(&format!("`handler {writer} disable`")),
                "{command}: {form}: {reason}"
            );
        }
        for form in ["add jane.doe", "remove jane.doe", "set jane.doe", "clear"] {
            rig.ok(&format!("greet param seen {form}"));
        }
        rig.ok(&format!("{writer} disable"));
        rig.ok("greet param seen type set<Group>");
        rig.ok("greet param seen delete");
    }
    // `this` in a dependent handler writes its own parameter, not that of
    // the handler it depends on.
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet param seen type set<Avatar>",
        "greet:seen event im:avatar",
        "greet:seen param seen type set<Avatar>",
        "greet:seen action handler this param seen add $ev.sender",
        "greet:seen enable",
    ]);
    rig.ok("greet param seen delete");
    assert!(rig.err("greet:seen param seen delete").contains("`greet:seen` writes"));
}

#[test]
fn a_parameter_a_dependent_handler_reads_is_in_use() {
    // Scenario "A parameter a dependent handler reads".
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet param known type set<Avatar>",
        "greet:seen event sent:im",
        "greet:seen filter add $ev.to in $parent.params.known",
        "greet:seen action handler parent pause reset",
        "greet:seen enable",
    ]);
    assert_eq!(rig.state("greet"), "disabled");
    let reason = rig.err("greet param known delete");
    assert!(
        reason.contains("the enabled handler `greet:seen` reads the parameter `known` of `greet`")
            && reason.contains("`handler greet:seen disable`"),
        "{reason}"
    );
    assert!(rig.err("greet param known type set<Group>").contains("`greet:seen` reads"));
    rig.ok("greet:seen disable");
    rig.ok("greet param known delete");
}

#[test]
fn written_by_an_action_while_it_is_read() {
    // Scenario "Written by an action while it is read".
    let mut rig = Rig::new();
    rig.global_ok("last type string");
    rig.global_ok("last set first");
    rig.set(&[
        "note event im:avatar",
        "note filter add $ev.text != tell",
        "note action global last set $ev.text",
        "note enable",
        "tell event im:avatar",
        "tell filter add $ev.text == tell",
        "tell action im $ev.sender $globals.last",
        "tell enable",
    ]);
    rig.fire(&janes("tell"));
    rig.fire(&janes("second"));
    rig.fire(&johns("tell"));
    rig.fire(&janes("third"));
    rig.fire(&johns("tell"));
    assert_eq!(rig.sent(), [pair("tell", "first"), pair("tell", "second"), pair("tell", "third")]);
}

// -------------------------------------------------------------- counting

/// The handler `greet` of "The first three": for `im:avatar`, with the
/// `int` `n` at `0`, which it reads and counts up; enabled.
fn the_first_three() -> Rig {
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet param n type int",
        "greet param n set 0",
        "greet filter add $params.n < 3",
        "greet action \"\nim $ev.sender hello\nhandler this param n add 1\n\"",
        "greet enable",
    ]);
    rig
}

/// The value of the parameter `param` of `handler`, as `show` gives it.
fn value_of(rig: &mut Rig, handler: &str, param: &str) -> String {
    let shown = rig.ok(&format!("{handler} param {param} show"));
    shown.rsplit('\t').next().unwrap().to_string()
}

/// The value of a global, as `show` gives it.
fn global_value(rig: &mut Rig, name: &str) -> String {
    let shown = rig.global_ok(&format!("{name} show"));
    shown.rsplit('\t').next().unwrap().to_string()
}

#[test]
fn a_count_that_does_not_fit_is_refused_by_enable() {
    // Scenario "A value of another type" of "Counting in an action".
    let reason = refused(
        &[
            "global paid type int",
            "global paid set 0",
            "tips event money:received",
            "tips action global paid add $ev.amount",
        ],
        "tips",
    );
    assert!(reason.contains("`amount`") && reason.contains("`int`"), "{reason}");
    assert!(reason.contains("`global paid add $ev.amount`"), "{reason}");
    // Scenario "A word that is no number".
    let counter = |action: &str| {
        refused(
            &[
                "greet event im:avatar",
                "greet param n type int",
                "greet param n set 0",
                &format!("greet action {action}"),
            ],
            "greet",
        )
    };
    let reason = counter("handler this param n add many");
    assert!(reason.contains("`many`") && reason.contains("`int`"), "{reason}");
    assert!(reason.contains("`handler this param n add many`"), "{reason}");
    // Scenario "Two steps in one command".
    let reason = counter("handler this param n add 1 $ev.text");
    assert!(reason.contains("is an `int`, which is counted on by one value"), "{reason}");
    assert!(reason.contains("`handler this param n add 1 $ev.text`"), "{reason}");
    let reason = counter("handler this param n remove 1 2");
    assert!(reason.contains("counted on by one value, not 2"), "{reason}");
    // A step of another type, written or a value.
    let reason = counter("handler this param n add 0.5");
    assert!(reason.contains("`0.5`") && reason.contains("`int`"), "{reason}");
    let reason = counter("handler this param n remove $ev.text");
    assert!(reason.contains("`$ev.text` is a `string`") && reason.contains("`int`"), "{reason}");
    // A step that is a list.
    let reason = refused(
        &[
            "greet event im:avatar",
            "greet param n type int",
            "greet param n set 0",
            "greet param seen type set<Avatar>",
            "greet action handler this param n add $params.seen",
        ],
        "greet",
    );
    assert!(reason.contains("`set<Avatar>`") && reason.contains("`int`"), "{reason}");
    assert!(reason.contains("`handler this param n add $params.seen`"), "{reason}");
    let reason = refused(
        &[
            "global n type int",
            "global n set 0",
            "scripts event request:script",
            "scripts action global n add $ev.permissions",
        ],
        "scripts",
    );
    assert!(reason.contains("`$ev.permissions`") && reason.contains("`int`"), "{reason}");
}

#[test]
fn a_counter_that_was_never_set_is_refused_by_enable() {
    // Scenarios "A counter that was never set" of "Counting in an action"
    // and "A number that is counted on" of "Enabling a handler".
    let lines = [
        "greet event im:avatar",
        "greet param n type int",
        "greet action handler this param n add 1",
    ];
    let reason = refused(&lines, "greet");
    assert!(reason.contains("`n`") && reason.contains("`handler greet param n set"), "{reason}");
    assert!(reason.contains("`handler this param n add 1`"), "{reason}");
    let mut lines = lines.to_vec();
    lines.push("greet param n set 0");
    assert_eq!(enabling(&lines, "greet"), Ok("handler greet: enabled".to_string()));
    // A global, and `remove`, likewise.
    let reason = refused(
        &[
            "global budget type amount",
            "spend event money:received",
            "spend action global budget remove $ev.amount",
        ],
        "spend",
    );
    assert!(reason.contains("`budget`") && reason.contains("`global budget set"), "{reason}");
    // Scenario "A number that is only set": a number set is asked for no
    // value.
    let answer = enabling(
        &[
            "greet event im:avatar",
            "greet param n type int",
            "greet action handler this param n set 3",
        ],
        "greet",
    );
    assert_eq!(answer, Ok("handler greet: enabled".to_string()));
}

#[test]
fn a_number_takes_add_and_remove_and_not_clear() {
    // Scenario "A value added to a number" of "The values an action
    // writes".
    let answer = enabling(
        &[
            "global tips type amount",
            "global tips set 0",
            "tips event money:received",
            "tips action global tips add $ev.amount",
        ],
        "tips",
    );
    assert_eq!(answer, Ok("handler tips: enabled".to_string()));
    // `add` and `remove` on a `float` and an `amount`, by a value of the
    // type and a word written out.
    for (ty, value, action) in [
        ("float", "1.5", "global v add $me.state.position.x"),
        ("float", "1.5", "global v remove 0.25"),
        ("amount", "100", "global v remove $ev.amount"),
        ("amount", "100", "global v add 250"),
    ] {
        let answer = enabling(
            &[
                &format!("global v type {ty}"),
                &format!("global v set {value}"),
                "tips event money:received",
                &format!("tips action {action}"),
            ],
            "tips",
        );
        assert_eq!(answer, Ok("handler tips: enabled".to_string()), "{action}");
    }
    let reason = refused(
        &[
            "global v type amount",
            "global v set 100",
            "tips event money:received",
            "tips action global v add 1.5",
        ],
        "tips",
    );
    assert!(reason.contains("`1.5`") && reason.contains("`amount`"), "{reason}");
    let reason = refused(
        &[
            "global v type float",
            "global v set 1",
            "tips event money:received",
            "tips action global v add $ev.amount",
        ],
        "tips",
    );
    assert!(reason.contains("`amount`") && reason.contains("`float`"), "{reason}");
    // Scenario "A number cleared".
    let reason = refused(
        &[
            "greet event im:avatar",
            "greet param n type int",
            "greet param n set 5",
            "greet action handler this param n clear",
        ],
        "greet",
    );
    assert!(reason.contains("`clear` is for a list and a set"), "{reason}");
    assert!(reason.contains("`handler greet param n set"), "{reason}");
    assert!(reason.contains("`handler this param n clear`"), "{reason}");
}

#[test]
fn the_first_three_are_answered() {
    // Scenario "The first three".
    let mut rig = the_first_three();
    for _ in 0..4 {
        rig.fire(&janes("hi"));
        rig.later(MINUTE);
    }
    assert_eq!(rig.sent(), [pair("greet", "hello"), pair("greet", "hello"), pair("greet", "hello")]);
    assert_eq!(value_of(&mut rig, "greet", "n"), "3");
}

#[test]
fn what_was_paid_is_added_up() {
    // Scenario "What was paid".
    let mut rig = Rig::new();
    rig.global_ok("tips type amount");
    rig.global_ok("tips set 0");
    rig.set(&["tips event money:received", "tips action global tips add $ev.amount", "tips enable"]);
    rig.fire(&money_of(&paid_by_jane(100)));
    rig.later(MINUTE);
    rig.fire(&money_of(&paid_by_jane(250)));
    assert_eq!(global_value(&mut rig, "tips"), "350");
}

#[test]
fn a_sum_counted_as_a_number() {
    // Scenario "A sum counted as a number" of "Casting a value": the cast
    // is checked as the `int` it gives.
    let mut rig = Rig::new();
    rig.global_ok("total type int");
    rig.global_ok("total set 100");
    rig.set(&["tally event money:received", "tally action global total add $ev.amount.into<int>()"]);
    assert!(rig.ok("tally show").contains("  global total add $ev.amount.into<int>()"));
    rig.ok("tally enable");
    rig.fire(&money_of(&paid_by_jane(250)));
    assert_eq!(global_value(&mut rig, "total"), "350");
    // A cast into another type than the variable's is refused as any value.
    let reason = refused(
        &[
            "global total type int",
            "global total set 0",
            "tips event money:received",
            "tips action global total add $ev.amount.into<string>()",
        ],
        "tips",
    );
    assert!(reason.contains("`string`") && reason.contains("`int`"), "{reason}");
}

#[test]
fn counted_down_to_nothing() {
    // Scenario "Counted down to nothing".
    let mut rig = Rig::new();
    rig.set(&[
        "gift event im:avatar",
        "gift param left type int",
        "gift param left set 2",
        "gift filter add $params.left > 0",
        "gift action \"\nim $ev.sender \\\"here you are\\\"\nhandler this param left remove 1\n\"",
        "gift enable",
    ]);
    for _ in 0..3 {
        rig.fire(&janes("hi"));
        rig.later(MINUTE);
    }
    assert_eq!(rig.sent(), [pair("gift", "here you are"), pair("gift", "here you are")]);
    assert_eq!(value_of(&mut rig, "gift", "left"), "0");
}

#[test]
fn counted_for_the_handler_depended_on() {
    // Scenario "Counted for the handler depended on".
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet param n type int",
        "greet param n set 1",
        "greet action im $ev.sender hello",
        "greet enable",
        "greet:seen event sent:im",
        "greet:seen action handler parent param n add 1",
        "greet:seen enable",
    ]);
    rig.fire(&sent_to_jane("one moment", false, SentBy::Operator));
    assert_eq!(value_of(&mut rig, "greet", "n"), "2");
}

/// The handler `spend` of "More taken than there is", whose first
/// command is `first`, with the global `budget` at L$100; enabled.
fn spending(first: &str) -> Rig {
    let mut rig = Rig::new();
    rig.global_ok("budget type amount");
    rig.global_ok("budget set 100");
    rig.set(&[
        "spend event money:received",
        &format!("spend action \"\n{first}\nim jane.doe thanks\n\""),
        "spend enable",
    ]);
    rig.log();
    rig
}

#[test]
fn more_taken_than_there_is_ends_the_action() {
    // Scenario "More taken than there is".
    let mut rig = spending("global budget remove $ev.amount");
    rig.fire(&money_of(&paid_by_jane(250)));
    assert_eq!(global_value(&mut rig, "budget"), "100");
    assert_eq!(rig.count(), 0);
    let log = rig.log();
    assert!(
        log.iter()
            .any(|line| line.starts_with("handler spend: global budget remove $ev.amount refused: ")
                && line.contains("`budget`")
                && line.contains("`amount`")),
        "{log:?}"
    );
    // Scenario "Refused under try".
    let mut rig = spending("try global budget remove $ev.amount");
    rig.fire(&money_of(&paid_by_jane(250)));
    assert_eq!(global_value(&mut rig, "budget"), "100");
    assert_eq!(rig.sent(), [pair("spend", "thanks")]);
    let log = rig.log();
    assert!(
        log.iter()
            .any(|line| line.starts_with("handler spend: try global budget remove $ev.amount refused: ")),
        "{log:?}"
    );
    // What there is is taken.
    let mut rig = spending("global budget remove $ev.amount");
    rig.fire(&money_of(&paid_by_jane(100)));
    assert_eq!(global_value(&mut rig, "budget"), "0");
    assert_eq!(rig.sent(), [pair("spend", "thanks")]);
}

#[test]
fn a_step_read_from_a_variable_counts_by_its_value() {
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet param n type int",
        "greet param n set 1",
        "greet param step type int",
        "greet param step set 5",
        "greet action handler this param n add $params.step",
        "greet enable",
    ]);
    rig.fire(&janes("hi"));
    assert_eq!(value_of(&mut rig, "greet", "n"), "6");
    rig.ok("greet param step set -10");
    rig.fire(&janes("hi"));
    assert_eq!(value_of(&mut rig, "greet", "n"), "-4");
}

#[test]
fn two_handlers_counting_one_global_lose_no_step() {
    let mut rig = Rig::new();
    rig.global_ok("seen type int");
    rig.global_ok("seen set 4");
    rig.set(&[
        "one event im:avatar",
        "one action global seen add 1",
        "one enable",
        "two event im:avatar",
        "two action global seen add 1",
        "two enable",
    ]);
    rig.fire(&janes("hi"));
    assert_eq!(global_value(&mut rig, "seen"), "6");
}

#[test]
fn a_number_an_action_counts_on_is_in_use() {
    // A number counted on always has a value: a `type` that changes it is
    // refused by that value, as for any variable with one, and the
    // `delete` it names by the handler.
    // `greet` reads `n` in its test as well as counting on it.
    let mut rig = the_first_three();
    let reason = rig.err("greet param n type float");
    assert!(reason.contains("`handler greet param n delete`"), "{reason}");
    let reason = rig.err("greet param n delete");
    assert!(
        reason.contains("the enabled handler `greet` reads the parameter `n` of `greet`") && reason.contains("`handler greet disable`"),
        "{reason}"
    );
    rig.global_ok("seen type int");
    rig.global_ok("seen set 0");
    rig.set(&["count event im:avatar", "count action global seen remove 1", "count enable"]);
    let reason = rig.global_err("seen type amount");
    assert!(reason.contains("`global seen delete`"), "{reason}");
    let reason = rig.global_err("seen delete");
    assert!(
        reason.contains("the enabled handler `count` writes the global `seen`") && reason.contains("`handler count disable`"),
        "{reason}"
    );
    // The operator's other forms are carried out.
    rig.global_ok("seen add 2");
    rig.global_ok("seen set 0");
    rig.ok("count disable");
    rig.global_ok("seen delete");
}

#[test]
fn two_messages_before_the_first_is_counted() {
    // A filter is read when an event arrives: two messages that arrive
    // together both pass `$params.n < 3` with `n` at 2, and a pause keeps
    // it to three.
    let together = |rig: &mut Rig| {
        rig.handlers.fire(&janes("hi"), &rig.sight, rig.now);
        rig.handlers.fire(&johns("hi"), &rig.sight, rig.now);
        rig.carry_out();
    };
    let mut rig = the_first_three();
    rig.ok("greet param n set 2");
    together(&mut rig);
    assert_eq!(rig.count(), 2);
    assert_eq!(value_of(&mut rig, "greet", "n"), "4");
    let mut rig = the_first_three();
    rig.set(&["greet disable", "greet pause period 10s", "greet enable", "greet param n set 2"]);
    together(&mut rig);
    assert_eq!(rig.count(), 1);
    assert_eq!(value_of(&mut rig, "greet", "n"), "3");
}
