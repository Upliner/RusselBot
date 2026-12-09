//! The fourth list the bot keeps, `$nearby.objects`: how it and its
//! `scan()` are written, typed and shown, its elements as a test and a
//! command read them, a search of them, and the `placement` and
//! `distance` of an object.

use super::*;
use russel_core::events::{Described, Found, Lookup, Object, Owner, Placement, Reach};
use russel_protocol::udp::messages::Click;

fn id(n: u8) -> Uuid {
    Uuid::from_bytes([n; 16])
}

/// A bench 5 metres from the avatar.
fn bench() -> Uuid {
    id(0xBE)
}

/// Two radio boxes, 4 and 12 metres away; the further has the lower UUID.
fn near_radio() -> Uuid {
    id(0x72)
}

fn far_radio() -> Uuid {
    id(0x71)
}

/// A HUD the bot's avatar wears.
fn hud() -> Uuid {
    id(0x4D)
}

/// An object in another region.
fn elsewhere() -> Uuid {
    id(0xEE)
}

/// Jane Doe's object `uuid`, named `name`, described where it is.
fn object(uuid: Uuid, name: &str, placement: Placement, distance: f32) -> Object {
    Object {
        uuid: Some(uuid),
        name: name.to_string(),
        owner: Some(Owner::Avatar(events::Avatar::new(jane(), "Jane Doe", None))),
        claimed_owner: None,
        described: Some(Described { placement, distance }),
    }
}

fn in_world(uuid: Uuid, name: &str, distance: f32) -> Object {
    object(uuid, name, Placement::InWorld, distance)
}

/// The bench, the two radio boxes and the HUD.
fn around() -> Vec<Object> {
    vec![
        in_world(bench(), "Bench", 5.0),
        in_world(near_radio(), "Radio box", 4.0),
        in_world(far_radio(), "Radio box", 12.0),
        object(hud(), "Hud", Placement::Hud, 0.0),
    ]
}

/// The message `text` of the object `uuid`, which Jane Doe owns.
fn of(uuid: Uuid, text: &str) -> Event {
    objects_saying(Some(uuid), jane(), text)
}

fn listed(reach: Reach) -> Outcome {
    let _ = reach;
    Ok(Found::Listed)
}

/// A rig whose bot has not looked the objects nearby up in its region,
/// with the enabled handler `near` for `event` that has these lines after
/// its name and tells Jane Doe `seen` where none is an action.
fn near(event: &str, lines: &[&str]) -> Rig {
    let mut rig = Rig::new();
    rig.sight.objects = None;
    rig.ok(&format!("near event {event}"));
    for line in lines {
        rig.ok(&format!("near {line}"));
    }
    if !lines.iter().any(|line| line.starts_with("action")) {
        rig.ok("near action im jane.doe seen");
    }
    rig.ok("near enable");
    rig
}

impl Rig {
    /// The bot looks the objects nearby within `reach` up and the
    /// simulator has described `objects`.
    fn objects_come(&mut self, objects: Vec<Object>, reach: Reach) {
        self.sight.objects = Some(objects);
        self.looked_up(Lookup::Objects(reach), listed(reach));
    }

    /// The commands answered at once since the last look.
    fn touched(&mut self) -> Vec<Request> {
        std::mem::take(&mut self.given).into_iter().map(|(_, request)| request).collect()
    }

    /// `handler ARGS...` as `rslbot ctl` passes it on; its error.
    fn ctl_refused(&mut self, args: &[&str]) -> String {
        match self.ctl(args) {
            Err(reason) => reason,
            Ok(answer) => panic!("{args:?}: expected an error, got: {answer}"),
        }
    }

    /// What `show` gives of the handler `name`.
    fn shown(&mut self, name: &str) -> String {
        self.ok(&format!("{name} show"))
    }
}

fn touch(uuid: Uuid) -> Request {
    Request::Touch(uuid.to_string(), Click::default())
}

// ---------------------------------------------------------- writing it

#[test]
fn the_lists_of_what_is_nearby_are_written_whole() {
    // Scenarios of "Writing the lists of what is nearby".
    let mut rig = Rig::new();
    rig.ok("here event im:object");
    // "Nearby alone".
    let reason = rig.err("here filter add $ev.sender in $nearby");
    assert!(
        reason.contains("`$nearby.avatars`") && reason.contains("`$nearby.objects`"),
        "{reason}"
    );
    // "Another field".
    let reason = rig.err("here filter add $ev.sender in $nearby.plants");
    assert!(
        reason.contains("`$nearby` has the fields `avatars` and `objects` and no other"),
        "{reason}"
    );
    // "No field of the list".
    for line in [
        "here filter add $ev.sender.name in $nearby.avatars.name",
        "here filter add $ev.sender.name in $nearby.objects.name",
    ] {
        let reason = rig.err(line);
        assert!(reason.contains("a list the bot keeps has no fields"), "{line}: {reason}");
    }
    // "On the left".
    let reason = rig.err("here filter add $nearby.avatars contains $ev.sender");
    assert!(reason.contains("`$nearby.avatars`") && reason.contains("right of `in`"), "{reason}");
    let reason = rig.err("here filter add $nearby.objects contains $ev.sender");
    assert!(reason.contains("`$nearby.objects`") && reason.contains("right of `in`"), "{reason}");
    // "Not asked for null", and "The objects where a value is asked for".
    for (line, list) in [
        ("here filter add $nearby.avatars is not null", "`$nearby.avatars`"),
        ("here pause key $nearby.avatars.get()", "`$nearby.avatars`"),
        ("here filter add $nearby.objects is not null", "`$nearby.objects`"),
        ("here action touch $nearby.objects", "`$nearby.objects`"),
        ("here pause key $nearby.objects.get()", "`$nearby.objects`"),
    ] {
        let reason = rig.err(line);
        assert!(reason.contains(list), "{line}: {reason}");
    }
    // "Nearby alone, in braces".
    let reason = rig.ctl_refused(&["here", "filter", "add", "${nearby.find(name, x)}", "is", "not", "null"]);
    assert!(
        reason.contains("`$nearby.avatars`") && reason.contains("`$nearby.objects`"),
        "{reason}"
    );
    // "Counted and searched", and "The objects counted and searched".
    for line in [
        "here filter add $nearby.avatars.count() > 0",
        "here filter add ${nearby.avatars.find(name, $ev.text)} is not null",
        "here filter add $nearby.objects.count() > 0",
        "here filter add ${nearby.objects.find(name, $ev.text)} is not null",
    ] {
        rig.ok(line);
    }
}

#[test]
fn the_objects_are_shown_as_written() {
    // Scenario "Shown as written", with the objects; and "A list of the
    // objects within a distance" of "A braced value as show gives it".
    let mut rig = Rig::new();
    rig.set(&["here event im:object", "here param reach type int", "here param reach set 64"]);
    let written = [
        "$ev.sender in $nearby.objects.must()",
        "$ev.sender not in $nearby.objects",
        "$ev.sender in $nearby.objects.quick()",
        "$nearby.objects.ready() == true",
        "$nearby.objects is not empty",
        "$nearby.objects.count() > 0",
        "$nearby.objects.scan().count() > 0",
        "$ev.sender in ${nearby.objects.scan($params.reach).quick()}",
        "${nearby.objects.scan(10)} is empty",
        "${nearby.objects.scan(chat).count()} > 0",
        "${nearby.objects.find(name, \"Radio box\").distance} < 5",
        "${nearby.objects.scan(64).find_quick(placement, $ev.sender.placement)} is not null",
    ];
    for test in written {
        rig.ok(&format!("here filter add {test}"));
    }
    rig.ok("here action im jane.doe seen");
    rig.ok("here enable");
    let shown = rig.shown("here");
    for (number, test) in written.iter().enumerate() {
        assert!(shown.contains(&format!("{}. {test}\n", number + 1)), "{test}: {shown}");
    }
}

#[test]
fn a_scan_with_a_distance_is_shown_in_braces() {
    // Scenario "A scan with a distance" of "A braced value as show gives
    // it", and "A distance with blanks around it" of "Arguments of a
    // method".
    let mut rig = Rig::new();
    rig.set(&[
        "radio event im:avatar",
        "radio action touch ${nearby.objects.scan( \"64\" ).find(name, \"Radio box\")}",
        "radio filter add ${nearby.objects.scan( 64 ).count()} > 0",
    ]);
    let shown = rig.shown("radio");
    assert!(
        shown.contains("touch ${nearby.objects.scan(64).find(name, \"Radio box\")}"),
        "{shown}"
    );
    assert!(shown.contains("1. ${nearby.objects.scan(64).count()} > 0\n"), "{shown}");
}

#[test]
fn every_value_shown_reads_again_as_the_same_value() {
    // The values of the tests of this file, as `show` gives them.
    let values = [
        "${nearby.objects.find(name, \"Radio box\")}",
        "${nearby.objects.scan(64).find(name, \"Radio box\")}",
        "${nearby.objects.scan(chat).count()}",
        "${nearby.objects.scan($params.reach).count()}",
        "$nearby.objects.scan().count()",
        "$nearby.objects.count()",
        "$nearby.objects.ready()",
        "${nearby.objects.find(uuid, $params.box)}",
        "${nearby.objects.find(placement, \"hud\")}",
        "${nearby.objects.find_quick(name, \"Bench\").distance.into<string>()}",
        "${nearby.objects.quick().find_quick(name, \"Bench\")}",
        "$nearby.objects.must().count()",
        "$ev.sender.placement.quick()",
        "$ev.sender.distance",
        "$me.state.seat.placement",
    ];
    for text in values {
        let word = Word::read(text).unwrap_or_else(|reason| panic!("{text}: {reason}"));
        assert_eq!(word.to_string(), text, "shown as written");
        assert_eq!(Word::read(&word.to_string()), Ok(word), "{text}");
    }
    let sides = [
        "$nearby.objects",
        "$nearby.objects.quick()",
        "$nearby.objects.scan()",
        "${nearby.objects.scan(10)}",
        "${nearby.objects.scan(shout).must()}",
        "${nearby.objects.scan($params.reach).quick()}",
    ];
    for text in sides {
        let side = Listed::read(text).unwrap_or_else(|reason| panic!("{text}: {reason}"));
        assert_eq!(side.to_string(), text, "shown as written");
        assert_eq!(Listed::read(&side.to_string()), Ok(side), "{text}");
    }
}

// ---------------------------------------------------- scan() as written

#[test]
fn a_scan_written_where_it_does_not_stand() {
    // Scenarios "Without a distance", "No distance at all", "Without
    // braces", "After another list, and twice" and "A field after it" of
    // "The objects within a distance, as written".
    let mut rig = Rig::new();
    rig.ok("near event im:object");
    rig.ok("near filter add $nearby.objects.scan().count() > 0");
    for distance in ["0", "2000", "far", "10, 20", "12.5"] {
        let value = format!("${{nearby.objects.scan({distance}).count()}}");
        let reason = rig.ctl_refused(&["near", "filter", "add", &value, ">", "0"]);
        assert!(
            reason.contains("a distance is a whole number from 1 to 1024, `shout`, `chat` or `whisper`"),
            "{distance}: {reason}"
        );
    }
    let reason = rig.ctl_refused(&["near", "filter", "add", "$nearby.objects.scan(10).count()", ">", "0"]);
    assert!(
        reason.contains("`$nearby.objects.scan(10).count()`") && reason.contains("a call with arguments is written in braces"),
        "{reason}"
    );
    for value in [
        "$friends.scan().count()",
        "${nearby.objects.scan(10).scan(20).count()}",
        "${nearby.avatars.scan(10).count()}",
        "${nearby.objects.count().scan(10)}",
        "${ev.text.scan()}",
    ] {
        let reason = rig.ctl_refused(&["near", "filter", "add", value, ">", "0"]);
        assert!(reason.contains("`scan()` follows `$nearby.objects`, once"), "{value}: {reason}");
    }
    let reason = rig.err("near filter add $ev.sender in $friends.scan()");
    assert!(reason.contains("`scan()` follows `$nearby.objects`, once"), "{reason}");
    let reason = rig.ctl_refused(&["near", "filter", "add", "${nearby.objects.scan(10).name}", "==", "Bench"]);
    assert!(reason.contains("a list the bot keeps has no fields"), "{reason}");
}

#[test]
fn a_scan_without_a_distance_is_the_list() {
    // Scenario "Without a distance": the test is the one without
    // `scan()`, and looks the same list up.
    for test in ["$nearby.objects.scan().count() > 0", "$nearby.objects.count() > 0"] {
        let mut rig = near("im:object", &[&format!("filter add {test}")]);
        rig.fire(&of(bench(), "hi"));
        assert_eq!(rig.lookups(), [Lookup::Objects(Reach::REGION)], "{test}");
        rig.objects_come(around(), Reach::REGION);
        assert_eq!(rig.count(), 1, "{test}");
    }
}

// --------------------------------------------------------------- typing

#[test]
fn what_enable_refuses_and_takes() {
    let refused = |event: &str, lines: &[&str]| {
        let mut rig = Rig::new();
        rig.ok(&format!("near event {event}"));
        for line in lines {
            rig.ok(&format!("near {line}"));
        }
        rig.ok("near action im jane.doe seen");
        rig.err("near enable")
    };
    // "A float as the distance".
    let reason = refused(
        "im:object",
        &[
            "param reach type float",
            "filter add ${nearby.objects.scan($params.reach).count()} > 0",
        ],
    );
    assert!(reason.contains("`float`") && reason.contains("`int`"), "{reason}");
    let reason = refused(
        "im:object",
        &[
            "param reach type float",
            "filter add $ev.sender in ${nearby.objects.scan($params.reach)}",
        ],
    );
    assert!(reason.contains("`float`") && reason.contains("`int`"), "{reason}");
    let reason = refused("im:object", &["filter add ${nearby.objects.scan($ev.text)} is empty"]);
    assert!(reason.contains("`string`") && reason.contains("`int`"), "{reason}");
    // "By distance, or by owner".
    for field in ["distance", "owner", "claimed_owner"] {
        let reason = refused(
            "im:object",
            &[&format!("filter add ${{nearby.objects.find({field}, $ev.sender)}} is not null")],
        );
        assert!(
            reason.contains(&format!("`{field}`")) && reason.contains("`uuid`, `name` or `placement`"),
            "{field}: {reason}"
        );
    }
    // "A word that is no placement", of a search and of a test.
    for test in [
        "${nearby.objects.find(placement, floating)} is not null",
        "$ev.sender.placement == floating",
    ] {
        let reason = refused("im:object", &[&format!("filter add {test}")]);
        for word in ["`floating`", "`hud`", "`worn`", "`worn_by`", "`in_world`"] {
            assert!(reason.contains(word), "{test}: {word}: {reason}");
        }
    }
    // What `enable` takes: "An object nearby as the object of a command",
    // "Where an object is", "After the placement of an object", and a
    // distance kept in an `int`.
    for (event, lines) in [
        ("im:avatar", &["action touch ${nearby.objects.find(name, \"Radio box\")}"][..]),
        ("im:object", &["filter add $ev.sender.distance < 10"][..]),
        ("im:object", &["filter add $ev.sender.placement.quick() == hud"][..]),
        ("im:object", &["filter add $ev.sender.placement != worn_by"][..]),
        (
            "im:object",
            &[
                "param reach type int",
                "filter add $ev.sender in ${nearby.objects.scan($params.reach)}",
            ][..],
        ),
        (
            "im:object",
            &["filter add ${nearby.objects.find(placement, $ev.sender.placement)} is null"][..],
        ),
        (
            "im:object",
            &["filter add ${nearby.objects.find(uuid, $ev.sender.uuid).distance} < 5"][..],
        ),
        (
            "im:avatar",
            &["action im $ev.sender ${nearby.objects.find(name, Bench).distance.into<string>()}"][..],
        ),
    ] {
        let mut rig = Rig::new();
        rig.ok(&format!("near event {event}"));
        for line in lines {
            rig.ok(&format!("near {line}"));
        }
        if !lines.iter().any(|line| line.starts_with("action")) {
            rig.ok("near action im jane.doe seen");
        }
        assert_eq!(rig.run("near enable"), Ok("handler near: enabled".to_string()), "{lines:?}");
    }
}

// ------------------------------------------------- reading the list

#[test]
fn an_object_that_is_around() {
    // Scenario "An object that is around" of "The objects nearby in a
    // test and a command", and "An object around the avatar" of "Lists
    // the bot keeps".
    let mut rig = near("im:object", &["filter add $ev.sender in $nearby.objects"]);
    rig.sight.objects = Some(around());
    rig.fire(&of(bench(), "hi"));
    assert_eq!(rig.count(), 1);
    rig.fire(&of(elsewhere(), "hi"));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.lookups(), [] as [Lookup; 0], "a list the bot knows is read as it is");
    // An object without a UUID is in no list, and decides the test.
    rig.fire(&objects_saying(None, jane(), "hi"));
    assert_eq!(rig.count(), 0);
}

#[test]
fn nothing_around() {
    // Scenarios "Nothing around" and "Waited for".
    let mut rig = near("im:object", &["filter add $nearby.objects is empty"]);
    rig.fire(&of(elsewhere(), "hi"));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.lookups(), [Lookup::Objects(Reach::REGION)]);
    rig.objects_come(Vec::new(), Reach::REGION);
    assert_eq!(rig.count(), 1, "decided when the lookup is answered");
}

#[test]
fn counted() {
    // Scenario "Counted".
    let many: Vec<Object> = (1..=40).map(|n| in_world(id(n), "Prim", f32::from(n) * 0.5)).collect();
    let mut rig = near("im:object", &["filter add $nearby.objects.count() > 100"]);
    rig.sight.objects = Some(many.clone());
    rig.fire(&of(bench(), "hi"));
    assert_eq!(rig.count(), 0);
    let mut rig = near("im:object", &["filter add $nearby.objects.count() == 40"]);
    rig.sight.objects = Some(many);
    rig.fire(&of(bench(), "hi"));
    assert_eq!(rig.count(), 1);
}

#[test]
fn the_nearest_of_a_name_touched() {
    // Scenario "The nearest of a name, touched", and "Two objects of one
    // name" of "The order of a kept list"; the example of
    // `russelbot.example.toml` until it looked the box up by its name.
    let mut rig = near(
        "im:avatar",
        &[
            "filter add $ev.text == radio",
            "action touch ${nearby.objects.find(name, \"Radio box\")}",
        ],
    );
    rig.sight.objects = Some(around());
    rig.fire(&janes("on"));
    assert_eq!(rig.touched(), []);
    rig.fire(&janes("radio"));
    assert_eq!(rig.touched(), [touch(near_radio())]);
}

#[test]
fn a_seat_by_its_name() {
    // Scenario "A seat by its name".
    let mut rig = near("im:avatar", &["action sit ${nearby.objects.find(name, Bench)}"]);
    rig.sight.objects = Some(around());
    rig.fire(&janes("sit"));
    let waiting: Vec<Request> = rig.moving.iter().map(|(_, request, _)| request.clone()).collect();
    assert_eq!(waiting, [Request::Sit(bench().to_string())]);
}

#[test]
fn a_search_waits_for_the_list() {
    // A command waits for the list as a filter does.
    let mut rig = near("im:avatar", &["action touch ${nearby.objects.find(name, Bench)}"]);
    rig.fire(&janes("on"));
    assert_eq!(rig.lookups(), [Lookup::Objects(Reach::REGION)]);
    assert_eq!(rig.touched(), []);
    rig.objects_come(around(), Reach::REGION);
    assert_eq!(rig.touched(), [touch(bench())]);
}

#[test]
fn as_it_is() {
    // Scenario "As it is": `find_quick()` starts no object scan, and reads
    // the list as `quick()` does. Scenario "The objects nearby as they
    // are" of "Methods of a list the bot keeps".
    for test in [
        "${nearby.objects.find_quick(name, Bench)} is not null",
        "${nearby.objects.quick().find_quick(name, Bench)} is not null",
        "$ev.sender in $nearby.objects.quick()",
        "$ev.sender in ${nearby.objects.scan(10).quick()}",
    ] {
        let mut rig = near("im:object", &[&format!("filter add {test}")]);
        rig.fire(&of(bench(), "hi"));
        assert_eq!(rig.count(), 0, "{test}");
        assert_eq!(rig.lookups(), [] as [Lookup; 0], "{test}: nothing is asked");
        rig.sight.objects = Some(around());
        rig.fire(&of(bench(), "hi"));
        assert_eq!(rig.count(), 1, "{test}: read as it is");
    }
    // Scenario "As it is, waited for": with `get()` before it, it waits
    // for the list, as `find()` does.
    let mut rig = near(
        "im:object",
        &["filter add ${nearby.objects.get().find_quick(name, Bench)} is not null"],
    );
    rig.fire(&of(bench(), "hi"));
    assert_eq!(rig.lookups(), [Lookup::Objects(Reach::REGION)]);
    rig.objects_come(around(), Reach::REGION);
    assert_eq!(rig.count(), 1);
}

#[test]
fn must() {
    // Scenario "Must": the avatar is teleported away while the list is
    // waited for, and the lookup fails.
    let mut rig = near("im:object", &["filter add $ev.sender in $nearby.objects.must()"]);
    rig.fire(&of(bench(), "hi"));
    assert_eq!(rig.lookups(), [Lookup::Objects(Reach::REGION)]);
    rig.looked_up(Lookup::Objects(Reach::REGION), Err("the avatar left the region".to_string()));
    assert_eq!(rig.count(), 0);
    let log = rig.log();
    assert!(
        log.iter()
            .any(|line| line.contains("turned away") && line.contains("`$nearby.objects.must()`")),
        "{log:?}"
    );
}

#[test]
fn a_field_of_the_object_found() {
    // Scenario "A field of the object found", and "Ready on an element"
    // of "Placement and distance in a test".
    let mut rig = near(
        "im:avatar",
        &["action im $ev.sender ${nearby.objects.find(name, \"Radio box\").distance.into<string>()}"],
    );
    rig.sight.objects = Some(around());
    rig.fire(&janes("how far"));
    assert_eq!(rig.sent(), [("near".to_string(), "4".to_string())]);
    let mut rig = near(
        "im:avatar",
        &["filter add ${nearby.objects.find(name, Bench).distance.ready()} == true"],
    );
    rig.sight.objects = Some(around());
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
    assert_eq!(rig.lookups(), [] as [Lookup; 0], "read without a lookup");
}

// --------------------------------------------------------- a distance

#[test]
fn further_than_the_object_scan_reaches() {
    // Scenario "Further than the object scan reaches": the box stands 80
    // metres away, beyond the 32 of the region's list.
    let far = in_world(near_radio(), "Radio box", 80.0);
    let mut rig = near("im:avatar", &["action touch ${nearby.objects.scan(96).find(name, \"Radio box\")}"]);
    rig.fire(&janes("on"));
    assert_eq!(rig.lookups(), [Lookup::Objects(Reach::metres(96))]);
    rig.objects_come(vec![far.clone()], Reach::metres(96));
    assert_eq!(rig.touched(), [touch(near_radio())]);
    // Without a distance the box is not in the list.
    let mut rig = near("im:avatar", &["action touch ${nearby.objects.find(name, \"Radio box\")}"]);
    rig.sight.objects = Some(vec![far]);
    rig.fire(&janes("on"));
    assert_eq!(rig.touched(), []);
}

#[test]
fn a_distance_by_a_word() {
    // Scenario "A distance by a word".
    for (word, metres) in [("chat", 20), ("whisper", 10), ("shout", 100)] {
        let mut rig = near("im:object", &[&format!("filter add ${{nearby.objects.scan({word}).count()}} > 0")]);
        rig.fire(&of(bench(), "hi"));
        assert_eq!(rig.lookups(), [Lookup::Objects(Reach::metres(metres))], "{word}");
    }
    let mut rig = near("im:object", &["filter add ${nearby.objects.scan(chat).count()} == 3"]);
    rig.sight.objects = Some(vec![
        in_world(bench(), "Bench", 5.0),
        in_world(near_radio(), "Radio box", 20.0),
        in_world(far_radio(), "Radio box", 21.0),
        object(hud(), "Hud", Placement::Hud, 0.0),
    ]);
    rig.fire(&of(bench(), "hi"));
    assert_eq!(rig.count(), 1, "within 20 metres");
}

#[test]
fn a_distance_kept_in_a_variable() {
    // Scenario "A distance kept in a variable".
    let lines = [
        "param reach type int",
        "param reach set 64",
        "filter add $ev.sender in ${nearby.objects.scan($params.reach)}",
    ];
    let mut rig = near("im:object", &lines);
    rig.sight.objects = Some(vec![in_world(bench(), "Bench", 50.0), in_world(near_radio(), "Radio box", 70.0)]);
    rig.fire(&of(bench(), "hi"));
    assert_eq!(rig.count(), 1);
    rig.fire(&of(near_radio(), "hi"));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.lookups(), [] as [Lookup; 0]);
    // Where the value is no distance, the lookup asked fails.
    let mut rig = near("im:object", &["param reach type int", "param reach set 5000", lines[2]]);
    rig.fire(&of(bench(), "hi"));
    assert_eq!(rig.lookups(), [Lookup::Objects(Reach::NONE)]);
    // Where it is null the list is not known: nothing is asked.
    let mut rig = near("im:object", &["param reach type int", lines[2]]);
    rig.fire(&of(bench(), "hi"));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.lookups(), [] as [Lookup; 0]);
}

// --------------------------------------------------------- a search

#[test]
fn what_a_search_of_the_objects_takes() {
    // Scenarios "By UUID", "By placement" and "The whole name".
    let lines = [
        "param box type uuid",
        &format!("param box set {}", bench()),
        "filter add ${nearby.objects.find(uuid, $params.box)} is not null",
    ];
    let mut rig = near("im:avatar", &lines);
    rig.sight.objects = Some(around());
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
    rig.sight.objects = Some(vec![in_world(near_radio(), "Radio box", 4.0)]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    for (test, holds) in [
        ("${nearby.objects.find(placement, hud)} is not null", true),
        ("${nearby.objects.find(placement, worn)} is not null", false),
        ("${nearby.objects.find(name, \"Radio box\")} is not null", true),
        ("${nearby.objects.find(name, Radio)} is not null", false),
        ("${nearby.objects.find(name, \"radio box\")} is not null", false),
    ] {
        let mut rig = near("im:avatar", &[&format!("filter add {test}")]);
        rig.sight.objects = Some(around());
        rig.fire(&janes("hi"));
        assert_eq!(rig.count() == 1, holds, "{test}");
    }
}

// ----------------------------------------- placement and distance

#[test]
fn a_hud_of_the_avatars() {
    // Scenario "A HUD of the avatar's".
    let mut rig = near("im:object", &["filter add $ev.sender.placement == hud"]);
    rig.fire(&of(hud(), "hi"));
    assert_eq!(rig.lookups(), [Lookup::Object(hud())]);
    let hud_is = Found::Described(Described {
        placement: Placement::Hud,
        distance: 0.0,
    });
    rig.looked_up(Lookup::Object(hud()), Ok(hud_is));
    assert_eq!(rig.count(), 1);
    rig.fire(&of(bench(), "hi"));
    let bench_is = Found::Described(Described {
        placement: Placement::InWorld,
        distance: 5.0,
    });
    rig.looked_up(Lookup::Object(bench()), Ok(bench_is));
    assert_eq!(rig.count(), 0);
}

#[test]
fn near_enough_and_not_around() {
    // Scenarios "Near enough" and "Not around".
    let mut rig = near("im:object", &["filter add $ev.sender.distance < 10"]);
    for (object, distance, holds) in [(bench(), 5.0, true), (near_radio(), 30.0, false)] {
        rig.fire(&of(object, "hi"));
        let is = Found::Described(Described {
            placement: Placement::InWorld,
            distance,
        });
        rig.looked_up(Lookup::Object(object), Ok(is));
        assert_eq!(rig.count() == 1, holds, "{distance}");
    }
    rig.log();
    rig.fire(&of(elsewhere(), "hi"));
    let why = "the simulator has described no such object within the distance of the object scan";
    rig.looked_up(Lookup::Object(elsewhere()), Err(why.to_string()));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.log(), [format!("handler near: lookup of `$ev.sender.distance` failed: {why}")]);
}

#[test]
fn as_the_event_arrives() {
    // Scenario "As the event arrives".
    let mut rig = near("im:object", &["filter add $ev.sender.distance.quick() is null"]);
    rig.sight.objects = Some(around());
    rig.fire(&of(bench(), "hi"));
    assert_eq!(rig.count(), 1);
    assert_eq!(rig.lookups(), [] as [Lookup; 0], "nothing is asked");
}

#[test]
fn placement_must() {
    // Scenario "Must" of "Placement and distance in a test".
    let mut rig = near("im:object", &["filter add $ev.sender.placement.must() != worn_by"]);
    rig.fire(&of(elsewhere(), "hi"));
    rig.looked_up(Lookup::Object(elsewhere()), Err("not around".to_string()));
    assert_eq!(rig.count(), 0);
    let log = rig.log();
    assert!(log.iter().any(|line| line.contains("turned away")), "{log:?}");
}

#[test]
fn the_seat() {
    // Scenario "The seat".
    let seat = id(0x5E);
    let mut rig = near("im:avatar", &["filter add $me.state.seat.placement == in_world"]);
    let at = Some([131.0, 64.5, 23.0]);
    rig.sight.state = Some(events::avatar_state(
        "Blue Lagoon",
        at,
        Some([0.0, 0.5, 0.6]),
        true,
        russel_protocol::surroundings::Sitting::Object(seat),
        "Bench",
    ));
    rig.fire(&janes("hi"));
    assert_eq!(rig.lookups(), [Lookup::Object(seat)]);
    let is = Found::Described(Described {
        placement: Placement::InWorld,
        distance: 0.4,
    });
    rig.looked_up(Lookup::Object(seat), Ok(is));
    assert_eq!(rig.count(), 1);
}

// ------------------------------------------------ after a teleport

#[test]
fn after_a_teleport_in_an_action() {
    // Scenario "After a teleport in an action" of "A lookup of the
    // objects nearby that fails": the filter's lookup found the list of
    // the region the avatar left; the command after the teleport looks it
    // up in the new one.
    let mut rig = near(
        "im:avatar",
        &[
            "filter add $nearby.objects is not empty",
            "action \"\ntp 128 128 25 Welcome\ntouch ${nearby.objects.find(name, Bell)}\n\"",
        ],
    );
    rig.fire(&janes("go"));
    assert_eq!(rig.lookups(), [Lookup::Objects(Reach::REGION)]);
    rig.objects_come(vec![in_world(bench(), "Bell", 3.0)], Reach::REGION);
    // The avatar arrives in Welcome: the bot gives no list there yet, and
    // its lookup is forgotten.
    rig.sight.objects = None;
    rig.sight.looked_up.clear();
    let (_, _, reply) = rig.moving.pop_front().expect("the teleport waits");
    let _ = reply.send(Response::Ok(None));
    rig.carry_out();
    assert_eq!(rig.lookups(), [Lookup::Objects(Reach::REGION)], "looked up once more");
    assert_eq!(rig.touched(), []);
    let bell = id(0xB1);
    rig.objects_come(vec![in_world(bell, "Bell", 2.0)], Reach::REGION);
    assert_eq!(rig.touched(), [touch(bell)], "the bell of Welcome");
}

#[test]
fn a_list_asked_again_that_does_not_come_is_not_known() {
    // Asked once more for a read: where the bot still gives no list, the
    // list is one the bot does not know, and nothing is asked again.
    let mut rig = near(
        "im:avatar",
        &[
            "filter add $nearby.objects is not empty",
            "action \"\ntp 128 128 25 Welcome\ntouch ${nearby.objects.find(name, Bell)}\n\"",
        ],
    );
    rig.fire(&janes("go"));
    assert_eq!(rig.lookups(), [Lookup::Objects(Reach::REGION)]);
    rig.objects_come(vec![in_world(bench(), "Bell", 3.0)], Reach::REGION);
    rig.sight.objects = None;
    rig.sight.looked_up.clear();
    let (_, _, reply) = rig.moving.pop_front().expect("the teleport waits");
    let _ = reply.send(Response::Ok(None));
    rig.carry_out();
    assert_eq!(rig.lookups(), [Lookup::Objects(Reach::REGION)]);
    rig.looked_up(Lookup::Objects(Reach::REGION), Ok(Found::Listed));
    assert_eq!(rig.lookups(), [] as [Lookup; 0], "once");
    assert_eq!(rig.touched(), []);
}

// ------------------------------------------- an object nearby, looked up

fn named(name: &str, reach: Reach) -> Lookup {
    Lookup::ObjectNamed(events::ObjectName::of(name), reach)
}

fn object_of(uuid: Uuid, reach: Reach) -> Lookup {
    Lookup::ObjectOf(uuid, reach)
}

fn here() -> Outcome {
    Ok(Found::Here)
}

/// The button of a door, a child prim, 3 metres away.
fn button() -> Uuid {
    id(0xD1)
}

/// The lines of the log that tell of a lookup that failed or of an event
/// turned away.
fn failed_lines(rig: &mut Rig) -> Vec<String> {
    let failed = |line: &String| line.contains(": lookup of ") || line.contains(": turned away ");
    rig.log().into_iter().filter(failed).collect()
}

/// The value `word` stands for, read as an argument and written again,
/// reads as the same value; what it is shown as.
fn shown_again(word: &str) -> String {
    let read = Word::read(word).unwrap_or_else(|reason| panic!("{word}: {reason}"));
    let shown = read.to_string();
    assert_eq!(Word::read(&shown).as_ref(), Ok(&read), "{word} is shown as {shown}");
    shown
}

/// The values the tests of the lookups of `$nearby.objects` and of
/// `into<Object>()` write.
const LOOKUPS_WRITTEN: [&str; 16] = [
    "${nearby.objects.by_name(\"Radio box\")}",
    "${nearby.objects.by_name($ev.text)}",
    "${nearby.objects.by_uuid($params.button)}",
    "${nearby.objects.lookup($ev.text).name}",
    "${nearby.objects.by_name(\"Radio box\").distance.into<string>()}",
    "${nearby.objects.by_name(Bench).owner.name}",
    "${nearby.objects.scan(96).by_name(Sign)}",
    "${nearby.objects.scan(chat).by_name(Lamp)}",
    "${nearby.objects.scan($params.reach).lookup($ev.text)}",
    "${nearby.objects.scan().by_name(\"Radio box\")}",
    "${nearby.objects.by_name(\"Radio box\").quick()}",
    "${nearby.objects.by_name($ev.text).must().owner.name}",
    "${nearby.objects.by_name(\"Radio box\").ready()}",
    "$params.box.into<Object>()",
    "$ev.text.into<Object>().must()",
    "$params.box.into<Object>().placement",
];

#[test]
fn a_lookup_of_an_object_is_written_after_the_list_or_its_scan() {
    // Scenarios "A lookup after the avatars nearby", "A lookup of an
    // object without braces" and "A lookup after a method of the list" of
    // "Writing the lists of what is nearby"; "A lookup after it" of "The
    // objects within a distance, as written"; and "No argument, or two".
    let mut rig = Rig::new();
    rig.ok("here event im:avatar");
    let reason = rig.ctl_refused(&["here", "filter", "add", "${nearby.avatars.by_name(\"Jane Doe\")}", "is", "null"]);
    assert!(
        reason.contains("`by_name()` follows `$grid.avatars`, `$grid.groups` and `$nearby.objects`"),
        "{reason}"
    );
    let reason = rig.ctl_refused(&["here", "filter", "add", "$nearby.objects.by_name(Bench)", "is", "null"]);
    assert!(
        reason.contains("`$nearby.objects.by_name(Bench)`") && reason.contains("a call with arguments is written in braces"),
        "{reason}"
    );
    for word in [
        "${nearby.objects.quick().by_name(Bench)}",
        "${nearby.objects.by_name(Bench).by_name(Bench)}",
    ] {
        let reason = rig.ctl_refused(&["here", "filter", "add", word, "is", "null"]);
        assert!(
            reason.contains("a lookup follows `$nearby.objects` or its `scan()`, once"),
            "{word}: {reason}"
        );
    }
    for word in [
        "${nearby.objects.count().by_name(Bench)}",
        "${nearby.objects.scan(10).scan(20).by_name(Bench)}",
        "${nearby.objects.by_name(Bench).scan(10)}",
    ] {
        assert!(rig.ctl(&["here", "filter", "add", word, "is", "null"]).is_err(), "{word}");
    }
    rig.ok("here action touch ${nearby.objects.scan(96).by_name(Sign)}");
    for word in ["${nearby.objects.by_name()}", "${nearby.objects.by_name(Radio, box)}"] {
        let reason = rig.ctl_refused(&["here", "filter", "add", word, "is", "null"]);
        assert!(reason.contains("`by_name()` takes one name"), "{word}: {reason}");
        assert!(reason.contains("${nearby.objects.by_name("), "{word}: {reason}");
    }
    let reason = rig.ctl_refused(&["here", "filter", "add", "${nearby.objects.scan(64).by_uuid()}", "is", "null"]);
    assert!(reason.contains("`by_uuid()` takes one UUID"), "{reason}");
}

#[test]
fn two_calls_with_an_argument_each() {
    // Scenario "Two calls with an argument each" of "Arguments of a
    // method", and "A lookup of an object" and "A cast into an object" of
    // "A braced value as show gives it".
    let mut rig = Rig::new();
    rig.ok("radio event im:avatar");
    rig.ok("radio action touch ${nearby.objects.scan( 64 ).by_name( \"Radio box\" )}");
    assert!(rig
        .shown("radio")
        .contains("touch ${nearby.objects.scan(64).by_name(\"Radio box\")}"));
    rig.ok("radio action touch ${nearby.objects.scan( 64 ).by_name( Bench )}");
    assert!(rig.shown("radio").contains("touch ${nearby.objects.scan(64).by_name(\"Bench\")}"));
    rig.ok("radio param box type uuid");
    rig.ok("radio action touch ${params.box.into<Object>().must()}");
    assert!(rig.shown("radio").contains("touch $params.box.into<Object>().must()"));
    assert_eq!(
        Word::read("${nearby.objects.scan( 64 ).by_name( \"Radio box\" )}"),
        Word::read("${nearby.objects.scan(64).by_name(\"Radio box\")}")
    );
}

#[test]
fn every_lookup_of_an_object_reads_again_as_it_is_shown() {
    for word in LOOKUPS_WRITTEN {
        shown_again(word);
    }
    assert_eq!(
        shown_again("${nearby.objects.by_name( Bench )}"),
        "${nearby.objects.by_name(\"Bench\")}"
    );
    assert_eq!(
        shown_again("${nearby.objects.scan(\"64\").lookup($ev.text)}"),
        "${nearby.objects.scan(64).lookup($ev.text)}"
    );
    assert_eq!(shown_again("${params.box.into<Object>()}"), "$params.box.into<Object>()");
    // A cast whose argument has a search is written in braces.
    assert_eq!(
        shown_again("${nearby.avatars.find(name, $ev.text).uuid.into<Object>()}"),
        "${nearby.avatars.find(name, $ev.text).uuid.into<Object>()}"
    );
}

#[test]
fn a_lookup_of_an_object_is_typed_as_one_of_the_grid() {
    // Scenarios "A text as the UUID", "An object as the argument" and "In
    // a pause key" of "The objects nearby, looked up"; "An object looked up
    // as the object of a command" of "Values in a command"; "After a
    // lookup of an object" of "Where a method may stand"; and "A field
    // after a method" of "Reading a lookup of the objects nearby".
    let reason = near_enabling("im:avatar", &["filter add ${nearby.objects.by_uuid($ev.text)} is null"]);
    assert!(reason.contains("`string`") && reason.contains("`uuid`"), "{reason}");
    let reason = near_enabling("im:avatar", &["filter add ${nearby.objects.by_uuid(hello)} is null"]);
    assert!(reason.contains("`hello`") && reason.contains("UUID"), "{reason}");
    let reason = near_enabling("im:object", &["filter add ${nearby.objects.lookup($ev.sender)} is null"]);
    assert!(
        reason.contains("`Object`") && reason.contains("`lookup()` takes a `string` or a `uuid`"),
        "{reason}"
    );
    let reason = near_enabling("im:avatar", &["filter add ${nearby.objects.scan($ev.text).by_name(Lamp)} is null"]);
    assert!(reason.contains("`string`") && reason.contains("`int`"), "{reason}");
    for lines in [
        &["pause key ${nearby.objects.by_name($ev.text)}"][..],
        &[
            "action touch ${nearby.objects.by_name(\"Radio box\")}",
            "action sit $ev.text.into<Object>()",
        ][..],
        &["filter add ${nearby.objects.by_name(\"Radio box\").quick().distance} < 10"][..],
        &["action im $ev.sender ${nearby.objects.by_name($ev.text).must().owner.name}"][..],
        &["filter add ${nearby.objects.by_name($ev.text).get()} in $nearby.objects"][..],
        &["action im $ev.sender ${nearby.objects.by_name(\"Radio box\").distance.into<string>()}"][..],
    ] {
        let mut rig = Rig::new();
        rig.ok("radio event im:avatar");
        for line in lines {
            rig.ok(&format!("radio {line}"));
        }
        if !lines.iter().any(|line| line.starts_with("action")) {
            rig.ok("radio action im jane.doe seen");
        }
        rig.ok("radio enable");
    }
}

/// What `enable` answers `near` for `event` with these lines with: its
/// error.
fn near_enabling(event: &str, lines: &[&str]) -> String {
    let mut rig = Rig::new();
    rig.ok(&format!("near event {event}"));
    for line in lines {
        rig.ok(&format!("near {line}"));
    }
    rig.ok("near action im jane.doe seen");
    rig.err("near enable")
}

#[test]
fn a_cast_into_an_object_is_typed_as_its_value() {
    // Scenarios "An object into an object" and "A number into an object"
    // of "Casting into an object", and "A field after a cast into an
    // object" of "What may follow a cast".
    let reason = near_enabling("im:object", &["filter add $ev.sender.into<Object>() in $nearby.objects"]);
    assert!(reason.contains("no cast of an `Object` into an `Object`"), "{reason}");
    let mut rig = Rig::new();
    rig.ok("near event money:received");
    rig.ok("near action touch $ev.amount.into<Object>()");
    let reason = rig.err("near enable");
    assert!(reason.contains("`amount`") && reason.contains("`Object`"), "{reason}");
    let mut rig = Rig::new();
    rig.ok("near event im:avatar");
    rig.ok("near action im $ev.sender $ev.text.into<Object>().owner.name");
    rig.ok("near enable");
}

#[test]
fn touched_by_its_name() {
    // Scenario "Touched by its name", and "Waited for".
    let mut rig = near("im:avatar", &["action touch ${nearby.objects.by_name(\"Radio box\")}"]);
    rig.fire(&janes("radio"));
    assert_eq!(rig.lookups(), [named("radio box", Reach::REGION)]);
    assert_eq!(rig.touched(), []);
    rig.sight.objects = Some(around());
    rig.looked_up(named("radio box", Reach::REGION), here());
    assert_eq!(rig.touched(), [touch(near_radio())], "the nearest");
    // Known already: at once, and nothing is asked.
    rig.fire(&janes("radio"));
    assert_eq!(rig.touched(), [touch(near_radio())]);
    assert_eq!(rig.lookups(), [] as [Lookup; 0]);
}

#[test]
fn a_name_someone_wrote() {
    // Scenario "A name someone wrote" of "The objects nearby, looked up"
    // and of "Casting into an object", and "A text as an object" of "The
    // casts".
    for action in ["sit ${nearby.objects.by_name($ev.text)}", "sit $ev.text.into<Object>()"] {
        let mut rig = near("im:avatar", &[&format!("action {action}")]);
        rig.sight.objects = Some(around());
        rig.fire(&johns("bench"));
        let waiting: Vec<Request> = rig.moving.iter().map(|(_, request, _)| request.clone()).collect();
        assert_eq!(waiting, [Request::Sit(bench().to_string())], "{action}");
        assert_eq!(rig.lookups(), [] as [Lookup; 0]);
    }
    let mut rig = near("im:avatar", &["action touch $ev.text.into<Object>()"]);
    rig.sight.objects = Some(around());
    rig.fire(&johns("Radio box"));
    assert_eq!(rig.touched(), [touch(near_radio())]);
}

#[test]
fn a_uuid_someone_wrote_or_a_variable_keeps() {
    // Scenarios "A UUID kept in a variable" of "The objects nearby,
    // looked up" and of "Casting into an object", and "A UUID someone
    // wrote".
    let mut rig = near(
        "im:avatar",
        &[
            "param button type uuid",
            &format!("param button set {}", button()),
            "action touch ${nearby.objects.by_uuid($params.button)}",
        ],
    );
    rig.fire(&janes("open"));
    assert_eq!(rig.lookups(), [object_of(button(), Reach::REGION)]);
    rig.sight.prims = vec![in_world(button(), "Open", 3.0)];
    rig.looked_up(object_of(button(), Reach::REGION), here());
    assert_eq!(rig.touched(), [touch(button())]);
    let mut rig = near(
        "im:avatar",
        &[
            "param box type uuid",
            &format!("param box set {}", bench()),
            "action touch $params.box.into<Object>()",
        ],
    );
    rig.fire(&janes("on"));
    assert_eq!(rig.lookups(), [object_of(bench(), Reach::REGION)], "as `lookup()` of the UUID");
    rig.sight.objects = Some(around());
    rig.looked_up(object_of(bench(), Reach::REGION), here());
    assert_eq!(rig.touched(), [touch(bench())]);
    let mut rig = near("im:avatar", &["action sit $ev.text.into<Object>()"]);
    rig.fire(&johns(&bench().to_string()));
    assert_eq!(rig.lookups(), [object_of(bench(), Reach::REGION)]);
}

#[test]
fn either_by_a_name_or_by_a_uuid() {
    // Scenario "Either", and "Where it is".
    let mut rig = near("im:avatar", &["action im $ev.sender ${nearby.objects.lookup($ev.text).name}"]);
    rig.sight.objects = Some(around());
    rig.fire(&janes("radio box"));
    rig.fire(&janes(&far_radio().to_string()));
    assert_eq!(rig.sent(), [pair("near", "Radio box"), pair("near", "Radio box")]);
    let mut rig = near(
        "im:avatar",
        &["action im $ev.sender ${nearby.objects.by_name(\"Radio box\").distance.into<string>()}"],
    );
    rig.sight.objects = Some(around());
    rig.fire(&janes("where"));
    assert_eq!(rig.sent(), [pair("near", "4")]);
    assert_eq!(rig.lookups(), [] as [Lookup; 0], "the distance is read without another lookup");
}

#[test]
fn whose_it_is() {
    // Scenario "Whose it is": the owner's name is looked up as any
    // avatar's.
    let mut rig = near("im:avatar", &["action im $ev.sender ${nearby.objects.by_name(Bench).owner.name}"]);
    let mut bench_of_jane = in_world(bench(), "Bench", 5.0);
    bench_of_jane.owner = Some(Owner::Avatar(events::Avatar::new(jane(), "", None)));
    rig.sight.objects = Some(vec![bench_of_jane]);
    rig.fire(&janes("whose"));
    assert_eq!(rig.lookups(), [Lookup::Names(jane())]);
    let names = russel_protocol::names::Names {
        legacy: "Jane Doe".to_string(),
        display: String::new(),
    };
    rig.looked_up(Lookup::Names(jane()), Ok(Found::Names(names)));
    assert_eq!(rig.sent(), [pair("near", "Jane Doe")]);
}

#[test]
fn the_object_of_an_event_and_among_the_objects_nearby() {
    // Scenarios "The object of an event" and "Among the objects nearby".
    let mut rig = near("im:object", &["filter add $ev.sender == ${nearby.objects.by_name(\"Radio box\")}"]);
    rig.sight.objects = Some(around());
    rig.fire(&of(near_radio(), "hi"));
    assert_eq!(rig.count(), 1);
    rig.fire(&of(bench(), "hi"));
    assert_eq!(rig.count(), 0);
    for (object, holds) in [(bench(), true), (button(), false)] {
        let mut rig = near(
            "im:avatar",
            &[
                "param box type uuid",
                &format!("param box set {object}"),
                "filter add ${nearby.objects.by_uuid($params.box)} in $nearby.objects",
            ],
        );
        rig.sight.objects = Some(around());
        rig.sight.prims = vec![in_world(button(), "Open", 5.0)];
        rig.fire(&janes("hi"));
        assert_eq!(rig.count() == 1, holds, "{object}");
    }
}

#[test]
fn an_absent_value_as_the_name() {
    // Scenario "An absent value as the name", and "No distance" of "A
    // lookup within a distance".
    let mut rig = near("request", &["filter add ${nearby.objects.by_name($ev.text)} is null"]);
    let offer = rig.waits(perms::Request::new(super::requests::jane_doe(), super::requests::tp()), &[]);
    rig.fire(&offer);
    assert_eq!(rig.count(), 1);
    assert_eq!(rig.lookups(), [] as [Lookup; 0], "nothing is asked");
    let mut rig = near(
        "im:avatar",
        &[
            "param reach type int",
            "filter add ${nearby.objects.scan($params.reach).by_name(Lamp)} is null",
        ],
    );
    rig.fire(&janes("lamp"));
    assert_eq!(rig.count(), 1);
    assert_eq!(rig.lookups(), [] as [Lookup; 0]);
}

#[test]
fn a_lookup_within_a_distance() {
    // Scenarios "Further than the object scan reaches", "Nearer than the
    // object is", "A distance kept in a variable" and "Without a distance"
    // of "A lookup within a distance".
    let sign = id(0x51);
    let mut rig = near("im:avatar", &["action touch ${nearby.objects.scan(96).by_name(Sign)}"]);
    rig.fire(&janes("sign"));
    assert_eq!(rig.lookups(), [named("sign", Reach::metres(96))]);
    rig.sight.objects = Some(vec![in_world(sign, "Sign", 80.0)]);
    rig.looked_up(named("sign", Reach::metres(96)), here());
    assert_eq!(rig.touched(), [touch(sign)]);
    let lamp = id(0x1A);
    for (scan, holds) in [("chat", true), ("whisper", false)] {
        let mut rig = near(
            "im:avatar",
            &[&format!("filter add ${{nearby.objects.scan({scan}).by_name(Lamp)}} is not null")],
        );
        rig.sight.objects = Some(vec![in_world(lamp, "Lamp", 20.0)]);
        rig.fire(&janes("lamp"));
        if !holds {
            assert_eq!(rig.lookups(), [named("lamp", Reach::metres(10))]);
            rig.looked_up(
                named("lamp", Reach::metres(10)),
                Err("no object within 10 m is named `lamp`".to_string()),
            );
        }
        assert_eq!(rig.count() == 1, holds, "{scan}");
    }
    let mut rig = near(
        "im:avatar",
        &[
            "param reach type int",
            "param reach set 64",
            "action touch ${nearby.objects.scan($params.reach).lookup($ev.text)}",
        ],
    );
    rig.fire(&janes("Radio box"));
    assert_eq!(rig.lookups(), [named("radio box", Reach::metres(64))]);
    let mut rig = near("im:avatar", &["action touch ${nearby.objects.scan().by_name(\"Radio box\")}"]);
    rig.fire(&janes("radio"));
    assert_eq!(rig.lookups(), [named("radio box", Reach::REGION)]);
}

#[test]
fn read_as_it_is_or_waited_for() {
    // Scenarios "Known already", "Not known, as it is" and "Ready or not"
    // of "Reading a lookup of the objects nearby", and "Quick after a
    // cast" and "A field after a cast" of "Casting into an object".
    for (test, known, holds) in [
        ("${nearby.objects.by_name(\"Radio box\").quick()} is not null", true, true),
        ("${nearby.objects.by_name(\"Radio box\").quick()} is null", false, true),
        ("${nearby.objects.by_name(\"Radio box\").ready()} == false", false, true),
        ("${nearby.objects.by_name(\"Radio box\").ready()} == false", true, false),
        ("$ev.text.into<Object>().quick() is not null", true, true),
        ("$ev.text.into<Object>().quick() is not null", false, false),
    ] {
        let mut rig = near("im:avatar", &[&format!("filter add {test}")]);
        if known {
            rig.sight.objects = Some(around());
        }
        rig.fire(&janes("Radio box"));
        assert_eq!(rig.count() == 1, holds, "{test}, known: {known}");
        assert_eq!(rig.lookups(), [] as [Lookup; 0], "{test}: nothing is asked");
    }
    let mut rig = near(
        "im:avatar",
        &[
            "param box type uuid",
            &format!("param box set {}", hud()),
            "filter add $params.box.into<Object>().placement == hud",
        ],
    );
    rig.sight.objects = Some(around());
    rig.fire(&janes("hud"));
    assert_eq!(rig.count(), 1);
}

#[test]
fn not_there_and_must() {
    // Scenarios "Not there" and "Must" of "Reading a lookup of the
    // objects nearby", and "Must after a cast".
    let mut rig = near("im:avatar", &["filter add ${nearby.objects.by_name(\"No such thing\")} is null"]);
    rig.fire(&janes("hi"));
    let why = "no object within 32 m is named `no such thing`";
    rig.looked_up(named("No such thing", Reach::REGION), Err(why.to_string()));
    assert_eq!(rig.count(), 1);
    assert_eq!(
        failed_lines(&mut rig),
        [format!(
            "handler near: lookup of `${{nearby.objects.by_name(\"No such thing\")}}` failed: {why}"
        )]
    );
    for action in [
        "touch ${nearby.objects.by_name($ev.text).must()}",
        "touch $ev.text.into<Object>().must()",
    ] {
        let mut rig = near("im:avatar", &[&format!("action {action}")]);
        rig.fire(&janes("No such thing"));
        rig.looked_up(named("no such thing", Reach::REGION), Err(why.to_string()));
        assert_eq!(rig.touched(), [], "{action}");
        let log = rig.log();
        assert!(log.iter().any(|line| line.contains("gave up on im:avatar")), "{action}: {log:?}");
        assert!(rig.state("near").contains("enabled"), "{action}: the handler stays enabled");
    }
}

#[test]
fn two_handlers_one_lookup() {
    // Scenario "Two handlers, one lookup".
    let mut rig = Rig::new();
    rig.sight.objects = None;
    for name in ["one", "two"] {
        rig.ok(&format!("{name} event im:avatar"));
        rig.ok(&format!("{name} filter add ${{nearby.objects.by_name($ev.text)}} is not null"));
        rig.ok(&format!("{name} action im jane.doe seen"));
        rig.ok(&format!("{name} enable"));
    }
    rig.fire(&janes("Radio box"));
    assert_eq!(rig.lookups(), [named("radio box", Reach::REGION)], "asked once");
    rig.sight.objects = Some(around());
    rig.looked_up(named("radio box", Reach::REGION), here());
    assert_eq!(rig.sent(), [pair("one", "seen"), pair("two", "seen")]);
}

#[test]
fn read_again_later_in_an_action() {
    // Scenario "Read again later in an action": the cart is looked up once,
    // and read where it is then.
    let cart = id(0xCA);
    let mut rig = near(
        "im:avatar",
        &["action \"\ntouch ${nearby.objects.by_name(Cart)}\nsleep 10s\nim $ev.sender ${nearby.objects.by_name(Cart).distance.into<string>()}\n\""],
    );
    rig.fire(&janes("cart"));
    assert_eq!(rig.lookups(), [named("cart", Reach::REGION)]);
    rig.sight.objects = Some(vec![in_world(cart, "Cart", 4.0)]);
    rig.looked_up(named("cart", Reach::REGION), here());
    assert_eq!(rig.touched(), [touch(cart)]);
    rig.sight.objects = Some(vec![in_world(cart, "Cart", 9.0)]);
    rig.later(10);
    rig.carry_out();
    assert_eq!(rig.sent(), [pair("near", "9")]);
    assert_eq!(rig.lookups(), [] as [Lookup; 0], "looked up once");
}

#[test]
fn a_lookup_of_an_object_after_a_teleport_in_an_action() {
    // Scenario "After a teleport in an action" of "Reading a lookup of the
    // objects nearby": the bell of the region left is not had any more,
    // and the bell of Welcome is looked up.
    let mut rig = near(
        "im:avatar",
        &["action \"\ntouch ${nearby.objects.by_name(Bell)}\ntp 128 128 25 Welcome\ntouch ${nearby.objects.by_name(Bell)}\n\""],
    );
    rig.fire(&janes("go"));
    assert_eq!(rig.lookups(), [named("bell", Reach::REGION)]);
    rig.sight.objects = Some(vec![in_world(bench(), "Bell", 3.0)]);
    rig.looked_up(named("bell", Reach::REGION), here());
    assert_eq!(rig.touched(), [touch(bench())]);
    rig.sight.objects = None;
    rig.sight.looked_up.clear();
    let (_, _, reply) = rig.moving.pop_front().expect("the teleport waits");
    let _ = reply.send(Response::Ok(None));
    rig.carry_out();
    assert_eq!(rig.lookups(), [named("bell", Reach::REGION)], "looked up once more");
    assert_eq!(rig.touched(), []);
    let bell = id(0xB1);
    rig.sight.objects = Some(vec![in_world(bell, "Bell", 2.0)]);
    rig.looked_up(named("bell", Reach::REGION), here());
    assert_eq!(rig.touched(), [touch(bell)], "the bell of Welcome");
}

#[test]
fn a_lookup_answered_that_the_bot_no_longer_has_is_asked_once_more() {
    // Where the bot answered the lookup and gives no object for it, the
    // lookup is asked once more; a second none is a lookup that failed.
    let mut rig = near("im:avatar", &["action touch ${nearby.objects.by_name(Bell)}"]);
    rig.fire(&janes("go"));
    assert_eq!(rig.lookups(), [named("bell", Reach::REGION)]);
    rig.looked_up(named("bell", Reach::REGION), here());
    assert_eq!(rig.lookups(), [named("bell", Reach::REGION)], "once more");
    rig.sight.looked_up.clear();
    rig.looked_up(named("bell", Reach::REGION), here());
    assert_eq!(rig.lookups(), [] as [Lookup; 0], "once");
    assert_eq!(rig.touched(), []);
}
