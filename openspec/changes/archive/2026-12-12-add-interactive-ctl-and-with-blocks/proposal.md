# Proposal

## Why

Setting up handlers and driving the avatar means typing many commands that share their first words (`handler sttc …`, `touch <uuid> --prim …`), and each one needs its own `rslbot ctl` call. Comments only work as whole lines, and a block left open at the end of a script is an error. This change makes scripts and the terminal easier to write: a `with` block for shared first words, `#` comments at the end of any line, blocks that close by themselves at the end, and an interactive `rslbot ctl`.

## What Changes

- **Interactive `rslbot ctl`**: `rslbot ctl` with no command used to print usage and exit with status 2. In a terminal it now opens a prompt: each line is a command, read as a startup-script line is (quotes, `${…}`, comments, blocks) and sent to the bot, and its answer is printed. `exit`, `quit`, `end` while no block is open, or Ctrl-D leaves the prompt. With standard input that is not a terminal (`rslbot ctl < setup.rsl`), it reads the input as a script, carries out its commands one by one and stops at the first one refused. In both, `rslbot ctl` carries out `sleep` itself. `help` prints the list of commands. **BREAKING** for scripts that relied on the usage error.
- **`quit` is renamed to `shutdown`** (**BREAKING**): the bot's command that logs out and stops the bot is now `shutdown` everywhere: the control socket, the startup script, the web console and XMPP. `quit` is no longer a bot command. The bot refuses it with a text naming `shutdown`, and in the interactive `rslbot ctl` it leaves the prompt instead.
- **`#` comments everywhere** (**BREAKING**): an unquoted `#` at the start of a word, followed by a blank or the end of the line, begins a comment that runs to the end of the line, as `# note` does in bash. This holds in the startup script, handler bodies, `rslbot ctl` interactive and piped, web console lines and XMPP command messages. A `#` that the next character touches (`#7`, `#RLV/Collar`, `#1 is here`), a `#` inside double quotes, inside `${…}` or `$"…"`, or in the middle of a word (`a#b`) is text, so `accept tp #7` still names request 7. `say hi # there` used to say `hi # there`; it now says `hi`. Arguments that `rslbot ctl` takes on its own command line and tab-separated control socket lines are not affected.
- **Blocks close by themselves at the end**: blocks still open at the end of the startup script, of a handler body, of a body read with `-`, or of piped input to `rslbot ctl` are closed there instead of being an error. `end KIND` (`end action`, `end with`) closes the innermost open block of that kind together with every block opened inside it, so `end action` may leave the `with` blocks of the body unclosed. `end` alone still closes the innermost block. Ctrl-D and `cancel` in a terminal still give up a body.
- **`with` blocks**: a line `with WORDS…` opens a block whose words later lines can repeat. A line that starts with N dots (`.`, `..`, …) as its first word stands for the words of the N outermost open `with` lines followed by the rest of the line. A nested `with` adds its words after those of the `with` around it. A line without dots inside a `with` block is an ordinary command. The block closes with `end with`, `end`, or at the end of the script or body. Each dotted line is a command of its own, carried out as it is read; `.. action` opens a body block as `handler NAME action` does. A handler body is a scope of its own: the dots in it count only the `with` blocks opened in that body. `with` works wherever blocks do: the startup script, handler bodies, `rslbot ctl`, the web console and the XMPP control contact. `handler NAME show` shows the commands with the dots expanded.

The example, as it will work:

```
with handler
    with imding
    .. event im
    .. action ding bell.ogg local web
    .. enable
    end with
    with sttc
    .. event attachments_restored
    .. action
        sleep 3s
        with touch 1b85a31d-7074-3b45-93c4-791145313286 --prim
        with "Eyes buttons" --face
        .. 7          # touch 1b85… --prim "Eyes buttons" --face 7
        sleep 1s
        . staticposeF --face 4
        sleep 1s
        . BTN_Free
      end action      # closes the two `with` blocks of the body too
    .. enable
    end with
end with
```

(The request's example had `with --prim "Eyes buttons" --face` as the inner line. That would repeat `--prim`, so the inner line here leaves it out.)

## Capabilities

### New Capabilities
- `with-blocks`: the `with` block: opening, dots and how they expand, nesting, scope inside handler bodies, closing, and how the startup script, bodies, `rslbot ctl`, the web console and XMPP take it.
- `ctl-shell`: `rslbot ctl` without a command: the interactive prompt in a terminal, a script read from standard input, leaving with `exit`/`quit`/`end`/Ctrl-D, `help`, and `sleep` carried out by the client.

### Modified Capabilities
- `startup-script`: "Script lines" takes `#` comments at the end of a line and `with` blocks, and closes open blocks at the end of the script. "Arguments of a command" starts a comment at an unquoted `#` that begins a word. "A refused command stops the script" names `shutdown`.
- `handler-bodies`: "Closing a block" adds `end with` and `end KIND` closing the blocks inside it, and no longer refuses a block left open at the end. "Nested blocks" counts `with` blocks in the prompt depth. "The lines of a body" takes trailing comments. "A body from standard input that is no terminal" closes open blocks at the end of input. "A body with blocks shown" shows `with` lines expanded. Scenarios that used `quit` as a command an action may not use now use `shutdown`.
- `control-socket`: "Control client subcommand" no longer prints usage for `rslbot ctl` alone; `ctl-shell` says what happens.
- `avatar-commands`: "Quit command" becomes "Shutdown command".
- `rlv-restrictions`: "Operator commands under restrictions" and "Override exempts one command" name `shutdown` in place of `quit`.
- `event-handlers`: "Commands an action may use" uses `shutdown` in its example of a command not for an action.
- `command-timing`: "Where sleep is taken" adds the interactive and piped `rslbot ctl`. "A sleep needs no grid" stops with `shutdown`.
- `web-server`: "Console lines" takes comments and `with` blocks. "Commands from the page" stops with `shutdown`.
- `xmpp-gateway`: "Control contact" takes comments and `with` blocks, and stops with `shutdown`.
- `bot-events`: "Session events" stops with `shutdown`.

## Impact

- `crates/russel-core/src/control.rs`: `split` ends a line at a word-start `#` followed by a blank. `quit` becomes `shutdown`, and `quit` is refused with a hint. `CTL_USAGE` and `client` change.
- `crates/russel-core/src/body.rs`: the block stack holds `with` frames as well as action frames, expands dots, closes by kind, and closes everything at the end of input. `LineChecker` and its prompts follow it.
- `crates/russel-core/src/startup.rs`: `commands_of`/`read_as` use the new stack: expanded commands, implicit closing at the end, and line numbers of dotted lines.
- `crates/russel-handlers/src/scripted.rs`: `read_body` already parses bodies through `startup::read_body`, so actions get `with` and comments from it. `check_step` messages use `shutdown`.
- `crates/russel-bot/src/ctl.rs`, `main.rs`: the interactive shell (rustyline, already a dependency), piped scripts, client-side `sleep`. A piped body is sent at the end of input.
- `crates/russel-web`: console lines go through a per-page block state that expands dots. The strip shows open `with` lines as well as a body being written. `app.js` and the help list change.
- `crates/russel-xmpp/src/gateway.rs`: the per-owner state keeps `with` blocks too.
- `README.md`, `docs/events.md`, `docs/test-rig.md`: `quit` → `shutdown`, comments, `with`, interactive `rslbot ctl`.
