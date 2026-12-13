# Proposal

## Why

The page of the web interface can change the bot's scripting only through the Console tab, a line at a time, with the answers to read as text. To see what a handler holds, change a value in a set, or fix one line of an action, the operator types `global`, `handler NAME show` and the forms of `param` by heart. A tab that shows the globals, the subs and the handlers, and edits them in place, makes that work possible from a phone and shows the state as it changes.

## What Changes

- A new **Scripts** tab on the page, between Inventory (or Money, when the web interface may pay) and Console, with three sections: **Global variables**, **Subroutines** and **Event Handlers**.
- **Global variables:**
  - The globals as `global` lists them, each with its name, type and value, or the number of elements of a list or a set.
  - A form makes a global of a name and a type.
  - A global's row opens to its value: a box with Set for a scalar, and for a list or a set its elements one to a line, each with a Remove button, an Add box and Clear.
  - Delete, after a confirmation.
- **Subroutines:**
  - The subs as `sub list` lists them.
  - A sub's row opens to its opening line and its body in a field of several lines; Save defines the sub anew with them.
  - A form defines a new sub.
  - Delete, after a confirmation.
- **Event Handlers:**
  - The handlers as `handler list` lists them, with their event and state.
  - A handler's row opens to:
    - its parameters, edited as the globals are, with a form for a new one;
    - its filter, numbered, with Remove on each entry, Clear and a box that adds an expression;
    - its pause period, with Set;
    - its action in a field of several lines, with Save.
  - Enable and Disable buttons, the answer of a refused `enable` shown in the row.
  - A form makes a handler of a name and an event.
  - Delete, after a confirmation.
  - The action and the filter are changed only while the handler is disabled, as the bot already requires. The page offers no Save while it is enabled, and says why.
- Every change is the command the operator would type, carried out and logged as one. The page reads what it shows with `global`, `handler list`, `handler NAME show`, `handler NAME param`, `sub list`, `sub NAME show` and the `show` forms of a variable. It marks these reads as its own, so they stay out of the log and leave an RLV override alone.
- A new event on the event stream says that the scripts changed: a global, a handler, a parameter or a sub was made, changed or deleted, by any interface, an action or the bot itself. The page reads its lists again. A field the operator is editing is not overwritten; it is marked as changed elsewhere instead.

## Capabilities

### New Capabilities
- `web-scripts`: the Scripts tab of the page: its three sections, what each shows, the forms and buttons that change the globals, the subs and the handlers, and how the tab follows changes made elsewhere.

### Modified Capabilities
- `web-ui`: "Tabs" gains the Scripts tab in its order.
- `web-server`: "Requests the page makes by itself" accepts the reads of the Scripts tab as the page's own. A new requirement covers the event that says that the scripts changed.

## Impact

- `russel-web`: `assets/index.html`, `app.js` and `style.css` for the tab. `lib.rs` accepts the new page's-own commands, and `hub.rs` gets the new event, sent at most once a second.
- `russel-core`: a `Change::Scripts` for the modules, and a way for the bot to learn from its handlers that the scripts changed.
- `russel-handlers`: the scripted handlers note every change of a global, a handler, a parameter or a sub.
- README: the web interface's section on the new tab. `docs/test-rig.md`: a run of the tab in the built-in browser.
- No command, config key or answer of the control socket changes. XMPP and `rslbot ctl` are untouched.
