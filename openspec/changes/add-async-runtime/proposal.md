## Why

Everything in the bot that waits does so by hand. A handler's firing keeps a program counter and a receiver for the answer it awaits; the startup script keeps the same pair; the commands park their replies in some fifteen tables and name what comes after the wait in an enum. That has held up, but it makes two things the operator asks for awkward to add: a delay between the commands of an action, and a command whose answer is not waited for. A small async runtime under the bot lets what waits be written as code that waits, and `sleep` and `spawn` are its first users.

## What Changes

- **A runtime of the bot's own.** A single-threaded task runtime in `russel-core`, built on the standard library alone and without `unsafe`. The threads that read the network, the one channel into the main loop and the loop itself stay as they are. No behaviour changes with it.
- **What moves onto it in this change:** the firings of the scripted handlers, the rest of the startup script, and `tp` and `sit` as the first family of commands. Every other command keeps its parked reply. No behaviour changes with this either: the order of answers, events and log lines is the one the specs give today.
- **`sleep DURATION`**, a new command for the action of a handler and for the startup script. The firing, or the script, goes on when the time has passed. It needs no session and no RLV restriction holds it. From the control socket, the web interface and the XMPP gateway it is refused.
- **In an action the duration may be a value**, such as `$params.delay` of the type `duration`.
- **A handler that is disabled or deleted while its firing sleeps ends that firing at once.** Today a firing ends after the command it is carrying out; for a `sleep` that could be a long time.
- **`spawn COMMAND...`**, a prefix every interface takes: the control socket, the startup script, the web interface, the XMPP control contact, and an action. The command is carried out as it would be without the prefix. When it is answered at once, the answer is its own; when it would wait for the grid, the answer is `spawned` and the command goes on by itself.
- **A spawned command that is refused later is in the operator log**, and nowhere else.
- **In an action**, a command marked with `spawn` does not hold up the commands after it. A refusal that comes at once still ends the action unless the command is marked with `try`, which is written first; one that comes later cannot. The events it holds back from the scripted handlers stay held back until it has ended.

Not in this change: the other families of commands, which move onto the runtime one at a time in changes of their own that change no behaviour; firings of one handler that run side by side, which stay one at a time; and the network threads, which stay threads.

## Capabilities

### New Capabilities

- `command-timing`: the `sleep` command and the `spawn` prefix: where each is taken, what a sleep needs, what a spawned command is answered with and what becomes of it.

### Modified Capabilities

- `event-handlers`: `sleep` joins the commands an action may use, with its duration written or a value; `spawn` joins `try` as a word in front of a command; an action goes on past a spawned command and has succeeded with one still under way; a `disable` or a `delete` ends a sleeping firing at once.
- `startup-script`: the script takes `sleep` beside the commands of the control socket; `sleep` is no setting command, and a setting command stays one behind `spawn`.

## Impact

- `crates/russel-core`: a new module for the runtime; `control.rs` (the requests `sleep` and `spawn`, the usage text); `bot.rs` (the script as a task, the `spawn` prefix, the deadlines); `startup.rs`; `commands.rs` (`tp`, `sit`, and the waits for a teleport's and a sit's end).
- `crates/russel-handlers/src/scripted.rs`: a firing as a task, `sleep` and `spawn` in an action, what a `disable` ends.
- `crates/russel-web` and `crates/russel-xmpp`: nothing but tests; both hand a command line on as they do today.
- No new dependency.
- `README.md` (the startup script, "Event handlers", the list of commands), `docs/events.md`, `docs/test-rig.md`.
- No config and no startup script that works today changes its meaning: `sleep` and `spawn` were unknown commands before.
