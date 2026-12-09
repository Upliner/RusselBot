## Context

Commands are decoded in `russel-core/src/control.rs` (`Request`, `Request::decode`, `help()`) and carried out in `russel-core/src/commands.rs`, where a command that waits is an `async` task polled by the main loop (`rt.rs`): nothing wakes a task, so whatever it waits for must arrive as an `Event` on the main loop's channel, which makes the loop turn. `sound` (`commands.rs`, `sound`/`play`) is the closest command, but it needs the grid; `ding` does not.

The web interface is a `Module` (`russel-core/src/module.rs`) in `russel-web`. The bot tells modules what happens through methods with default no-op bodies (`message`, `transaction`, `changed`, ...). The `Hub` (`russel-web/src/hub.rs`) turns that into Server-Sent Events; events such as `groups` and `dialogs` are published but not kept for replay, which is what a ding wants. Routes are a fixed match in `russel-web/src/http.rs::route`, and the page's assets are built into the binary.

`russel-bot` owns the Cargo features (`web`, `xmpp`, `timezones`), reads the TOML (`russel-bot/src/config.rs`) into `russel_core::config::Config` plus module configs, and builds the modules in `main.rs`. `russel-core` must stay free of module and heavy optional crates (`workspace-crates`).

## Goals / Non-Goals

**Goals:**
- `ding` checked whole before anything plays, and answered without waiting for the sound to end.
- The main loop never blocks on audio: device open, decoding and playback happen off it.
- The audio crates stay out of `russel-core`, `russel-web` and `russel-handlers`, and out of a build without `local-sound`.
- One rule for what a sound file name is, shared by the command and the web route.

**Non-Goals:**
- A queue or priority of dings, volume, stopping a ding, a choice of device.
- Caching decoded sounds; files are small and read on each ding.
- Playing over XMPP or in a viewer.

## Decisions

### `ding` lives in `russel-core`, the player behind a trait
`russel-core` gets a module `ding.rs` with:
- `Config::sounds_dir: Option<PathBuf>`, read from the root key of that name: one key needs no table of its own.
- `Sink` (`Local`, `Web`) and the parsing of sink words, used by `Request::decode` and by `russel-handlers`.
- `sound_file(dir, name) -> Result<(PathBuf, Format), String>`: the one check of a FILE (no `/` or `\`, no leading `.`, ending `.wav`/`.ogg`/`.oga` in any case, an entry that is a file or a link to one, at most 8 MiB). The web route calls it too.
- `trait Player: Send { fn play(&mut self, path: PathBuf, done: Done); }`, where `Done` sends `Event::Ding { id, result }` into the main loop.

`Bot` takes an `Option<Box<dyn Player>>` (a new `Bot::set_player`, so the many existing `Bot::new` call sites in tests do not change). `russel-bot` hands one in when built with `local-sound`; otherwise there is none, and `ding ... local` is refused with "this rslbot is built without local sounds".

*Alternative*: make the player a `Module`. Rejected: a module is an `Interface` that takes requests and gets events back; the player is neither, and `Interface` is part of `payments.perms`.

*Alternative*: a seventh crate `russel-sound`. Rejected for now: the player is ~150 lines with one user, and a new crate changes the crate list and dependency rules of `workspace-crates`. It can move out later without a spec change.

### Carrying out `ding`
`Request::Ding { file: String, sinks: Vec<Sink> }`, deduplicated in decode order. Decoding refuses fewer than two arguments and an unknown sink; this makes both form errors, so the startup script rejects them at load (`startup-script`, "Commands the script takes"). The task then:
1. Refuses without `sounds_dir`; refuses `web` when no module has `Interface::Web`; refuses `local` without a player.
2. Runs `sound_file` (a `stat` of one file: cheap enough on the main loop).
3. If `local` is named: hands the path to the player and awaits `Event::Ding` with a 5 s deadline ("the audio device did not answer"). An error ends the command; nothing goes to the pages.
4. If `web` is named: calls a new `Module::ding(&mut self, file: &str)` (default no-op) on every module; the web module publishes it on the hub.
5. Answers `dinged FILE: local, web` (sinks in the order given) and writes the operator log line, `control: dinged ...` or, for a handler's, `handler NAME: dinged ...` (unlike its other commands, which its `acting on` line stands for: a sound is noticed, and the log says where it came from); refusals log their reason, as `sound` does, a handler's through the handler.

`ding` is not routed through the grid, the RLV checks or the placement, so it works between logins and is never held by a restriction.

### The local player (`russel-bot/src/player.rs`, feature `local-sound`)
Built on `rodio` 0.23 with `default-features = false, features = ["playback", "wav", "vorbis"]` (cpal for the device, symphonia for decoding). `rodio` is the usual choice: it mixes overlapping sources for free, which "plays over it, not after it" needs, and its decoders cover both formats.

One thread owns the output stream; `play` sends it `(path, done)` over a channel and returns at once. The thread opens the default device lazily on the first ding (a bot that never dings never touches audio), opens and decodes the file, adds the source to the stream's mixer and replies `Ok` — or `Err` with "no audio device", "cannot open the audio device: ..." or "cannot decode FILE: ...". If the stream reports an error (device unplugged), the thread drops it and opens the default device again on the next ding. A panic in the thread is caught at its top: later dings get "the audio player stopped" rather than taking down the bot.

*Alternative*: `cpal` with hand-written decoding (`hound`, `lewton`). Rejected: we would rewrite rodio's mixer and resampler.

### The web sink
- `Hub::ding(file)` publishes `event: ding` with the file name as data; nothing is kept in the rings, so replays and late pages never see it.
- `WebConfig` gains `sounds: Option<PathBuf>`, filled by `russel-bot` from `sounds_dir`. `route` gains `Route::Sound(name)` for `GET /sounds/<name>`, where `<name>` is the rest of the path with its `%XX` escapes decoded (a browser writes a space as `%20`), and judged only once decoded, so `%2e%2e%2f` is a `../` that fails the check like any other. The handler calls `russel_core::ding::sound_file`; any failure, and the absence of `sounds_dir`, is 404.
- It sits behind the same session check as `/api/*`. Against other sites, the response carries `Cross-Origin-Resource-Policy: same-origin` (which stops an `<audio>` on another site from loading it even without a password), and a request whose `Sec-Fetch-Site` is `cross-site` or `same-site` is refused with 403.
- The file is read on the connection's thread, never the main loop, sent with `Cache-Control: private, no-cache` and an ETag from size and mtime, so a page that dings often revalidates with 304s.

### The page
`app.js` listens for `ding`, and when dings are on (`localStorage`, key next to the theme's, default on) does `new Audio('/sounds/' + encodeURIComponent(name)).play()`. A fresh `Audio` per ding gives overlap. A rejected `play()` with `NotAllowedError` shows a note (the existing dismissible-notice helper) until the first `pointerdown`/`keydown`; other errors are ignored. The Settings tab gets a checkbox next to the theme choice.

### Handlers
`russel-handlers/src/scripted.rs` reads `["ding", file, sinks @ ..]` into `Command::Ding(Word, Vec<Sink>)`: FILE a `Word` that must be a `string` (templates included), sinks parsed with the core's sink parser when the action is set, refusing `$` values. At firing time it builds `Request::Ding` as `sound` builds `Request::Sound`.

## Risks / Trade-offs

- [Building with `local-sound` on Linux needs ALSA headers (`alsa-lib` / `libasound2-dev`) via `cpal`'s `alsa-sys`] → Say so in the README; `--no-default-features --features web,xmpp,timezones` builds without it. The rig machine has `alsa` 1.2.16.
- [A running bot as a systemd system service often has no access to the user's PulseAudio/PipeWire session] → The error names the device problem; the README notes running the bot as the desktop user or using `web`.
- [Browsers block autoplay until the page is clicked] → The note on the page (`web-ui`, "A ding the browser blocks"); one click per page load fixes it.
- [Safari on iOS does not play Ogg Vorbis] → Out of scope; use `.wav` for such pages. The page ignores the decode error rather than showing the autoplay note.
- [A local ding that answers after the 5 s deadline still plays later] → Accepted: the operator has been told the device was slow; the alternative, cancelling inside rodio, is not worth it.
- [`rodio`'s API changes between minor versions] → Pin `0.23` in `[workspace.dependencies]`; the player is one small file.
- [Files are read anew for each ding and each fetch] → They are notification sounds, at most 8 MiB by rule; no cache.

## Migration Plan

Additive. Without `sounds_dir` nothing changes. A default build gains the ALSA build dependency on Linux; packagers without it build with `--no-default-features` and the features they want.
