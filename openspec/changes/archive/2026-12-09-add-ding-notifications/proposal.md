## Why

The bot has no way to get the operator's attention. A handler can send an IM or play a sound in-world, but nobody hears an in-world sound without a viewer, and the operator sitting at the bot's machine or with the web page open in a tab is not told that, for example, an IM came or a dialog waits. A short sound on the operator's own machine or in the open page, a "ding", fills that gap.

`sound` is already taken by the in-world command (see `animation-sound`), so the new command is `ding`.

## What Changes

- **A new command, `ding FILE SINK [SINK...]`**, plays the sound file FILE once on each sink named: `ding bell.ogg local web`. It works from every interface that carries out commands (`rslbot ctl`, the XMPP control contact, the web console, the startup script) and needs no grid: it is carried out between logins too.
- **Two sinks.** `local` plays the file on the default audio output device of the machine the bot runs on. `web` tells every open page of the web interface to play it. A sink named twice counts once. A sink that is unknown, or that the bot cannot serve (no `[web]` table, a build without local sounds), refuses the whole command and nothing is played.
- **A sounds directory in the config**: a new root key `sounds_dir`, the directory FILE is looked up in, such as `/usr/share/sounds/oxygen/stereo`. Without the key `ding` is refused. FILE is one file name in that directory, never a path; WAV and Ogg Vorbis files are played.
- **The web interface serves the sound files** of that directory to its pages, behind the same password as the rest of it, and sends a ding event on the event stream. A ding is not kept for pages that open later. The page plays it, and the Settings tab has a switch to mute dings in that browser.
- **Handlers may ding**: `ding` joins the commands an action may use, so `handler greet action ding message-new-instant.ogg local web` rings when an IM arrives.
- **Local sounds are an optional part of the program**: the Cargo feature `local-sound` of `russel-bot`, on by default, brings in the crates that decode WAV and Ogg Vorbis and talk to the audio device. A build without it refuses `ding ... local` with an error saying so, and plays `web` dings as any build does.
- `ding` is written to the operator log, carried out or refused, as `sound` is.

Not in this change: other formats (MP3, FLAC), volume, files in subdirectories of `sounds_dir`, choosing an audio device other than the default, stopping a ding that plays, and a ding over XMPP.

## Capabilities

### New Capabilities

- `sound-notifications`: the `ding` command, its file and sinks, how it is answered and logged, the `local` sink, and the sounds directory it reads.

### Modified Capabilities

- `bot-config`: the root key `sounds_dir`.
- `web-server`: the ding event on the event stream, and the sound files the web interface serves.
- `web-ui`: the page plays a ding, says when the browser blocks it, and the Settings tab's switch to mute dings, kept in the browser.
- `event-handlers`: `ding` among the commands an action may use, and how it is read in an action.
- `workspace-crates`: the optional `local-sound` feature of `rslbot`.

## Impact

- `russel-core`: `control.rs` (`Request::Ding`, its decoding and help), `commands.rs` (carrying out `ding`, checking the file and sinks), `config.rs` (`sounds_dir`), `module.rs` (a ding passed to the modules; a `Player` trait for the local sink).
- `russel-web`: `hub.rs` (the ding event), `http.rs` (the `/sounds/` route), `lib.rs`, `assets/app.js`, `assets/index.html` (playing, the Settings switch).
- `russel-handlers`: `scripted.rs` (`ding` in an action).
- `russel-bot`: `Cargo.toml` (the `local-sound` feature, on by default), `config.rs` (reading `sounds_dir`), `main.rs` (handing the bot a local player), a new `player.rs` built on `rodio`.
- New dependency: `rodio` 0.23 without its default features, with `playback`, `wav` and `vorbis` (pulling in `cpal` and `symphonia`). On Linux `cpal` needs the ALSA development library (`alsa-lib`, `libasound2-dev`) to build; a build without `local-sound` does not.
- README, `russelbot.example.toml`, `docs/events.md`.
