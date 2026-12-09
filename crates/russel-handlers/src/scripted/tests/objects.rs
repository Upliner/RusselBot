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
    // name" of "The order of a kept list".
    // The example of `russelbot.example.toml`.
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
