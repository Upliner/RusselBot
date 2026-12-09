## 1. Baseline and dependencies

- [x] 1.1 Run `cargo test --workspace` on the unchanged tree; verify that it passes and write the number of tests at the end of this line: 3827
- [x] 1.2 Add `rodio = { version = "0.23", default-features = false, features = ["playback", "wav", "vorbis"] }` to `[workspace.dependencies]`, and to `russel-bot` as an optional dependency with the feature `local-sound = ["dep:rodio"]`, added to `default`, with a comment as the other features have; verify that `cargo build -p russel-bot` and `cargo build -p russel-bot --no-default-features` both succeed, and that `cargo tree -p russel-bot --no-default-features` and `cargo tree -p russel-core` list neither `rodio`, `cpal` nor `symphonia`

## 2. Config: `sounds_dir` (`russel-core`: `config.rs`; `russel-bot`: `config.rs`)

- [x] 2.1 `Config::sounds_dir: Option<PathBuf>`; `config::testing` builders keep `sounds_dir: None`; verify that `cargo test --workspace` passes unchanged
- [x] 2.2 `russel-bot/src/config.rs` reads the root key `sounds_dir` in every build: optional, a non-empty string, relative to the start directory, existing and a directory; errors name `sounds_dir`; verify with tests in `config.rs` for every scenario of `bot-config`, "The sounds directory key" and "The sounds directory is checked at startup", and that a build with `--no-default-features` accepts the key
- [x] 2.3 `russelbot.example.toml`: a commented `sounds_dir = "/usr/share/sounds/oxygen/stereo"` among the root keys and one line on what `ding` does; verify that the file with that line uncommented still loads in the config tests that read the example

## 3. The file and the sinks (`russel-core`: `ding.rs`, `control.rs`)

- [x] 3.1 `Sink` with its parser and `sound_file(dir, name)` as `design.md`, "`ding` lives in `russel-core`", says; verify with unit tests in `ding.rs` for every scenario of `sound-notifications`, "The file of a ding" (a path, `..`, a leading dot, `\`, `.mp3`, the letter case of the ending, a missing file, a directory named `x.ogg`, a link to a file, a file of 8 MiB and one byte), using a temporary directory
- [x] 3.2 `Request::Ding { file, sinks }`: decoding with the sinks deduplicated in order, refusing fewer than two arguments and an unknown sink with the texts of "Ding command" and "Sinks of a ding"; its name `ding` in `Request::name`; `help()` lists `ding FILE SINK [SINK...]` with the two sinks; verify with tests in `control.rs` beside those of `sound`, and that `help_lists_the_commands_without_the_ctl_prefix` covers `ding`
- [x] 3.3 A startup script line `ding bell.ogg phone` is a form error and `ding bell.ogg local` is not; verify with a test beside the startup script's form tests

## 4. Carrying out `ding` (`russel-core`: `ding.rs`, `event.rs`, `module.rs`, `bot.rs`, `commands.rs`)

- [x] 4.1 The `Player` trait and `Done`; `Event::Ding { id, result }` delivered to the waiting command; `Bot::set_player`; `Module::ding(&mut self, file: &str)` with a default no-op; verify that `cargo test --workspace` passes unchanged
- [x] 4.2 The `ding` task in `commands.rs` as `design.md`, "Carrying out `ding`", says: the refusals without `sounds_dir`, without a web module and without a player; the file check; the player awaited with its 5 s deadline; then the modules; the answer `dinged FILE: SINKS`; the operator log line for a ding carried out and for one refused; verify with tests in `commands.rs` using a stand-in `Player` that records paths and answers as told, and a stand-in module that records dings, for every scenario of `sound-notifications` but those of "The local sink" and "A ding never disturbs the bot" that need a real device: between logins and during a teleport, nothing sent to the grid, an RLV restriction in force, a player that fails leaving the module untold, a player that never answers giving the deadline error, and the log lines of "Dings appear in the operator log"

## 5. The local player (`russel-bot`: `player.rs`, `main.rs`)

- [x] 5.1 `player.rs` behind `local-sound`: the thread that owns the stream, opens the default device on the first ding and again after a stream error, decodes the file, adds it to the mixer and answers through `Done`; a panic caught at the top of the thread turns into "the audio player stopped" for later dings; verify with tests in `player.rs` for the answers that need no device: a text file named `notes.ogg` answers "cannot decode", and a WAV built in the test decodes (test the decode step apart from the device)
- [x] 5.2 `main.rs` hands the bot a player when built with `local-sound`; verify that `cargo test -p russel-bot` and `cargo test -p russel-bot --no-default-features` pass, and with a test in `main.rs` built without `local-sound` that `ding bell.ogg local` is answered with the error naming local sounds while `ding bell.ogg web` is not refused for that reason
- [x] 5.3 README: `ding` in the command list beside `sound`, the `sounds_dir` key, the `local-sound` feature in "Building without a module" with the ALSA build dependency and the command that builds without it, and the note on a bot running as a service without the user's audio session; verify that every command line the README gives for `ding` is one a test of groups 3 or 4 runs

## 6. The web sink (`russel-web`: `hub.rs`, `http.rs`, `lib.rs`, `assets/`)

- [x] 6.1 `Hub::ding(file)` publishes `event: ding` with the file name and keeps nothing; the web module's `Module::ding` calls it; verify with tests in `hub.rs` for the three scenarios of `web-server`, "Dings on the event stream", beside `a_change_of_the_groups_is_sent_and_not_kept`
- [x] 6.2 `WebConfig::sounds` from `sounds_dir` (filled in `russel-bot/src/main.rs`); `Route::Sound(name)` for `GET /sounds/<name>`, behind the session check; the file through `russel_core::ding::sound_file`, read on the connection's thread, sent with its content type, `Cross-Origin-Resource-Policy: same-origin`, `Cache-Control: private, no-cache` and an ETag, a matching `If-None-Match` answered 304; 404 for every refusal and without `sounds_dir`; 403 for `Sec-Fetch-Site` `cross-site` or `same-site`; verify with tests in `http.rs` (routing) and `tests.rs` (over a socket) for every scenario of "Sound files of the web interface" and "Nothing else is served as a sound", the percent-encoded and `..` paths among them
- [x] 6.3 The page: a `ding` listener in `app.js` that plays `/sounds/` + the encoded name in a new `Audio` when dings are on, the note on `NotAllowedError` that goes on the first click or key, other errors ignored; the Settings tab's dings switch, on by default, kept in `localStorage` beside the theme; verify by loading the page with the bot on the rig (group 8) and with the existing asset tests still passing
- [x] 6.4 Bot test in `russel-web/src/bot_tests.rs`: a bot with the web module and a `sounds_dir` runs `ding bell.wav web` from the control socket and from the web console, and an open stream gets one `ding` event each time while a stream opened after gets none; verify that the test passes

## 7. Handlers (`russel-handlers`: `scripted.rs`)

- [x] 7.1 `Command::Ding(Word, Vec<Sink>)`: FILE written out or a `string` value, templates included; sinks written out and parsed when the action is set; `ding` in the list of commands an action may use and in its error text; carried out as `Request::Ding`; `show` gives it back as written; verify with tests in a new `scripted/tests/ding.rs` for every scenario of `event-handlers`, "Ding in an action", and "A ding is for an action" of "Commands an action may use", using the stand-in player
- [x] 7.2 `docs/events.md`: `ding` among the commands of an action, with the decisions of `design.md` and the alternatives not taken; verify that it names the two sinks and the file rule as the spec does

## 8. Through the whole, and on the rig

- [x] 8.1 Run `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features` and with `--no-default-features --features local-sound`; `openspec validate add-ding-notifications --strict`; verify that all pass, and write the number of tests at the end of this line, the number of 1.1 plus the new ones: 3868 (3827 and 41 new); `russel-bot` 113 without default features, 116 with `local-sound` alone
- [x] 8.2 On the rig, with `sounds_dir = "/usr/share/sounds/oxygen/stereo"` and `[web]`: run `rslbot ctl ding bell.ogg local`, `ding camera-shutter.wav local` half a second after `ding desktop-login-long.ogg local`, `ding bell.ogg local` while the bot waits to log in again, `ding ../stereo/bell.ogg local`, `ding nope.ogg local web`; with the page open in the browser pane (via `test-rig/web.py` or by hand), run `ding message-new-instant.ogg web` before and after clicking the page, with dings switched off, and in a second tab opened afterwards; then a handler for `im:avatar` with the action `ding message-new-instant.ogg local web` and an IM from `Rig Owner`; verify each answer and log line, that `pactl list sink-inputs` (or `pw-dump`) shows the bot's stream while a local ding plays, that the page shows the note before the click and plays after, plays nothing when switched off or in the later tab, and that the handler rings both sinks
- [x] 8.3 `docs/test-rig.md`: a section "Dings" with the rows of 8.2 and their results, and what the rig does not cover (a missing device, an unplugged device, Safari); verify that every row has its result

## Workflow follow-up

- Archive the change once it is reviewed, so that the deltas are merged into `bot-config`, `web-server`, `web-ui`, `event-handlers` and `workspace-crates`, and `sound-notifications` becomes a spec of its own.
