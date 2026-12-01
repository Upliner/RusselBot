# Proposal

## Why

In an XMPP client the gateway's own contacts sit among the avatars and look like them: `local@...` could be an avatar's address, and commands go to the bare domain, which many clients list as a server and not as a contact. Every object that sends an instant message becomes a contact of its own, which a viewer does not do and which fills the list with contacts that cannot be answered. Two things the bot knows are not passed on at all: a script dialog waits unseen until the operator opens the page or a shell, and group chat is written to the log only. This change gives the gateway's own contacts a mark no avatar can have, makes the control contact an address like the others, puts objects' messages into local chat unless the operator wants them elsewhere, adds a contact for dialogs and one for each group, and lets the operator switch each kind on and off.

## What Changes

- **Everything that is not an avatar carries a `$`.** The gateway's own contacts are `$control@<domain>`, `$local@<domain>`, `$dialogs@<domain>`, `$objects@<domain>`, `group$<group>@<domain>` and `obj$<uuid>@<domain>`. An avatar whose name has a `$` gets its UUID address, so no avatar's address can be taken for one of them.
- **BREAKING: commands go to `$control@<domain>`**, not to the bare domain. The bare domain keeps service discovery and ping, has no presence, and answers a message with an error that names `$control@<domain>`. The region's name as status moves to `$control`. An instant message of the grid itself comes from the bare domain as before.
- **BREAKING: local chat is `$local@<domain>`**, not `local@<domain>`. `local` stays reserved: a message to the old address is answered with an error that names the new one, and is not sent to an avatar called `local`.
- **BREAKING: an object's instant messages go to local chat**, as a viewer shows them, and no longer come from `obj-<uuid>@<domain>`. Where they go is a setting, the objects mode:
  - `xmpp objects local`, the mode the bot starts in: from `$local@<domain>` among the chat, as `Collar [im]: locked`;
  - `xmpp objects channel`: all from the one contact `$objects@<domain>`, as `Collar: locked`;
  - `xmpp objects separate`: each object from an address of its own, now `obj$<uuid>@<domain>`, with the object's name as nickname, as before.

  Objects still cannot be written to, in any mode. `obj-` is no longer a reserved start of an address.
- **A `$dialogs` channel.**
  - Every script dialog that begins to wait is sent to the owners: its number, the object and its owner, the text, and the buttons numbered from 1, or the word that it is a text box.
  - A message to it answers a dialog, in the form `[<dialog>:](<button>|.<label>)`: a button's number presses that button, `0` ignores the dialog, and a dot followed by a label presses the button with that label or, for a text box, sends the text. Without `<dialog>:` in front it is the waiting dialog read last; with it, the dialog with that number (the number of `script-dialogs`).
  - Every dialog that is answered or ignored, from whatever interface, is reported with one line, so the conversation shows what still waits.
- **`group$<group>` channels**, one for each group the avatar is in.
  - The address is made from the group's name as an avatar's is from its name; a group gets `group$<uuid>` instead when another of the avatar's groups has the same name, or when the name cannot be an address.
  - Group chat, the lines the bot says itself, and notices are sent from the group's address. Until now no group message reached the owners.
  - A message to a group's address is said in that group's chat, as `group chat` says it.
- **Switching channels on and off**, from every interface:
  - `xmpp enable <channel>...` and `xmpp disable <channel>...`, with the channels `control`, `local`, `dialogs`, `objects` and `groups`; `groups` stands for all group channels together, and `objects` for the instant messages of objects in whatever mode.
  - `xmpp status` lists the channels, whether each is on, the objects mode, and the addresses, the groups' among them.
  - `control`, `local` and `objects` are on when the bot starts, `dialogs` and `groups` are off. A setting lasts until the bot exits. `xmpp` is a setting command of the startup script, so a script that begins with `xmpp enable dialogs groups` has them on from the start.
  - A channel that is off shows as offline, sends nothing, and answers a message with an error that says how to switch it on. Avatars' addresses are not a channel and cannot be switched off.

Not in this change: a config key for the channels the bot starts with (the startup script does it); multi-user chat rooms (XEP-0045) for local chat or for groups; listing the channels through service discovery or pushing them into the owner's contact list; answering a dialog by a rule; a channel for the friends list, for payments or for permission requests.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `xmpp-gateway`: the address scheme (`$` for the gateway's own contacts, the bare domain no longer a contact, `local` reserved), the control and local chat contacts under their new addresses, where an object's instant messages go and that neither `$objects` nor an object's address takes a message, presence for every channel, and what waits while the component is disconnected; new requirements for service channels and their on and off state, the objects mode, the `xmpp` commands, the dialogs channel (what it sends, how it is answered) and the group channels (addresses, what they send, speaking in a group).
- `group-chat`: group messages are no longer kept from the owners of the XMPP gateway: they go to them through the group channels while those are on.
- `startup-script`: `xmpp` commands join the setting commands that run before the first login.

## Impact

- `src/xmpp/address.rs`: the contacts a stanza can name (the bare domain, the four named channels, a group, an object, an avatar, and what is none of them), the `$` rule and the reserved `local` for avatars' addresses, the address of a group, `obj$` in place of `obj-`.
- `src/xmpp/presence.rs`, `src/xmpp/gateway.rs`: presence for a changing set of addresses, the channels' on and off state, the dialogs channel and the group channels, answers that go back as messages or as errors by channel.
- `src/xmpp/chat.rs`: where an object's instant message goes and its body in each objects mode; the body of a dialog, of a closing, of a group line and of a notice.
- `src/dialogs.rs`, `src/commands/dialog.rs`: what began to wait and what was closed, for the gateway to take, beside the flag the page uses.
- `src/control.rs`: the `xmpp` command and its usage text.
- `src/main.rs`: carrying out `xmpp`, handing dialogs, group messages and the list of groups to the gateway.
- `src/startup.rs`: `xmpp` as a setting command.
- `README.md`, `russelbot.example.toml` (comments only), `docs/test-rig.md`, `test-rig/asker.py` (a command that makes the box send an instant message).
- No new dependency and no new config key. `Interface::Xmpp` stands for every channel: what the dialogs channel and a group channel carry out is a command of the interface `xmpp`.
- An owner who used the gateway before has to add `$control@<domain>` and `$local@<domain>` to the contacts and may remove the bare domain, `local@<domain>` and every `obj-<uuid>@<domain>`. One who wants objects as contacts of their own again runs `xmpp objects separate`.
