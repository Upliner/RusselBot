# sound-notifications Specification

## Purpose

Short sounds that get the operator's attention, called dings so as not to be mistaken for `sound`, which plays a sound in the world: `ding FILE SINK [SINK...]` plays a file of the config's `sounds_dir` once on each sink named, `local` on the default audio output device of the bot's machine and `web` in the open pages of the web interface. How the pages get and play a ding is described in `web-server` and `web-ui`, and a ding in a handler's action in `event-handlers`.

## Requirements

### Requirement: Ding command
`ding FILE SINK [SINK...]` SHALL play the sound file FILE once on each sink named. It SHALL take at least two arguments; with fewer it SHALL be answered with an error naming the form `ding FILE SINK [SINK...]` and SHALL play nothing. It SHALL be taken from every interface that carries out commands: the control socket, the XMPP control contact, the web console, the startup script and handlers.

#### Scenario: Ringing a bell on two sinks
- **WHEN** `rslbot ctl ding bell.ogg local web` is run and `bell.ogg` is in the sounds directory
- **THEN** the bell plays once on the bot's machine and once in every open page, and the command exits with status 0

#### Scenario: No sink
- **WHEN** `rslbot ctl ding bell.ogg` is run
- **THEN** the command exits with status 1 naming the form `ding FILE SINK [SINK...]`, and nothing is played

### Requirement: Sinks of a ding
A sink SHALL be `local`, the default audio output device of the machine the bot runs on, or `web`, the open pages of the web interface. A sink named more than once SHALL count once. An argument after FILE that is no sink SHALL be answered with an error naming it and the two sinks, and nothing SHALL be played.

#### Scenario: Unknown sink
- **WHEN** `rslbot ctl ding bell.ogg local phone` is run
- **THEN** the command exits with status 1 naming `phone`, `local` and `web`, and nothing is played on the machine

#### Scenario: A sink twice
- **WHEN** `rslbot ctl ding bell.ogg local local` is run
- **THEN** the bell plays once on the machine

### Requirement: The sounds directory
FILE SHALL be looked up in the directory `sounds_dir` of the config names (see `bot-config`, "The sounds directory key"), when the command is carried out, so that a file put there while the bot runs is found. Without `sounds_dir` every `ding` SHALL be answered with an error naming `sounds_dir`, and nothing SHALL be played.

#### Scenario: No sounds directory
- **WHEN** the config has no `sounds_dir` and `rslbot ctl ding bell.ogg local` is run
- **THEN** the command exits with status 1 naming `sounds_dir`

#### Scenario: A file added later
- **WHEN** `chime.wav` is copied into the sounds directory while the bot runs, and `rslbot ctl ding chime.wav local` is run
- **THEN** the chime plays

### Requirement: The file of a ding
FILE SHALL be one file name, not a path: it SHALL be refused when it holds `/` or `\`, starts with `.`, or does not end in `.wav`, `.ogg` or `.oga`, in any letter case. It SHALL be refused when the directory has no such entry, when the entry is not a file or a link to one, or when the file is larger than 8 MiB. A refused FILE SHALL be answered with an error naming it and the reason, and nothing SHALL be played.

#### Scenario: A path
- **WHEN** `rslbot ctl ding ../../../etc/passwd local` or `rslbot ctl ding /usr/share/sounds/oxygen/stereo/bell.ogg local` is run
- **THEN** the command exits with status 1 saying that FILE is a file name in the sounds directory, and no file is read

#### Scenario: Another format
- **WHEN** `rslbot ctl ding tune.mp3 local` is run and `tune.mp3` is in the sounds directory
- **THEN** the command exits with status 1 naming the formats `.wav`, `.ogg` and `.oga`

#### Scenario: Missing file
- **WHEN** `rslbot ctl ding nope.ogg web` is run and the sounds directory has no `nope.ogg`
- **THEN** the command exits with status 1 naming `nope.ogg`, and no page gets a ding

#### Scenario: Letter case of the ending
- **WHEN** `rslbot ctl ding Alert.WAV local` is run and `Alert.WAV` is a WAV file in the sounds directory
- **THEN** it plays

### Requirement: A ding is played everywhere or nowhere
Before anything is played, the bot SHALL check every sink named. `web` SHALL be refused, with an error naming `[web]`, when the config has no `[web]` table. `local` SHALL be refused, with an error saying that this `rslbot` is built without local sounds, in a build without them (see `workspace-crates`). When one sink is refused, or `local` cannot play the file, the command SHALL be answered with that error and no sink SHALL play.

#### Scenario: No web interface
- **WHEN** the config has no `[web]` table and `rslbot ctl ding bell.ogg local web` is run
- **THEN** the command exits with status 1 naming `[web]`, and the bell does not play on the machine

#### Scenario: A build without local sounds
- **WHEN** an `rslbot` built without local sounds runs `ding bell.ogg web local`
- **THEN** the command exits with status 1 saying so, and no page gets a ding

#### Scenario: Web only in a build without local sounds
- **WHEN** an `rslbot` built without local sounds, with a `[web]` table, runs `ding bell.ogg web`
- **THEN** every open page gets the ding, and the command exits with status 0

### Requirement: The local sink
`local` SHALL play the file on the default audio output device of the machine the bot runs on, at the volume the file has. It SHALL play WAV files and Ogg Vorbis files. A ding that starts while another plays SHALL play over it, not after it. When there is no output device, the device cannot be opened, or the file cannot be decoded, the command SHALL be answered with an error saying which.

#### Scenario: Two dings at once
- **WHEN** `ding bell.ogg local` and, half a second later, `ding camera-shutter.wav local` are run
- **THEN** the shutter is heard while the bell still rings

#### Scenario: Not a sound file
- **WHEN** `notes.ogg` in the sounds directory is a text file and `rslbot ctl ding notes.ogg local web` is run
- **THEN** the command exits with status 1 saying that the file cannot be decoded, and no page gets a ding

#### Scenario: No audio device
- **WHEN** the bot runs on a machine without an audio output device and `rslbot ctl ding bell.ogg local` is run
- **THEN** the command exits with status 1 saying that there is no audio device, and the bot goes on as before

### Requirement: A ding needs no grid
`ding` SHALL be carried out whether or not the avatar is connected to a region, during a teleport and between logins, and SHALL send the grid nothing. RLV restrictions SHALL NOT hold it back.

#### Scenario: Between logins
- **WHEN** `rslbot ctl ding bell.ogg local` is run while the bot waits to log in again
- **THEN** the bell plays and the command exits with status 0

### Requirement: The answer of a ding
A ding SHALL be answered with success once every sink named has been given the file, naming the file and the sinks, such as `dinged bell.ogg: local, web`; it SHALL NOT wait for the sound to end. `web` SHALL count as given the file when no page is open.

#### Scenario: A long sound
- **WHEN** `rslbot ctl ding desktop-login-long.ogg local` is run and the file plays for several seconds
- **THEN** the command exits with status 0 before the sound ends

#### Scenario: No page open
- **WHEN** the config has a `[web]` table, no page is open, and `rslbot ctl ding bell.ogg web` is run
- **THEN** the command exits with status 0, and a page opened afterwards plays nothing

### Requirement: A ding never disturbs the bot
Playing a ding SHALL NOT delay the bot's simulator traffic or its answers to the control socket, the XMPP gateway and the pages. An audio device that fails, hangs or disappears SHALL NOT make the bot exit, lose its session or stop answering; it SHALL make later `local` dings fail with an error at most.

#### Scenario: Device unplugged
- **WHEN** the USB headset that is the default output device is unplugged while a ding plays
- **THEN** the avatar stays connected and the control socket is answered as before

### Requirement: Dings appear in the operator log
The bot SHALL write a line to its operator log for every `ding` it carries out, naming the file and the sinks, and for every one it refuses, with the reason.

#### Scenario: Reading the log
- **WHEN** the operator has run `ding bell.ogg local web` and `ding nope.ogg local`, and `nope.ogg` does not exist
- **THEN** the log has a line for the first naming `bell.ogg`, `local` and `web`, and a line for the second saying that `nope.ogg` is not in the sounds directory
