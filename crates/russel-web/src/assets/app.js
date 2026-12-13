// The page of RusselBot's web interface. Plain JavaScript, no framework,
// nothing loaded from elsewhere.
//
// Everything the page does is a command of the bot, sent as the control
// socket takes it: the command's name and its arguments separated by tabs,
// with backslash, tab, line feed and carriage return written as \\, \t, \n
// and \r. Answers and listings come back in the same form. What the avatar
// hears and where it is arrive over one event stream.
//
// Text from the grid is only ever put on the page as text (textContent):
// nothing here builds markup from a string.

'use strict';

// The theme, before anything is painted: this script is loaded in <head>.
(function () {
  var theme = null;
  try { theme = window.localStorage.getItem('theme'); } catch (e) { /* no storage: the browser's theme */ }
  if (theme === 'light' || theme === 'dark') {
    document.documentElement.setAttribute('data-theme', theme);
  }
})();

(function () {
  var TABS = ['world', 'chat', 'im', 'groups', 'dialogs', 'inventory', 'money', 'scripts', 'console', 'settings'];
  var NEARBY_EVERY = 15000;
  var FRIENDS_EVERY = 60000;
  var MAX_CHAT_LINES = 1000;
  var MAX_TRANSACTIONS = 1000;
  var OTHER_AMOUNT = 'other';
  // The kinds of lines on the Local chat tab, each with a filter: what
  // avatars say, what objects say for all to hear, the instant messages
  // of objects, and what objects say to their owner.
  var CHAT_KINDS = ['avatar', 'obj-nearby', 'obj-im', 'obj-owner'];
  var CHAT_OFF = 'chat-off';
  var UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
  var NUMBER = /^-?(\d+\.?\d*|\.\d+)$/;

  var state;

  function freshState() {
    return {
      tab: 'world',
      session: 'open',        // 'open' (no password) or 'in' (logged in)
      lost: false,
      status: null,           // the status text's lines as an object
      chat: [],               // records of local chat, and of objects' instant messages
      chatFollow: true,       // the chat view is at its end
      chatFilters: freshChatFilters(),
      chatSpeakers: freshSpeakers(),  // by kind: who has lines, by key: {label, count}
      chatHidden: 0,          // how many of the lines the filters hide
      convs: {},              // conversations by key
      conv: null,             // the key of the one shown
      pendingSent: null,      // a first message sent by name: {key, text}
      nearby: null,
      nearbyBusy: false,
      friends: null,
      friendsBusy: false,
      groups: freshGroups(),  // the Groups tab
      dialogs: freshDialogs(),  // the Dialogs tab
      requests: freshRequests(),  // what waits for an answer, on three tabs
      scripts: freshScripts(),  // the Scripts tab
      inventory: { root: null, attachedOnly: false, attached: null, started: false },
      giving: null,           // the giving mode of the Inventory tab: {id, label} of the recipient
      history: [],            // console lines sent
      body: null,             // the blocks open on the console: {whole, lines, depth, inBody, out}, or a whole body {handler, whole, out}
      historyAt: -1,
      money: [],              // transactions, oldest first
      payees: null,           // the avatars of the answer of `payees`
      payeesError: '',
      payeesBusy: false,
      payeesAsked: false,     // the Money tab was shown: `payees` was sent
      payee: null,            // the payee chosen from a list: {shown, pay, id}
      paying: false,          // the Send money form's payment is under way
      focusAmount: false      // the amount box gets the cursor when the tab is shown
    };
  }

  // --------------------------------------------------------------- helpers

  function $(id) { return document.getElementById(id); }

  // A new element with a class and a text. The text is text, whatever it holds.
  function el(tag, cls, text) {
    var node = document.createElement(tag);
    if (cls) { node.className = cls; }
    if (text !== undefined && text !== null) { node.textContent = text; }
    return node;
  }

  function clear(node) {
    while (node.firstChild) { node.removeChild(node.firstChild); }
  }

  function show(node, on) { node.hidden = !on; }

  function escapeField(text) {
    return String(text).replace(/\\/g, '\\\\').replace(/\t/g, '\\t').replace(/\n/g, '\\n').replace(/\r/g, '\\r');
  }

  function unescapeField(text) {
    var out = '';
    for (var i = 0; i < text.length; i++) {
      var c = text[i];
      if (c !== '\\' || i + 1 >= text.length) { out += c; continue; }
      var next = text[++i];
      if (next === '\\') { out += '\\'; }
      else if (next === 't') { out += '\t'; }
      else if (next === 'n') { out += '\n'; }
      else if (next === 'r') { out += '\r'; }
      else { out += '\\' + next; }
    }
    return out;
  }

  // The fields of the lines of a listing.
  function listing(text) {
    if (!text) { return []; }
    return text.split('\n').filter(function (line) { return line !== ''; }).map(function (line) {
      return line.split('\t').map(unescapeField);
    });
  }

  // The names of an inventory path, which writes a slash inside a name as \/.
  // The path's fields were unescaped once already, so \\ is one backslash here.
  function pathNames(path) {
    var names = [];
    var name = '';
    for (var i = 0; i < path.length; i++) {
      var c = path[i];
      if (c === '\\' && i + 1 < path.length) { name += path[++i]; }
      else if (c === '/') { names.push(name); name = ''; }
      else { name += c; }
    }
    if (name !== '') { names.push(name); }
    return names;
  }

  function two(n) { return (n < 10 ? '0' : '') + n; }

  function clock(date, seconds) {
    return two(date.getHours()) + ':' + two(date.getMinutes()) + (seconds ? ':' + two(date.getSeconds()) : '');
  }

  // The time of a message: the hour, and the day when it is not today.
  function timeLabel(epoch) {
    var date = new Date(epoch * 1000);
    var now = new Date();
    var sameDay = date.getFullYear() === now.getFullYear() && date.getMonth() === now.getMonth() && date.getDate() === now.getDate();
    return (sameDay ? '' : two(date.getMonth() + 1) + '-' + two(date.getDate()) + ' ') + clock(date, false);
  }

  function timeNode(epoch) {
    var node = el('span', 'time', timeLabel(epoch));
    node.title = new Date(epoch * 1000).toLocaleString();
    return node;
  }

  // ---------------------------------------------------------------- notices

  // What became of the operator's commands, visible on every tab. One per
  // control: an error stays until it is dismissed or the control is used
  // again; an answer goes away by itself.
  var notices = {};

  function dismiss(key) {
    var notice = notices[key];
    if (!notice) { return; }
    if (notice.timer) { window.clearTimeout(notice.timer); }
    if (notice.node.parentNode) { notice.node.parentNode.removeChild(notice.node); }
    delete notices[key];
  }

  function notify(key, what, text, isError) {
    dismiss(key);
    var node = el('div', 'notice' + (isError ? ' error' : ''));
    node.setAttribute('role', isError ? 'alert' : 'status');
    node.appendChild(el('span', 'what', what));
    node.appendChild(el('span', 'text', text));
    var close = el('button', null, '×');
    close.type = 'button';
    close.title = 'Dismiss';
    close.addEventListener('click', function () { dismiss(key); });
    node.appendChild(close);
    $('notices').appendChild(node);
    var notice = { node: node, timer: null };
    if (!isError) { notice.timer = window.setTimeout(function () { dismiss(key); }, 6000); }
    notices[key] = notice;
  }

  function dismissAll() {
    Object.keys(notices).forEach(dismiss);
  }

  // --------------------------------------------------------------- the bot

  function post(path, body, own) {
    var headers = { 'X-Rslbot': '1' };
    if (own) { headers['X-Rslbot-Own'] = '1'; }
    return window.fetch(path, { method: 'POST', headers: headers, body: body, cache: 'no-store', credentials: 'same-origin' });
  }

  // The answer line of a command: ok with a text or without, or an error.
  // A console line `handler NAME action -` is answered `body`. A console
  // line that opens a block, or is taken into one, is answered `more`, a
  // command carried out while a block is open `ran` with its answer, and a
  // wrong line in a block `refused`; `head` says which. `more` and `ran`
  // give the blocks open after the line: how many, how many of the open
  // lines go in the strip, whether a body is open, and the open lines.
  function decodeAnswer(line) {
    line = line.replace(/\r?\n$/, '');
    var tab = line.indexOf('\t');
    var head = tab < 0 ? line : line.slice(0, tab);
    var fields = line.split('\t').map(unescapeField);
    if (head === 'body') {
      var opening = fields.length > 3 ? fields.slice(3) : ['handler', fields[1] || '', 'action'];
      return { ok: true, head: head, text: '', body: { handler: fields[1] || '', whole: fields[2] === 'whole', opening: opening } };
    }
    var blocks = function (rest) {
      return { depth: Number(fields[1]) || 0, heads: Number(fields[2]) || 0, inBody: fields[3] === 'body', lines: rest };
    };
    if (head === 'more') { return { ok: true, head: head, text: '', blocks: blocks(fields.slice(4)) }; }
    if (head === 'ran') { return { ok: fields[4] === 'ok', head: head, text: fields[5] || '', blocks: blocks(fields.slice(6)) }; }
    if (head === 'refused') { return { ok: false, head: head, text: fields[1] || '' }; }
    var text = tab < 0 ? '' : unescapeField(line.slice(tab + 1));
    return { ok: head === 'ok', head: head, text: text };
  }

  function answerOf(response) {
    if (response.status === 401) {
      needLogin();
      return { ok: false, text: 'the session has ended; log in again' };
    }
    return response.text().then(function (text) {
      reached();
      if (response.status !== 200) {
        return { ok: false, text: text.trim() || 'the bot answered ' + response.status };
      }
      return decodeAnswer(text);
    });
  }

  function unreachable() {
    setLost(true);
    return { ok: false, text: 'the bot cannot be reached; nothing was sent' };
  }

  // Carries out a command given as its name and arguments. `own` marks
  // one the page sends by itself, to keep a list up to date.
  function run(args, own) {
    return post('/api/command', args.map(escapeField).join('\t'), own).then(answerOf, unreachable);
  }

  // Carries out a line as it was typed in the console.
  function runLine(line) {
    return post('/api/console', line, false).then(answerOf, unreachable);
  }

  // Carries out the command of a control: the control shows that it is
  // under way and does not send it twice; its answer or its error is shown.
  function act(button, key, what, args, quiet) {
    if (button.disabled) { return Promise.resolve(null); }
    dismiss(key);
    button.disabled = true;
    button.classList.add('busy');
    return run(args, false).then(function (result) {
      button.disabled = false;
      button.classList.remove('busy');
      if (!result.ok) { notify(key, what, result.text, true); }
      else if (!quiet) { notify(key, what, result.text || 'done', false); }
      return result;
    });
  }

  // ------------------------------------------------------- losing the bot

  var stream = null;
  var lastId = null;
  var retryIn = 1000;
  var retryTimer = null;
  var replaying = false;  // what arrives is from before the page was opened
  var freshStream = false;  // no status has come over the stream yet

  function setLost(lost) {
    if (state.lost === lost) { return; }
    state.lost = lost;
    show($('lost'), lost);
    if (lost && !stream && retryTimer === null) { scheduleRetry(); }
  }

  // A command was answered: the bot is there, if the stream says so too.
  function reached() {
    if (state.lost && stream && stream.readyState === 1) { found(); }
  }

  function found() {
    var was = state.lost;
    retryIn = 1000;
    setLost(false);
    if (was) { refreshOwn(); }
  }

  function scheduleRetry() {
    if (retryTimer !== null) { return; }
    retryTimer = window.setTimeout(function () {
      retryTimer = null;
      reconnect();
    }, retryIn);
    retryIn = Math.min(retryIn * 2, 30000);
  }

  function reconnect() {
    window.fetch('/api/session', { cache: 'no-store', credentials: 'same-origin' }).then(function (response) {
      return response.text();
    }).then(function (text) {
      if (text.trim() === 'login') { needLogin(); }
      else { openStream(); }
    }, function () {
      scheduleRetry();
    });
  }

  function fields(event) {
    return event.data.split('\t').map(unescapeField);
  }

  function openStream() {
    if (stream) { stream.close(); }
    var url = '/api/events' + (lastId ? '?last=' + encodeURIComponent(lastId) : '');
    var source = new window.EventSource(url);
    stream = source;
    freshStream = true;
    source.addEventListener('reset', function () {
      // What follows is everything the bot kept: start over.
      replaying = true;
      dropMessages();
    });
    source.addEventListener('chat', function (event) {
      if (event.lastEventId) { lastId = event.lastEventId; }
      addChat(record(fields(event)));
    });
    source.addEventListener('im', function (event) {
      if (event.lastEventId) { lastId = event.lastEventId; }
      var rec = record(fields(event));
      // An object's instant message is a line of local chat, as a viewer
      // shows it; an object has no conversation.
      if (rec.kind === 'object') { rec.im = true; addChat(rec); } else { addIm(rec); }
    });
    source.addEventListener('group', function (event) {
      if (event.lastEventId) { lastId = event.lastEventId; }
      addGroupMessage(groupRecord(fields(event)));
    });
    source.addEventListener('groups', function () {
      // The groups or the invitations changed: not kept, not replayed.
      refreshGroups(true);
    });
    source.addEventListener('dialogs', function () {
      // A dialog began or stopped waiting: not kept, not replayed.
      refreshDialogs(true);
    });
    source.addEventListener('requests', function () {
      // A request began or stopped waiting: not kept, not replayed.
      refreshRequests();
    });
    source.addEventListener('scripts', function () {
      // A global, a sub or a handler changed: not kept, not replayed.
      scriptsChanged();
    });
    source.addEventListener('ding', function (event) {
      // Not kept, not replayed: a ding is for the pages open now.
      ding(unescapeField(event.data));
    });
    source.addEventListener('money', function (event) {
      if (event.lastEventId) { lastId = event.lastEventId; }
      addTransaction(transaction(fields(event)));
    });
    source.addEventListener('status', function (event) {
      // The status ends what a page is sent when it opens its stream.
      replaying = false;
      var first = freshStream;
      freshStream = false;
      var wasLost = state.lost;
      setStatus(unescapeField(event.data));
      found();
      // The bot is there now: what waits may have changed meanwhile. Once
      // found again, `refreshOwn` asks already.
      if (first && !wasLost && !groupsState().busy) { refreshGroups(true); }
      if (first && !wasLost) { refreshDialogs(true); refreshRequests(); }
    });
    source.onerror = function () {
      // The browser would try again at a pace of its own, and without
      // saying whether the session is gone: the page does it itself.
      source.close();
      if (stream === source) { stream = null; }
      setLost(true);
      scheduleRetry();
    };
  }

  function closeStream() {
    if (stream) { stream.close(); stream = null; }
    if (retryTimer !== null) { window.clearTimeout(retryTimer); retryTimer = null; }
  }

  // A message as the event stream gives it.
  function record(f) {
    return {
      time: parseInt(f[0], 10) || 0,
      kind: f[1] || '',
      avatarId: (f[2] || '').toLowerCase(),
      avatarName: f[3] || '',
      displayName: f[4] || '',
      objectId: (f[5] || '').toLowerCase(),
      objectName: f[6] || '',
      offline: f[7] === '1',
      text: f[8] || ''
    };
  }

  // The lists the page keeps up to date by itself, for the tab that is shown.
  function refreshOwn() {
    if (state.tab === 'chat') { refreshNearby(true); }
    if (state.tab === 'im' || state.tab === 'money') { refreshFriends(true); }
    if (state.payeesAsked && canPay()) { refreshPayees(true); }
    refreshGroups(true);
    refreshDialogs(true);
    refreshRequests();
    if (state.scripts.asked) { scriptsChanged(); }
  }

  // ----------------------------------------------------------------- login

  function showLogin(message) {
    show($('app'), false);
    show($('login'), true);
    var note = $('login-message');
    note.textContent = message || '';
    show(note, !!message);
    $('login-password').value = '';
    $('login-password').focus();
  }

  // The session is gone: nothing of what was shown stays on screen.
  function needLogin() {
    if (!$('login').hidden) { return; }
    closeStream();
    lastId = null;
    retryIn = 1000;
    dismissAll();
    closeDialog();
    closeGiveDialog();
    state = freshState();
    renderEverything();
    show($('lost'), false);
    showLogin('');
  }

  function enter(mode) {
    state.session = mode;
    show($('login'), false);
    show($('app'), true);
    show($('logout-panel'), mode === 'in');
    route();
    openStream();
  }

  function begin() {
    window.fetch('/api/session', { cache: 'no-store', credentials: 'same-origin' }).then(function (response) {
      return response.text().then(function (text) {
        text = text.trim();
        if (response.status !== 200) {
          // Refused before anything else, as under a name the bot does not
          // answer to: say what the bot said.
          show($('app'), false);
          show($('login'), false);
          var refusal = el('p', 'login error', text || 'The bot answered ' + response.status + '.');
          document.body.appendChild(refusal);
        } else if (text === 'login') {
          showLogin('');
        } else {
          enter(text === 'in' ? 'in' : 'open');
        }
      });
    }, function () {
      // Not there right now: show the page and keep trying.
      show($('app'), true);
      route();
      setLost(true);
    });
  }

  function wireLogin() {
    $('login').addEventListener('submit', function (event) {
      event.preventDefault();
      var button = $('login-button');
      if (button.disabled) { return; }
      var password = $('login-password').value;
      button.disabled = true;
      post('/api/login', password, false).then(function (response) {
        button.disabled = false;
        if (response.status === 204) { enter('in'); }
        else if (response.status === 403) { showLogin('The password is wrong.'); }
        else if (response.status === 429) { showLogin('Too many attempts. Try again in a minute.'); }
        else { showLogin('The bot answered ' + response.status + '.'); }
      }, function () {
        button.disabled = false;
        showLogin('The bot cannot be reached.');
      });
    });
    $('logout-button').addEventListener('click', function () {
      post('/api/logout', '', false).then(needLogin, needLogin);
    });
  }

  // ------------------------------------------------------------------ tabs

  function tabOfAddress() {
    var name = window.location.hash.replace(/^#/, '');
    if (name === 'money' && !canPay()) { return 'world'; }
    return TABS.indexOf(name) >= 0 ? name : 'world';
  }

  function route() {
    var tab = tabOfAddress();
    state.tab = tab;
    TABS.forEach(function (name) { show($('tab-' + name), name === tab); });
    var links = $('tabs').querySelectorAll('a');
    for (var i = 0; i < links.length; i++) {
      var current = links[i].getAttribute('data-tab') === tab;
      links[i].classList.toggle('current', current);
      if (current) { links[i].setAttribute('aria-current', 'page'); } else { links[i].removeAttribute('aria-current'); }
    }
    // Behind the login box nothing is asked of the bot; `enter` routes
    // again once the page is let in.
    if ($('app').hidden) { return; }
    if (tab === 'chat') {
      show($('mark-chat'), false);
      if (state.chatFollow) { scrollToEnd($('chat-log')); }
      refreshNearby(true);
    } else if (tab === 'im') {
      seen(state.conv);
      renderConversations();
      scrollToEnd($('im-log'));
      refreshFriends(true);
    } else if (tab === 'groups') {
      if (!state.groups.asked) { state.groups.asked = true; refreshGroups(true); }
      groupSeen();
      renderGroupList();
      if (state.groups.follow) { scrollToEnd($('group-log')); }
    } else if (tab === 'inventory') {
      if (!state.inventory.started) { state.inventory.started = true; reloadInventory(); }
    } else if (tab === 'scripts') {
      showScripts();
    } else if (tab === 'money') {
      refreshFriends(true);
      if (!state.payeesAsked) { state.payeesAsked = true; refreshPayees(true); }
      if (state.focusAmount) { state.focusAmount = false; $('pay-amount').focus(); }
    }
  }

  // ---------------------------------------------------------------- status

  function setStatus(text) {
    var status = {};
    text.split('\n').forEach(function (line) {
      var colon = line.indexOf(': ');
      if (colon > 0) { status[line.slice(0, colon)] = line.slice(colon + 2); }
    });
    var before = state.status ? state.status.region : undefined;
    var could = canPay();
    var wasConnected = connected();
    state.status = status;
    renderStatus();
    if (canPay() !== could) { renderPayControls(); }
    if (connected() !== wasConnected) { renderGroupList(); renderInvitations(); renderDialogs(); }
    renderDescription();
    // Another region has other avatars in it.
    if (status.region !== before && state.tab === 'chat') { refreshNearby(true); }
  }

  function statusItem(name, value, cls) {
    var item = el('span', 'item');
    item.appendChild(el('span', 'name', name));
    item.appendChild(el('span', cls || 'value', value));
    return item;
  }

  function seatText(status) {
    var seat = status.seat || 'unknown';
    var name = status['seat name'] ? unescapeField(status['seat name']) : '';
    if (seat === 'none') { return 'not seated'; }
    if (seat === 'unknown') { return 'not known yet'; }
    if (name) { return name + (seat === 'target' ? ' (the held seat)' : ''); }
    if (seat === 'target') { return 'the held seat'; }
    if (seat === 'other') { return 'something unnamed'; }
    return seat;
  }

  function renderStatus() {
    var panels = document.querySelectorAll('[data-status]');
    for (var i = 0; i < panels.length; i++) {
      var panel = panels[i];
      clear(panel);
      var status = state.status;
      if (!status) {
        panel.appendChild(statusItem('Avatar', 'not known yet'));
        continue;
      }
      panel.appendChild(statusItem('Avatar', status.avatar || '?'));
      if (status.connected !== 'yes') {
        panel.appendChild(el('span', 'item off', 'not connected'));
        if (status.mode) { panel.appendChild(statusItem('Mode', status.mode)); }
      } else {
        panel.appendChild(statusItem('Region', status.region || '?'));
        panel.appendChild(statusItem('Position', status.position || '?'));
        panel.appendChild(statusItem('Seat', seatText(status)));
        panel.appendChild(statusItem('Mode', status.mode || '?'));
      }
    }
    // The balance and the limit are the Money tab's.
    renderMoneyHeader();
  }

  // ----------------------------------------------------------------- world

  // A coordinate box: its number, '' when empty and allowed to be, or null
  // when it does not hold what it should, in which case the box is marked.
  function coordinate(input, required) {
    var text = input.value.trim();
    var good = text === '' ? !required : NUMBER.test(text);
    input.classList.toggle('bad', !good);
    return good ? text : null;
  }

  function wireWorld() {
    $('tp-form').addEventListener('submit', function (event) {
      event.preventDefault();
      var x = coordinate($('tp-x'), true);
      var y = coordinate($('tp-y'), true);
      var z = coordinate($('tp-z'), false);
      if (x === null || y === null || z === null) { return; }
      var region = $('tp-region').value.trim();
      var args = ['tp', x, y];
      if (z !== '') { args.push(z); }
      if (region !== '') { args.push(region); }
      act($('tp-button'), 'tp', 'Teleport', args, false);
    });
    $('stand-button').addEventListener('click', function () {
      act($('stand-button'), 'stand', 'Stand up', ['stand'], false);
    });
    $('avatars-form').addEventListener('submit', function (event) {
      event.preventDefault();
      var args = ['scan', 'avatars'];
      var distance = $('avatars-distance').value.trim();
      if (distance !== '') { args.push(distance); }
      act($('avatars-button'), 'avatars', 'Scan avatars', args, true).then(function (result) {
        if (result && result.ok) { renderAvatars(listing(result.text)); }
      });
    });
    $('objects-form').addEventListener('submit', function (event) {
      event.preventDefault();
      var args = ['scan', '--position'];
      var distance = $('objects-distance').value.trim();
      var name = $('objects-name').value.trim();
      if (distance !== '') { args.push(distance); }
      if (name !== '') { args.push('-n', name); }
      act($('objects-button'), 'objects', 'Scan objects', args, true).then(function (result) {
        if (result && result.ok) { renderObjects(listing(result.text)); }
      });
    });
  }

  function unknown(text) { return text === '?' || text === '' || text === undefined; }

  // The arguments of the teleport to a position of a listing, `x,y,z`:
  // without the height when the listing does not know it.
  function teleportTo(position) {
    var parts = position.split(',');
    if (parts.length < 2 || unknown(parts[0]) || unknown(parts[1])) { return null; }
    var args = ['tp', parts[0], parts[1]];
    if (parts.length > 2 && !unknown(parts[2])) { args.push(parts[2]); }
    return args;
  }

  function rowButton(label, onClick) {
    var button = el('button', null, label);
    button.type = 'button';
    button.addEventListener('click', function () { onClick(button); });
    return button;
  }

  function made(node, count, what) {
    node.textContent = 'Scanned at ' + clock(new Date(), true) + ': ' +
      (count === 0 ? 'nothing was found.' : count + ' ' + what + (count === 1 ? '' : 's') + '.');
    show(node, true);
  }

  // The name of an avatar as it is shown: with its display name where
  // that says more.
  function avatarLabel(name, display) {
    var legacy = unknown(name) ? '' : name;
    var shown = unknown(display) ? '' : display;
    if (legacy === '' && shown === '') { return ''; }
    if (legacy === '') { return shown; }
    if (shown === '' || sameName(legacy, shown)) { return legacy; }
    return shown + ' (' + legacy + ')';
  }

  function sameName(legacy, display) {
    var first = legacy.replace(/ Resident$/, '');
    return display.toLowerCase() === legacy.toLowerCase() || display.toLowerCase() === first.toLowerCase();
  }

  // ------------------------------------------------------ rows that open

  // What a row that opens holds: whether it is open, what the bot said its
  // parts are, and whether that is being read. The inventory keeps one on
  // each entry, because its tree is built anew after every answer.
  function freshParts() {
    return { open: false, lines: null, error: '', loading: false };
  }

  // The row of a part, from a line of `scan --of`: UUID, distance, flags,
  // owner's UUID, owner's name, name, description. A part that handles
  // touches can be touched; one that an avatar wears opens to its own parts.
  function partNode(f) {
    var id = f[0];
    var flags = !f[2] || f[2] === '-' ? [] : f[2].split(',');
    var name = unknown(f[5]) ? '(name unknown)' : f[5];
    var description = unknown(f[6]) ? '' : f[6];
    var row = el('li');
    var who = el('div', 'who');
    who.appendChild(el('div', 'title', name));
    if (description !== '') { who.appendChild(el('div', null, description)); }
    who.appendChild(el('div', 'more', flags.length ? flags.join(', ') : 'no flags'));
    row.appendChild(who);
    var acts = el('div', 'acts');
    var inside = null;
    if (flags.indexOf('attachment') >= 0 && flags.indexOf('child') < 0) {
      inside = opener(id, 'Parts', name + ' has no parts.', freshParts(), null);
      acts.appendChild(inside.button);
    }
    if (flags.indexOf('touch') >= 0) {
      acts.appendChild(rowButton('Touch', function (button) {
        act(button, 'part-touch:' + id, 'Touch ' + name, ['touch', id], false);
      }));
    }
    row.appendChild(acts);
    if (inside) { row.appendChild(inside.area); }
    return row;
  }

  // The control that opens a row to its parts and closes it, and the place
  // the parts are shown in: `scan --of` with the UUID of the object, the
  // avatar or the attached inventory item. It is the operator's command,
  // sent when the row is opened and never by the page itself. `again`
  // draws what holds the row anew, where that is not this place alone.
  function opener(id, label, none, parts, again) {
    var button = el('button', 'twist-button');
    button.type = 'button';
    var area = el('div', 'parts');
    function draw() {
      button.textContent = (parts.open ? '▾ ' : '▸ ') + label;
      button.setAttribute('aria-expanded', parts.open ? 'true' : 'false');
      clear(area);
      show(area, parts.open);
      if (!parts.open) { return; }
      if (parts.loading) { area.appendChild(el('p', 'note', 'Reading…')); return; }
      if (parts.error) {
        var error = el('p', 'error', parts.error);
        error.setAttribute('role', 'alert');
        area.appendChild(error);
        return;
      }
      if (!parts.lines || parts.lines.length === 0) { area.appendChild(el('p', 'note', none)); return; }
      var list = el('ul');
      parts.lines.forEach(function (f) { list.appendChild(partNode(f)); });
      area.appendChild(list);
    }
    function changed() { if (again) { again(); } else { draw(); } }
    button.addEventListener('click', function (event) {
      event.stopPropagation();
      if (parts.open) {
        parts.open = false;
        changed();
        return;
      }
      parts.open = true;
      // One that is still being read is not asked for twice.
      if (parts.loading) { changed(); return; }
      parts.loading = true;
      parts.error = '';
      changed();
      run(['scan', '--of', id], false).then(function (result) {
        parts.loading = false;
        if (result.ok) { parts.lines = listing(result.text); parts.error = ''; }
        else { parts.lines = null; parts.error = result.text; }
        changed();
      });
    });
    draw();
    return { button: button, area: area };
  }

  function renderAvatars(lines) {
    var list = $('avatars-list');
    clear(list);
    made($('avatars-made'), lines.length, 'avatar');
    lines.forEach(function (f) {
      // UUID, distance, position, name, display name.
      var id = f[0], distance = f[1], position = f[2] || '';
      var label = avatarLabel(f[3], f[4]) || (unknown(id) ? 'Someone (hidden)' : id);
      var row = el('li');
      var who = el('div', 'who');
      who.appendChild(el('div', 'title', label));
      who.appendChild(el('div', 'more', (unknown(distance) ? 'distance unknown' : distance + ' m') + ' · at ' + position));
      row.appendChild(who);
      var acts = el('div', 'acts');
      var to = teleportTo(position);
      if (to) {
        acts.appendChild(rowButton('Teleport', function (button) {
          act(button, 'av-tp:' + id + position, 'Teleport to ' + label, to, false);
        }));
      }
      var worn = null;
      if (UUID.test(id)) {
        acts.appendChild(rowButton('IM', function () {
          openAvatar(id, unknown(f[3]) ? '' : f[3], unknown(f[4]) ? '' : f[4]);
          window.location.hash = '#im';
        }));
        // What the avatar wears, as far as the object scan reaches.
        worn = opener(id, 'Attachments', 'Nothing that ' + label + ' wears is known.', freshParts(), null);
        acts.appendChild(worn.button);
      }
      row.appendChild(acts);
      if (worn) { row.appendChild(worn.area); }
      list.appendChild(row);
    });
  }

  function renderObjects(lines) {
    var list = $('objects-list');
    clear(list);
    made($('objects-made'), lines.length, 'object');
    lines.forEach(function (f) {
      // UUID, distance, position, flags, owner's UUID, owner's name, name, description.
      var id = f[0], distance = f[1], position = f[2] || '', flags = f[3] || '-';
      var owner = unknown(f[5]) ? 'owner unknown' : 'of ' + f[5];
      var name = unknown(f[6]) ? '(name unknown)' : f[6];
      var description = unknown(f[7]) ? '' : f[7];
      var row = el('li');
      var who = el('div', 'who');
      who.appendChild(el('div', 'title', name));
      if (description !== '') { who.appendChild(el('div', null, description)); }
      who.appendChild(el('div', 'more', distance + ' m · at ' + position + ' · ' + owner + (flags === '-' ? '' : ' · ' + flags.split(',').join(', '))));
      row.appendChild(who);
      var acts = el('div', 'acts');
      var to = teleportTo(position);
      if (to) {
        acts.appendChild(rowButton('Teleport', function (button) {
          act(button, 'obj-tp:' + id, 'Teleport to ' + name, to, false);
        }));
      }
      acts.appendChild(rowButton('Sit', function (button) {
        act(button, 'obj-sit:' + id, 'Sit on ' + name, ['sit', id], false);
      }));
      acts.appendChild(rowButton('Touch', function (button) {
        act(button, 'obj-touch:' + id, 'Touch ' + name, ['touch', id], false);
      }));
      // An object that takes money: what it offers is asked for first.
      var area = null;
      if (flags.split(',').indexOf('pay') >= 0) {
        area = el('div', 'pay-area pay-control');
        var pay = rowButton('Pay', function (button) { askPrices(button, area, id, name); });
        pay.classList.add('pay-control');
        show(pay, canPay());
        show(area, canPay());
        acts.appendChild(pay);
      }
      // Its child prims.
      var inside = opener(id, 'Parts', name + ' has no parts.', freshParts(), null);
      acts.appendChild(inside.button);
      row.appendChild(acts);
      if (area) { row.appendChild(area); }
      row.appendChild(inside.area);
      list.appendChild(row);
    });
  }

  // ------------------------------------------------------------ local chat

  // Who speaks, as the XMPP local chat contact names it.
  function speaker(rec) {
    if (rec.objectName !== '' || rec.objectId !== '') {
      return rec.objectName.trim() === '' ? '(object)' : rec.objectName.trim();
    }
    var legacy = rec.avatarName.trim(), display = rec.displayName.trim();
    if (legacy === '' && display === '') { return rec.avatarId || '(someone)'; }
    if (display === '') { return legacy; }
    if (legacy === '') { return display; }
    return sameName(legacy, display) ? legacy : display + ' (' + legacy + ')';
  }

  // A line of local chat, put together as that contact puts it together;
  // an object's instant message as the gateway's objects mode `local` does.
  function chatLine(rec) {
    var name = speaker(rec);
    var text = rec.text;
    if (rec.im) { return { text: name + ' [im]: ' + text, emote: false, other: true }; }
    if (text.slice(0, 3) === '/me' && (text[3] === ' ' || text[3] === '\'')) {
      return { text: name + text.slice(3), emote: true };
    }
    var how = rec.kind === 'say' ? '' : rec.kind === 'whisper' ? ' whispers' : rec.kind === 'shout' ? ' shouts' : ' [' + rec.kind + ']';
    return { text: name + how + ': ' + text, emote: false, other: how !== '' && how[1] === '[' };
  }

  function atEnd(log) {
    return log.scrollTop + log.clientHeight >= log.scrollHeight - 8;
  }

  function scrollToEnd(log) {
    log.scrollTop = log.scrollHeight;
  }

  function chatNode(rec) {
    var line = chatLine(rec);
    var node = el('div', 'line' + (line.emote ? ' emote' : '') + (line.other ? ' other' : ''));
    node.appendChild(timeNode(rec.time));
    node.appendChild(document.createTextNode(line.text));
    if (rec.im && rec.offline) { node.appendChild(el('span', 'tag', 'stored while offline')); }
    return node;
  }

  // The kind of a line, which is what its filter goes by.
  function lineKind(rec) {
    if (rec.im) { return 'obj-im'; }
    if (rec.kind === 'owner') { return 'obj-owner'; }
    return rec.objectName !== '' || rec.objectId !== '' ? 'obj-nearby' : 'avatar';
  }

  // Who a line is of, among the lines of its kind: the avatar's UUID or
  // the object's, and the name where the line carries no UUID.
  function speakerKey(rec, kind) {
    if (kind === 'avatar') { return rec.avatarId ? 'u:' + rec.avatarId : 'n:' + speaker(rec); }
    return rec.objectId ? 'u:' + rec.objectId : 'n:' + rec.objectName.trim();
  }

  // The speaker as its list names it: an avatar as the tab does, an object
  // with its owner's name where the line gives one, as the World tab
  // writes whose an object is.
  function speakerLabel(rec, kind) {
    if (kind === 'avatar') { return speaker(rec); }
    var owner = avatarLabel(rec.avatarName.trim(), rec.displayName.trim());
    return speaker(rec) + (owner ? ' of ' + owner : '');
  }

  function freshSpeakers() {
    var speakers = {};
    CHAT_KINDS.forEach(function (kind) { speakers[kind] = {}; });
    return speakers;
  }

  // The filters: each kind on or off, and narrowed to one speaker or not.
  // Which kinds are off is kept in this browser, as the theme is; who is
  // chosen is not.
  function freshChatFilters() {
    var off = [];
    try { off = (window.localStorage.getItem(CHAT_OFF) || '').split(','); } catch (e) { /* no storage: all on */ }
    var filters = {};
    CHAT_KINDS.forEach(function (kind) { filters[kind] = { on: off.indexOf(kind) < 0, who: '', label: '' }; });
    return filters;
  }

  function keepChatFilters() {
    var off = CHAT_KINDS.filter(function (kind) { return !state.chatFilters[kind].on; });
    try { window.localStorage.setItem(CHAT_OFF, off.join(',')); } catch (e) { /* not kept, then */ }
  }

  // Whether the filters show a line.
  function shown(rec) {
    var filter = state.chatFilters[rec.lineKind];
    return filter.on && (filter.who === '' || filter.who === rec.who);
  }

  // A line more, or a line less, of a speaker. Returns whether the list of
  // its kind has to be drawn anew.
  function countSpeaker(rec, by) {
    var speakers = state.chatSpeakers[rec.lineKind];
    var entry = speakers[rec.who];
    if (by > 0) {
      var label = speakerLabel(rec, rec.lineKind);
      if (!entry) { speakers[rec.who] = { label: label, count: 1 }; return true; }
      entry.count++;
      // The names of the newest line.
      if (entry.label === label) { return false; }
      entry.label = label;
      return true;
    }
    if (!entry) { return false; }
    entry.count--;
    // The speaker that is chosen stays in its list without a line.
    if (entry.count > 0 || state.chatFilters[rec.lineKind].who === rec.who) { return false; }
    delete speakers[rec.who];
    return true;
  }

  function renderHidden() {
    var note = $('chat-hidden');
    var count = state.chatHidden;
    note.textContent = count === 0 ? '' : count + (count === 1 ? ' line is' : ' lines are') + ' hidden by the filters.';
    show(note, count > 0);
  }

  // The list of one kind: everyone, and who has lines of it, by name. Two
  // that would read the same are told apart by the start of their UUID.
  function renderSpeakers(kind) {
    var select = $('chat-filters').querySelector('select[data-kind="' + kind + '"]');
    var filter = state.chatFilters[kind];
    var speakers = state.chatSpeakers[kind];
    var keys = Object.keys(speakers);
    var times = {};
    keys.forEach(function (key) { times[speakers[key].label] = (times[speakers[key].label] || 0) + 1; });
    var entries = keys.map(function (key) {
      var label = speakers[key].label;
      if (times[label] > 1 && key.slice(0, 2) === 'u:') { label += ' · ' + key.slice(2, 10); }
      return { key: key, label: label };
    });
    entries.sort(function (a, b) { return a.label.localeCompare(b.label, undefined, { sensitivity: 'base' }) || (a.key < b.key ? -1 : 1); });
    clear(select);
    var everyone = el('option', null, 'everyone');
    everyone.value = '';
    select.appendChild(everyone);
    entries.forEach(function (entry) {
      var option = el('option', null, entry.label);
      option.value = entry.key;
      select.appendChild(option);
    });
    select.value = filter.who;
    select.disabled = !filter.on;
  }

  function renderFilters() {
    CHAT_KINDS.forEach(function (kind) {
      $('chat-filters').querySelector('input[data-kind="' + kind + '"]').checked = state.chatFilters[kind].on;
      renderSpeakers(kind);
    });
    renderHidden();
  }

  // The filters changed: every line is shown or hidden as they say now,
  // where it stands. Nothing is asked of the bot.
  function applyFilters() {
    var log = $('chat-log');
    var hidden = 0;
    state.chat.forEach(function (rec, i) {
      var node = log.children[i];
      if (!node) { return; }
      node.hidden = !shown(rec);
      if (node.hidden) { hidden++; }
    });
    state.chatHidden = hidden;
    renderHidden();
    if (state.tab === 'chat' && state.chatFollow) { scrollToEnd(log); }
  }

  function addChat(rec) {
    var log = $('chat-log');
    rec.lineKind = lineKind(rec);
    rec.who = speakerKey(rec, rec.lineKind);
    var lists = {};
    if (countSpeaker(rec, 1)) { lists[rec.lineKind] = true; }
    var node = chatNode(rec);
    var visible = shown(rec);
    node.hidden = !visible;
    if (!visible) { state.chatHidden++; }
    state.chat.push(rec);
    log.appendChild(node);
    while (state.chat.length > MAX_CHAT_LINES) {
      var gone = state.chat.shift();
      if (countSpeaker(gone, -1)) { lists[gone.lineKind] = true; }
      if (log.firstChild) {
        if (log.firstChild.hidden) { state.chatHidden--; }
        log.removeChild(log.firstChild);
      }
    }
    Object.keys(lists).forEach(renderSpeakers);
    renderHidden();
    // A line the filters hide moves nothing and marks nothing.
    if (!visible) { return; }
    if (state.tab === 'chat') {
      if (state.chatFollow) { scrollToEnd(log); }
      else if (!replaying) { show($('chat-new'), true); }
    } else if (!replaying) {
      show($('mark-chat'), true);
    }
  }

  function renderChat() {
    var log = $('chat-log');
    clear(log);
    state.chatSpeakers = freshSpeakers();
    state.chatHidden = 0;
    state.chat.forEach(function (rec) {
      countSpeaker(rec, 1);
      var node = chatNode(rec);
      node.hidden = !shown(rec);
      if (node.hidden) { state.chatHidden++; }
      log.appendChild(node);
    });
    // Who is chosen stays in the list while the page holds no line of it.
    CHAT_KINDS.forEach(function (kind) {
      var filter = state.chatFilters[kind];
      if (filter.who !== '' && !state.chatSpeakers[kind][filter.who]) {
        state.chatSpeakers[kind][filter.who] = { label: filter.label, count: 0 };
      }
    });
    renderFilters();
    show($('chat-new'), false);
  }

  function parseAvatars(text) {
    return listing(text).map(function (f) {
      return { id: f[0], distance: f[1], label: avatarLabel(f[3], f[4]) || (unknown(f[0]) ? 'Someone (hidden)' : f[0]) };
    });
  }

  function renderNearby(note) {
    var list = $('nearby-list');
    clear(list);
    (state.nearby || []).forEach(function (avatar) {
      var chip = el('li');
      chip.appendChild(document.createTextNode(avatar.label + ' '));
      chip.appendChild(el('span', 'more', unknown(avatar.distance) ? '' : avatar.distance + ' m'));
      list.appendChild(chip);
    });
    var text = note || (state.nearby && state.nearby.length === 0 ? 'Nobody within chat range.' : '');
    $('nearby-note').textContent = text;
    show($('nearby-note'), text !== '');
  }

  function nearbyAnswer(result) {
    if (result.ok) {
      state.nearby = parseAvatars(result.text);
      renderNearby('');
    } else {
      state.nearby = [];
      renderNearby(result.text);
    }
  }

  // The avatars within chat range. The page's own refreshes are marked as
  // such: they are not the operator's commands.
  function refreshNearby(own) {
    if (state.nearbyBusy || !$('login').hidden) { return; }
    state.nearbyBusy = true;
    run(['scan', 'avatars', 'chat'], own).then(function (result) {
      state.nearbyBusy = false;
      nearbyAnswer(result);
    });
  }

  function wireChat() {
    var log = $('chat-log');
    $('chat-filters').addEventListener('change', function (event) {
      var kind = event.target.getAttribute('data-kind');
      var filter = state.chatFilters[kind];
      if (!filter) { return; }
      if (event.target.type === 'checkbox') {
        filter.on = event.target.checked;
        keepChatFilters();
      } else {
        filter.who = event.target.value;
        var speakers = state.chatSpeakers[kind];
        filter.label = filter.who !== '' && speakers[filter.who] ? speakers[filter.who].label : '';
        // Who was chosen before and has no line left goes from the list.
        Object.keys(speakers).forEach(function (key) {
          if (speakers[key].count === 0 && key !== filter.who) { delete speakers[key]; }
        });
      }
      renderSpeakers(kind);
      applyFilters();
    });
    log.addEventListener('scroll', function () {
      if (state.tab !== 'chat') { return; }
      state.chatFollow = atEnd(log);
      if (state.chatFollow) { show($('chat-new'), false); }
    });
    $('chat-new').addEventListener('click', function () {
      state.chatFollow = true;
      scrollToEnd(log);
      show($('chat-new'), false);
    });
    $('chat-form').addEventListener('submit', function (event) {
      event.preventDefault();
      var input = $('chat-text');
      var text = input.value;
      if (text.trim() === '') { return; }
      act($('chat-button'), 'say', 'Say', ['say', text], true).then(function (result) {
        // The text stays in the box when it was not said.
        if (result && result.ok && input.value === text) { input.value = ''; }
        input.focus();
      });
    });
    $('nearby-refresh').addEventListener('click', function () {
      var button = $('nearby-refresh');
      if (button.disabled || state.nearbyBusy) { return; }
      state.nearbyBusy = true;
      button.disabled = true;
      button.classList.add('busy');
      // The operator asked: an ordinary command.
      run(['scan', 'avatars', 'chat'], false).then(function (result) {
        state.nearbyBusy = false;
        button.disabled = false;
        button.classList.remove('busy');
        nearbyAnswer(result);
      });
    });
  }

  // -------------------------------------------------------------------- IM

  // The conversation a message belongs to: an avatar's, or the grid's for
  // what carries no avatar's UUID. The instant messages of objects are
  // lines of the Local chat tab and never get here.
  function conversationOf(rec) {
    return rec.avatarId ? { key: 'a:' + rec.avatarId, kind: 'avatar', id: rec.avatarId } : { key: 'grid', kind: 'grid', id: '' };
  }

  function ensureConversation(key, kind, id) {
    var conv = state.convs[key];
    if (!conv) {
      // `past` holds the teleport offers and requests that stopped waiting
      // since the page was loaded; `asked` says a request made it.
      conv = { key: key, kind: kind, id: id, name: '', display: '', messages: [], unread: 0, draft: '', last: 0, opened: 0, past: [], asked: false };
      state.convs[key] = conv;
    }
    return conv;
  }

  function conversationTitle(conv) {
    if (conv.kind === 'grid') { return 'The grid'; }
    if (conv.kind === 'name') { return conv.name; }
    return avatarLabel(conv.name, conv.display) || conv.id;
  }

  function sentKind(kind) { return kind === 'im_out' || kind === 'im_auto'; }

  function addIm(rec) {
    var where = conversationOf(rec);
    var conv = ensureConversation(where.key, where.kind, where.id);
    if (conv.kind === 'avatar') {
      if (rec.avatarName) { conv.name = rec.avatarName; }
      if (rec.displayName) { conv.display = rec.displayName; }
    }
    conv.messages.push(rec);
    conv.last = Math.max(conv.last, rec.time);
    var looking = state.tab === 'im' && state.conv === conv.key && document.visibilityState === 'visible';
    if (!sentKind(rec.kind) && !replaying && !looking) { conv.unread++; }
    // A first message sent by name, whose answer did not say whom it went
    // to: this is where it went.
    var pending = state.pendingSent;
    if (pending && rec.kind === 'im_out' && conv.kind === 'avatar' && rec.text === pending.text) {
      state.pendingSent = null;
      merge(pending.key, conv.key);
    }
    renderConversations();
    if (state.conv === conv.key) { appendMessage(rec, true); }
  }

  // The messages are gone: the bot sends what it kept anew. Conversations
  // the operator opened stay, empty.
  function dropMessages() {
    // What is being typed stays where it is.
    if (state.conv && state.convs[state.conv]) { state.convs[state.conv].draft = $('im-text').value; }
    state.chat = [];
    renderChat();
    state.money = [];
    renderTransactions();
    Object.keys(state.convs).forEach(function (key) {
      var conv = state.convs[key];
      conv.messages = [];
      conv.unread = 0;
      conv.last = 0;
      if (!conv.opened && !conv.asked && state.conv !== key) { delete state.convs[key]; }
    });
    renderConversations();
    renderConversation();
    var groups = groupsState();
    saveGroupDrafts();
    Object.keys(groups.known).forEach(function (id) {
      var group = groups.known[id];
      group.messages = [];
      group.unread = 0;
      group.last = 0;
    });
    renderGroupList();
    renderGroupView();
  }

  function seen(key) {
    var conv = key ? state.convs[key] : null;
    if (conv && state.tab === 'im') { conv.unread = 0; }
  }

  function renderConversations() {
    var list = $('im-conversations');
    clear(list);
    var convs = Object.keys(state.convs).map(function (key) { return state.convs[key]; });
    // Those of which a request waits come first; then by the newest of
    // what each holds, a message or a waiting request.
    var asking = {};
    var newest = {};
    requestsOn('im').forEach(function (request) {
      var key = 'a:' + request.id;
      asking[key] = true;
      newest[key] = Math.max(newest[key] || 0, request.time);
    });
    var when = function (conv) { return Math.max(conv.last || conv.opened || 0, newest[conv.key] || 0); };
    convs.sort(function (a, b) {
      var first = (asking[b.key] ? 1 : 0) - (asking[a.key] ? 1 : 0);
      return first !== 0 ? first : when(b) - when(a);
    });
    var unread = 0;
    var asks = 0;
    convs.forEach(function (conv) {
      unread += conv.unread;
      var item = el('li', conv.key === state.conv ? 'current' : null);
      item.appendChild(el('span', 'label', conversationTitle(conv)));
      if (asking[conv.key]) {
        asks++;
        var ask = el('span', 'count ask', '!');
        ask.title = 'A request waits';
        item.appendChild(ask);
      }
      if (conv.unread > 0) { item.appendChild(el('span', 'count', String(conv.unread))); }
      item.addEventListener('click', function () { choose(conv.key); });
      list.appendChild(item);
    });
    if (convs.length === 0) { list.appendChild(el('li', 'more', 'None yet.')); }
    show($('mark-im'), unread > 0 || asks > 0);
  }

  function messageNode(rec) {
    var sent = sentKind(rec.kind);
    var node = el('div', 'msg' + (sent ? ' sent' : ''));
    var bubble = el('div', 'bubble');
    var tags = [timeLabel(rec.time)];
    if (rec.kind === 'im_auto') { tags.push('sent by the bot itself'); }
    if (rec.offline) { tags.push('stored while offline'); }
    var tag = el('span', 'tag', tags.join(' · '));
    tag.title = new Date(rec.time * 1000).toLocaleString();
    bubble.appendChild(tag);
    bubble.appendChild(document.createTextNode(rec.text));
    node.appendChild(bubble);
    return node;
  }

  function appendMessage(rec, follow) {
    var log = $('im-log');
    var end = atEnd(log);
    log.appendChild(messageNode(rec));
    if (follow && (end || sentKind(rec.kind))) { scrollToEnd(log); }
  }

  function renderConversation() {
    var conv = state.conv ? state.convs[state.conv] : null;
    var log = $('im-log');
    clear(log);
    $('im-title').textContent = conv ? conversationTitle(conv) : 'No conversation chosen';
    renderImPay();
    renderImButtons();
    renderImRequests();
    var canAnswer = !!conv && (conv.kind === 'avatar' || conv.kind === 'name');
    show($('im-form'), canAnswer);
    show($('im-readonly'), !!conv && !canAnswer);
    show($('im-close'), !!conv && conv.messages.length === 0 && !conv.asked);
    if (!conv) { requestsState().logShown = ''; return; }
    fillImLog(conv);
    $('im-text').value = conv.draft;
    scrollToEnd(log);
  }

  // The conversation's messages and, where their time puts them, the
  // lines of its teleport offers and requests to be teleported: those
  // that wait, with their buttons, and those that stopped waiting since
  // the page was loaded, without.
  function fillImLog(conv) {
    var log = $('im-log');
    clear(log);
    var entries = conv.messages.map(function (rec, at) {
      return { time: rec.time, at: at, node: function () { return messageNode(rec); } };
    });
    var lines = conversationLines(conv);
    lines.forEach(function (line, at) {
      entries.push({ time: line.request.time, at: conv.messages.length + at, node: function () { return lineNode(line); } });
    });
    // A message and a line of one second stay in the order they came in.
    entries.sort(function (a, b) { return a.time - b.time || a.at - b.at; });
    entries.forEach(function (entry) { log.appendChild(entry.node()); });
    requestsState().logShown = linesShown(conv, lines);
  }

  function choose(key) {
    var before = state.conv ? state.convs[state.conv] : null;
    if (before) { before.draft = $('im-text').value; }
    state.conv = key;
    seen(key);
    renderConversations();
    renderConversation();
    if (key && state.tab === 'im') { $('im-text').focus(); }
  }

  // Moves what the operator typed in one conversation into another, which
  // is the avatar's the first turned out to be.
  function merge(fromKey, toKey) {
    var from = state.convs[fromKey];
    if (!from || fromKey === toKey) { return; }
    var to = state.convs[toKey];
    if (!to) { return; }
    to.opened = to.opened || from.opened;
    if (state.conv === fromKey) {
      to.draft = $('im-text').value;
      state.conv = toKey;
    }
    delete state.convs[fromKey];
    seen(toKey);
    renderConversations();
    renderConversation();
  }

  function openAvatar(id, name, display) {
    id = id.toLowerCase();
    var conv = ensureConversation('a:' + id, 'avatar', id);
    if (name && !conv.name) { conv.name = name; }
    if (display && !conv.display) { conv.display = display; }
    conv.opened = conv.opened || Date.now() / 1000;
    choose(conv.key);
  }

  // A name as the bot compares names: `first.last` and one word alike.
  function plainName(name) {
    var words = name.trim().toLowerCase().replace(/\./g, ' ').split(/\s+/);
    if (words.length === 1) { words.push('resident'); }
    return words.join(' ');
  }

  function openByName(typed) {
    typed = typed.trim();
    if (typed === '') { return; }
    if (UUID.test(typed)) { openAvatar(typed, '', ''); return; }
    // Someone the page already knows by that name.
    var wanted = plainName(typed);
    var known = Object.keys(state.convs).filter(function (key) {
      var conv = state.convs[key];
      return conv.kind === 'avatar' && conv.name !== '' && plainName(conv.name) === wanted;
    });
    if (known.length === 1) { choose(known[0]); return; }
    var conv = ensureConversation('n:' + wanted, 'name', '');
    conv.name = typed;
    conv.opened = conv.opened || Date.now() / 1000;
    choose(conv.key);
  }

  function sendIm() {
    var conv = state.conv ? state.convs[state.conv] : null;
    var input = $('im-text');
    var text = input.value;
    if (!conv || text.trim() === '') { return; }
    var byName = conv.kind === 'name';
    var key = conv.key;
    act($('im-button'), 'im', 'Message to ' + conversationTitle(conv), ['im', byName ? conv.name : conv.id, text], true).then(function (result) {
      if (!result || !result.ok) { input.focus(); return; }
      if (state.conv === key && input.value === text) { input.value = ''; }
      if (state.convs[key]) { state.convs[key].draft = ''; }
      if (byName) {
        // The answer names whom it went to: `sent to Jane Doe <uuid>`.
        var found = /^sent to (.*?)\s*<([0-9a-fA-F-]{36})>\s*$/.exec(result.text) || /^sent to()\s*([0-9a-fA-F-]{36})\s*$/.exec(result.text);
        if (found && UUID.test(found[2])) {
          var id = found[2].toLowerCase();
          var to = ensureConversation('a:' + id, 'avatar', id);
          if (found[1] && !to.name) { to.name = found[1]; }
          merge(key, to.key);
        } else {
          state.pendingSent = { key: key, text: text };
        }
      }
      input.focus();
    });
  }

  function friendNode(friend, onClick) {
    var item = el('li');
    var dot = el('span', 'dot' + (friend.status === 'online' ? ' online' : friend.status === 'offline' ? '' : ' unknown'));
    item.appendChild(dot);
    item.appendChild(el('span', 'label', friend.label));
    item.appendChild(el('span', 'more', friend.status === '?' ? 'not shown' : friend.status));
    item.addEventListener('click', onClick);
    return item;
  }

  // The friends, on the IM tab and as payees on the Money tab.
  function renderFriends(note) {
    var list = $('im-friends');
    var payees = $('money-friends');
    clear(list);
    clear(payees);
    (state.friends || []).forEach(function (friend) {
      list.appendChild(friendNode(friend, function () { openAvatar(friend.id, friend.name, friend.display); }));
      payees.appendChild(friendNode(friend, function () { choosePayee(friend.label, friend.id, friend.id); }));
    });
    var none = state.friends && state.friends.length === 0 ? 'No friends.' : '';
    var text = note || none;
    $('friends-note').textContent = text;
    show($('friends-note'), text !== '');
    var moneyText = note ? 'The friend list could not be read: ' + note : none;
    var moneyNote = $('money-friends-note');
    moneyNote.textContent = moneyText;
    moneyNote.classList.toggle('error', !!note);
    show(moneyNote, moneyText !== '');
    renderInviteFriends();
    if (recipient) { renderGiveFriends(); }
    renderImButtons();
  }

  function friendsAnswer(result) {
    if (result.ok) {
      // UUID, status, name, display name; in the bot's order, online first.
      state.friends = listing(result.text).map(function (f) {
        var name = unknown(f[2]) ? '' : f[2], display = unknown(f[3]) ? '' : f[3];
        return { id: f[0], status: f[1], name: name, display: display, label: avatarLabel(name, display) || f[0] };
      });
      renderFriends('');
    } else {
      state.friends = [];
      renderFriends(result.text);
    }
  }

  function refreshFriends(own) {
    if (state.friendsBusy || !$('login').hidden) { return; }
    state.friendsBusy = true;
    run(['friends'], own).then(function (result) {
      state.friendsBusy = false;
      friendsAnswer(result);
    });
  }

  function wireIm() {
    $('im-open-form').addEventListener('submit', function (event) {
      event.preventDefault();
      var input = $('im-open-name');
      openByName(input.value);
      input.value = '';
    });
    $('im-form').addEventListener('submit', function (event) {
      event.preventDefault();
      sendIm();
    });
    $('im-close').addEventListener('click', function () {
      var key = state.conv;
      if (key && state.convs[key] && state.convs[key].messages.length === 0 && !state.convs[key].asked) { delete state.convs[key]; }
      state.conv = null;
      $('im-text').value = '';
      renderConversations();
      renderConversation();
    });
    $('friends-refresh').addEventListener('click', function () {
      var button = $('friends-refresh');
      if (button.disabled || state.friendsBusy) { return; }
      state.friendsBusy = true;
      button.disabled = true;
      button.classList.add('busy');
      run(['friends'], false).then(function (result) {
        state.friendsBusy = false;
        button.disabled = false;
        button.classList.remove('busy');
        friendsAnswer(result);
      });
    });
    // Coming back to the window is looking at the conversation that is shown.
    document.addEventListener('visibilitychange', function () {
      if (document.visibilityState === 'visible' && state.tab === 'im' && state.conv) {
        seen(state.conv);
        renderConversations();
      }
    });
    // Ask the avatar of the conversation for a teleport, or offer it
    // friendship: each a command with its UUID and without a message.
    $('im-tp').addEventListener('click', function () {
      var conv = state.conv ? state.convs[state.conv] : null;
      if (!conv || conv.kind !== 'avatar') { return; }
      act($('im-tp'), 'im-tp', 'Teleport request to ' + conversationTitle(conv), ['requesttp', conv.id], false);
    });
    $('im-friend').addEventListener('click', function () {
      var conv = state.conv ? state.convs[state.conv] : null;
      if (!conv || conv.kind !== 'avatar') { return; }
      act($('im-friend'), 'im-friend', 'Friendship offer to ' + conversationTitle(conv), ['addfriend', conv.id], false);
    });
    // Give in an avatar's conversation: the Inventory tab in its giving
    // mode, with that avatar as the recipient by its UUID and nothing sent.
    $('im-give').addEventListener('click', function () {
      var conv = state.conv ? state.convs[state.conv] : null;
      if (!conv || conv.kind !== 'avatar') { return; }
      startGiving(conv.id, conversationTitle(conv));
    });
    // Pay in an avatar's conversation: the Money tab, with that avatar as
    // the payee by its UUID and nothing sent.
    $('im-pay').addEventListener('click', function () {
      var conv = state.conv ? state.convs[state.conv] : null;
      if (!conv || conv.kind !== 'avatar' || !canPay()) { return; }
      choosePayee(conversationTitle(conv), conv.id, conv.id);
      var amount = $('pay-amount');
      amount.value = '';
      amount.classList.remove('bad');
      state.focusAmount = true;
      window.location.hash = '#money';
    });
  }

  // -------------------------------------------------- requests that wait

  // What waits for an answer besides invitations and dialogs: the lines
  // of `perms waiting`. `acting` holds the command of a row that is under
  // way or its error; `outcomes` what became of a request this page
  // answered; `known` the requests of the list before. All three go by a
  // request's key, its number and the time it arrived: a bot that was
  // started anew counts from 1 again.
  function freshRequests() {
    return { list: null, error: '', busy: false, again: false, acting: {}, outcomes: {}, known: {}, logShown: '' };
  }

  function requestsState() {
    if (!state.requests) { state.requests = freshRequests(); }
    return state.requests;
  }

  // A request as a line of `perms waiting` gives it: number, time, kinds,
  // `avatar` or `object`, the sender's UUID and name, then of an object's
  // owner what it is, its UUID and its name, the type of what is offered
  // or the experience's UUID, and the message or the name.
  function requestOf(f) {
    return {
      number: f[0] || '',
      key: (f[0] || '') + '@' + (f[1] || ''),
      time: parseInt(f[1], 10) || 0,
      kinds: (f[2] || '').split(',').filter(function (kind) { return kind !== ''; }),
      sender: f[3] || '',
      id: (f[4] || '').toLowerCase(),
      name: f[5] || '',
      ownerSort: f[6] || '',
      ownerId: f[7] || '',
      ownerName: f[8] || '',
      detail: f[9] || '',
      text: f[10] || ''
    };
  }

  var SCRIPT_KINDS = ['anim', 'attach', 'controls', 'camera', 'experience'];

  // The tab a request is shown on: what an avatar offers or asks in its
  // conversation, what an object offers above the inventory, what a
  // script asks among the dialogs.
  function placeOf(request) {
    var kind = request.kinds[0] || '';
    if (SCRIPT_KINDS.indexOf(kind) >= 0) { return 'dialogs'; }
    if (kind === 'inventory' && request.sender === 'object') { return 'inventory'; }
    if (request.sender === 'avatar' && ['tp', 'tprequest', 'friend', 'inventory'].indexOf(kind) >= 0) { return 'im'; }
    return '';
  }

  function requestsOn(place) {
    return (requestsState().list || []).filter(function (request) { return placeOf(request) === place; });
  }

  // A teleport offer and a request to be teleported are lines among the
  // messages of their conversation, as a viewer shows them.
  function isLine(request) {
    return placeOf(request) === 'im' && (request.kinds[0] === 'tp' || request.kinds[0] === 'tprequest');
  }

  function loadRequests() {
    var requests = requestsState();
    requests.busy = true;
    return run(['perms', 'waiting'], true).then(function (result) {
      if (state.requests !== requests) { return; }
      requests.busy = false;
      if (result.ok) {
        requests.error = '';
        settleRequests(listing(result.text).map(requestOf));
      } else {
        requests.error = result.text;
      }
      renderRequests();
      if (requests.again) {
        requests.again = false;
        refreshRequests();
      }
    });
  }

  // Asks for the waiting requests, always as the page's own. While they
  // are being asked for, another ask is made once they are answered.
  function refreshRequests() {
    if (!$('login').hidden) { return; }
    var requests = requestsState();
    if (requests.busy) { requests.again = true; return; }
    loadRequests();
  }

  // Takes a new list in: an avatar of whom something waits has a
  // conversation; a teleport offer or request that stopped waiting stays
  // in its conversation as a line; what the page keeps for a row goes
  // with the row.
  function settleRequests(list) {
    var requests = requestsState();
    var waiting = {};
    list.forEach(function (request) { waiting[request.key] = request; });
    list.forEach(function (request) {
      if (placeOf(request) !== 'im') { return; }
      var conv = ensureConversation('a:' + request.id, 'avatar', request.id);
      if (!conv.name && !unknown(request.name)) { conv.name = request.name; }
      conv.asked = true;
    });
    Object.keys(requests.known).forEach(function (key) {
      var was = requests.known[key];
      if (waiting[key] || !isLine(was)) { return; }
      var conv = state.convs['a:' + was.id];
      if (conv && !conv.past.some(function (past) { return past.key === key; })) { conv.past.push(was); }
    });
    // One that waits again, as after an acceptance that failed, is no
    // line of the past.
    Object.keys(state.convs).forEach(function (key) {
      var conv = state.convs[key];
      conv.past = conv.past.filter(function (past) { return !waiting[past.key]; });
    });
    Object.keys(requests.acting).forEach(function (key) {
      var acting = requests.acting[key];
      if (waiting[key] || acting.kind === 'wait') { return; }
      if (acting.kind === 'error') { notify('request:' + key, acting.what, acting.text, true); }
      delete requests.acting[key];
    });
    requests.known = waiting;
    requests.list = list;
  }

  // Accept or Decline of a request's row: the command with the first of
  // the request's kinds and its number. The row says that it is under
  // way, then shows its error; the requests are asked for again.
  function answerRequest(request, verb) {
    var requests = requestsState();
    var key = request.key;
    var now = requests.acting[key];
    if (now && now.kind === 'wait') { return; }
    var what = (verb === 'accept' ? 'Accept: ' : 'Decline: ') + requestTitle(request);
    dismiss('request:' + key);
    requests.acting[key] = { kind: 'wait', text: verb === 'accept' ? acceptingText(request) : 'Declining…', what: what };
    renderRequests();
    run([verb, request.kinds[0], '#' + request.number], false).then(function (result) {
      if (state.requests !== requests) { return; }
      if (result.ok) {
        delete requests.acting[key];
        requests.outcomes[key] = verb === 'accept' ? 'accepted' : 'declined';
        notify('request:' + key, what, result.text || 'done', false);
        // A new friend is in the friend list without a press of its button.
        if (verb === 'accept' && request.kinds[0] === 'friend') { refreshFriends(true); }
      } else {
        requests.acting[key] = { kind: 'error', text: result.text, what: what };
      }
      renderRequests();
      refreshRequests();
    });
  }

  function acceptingText(request) {
    var kind = request.kinds[0];
    if (kind === 'tp') { return 'Teleporting…'; }
    if (kind === 'tprequest') { return 'Offering a teleport…'; }
    return 'Accepting…';
  }

  function senderLabel(request) {
    return unknown(request.name) ? (unknown(request.id) ? 'someone unknown' : request.id) : request.name;
  }

  // What a request is, in a few words, for a message of the page.
  function requestTitle(request) {
    var kind = request.kinds[0];
    var from = senderLabel(request);
    if (kind === 'tp') { return 'teleport offer of ' + from; }
    if (kind === 'tprequest') { return 'request of ' + from + ' to be teleported'; }
    if (kind === 'friend') { return 'friendship offer of ' + from; }
    if (kind === 'inventory') { return offeredLabel(request) + ' offered by ' + from; }
    return 'request ' + request.number + ' of ' + from;
  }

  // What an inventory offer offers: `notecard Rules`.
  function offeredLabel(request) {
    return ((request.detail || 'item') + ' ' + request.text).trim();
  }

  // The owner of an object: by name, by UUID where the list gives no
  // name, as a group, and marked where the simulator did not confirm it.
  function ownerLabel(request) {
    if (request.ownerSort === 'group') { return 'a group'; }
    var name = unknown(request.ownerName) ? (unknown(request.ownerId) ? '' : request.ownerId) : request.ownerName;
    if (name === '') { return 'an unknown owner'; }
    return request.ownerSort === 'avatar' ? name : name + ' (not confirmed)';
  }

  // Accept and Decline, off while a command of the row is under way, and
  // below them what the command says.
  function requestActs(request, into) {
    var requests = requestsState();
    var acting = requests.acting[request.key];
    var busy = !!acting && acting.kind === 'wait';
    var acts = el('div', 'acts');
    [['Accept', 'accept'], ['Decline', 'decline']].forEach(function (pair) {
      var button = rowButton(pair[0], function () { answerRequest(request, pair[1]); });
      button.disabled = busy;
      acts.appendChild(button);
    });
    into.appendChild(acts);
    if (acting) {
      var result = el('p', 'result ' + acting.kind, acting.text);
      result.setAttribute('role', acting.kind === 'error' ? 'alert' : 'status');
      into.appendChild(result);
    }
  }

  // A row above a conversation's messages or above the inventory: what
  // is offered, by whom or with what message, when, and the two buttons.
  function requestRow(request, title, more) {
    var row = el('li', 'request');
    var who = el('div', 'who');
    who.appendChild(el('div', 'title', title));
    if (request.kinds[0] === 'friend' && request.text !== '') { who.appendChild(el('div', 'said', request.text)); }
    var when = el('div', 'more', more.concat([timeLabel(request.time)]).join(' · '));
    when.title = new Date(request.time * 1000).toLocaleString();
    who.appendChild(when);
    row.appendChild(who);
    requestActs(request, row);
    return row;
  }

  // The teleport offers and requests to be teleported of a conversation:
  // those that wait and those that stopped waiting since the page was
  // loaded, each with what became of it.
  function conversationLines(conv) {
    if (conv.kind !== 'avatar') { return []; }
    var requests = requestsState();
    var lines = requestsOn('im').filter(function (request) {
      return isLine(request) && request.id === conv.id;
    }).map(function (request) { return { request: request, outcome: '' }; });
    conv.past.forEach(function (request) {
      var acting = requests.acting[request.key];
      var outcome = requests.outcomes[request.key] || (acting && acting.kind === 'wait' ? 'wait' : 'gone');
      lines.push({ request: request, outcome: outcome });
    });
    return lines;
  }

  // What the lines of a conversation show, to tell whether they changed.
  function linesShown(conv, lines) {
    var requests = requestsState();
    return conv.key + '|' + lines.map(function (line) {
      var acting = requests.acting[line.request.key];
      return line.request.key + ':' + line.outcome + ':' + (acting ? acting.kind + acting.text : '');
    }).join('|');
  }

  // A teleport offer or a request to be teleported as a line of its
  // conversation, set apart from the messages.
  function lineNode(line) {
    var request = line.request;
    var past = line.outcome !== '';
    var node = el('div', 'msg ask' + (past ? ' past' : ''));
    var bubble = el('div', 'bubble');
    var tag = el('span', 'tag', timeLabel(request.time));
    tag.title = new Date(request.time * 1000).toLocaleString();
    bubble.appendChild(tag);
    var offer = request.kinds[0] === 'tp';
    bubble.appendChild(el('div', 'what', senderLabel(request) + (offer ? ' offers a teleport.' : ' asks to be teleported to the avatar.')));
    if (request.text !== '') { bubble.appendChild(el('div', 'said', request.text)); }
    if (!past) {
      requestActs(request, bubble);
    } else {
      var what = offer ? 'The offer' : 'The request';
      var said = line.outcome === 'accepted' ? what + ' was accepted.'
        : line.outcome === 'declined' ? what + ' was declined.'
        : line.outcome === 'wait' ? requestsState().acting[request.key].text
        : what + ' no longer waits.';
      bubble.appendChild(el('div', 'outcome', said));
    }
    node.appendChild(bubble);
    return node;
  }

  // The rows above the messages of the conversation shown: its friendship
  // offers and inventory offers, oldest first; and the error of the list
  // in their place.
  function renderImRequests() {
    var requests = requestsState();
    var conv = state.conv ? state.convs[state.conv] : null;
    var list = $('im-requests');
    clear(list);
    var error = $('im-requests-error');
    var failed = requests.error !== '' && !!conv && conv.kind === 'avatar';
    error.textContent = failed ? 'The waiting requests could not be read: ' + requests.error : '';
    show(error, failed);
    var rows = !conv || conv.kind !== 'avatar' || failed ? [] : requestsOn('im').filter(function (request) {
      return !isLine(request) && request.id === conv.id;
    });
    rows.forEach(function (request) {
      var title = request.kinds[0] === 'friend' ? 'Offers friendship' : 'Offers the ' + offeredLabel(request);
      list.appendChild(requestRow(request, title, []));
    });
    show(list, rows.length > 0);
  }

  // The offers of objects, above the tree and above the attached view.
  function renderInventoryOffers() {
    var requests = requestsState();
    var offers = requests.error !== '' ? [] : requestsOn('inventory');
    var list = $('inventory-offers');
    clear(list);
    offers.forEach(function (request) {
      list.appendChild(requestRow(request, offeredLabel(request), ['offered by the object ' + senderLabel(request) + ' of ' + ownerLabel(request)]));
    });
    show($('inventory-offers-box'), offers.length > 0);
    var error = $('inventory-offers-error');
    error.textContent = requests.error !== '' ? 'The waiting offers could not be read: ' + requests.error : '';
    show(error, requests.error !== '');
    show($('mark-inventory'), requestsOn('inventory').length > 0);
  }

  // What a script asks for, in words: a phrase for each kind, or the
  // experience by its name, by its UUID where the list gives no name.
  function askedText(request) {
    if (request.kinds[0] === 'experience') {
      return 'The avatar is asked to take part in the experience ' + (unknown(request.text) ? request.detail : request.text) + '.';
    }
    var phrases = {
      anim: 'to animate the avatar',
      attach: 'to attach its object to the avatar',
      controls: 'to take the avatar\'s controls',
      camera: 'to track or control the camera'
    };
    var wants = request.kinds.map(function (kind) { return phrases[kind] || kind; });
    var last = wants.pop();
    return 'The script wants ' + (wants.length > 0 ? wants.join(', ') + ' and ' : '') + last + '.';
  }

  // The permission requests and experience requests, above the dialogs
  // that wait, the one with the highest number on top.
  function renderDialogRequests() {
    var requests = requestsState();
    var list = $('dialogs-requests');
    clear(list);
    var rows = requests.error !== '' ? [] : requestsOn('dialogs');
    rows.slice().reverse().forEach(function (request) {
      var row = el('li', 'request');
      row.appendChild(el('div', 'title', '#' + request.number + ' ' + senderLabel(request)));
      var more = el('div', 'more', 'owned by ' + ownerLabel(request) + ' · ' + timeLabel(request.time));
      more.title = new Date(request.time * 1000).toLocaleString();
      row.appendChild(more);
      row.appendChild(el('div', 'text', askedText(request)));
      requestActs(request, row);
      list.appendChild(row);
    });
    var error = $('dialogs-requests-error');
    error.textContent = requests.error !== '' ? 'The waiting requests could not be read: ' + requests.error : '';
    show(error, requests.error !== '');
  }

  // Shows the waiting requests where each belongs, and the marks.
  function renderRequests() {
    renderConversations();
    renderImRequests();
    var conv = state.conv ? state.convs[state.conv] : null;
    show($('im-close'), !!conv && conv.messages.length === 0 && !conv.asked);
    // The log is drawn again only when its lines changed, and stays
    // where the operator reads it unless that is its end.
    if (conv) {
      var lines = conversationLines(conv);
      if (linesShown(conv, lines) !== requestsState().logShown) {
        var log = $('im-log');
        var end = atEnd(log);
        var top = log.scrollTop;
        fillImLog(conv);
        if (end) { scrollToEnd(log); } else { log.scrollTop = top; }
      }
    }
    renderInventoryOffers();
    renderDialogs();
  }

  // ---------------------------------------------------------------- groups

  function freshGroups() {
    return {
      asked: false,           // the tab was shown: the lists were asked for
      list: null,             // the answer of `group list`: [{id, name, flags}]
      listError: '',
      invites: null,          // the answer of `group invitations`
      invitesError: '',
      busy: false,            // the two are being asked for
      again: false,           // and are to be asked for once more after
      known: {},              // by UUID: the groups the page has anything of
      chosen: null,           // the UUID of the group shown
      follow: true,           // the group's view is at its end
      answering: {}           // invitations being answered, by group UUID: {text, kind}
    };
  }

  function groupsState() {
    if (!state.groups) { state.groups = freshGroups(); }
    return state.groups;
  }

  function ensureGroup(id) {
    var groups = groupsState();
    var group = groups.known[id];
    if (!group) {
      group = {
        id: id, name: '', messages: [], unread: 0, last: 0, draft: '',
        info: null,           // {busy, error, lines}
        invite: null          // the Invite form: {text, chosen, result}
      };
      groups.known[id] = group;
    }
    return group;
  }

  function listedGroup(id) {
    var list = groupsState().list;
    if (!list) { return null; }
    for (var i = 0; i < list.length; i++) { if (list[i].id === id) { return list[i]; } }
    return null;
  }

  function groupName(id) {
    var listed = listedGroup(id);
    if (listed && listed.name) { return listed.name; }
    var group = groupsState().known[id];
    return group && group.name ? group.name : id;
  }

  function connected() {
    return !!state.status && state.status.connected === 'yes';
  }

  // A group message as the event stream gives it.
  function groupRecord(f) {
    return {
      time: parseInt(f[0], 10) || 0,
      kind: f[1] || '',
      groupId: (f[2] || '').toLowerCase(),
      groupName: f[3] || '',
      avatarId: (f[4] || '').toLowerCase(),
      avatarName: f[5] || '',
      displayName: f[6] || '',
      subject: f[7] || '',
      attachment: f[8] || '',
      offline: f[9] === '1',
      text: f[10] || ''
    };
  }

  function lookingAtGroup(id) {
    return state.tab === 'groups' && groupsState().chosen === id && document.visibilityState === 'visible';
  }

  function addGroupMessage(rec) {
    if (!rec.groupId) { return; }
    var group = ensureGroup(rec.groupId);
    if (rec.groupName && !unknown(rec.groupName)) { group.name = rec.groupName; }
    group.messages.push(rec);
    while (group.messages.length > MAX_CHAT_LINES) { group.messages.shift(); }
    group.last = Math.max(group.last, rec.time);
    if (rec.kind !== 'chat_out' && !replaying && !lookingAtGroup(group.id)) { group.unread++; }
    renderGroupList();
    if (groupsState().chosen !== group.id) { return; }
    var log = $('group-log');
    log.appendChild(groupMessageNode(rec));
    while (log.childNodes.length > MAX_CHAT_LINES) { log.removeChild(log.firstChild); }
    if (state.tab !== 'groups') { return; }
    if (groupsState().follow || rec.kind === 'chat_out') { scrollToEnd(log); }
    else if (!replaying) { show($('group-new'), true); }
  }

  // Who wrote a group message: as the Local chat tab names a speaker.
  function groupSpeaker(rec) {
    return speaker({ objectName: '', objectId: '', avatarId: rec.avatarId, avatarName: rec.avatarName, displayName: rec.displayName });
  }

  function groupMessageNode(rec) {
    if (rec.kind === 'notice') {
      var node = el('div', 'gnotice');
      var head = el('div', 'head');
      head.appendChild(el('span', 'badge', 'Notice'));
      head.appendChild(timeNode(rec.time));
      head.appendChild(el('span', 'from', groupSpeaker(rec)));
      if (rec.offline) { head.appendChild(el('span', 'stored', 'stored while offline')); }
      node.appendChild(head);
      node.appendChild(el('div', 'subject', rec.subject || '(no subject)'));
      if (rec.text !== '') { node.appendChild(el('div', 'body', rec.text)); }
      if (rec.attachment !== '') {
        var attached = el('div', 'attachment');
        attached.appendChild(document.createTextNode('Attached: '));
        attached.appendChild(el('span', 'item', rec.attachment));
        attached.appendChild(document.createTextNode(' (cannot be taken from the page)'));
        node.appendChild(attached);
      }
      return node;
    }
    var own = rec.kind === 'chat_out';
    var line = el('div', 'line' + (own ? ' own' : '') + (rec.kind !== 'chat' && !own ? ' other' : ''));
    line.appendChild(timeNode(rec.time));
    if (own) {
      line.appendChild(el('span', 'you', 'you'));
      line.appendChild(document.createTextNode(rec.text));
    } else {
      var how = rec.kind === 'chat' ? '' : ' [' + rec.kind + ']';
      line.appendChild(document.createTextNode(groupSpeaker(rec) + how + ': ' + rec.text));
    }
    if (rec.offline) { line.appendChild(el('span', 'stored', 'stored while offline')); }
    return line;
  }

  // The groups the list shows: the avatar's in the order of the answer,
  // then those the page has messages of, newest first.
  function shownGroups() {
    var groups = groupsState();
    var out = [];
    var seenIds = {};
    (groups.list || []).forEach(function (listed) {
      seenIds[listed.id] = true;
      out.push({ id: listed.id, listed: listed });
    });
    var others = Object.keys(groups.known).filter(function (id) {
      return !seenIds[id] && (groups.known[id].messages.length > 0 || groups.chosen === id);
    }).map(function (id) { return groups.known[id]; });
    others.sort(function (a, b) { return b.last - a.last; });
    others.forEach(function (group) { out.push({ id: group.id, listed: null }); });
    return out;
  }

  function groupsMark() {
    var groups = groupsState();
    var unread = 0;
    Object.keys(groups.known).forEach(function (id) { unread += groups.known[id].unread; });
    var waiting = !!groups.invites && groups.invites.length > 0;
    var mark = $('mark-groups');
    mark.title = waiting && unread > 0 ? 'An invitation waits; new messages' : waiting ? 'An invitation waits' : 'New messages';
    show(mark, waiting || unread > 0);
  }

  function renderGroupList() {
    var groups = groupsState();
    var list = $('groups-list');
    clear(list);
    var note = '';
    var isError = false;
    if (!connected() && state.status) { note = 'The avatar is not connected.'; }
    else if (groups.listError) { note = groups.listError; isError = true; }
    else if (groups.list && groups.list.length === 0) { note = 'The avatar is in no group.'; }
    else if (!groups.list && groups.busy) { note = 'Asking for the groups…'; }
    var noteNode = $('groups-note');
    noteNode.textContent = note;
    noteNode.classList.toggle('error', isError);
    show(noteNode, note !== '');
    shownGroups().forEach(function (entry) {
      var group = groups.known[entry.id];
      var item = el('li', (entry.id === groups.chosen ? 'current' : '') + (entry.listed ? '' : ' gone'));
      item.appendChild(el('span', 'label', groupName(entry.id)));
      if (entry.listed && entry.listed.flags.indexOf('active') >= 0) { item.appendChild(el('span', 'active', 'active')); }
      if (!entry.listed && groups.list) { item.appendChild(el('span', 'more', 'not a member')); }
      if (group && group.unread > 0) { item.appendChild(el('span', 'count', String(group.unread))); }
      item.tabIndex = 0;
      item.setAttribute('role', 'button');
      item.addEventListener('click', function () { chooseGroup(entry.id); });
      item.addEventListener('keydown', function (event) {
        if (event.key === 'Enter' || event.key === ' ') { event.preventDefault(); chooseGroup(entry.id); }
      });
      list.appendChild(item);
    });
    groupsMark();
  }

  // The chosen group's messages were seen.
  function groupSeen() {
    var groups = groupsState();
    var group = groups.chosen ? groups.known[groups.chosen] : null;
    if (group && state.tab === 'groups' && document.visibilityState === 'visible') { group.unread = 0; }
  }

  function saveGroupDrafts() {
    var groups = groupsState();
    var group = groups.chosen ? groups.known[groups.chosen] : null;
    if (!group) { return; }
    group.draft = $('group-text').value;
    if (group.invite) { group.invite.text = $('group-invite-who').value; }
  }

  function chooseGroup(id) {
    var groups = groupsState();
    saveGroupDrafts();
    groups.chosen = id;
    ensureGroup(id);
    groups.follow = true;
    groupSeen();
    renderGroupList();
    renderGroupView();
    if (listedGroup(id) && state.tab === 'groups') { $('group-text').focus(); }
  }

  function renderGroupView() {
    var groups = groupsState();
    var id = groups.chosen;
    var group = id ? ensureGroup(id) : null;
    var listed = id ? listedGroup(id) : null;
    var flags = listed ? listed.flags : [];
    var log = $('group-log');
    clear(log);
    show($('group-new'), false);
    $('group-title').textContent = group ? groupName(id) : 'No group chosen';
    show($('group-active'), !!listed && flags.indexOf('active') >= 0);
    show($('group-activate'), !!listed && flags.indexOf('active') < 0);
    show($('group-invite'), !!listed && flags.indexOf('invite') >= 0);
    show($('group-info'), !!group);
    show($('group-leave'), !!listed);
    var gone = $('group-gone');
    gone.textContent = !group || listed ? '' : groups.list ? 'The avatar is not in this group.' : 'The avatar\'s groups are not known right now.';
    show(gone, gone.textContent !== '');
    show($('group-form'), !!listed);
    show(log, !!group);
    renderGroupInfo();
    renderGroupInvite();
    if (!group) { return; }
    group.messages.forEach(function (rec) { log.appendChild(groupMessageNode(rec)); });
    if (group.messages.length === 0) { log.appendChild(el('div', 'made', 'No messages yet.')); }
    $('group-text').value = group.draft;
    scrollToEnd(log);
  }

  // ------------------------------------------------ refreshing the lists

  function groupsListAnswer(result) {
    var groups = groupsState();
    if (result.ok) {
      // UUID, flags, name.
      groups.list = listing(result.text).map(function (f) {
        var id = (f[0] || '').toLowerCase();
        return { id: id, name: f[2] || '', flags: !f[1] || f[1] === '-' ? [] : f[1].split(',') };
      }).filter(function (listed) { return listed.id !== ''; });
      // The name stays known for a group the avatar leaves.
      groups.list.forEach(function (listed) {
        var group = ensureGroup(listed.id);
        if (listed.name) { group.name = listed.name; }
      });
      groups.listError = '';
    } else {
      groups.list = null;
      groups.listError = result.text;
    }
  }

  function invitationsAnswer(result) {
    var groups = groupsState();
    if (result.ok) {
      // Group's UUID, fee, inviter's UUID or `?`, inviter's name, group's name or `?`.
      groups.invites = listing(result.text).map(function (f) {
        var fee = parseInt(f[1], 10);
        return {
          id: (f[0] || '').toLowerCase(),
          fee: isNaN(fee) || fee < 0 ? 0 : fee,
          inviterId: unknown(f[2]) ? '' : f[2],
          inviter: f[3] || '',
          name: unknown(f[4]) ? '' : f[4]
        };
      });
      groups.invitesError = '';
    } else {
      groups.invites = null;
      groups.invitesError = result.text;
    }
  }

  // Asks for the groups and the invitations. While they are being asked
  // for, another ask is made once they are answered.
  function loadGroups(own) {
    var groups = groupsState();
    groups.busy = true;
    renderGroupList();
    return Promise.all([run(['group', 'list'], own), run(['group', 'invitations'], own)]).then(function (results) {
      if (state.groups !== groups) { return; }
      groups.busy = false;
      groupsListAnswer(results[0]);
      invitationsAnswer(results[1]);
      renderGroupList();
      renderGroupView();
      renderInvitations();
      if (groups.again) {
        groups.again = false;
        refreshGroups(true);
      }
    });
  }

  function refreshGroups(own) {
    if (!$('login').hidden) { return; }
    var groups = groupsState();
    if (groups.busy) { groups.again = true; return; }
    loadGroups(own);
  }

  // ---------------------------------------------------- the invitations

  function renderInvitations() {
    var groups = groupsState();
    var panel = $('groups-invitations');
    var list = $('groups-invitations-list');
    clear(list);
    var note = $('groups-invitations-note');
    // Not connected: nothing can be answered, and the list says so.
    var error = connected() ? groups.invitesError : '';
    note.textContent = error;
    show(note, error !== '');
    var invites = groups.invites || [];
    invites.forEach(function (invite) { list.appendChild(invitationNode(invite)); });
    show(panel, error !== '' || invites.length > 0);
    groupsMark();
  }

  function invitationNode(invite) {
    var groups = groupsState();
    var label = invite.name || invite.id;
    var row = el('li', 'invitation');
    var who = el('div', 'who');
    var title = el('div', 'title', label);
    if (invite.fee > 0) {
      title.appendChild(document.createTextNode(' '));
      title.appendChild(el('span', 'fee', 'L$' + invite.fee));
    }
    who.appendChild(title);
    who.appendChild(el('div', 'more', 'invited by ' + (invite.inviter || invite.inviterId || 'someone unknown') + (invite.name ? ' · ' + invite.id : '')));
    var payless = invite.fee > 0 && !canPay();
    if (payless) { who.appendChild(el('div', 'more error', 'Payments are not enabled for the web interface, so it cannot be accepted here.')); }
    row.appendChild(who);
    var acts = el('div', 'acts');
    var answer = groups.answering[invite.id];
    var busy = !!answer && answer.kind === 'wait';
    var buttons = [];
    if (!payless) {
      buttons.push(rowButton('Accept', function () { acceptInvitation(invite, label); }));
    }
    buttons.push(rowButton('Reject', function () { answerInvitation(invite, label, ['decline', 'group', invite.id], 'Rejecting…'); }));
    buttons.forEach(function (button) {
      button.disabled = busy;
      acts.appendChild(button);
    });
    row.appendChild(acts);
    if (answer) {
      var result = el('p', 'result' + (answer.kind ? ' ' + answer.kind : ''), answer.text);
      result.setAttribute('role', answer.kind === 'error' ? 'alert' : 'status');
      row.appendChild(result);
    }
    return row;
  }

  function acceptInvitation(invite, label) {
    if (invite.fee <= 0) {
      answerInvitation(invite, label, ['accept', 'group', invite.id], 'Accepting…');
      return;
    }
    if (!canPay()) { return; }
    var fee = String(invite.fee);
    var details = [
      'Group: ' + (invite.name || '(name not known)'),
      'Group UUID: ' + invite.id,
      'Invited by: ' + (invite.inviter || invite.inviterId || 'someone unknown')
    ];
    confirmPayment('Pay the fee of L$' + fee + ' to join ' + label + '?', details, fee).then(function (yes) {
      if (!yes) { return; }
      answerInvitation(invite, label, ['accept', 'group', invite.id, '--pay', fee], 'Paying L$' + fee + ' and joining…');
    });
  }

  // Accepts or rejects: the row says so, then shows the answer or the
  // error; the lists are asked for again.
  function answerInvitation(invite, label, args, doing) {
    var groups = groupsState();
    var now = groups.answering[invite.id];
    if (now && now.kind === 'wait') { return; }
    groups.answering[invite.id] = { text: doing, kind: 'wait' };
    renderInvitations();
    run(args, false).then(function (result) {
      if (state.groups !== groups) { return; }
      if (result.ok) {
        delete groups.answering[invite.id];
        // The row goes once the invitation no longer waits: the answer
        // is shown where answers are.
        notify('ginv:' + invite.id, (args[0] === 'accept' ? 'Accept ' : 'Reject ') + label, result.text || 'done', false);
      } else {
        groups.answering[invite.id] = { text: result.text, kind: 'error' };
      }
      renderInvitations();
      refreshGroups(true);
    });
  }

  // --------------------------------------------------------------- Leave

  // Leaves the chosen group once the operator has confirmed it; the list
  // shows the change when the bot says the groups changed.
  function leaveGroup() {
    var id = groupsState().chosen;
    if (!id || !listedGroup(id)) { return; }
    var button = $('group-leave');
    if (button.disabled) { return; }
    var label = groupName(id);
    var details = [
      'Group: ' + label,
      'Group UUID: ' + id,
      'Joining it again may take an invitation or a fee.'
    ];
    confirmAction('Leave the group', 'Leave ' + label + '?', details, 'Leave').then(function (yes) {
      if (!yes) { return; }
      act(button, 'gleave:' + id, 'Leave ' + label, ['group', 'leave', id], false).then(function (result) {
        if (result && result.ok) { refreshGroups(true); }
      });
    });
  }

  // --------------------------------------------------- Info and Invite

  var INFO_NAMES = {
    name: 'Name', group: 'UUID', founder: 'Founder', fee: 'Fee', enrollment: 'Enrollment',
    members: 'Members', roles: 'Roles', listed: 'Listed', mature: 'Mature', member: 'Member',
    title: 'Title', charter: 'Charter'
  };

  // `name: value` lines, each value escaped.
  function infoLines(text) {
    return text.split('\n').filter(function (line) { return line !== ''; }).map(function (line) {
      var colon = line.indexOf(': ');
      if (colon < 0) { return [line.replace(/:$/, ''), '']; }
      return [line.slice(0, colon), unescapeField(line.slice(colon + 2))];
    });
  }

  function renderGroupInfo() {
    var groups = groupsState();
    var group = groups.chosen ? groups.known[groups.chosen] : null;
    var box = $('group-info-box');
    clear(box);
    var info = group ? group.info : null;
    show(box, !!info);
    if (!info) { return; }
    var head = el('div', 'head');
    head.appendChild(el('strong', null, 'Group info'));
    var close = rowButton('Close', function () {
      group.info = null;
      renderGroupInfo();
    });
    close.classList.add('small');
    head.appendChild(close);
    box.appendChild(head);
    if (info.busy) { box.appendChild(el('p', 'made', 'Asking the grid…')); return; }
    if (info.error) {
      var error = el('p', 'result error', info.error);
      error.setAttribute('role', 'alert');
      box.appendChild(error);
      return;
    }
    var list = el('dl');
    info.lines.forEach(function (pair) {
      list.appendChild(el('dt', null, INFO_NAMES[pair[0]] || pair[0]));
      list.appendChild(el('dd', pair[0] === 'charter' ? 'charter' : null, pair[1]));
    });
    box.appendChild(list);
  }

  function askGroupInfo() {
    var groups = groupsState();
    var id = groups.chosen;
    var button = $('group-info');
    if (!id || button.disabled) { return; }
    var group = ensureGroup(id);
    button.disabled = true;
    button.classList.add('busy');
    group.info = { busy: true, error: '', lines: [] };
    renderGroupInfo();
    run(['group', 'info', id], false).then(function (result) {
      button.disabled = false;
      button.classList.remove('busy');
      if (state.groups !== groups) { return; }
      group.info = result.ok ? { busy: false, error: '', lines: infoLines(result.text) } : { busy: false, error: result.text, lines: [] };
      if (groups.chosen === id) { renderGroupInfo(); }
    });
  }

  function renderGroupInvite() {
    var groups = groupsState();
    var group = groups.chosen ? groups.known[groups.chosen] : null;
    var listed = group ? listedGroup(group.id) : null;
    var invite = group && listed && listed.flags.indexOf('invite') >= 0 ? group.invite : null;
    var form = $('group-invite-form');
    show(form, !!invite);
    if (!invite) { return; }
    var box = $('group-invite-who');
    box.value = invite.text;
    box.classList.remove('bad');
    var chosen = $('group-invite-chosen');
    var isChosen = invite.chosen && invite.chosen.shown === invite.text;
    chosen.textContent = isChosen ? 'Invites ' + invite.chosen.shown + ' by the UUID ' + invite.chosen.id + '.' : '';
    show(chosen, !!isChosen);
    var result = $('group-invite-result');
    setResult(result, invite.result ? invite.result.text : '', invite.result ? invite.result.kind : '');
    renderInviteFriends();
  }

  function renderInviteFriends() {
    var list = $('group-invite-friends');
    clear(list);
    var groups = groupsState();
    var group = groups.chosen ? groups.known[groups.chosen] : null;
    (state.friends || []).forEach(function (friend) {
      list.appendChild(friendNode(friend, function () {
        if (!group || !group.invite) { return; }
        group.invite.text = friend.label;
        group.invite.chosen = { shown: friend.label, id: friend.id };
        renderGroupInvite();
        $('group-invite-send').focus();
      }));
    });
    var note = $('group-invite-friends-note');
    var text = state.friends && state.friends.length === 0 ? 'No friends.' : !state.friends ? 'Reading the friend list…' : '';
    note.textContent = text;
    show(note, text !== '');
  }

  function sendGroupInvite() {
    var groups = groupsState();
    var id = groups.chosen;
    var group = id ? groups.known[id] : null;
    if (!group || !group.invite) { return; }
    var box = $('group-invite-who');
    var typed = box.value.trim();
    box.classList.toggle('bad', typed === '');
    if (typed === '') { box.focus(); return; }
    group.invite.text = box.value;
    var chosen = group.invite.chosen && group.invite.chosen.shown === box.value ? group.invite.chosen : null;
    var who = chosen ? chosen.id : typed;
    var label = chosen ? chosen.shown : typed;
    var button = $('group-invite-send');
    if (button.disabled) { return; }
    button.disabled = true;
    button.classList.add('busy');
    group.invite.result = { text: 'Inviting ' + label + '…', kind: 'wait' };
    renderGroupInvite();
    run(['group', 'invite', id, who], false).then(function (result) {
      button.disabled = false;
      button.classList.remove('busy');
      if (state.groups !== groups || !group.invite) { return; }
      group.invite.result = { text: result.ok ? (result.text || 'Invited.') : result.text, kind: result.ok ? 'ok' : 'error' };
      if (groups.chosen === id) {
        group.invite.text = $('group-invite-who').value;
        renderGroupInvite();
      }
    });
  }

  function sendGroupChat() {
    var groups = groupsState();
    var id = groups.chosen;
    var input = $('group-text');
    var text = input.value;
    if (!id || !listedGroup(id) || text.trim() === '') { return; }
    act($('group-button'), 'gchat:' + id, 'Message to ' + groupName(id), ['group', 'chat', id, text], true).then(function (result) {
      if (!result || !result.ok) { input.focus(); return; }
      // The line shows when its record arrives.
      var group = groups.known[id];
      if (groups.chosen === id && input.value === text) { input.value = ''; }
      if (group && group.draft === text) { group.draft = ''; }
      if (groups.chosen === id) { input.focus(); }
    });
  }

  function wireGroups() {
    $('groups-refresh').addEventListener('click', function () {
      var button = $('groups-refresh');
      var groups = groupsState();
      if (button.disabled || groups.busy) { return; }
      button.disabled = true;
      button.classList.add('busy');
      // The operator asked: ordinary commands.
      loadGroups(false).then(function () {
        button.disabled = false;
        button.classList.remove('busy');
      });
    });
    $('group-form').addEventListener('submit', function (event) {
      event.preventDefault();
      sendGroupChat();
    });
    $('group-activate').addEventListener('click', function () {
      var id = groupsState().chosen;
      if (!id) { return; }
      act($('group-activate'), 'gact:' + id, 'Activate ' + groupName(id), ['group', 'activate', id], false);
    });
    $('group-info').addEventListener('click', askGroupInfo);
    $('group-leave').addEventListener('click', leaveGroup);
    $('group-invite').addEventListener('click', function () {
      var groups = groupsState();
      var group = groups.chosen ? groups.known[groups.chosen] : null;
      if (!group) { return; }
      if (group.invite) { group.invite.text = $('group-invite-who').value; }
      else { group.invite = { text: '', chosen: null, result: null }; }
      renderGroupInvite();
      $('group-invite-who').focus();
      refreshFriends(true);
    });
    $('group-invite-close').addEventListener('click', function () {
      var groups = groupsState();
      var group = groups.chosen ? groups.known[groups.chosen] : null;
      if (group) { group.invite = null; }
      renderGroupInvite();
    });
    $('group-invite-form').addEventListener('submit', function (event) {
      event.preventDefault();
      sendGroupInvite();
    });
    $('group-invite-who').addEventListener('input', function () {
      var groups = groupsState();
      var group = groups.chosen ? groups.known[groups.chosen] : null;
      var box = $('group-invite-who');
      box.classList.remove('bad');
      if (group && group.invite) { group.invite.text = box.value; }
      show($('group-invite-chosen'), !!(group && group.invite && group.invite.chosen && group.invite.chosen.shown === box.value));
    });
    var log = $('group-log');
    log.addEventListener('scroll', function () {
      if (state.tab !== 'groups') { return; }
      groupsState().follow = atEnd(log);
      if (groupsState().follow) { show($('group-new'), false); }
    });
    $('group-new').addEventListener('click', function () {
      groupsState().follow = true;
      scrollToEnd(log);
      show($('group-new'), false);
    });
    document.addEventListener('visibilitychange', function () {
      if (document.visibilityState === 'visible' && state.tab === 'groups') {
        groupSeen();
        renderGroupList();
      }
    });
  }

  // --------------------------------------------------------------- dialogs

  // The dialogs scripts have shown the avatar: the ones that wait, and with
  // the checkbox the ones that were answered or ignored.

  function freshDialogs() {
    return {
      list: null,             // the answer of `dialog list [all]`
      all: false,             // that answer was of `dialog list all`
      error: '',
      busy: false,            // the list is being asked for
      again: false,           // and is to be asked for once more after
      history: false,         // the checkbox: closed dialogs are shown too
      acting: {},             // commands of rows, by dialog number: {text, kind}
      drafts: {}              // text typed into text boxes, by dialog number
    };
  }

  function dialogsState() {
    if (!state.dialogs) { state.dialogs = freshDialogs(); }
    return state.dialogs;
  }

  // A dialog as a line of `dialog list` gives it: number, state, kind,
  // object's UUID, channel, owner's UUID or `?`, `avatar` or `group`,
  // owner's name, object's name, text, what was sent, then the buttons.
  function dialogOf(f) {
    return {
      number: f[0] || '',
      state: f[1] || '',
      text: f[2] === 'text',
      channel: f[4] || '',
      group: f[6] === 'group',
      owner: f[7] || '',
      object: f[8] || '',
      message: f[9] || '',
      sent: f[10] || '',
      buttons: f.slice(11)
    };
  }

  function waitingDialogs() {
    return (dialogsState().list || []).filter(function (dialog) { return dialog.state === 'waiting'; });
  }

  function loadDialogs(own) {
    var dialogs = dialogsState();
    dialogs.busy = true;
    var args = ['dialog', 'list'];
    var all = dialogs.history;
    if (all) { args.push('all'); }
    return run(args, own).then(function (result) {
      if (state.dialogs !== dialogs) { return; }
      dialogs.busy = false;
      if (result.ok) {
        dialogs.list = listing(result.text).map(dialogOf);
        dialogs.all = all;
        dialogs.error = '';
        settleDialogs();
      } else {
        dialogs.error = result.text;
      }
      renderDialogs();
      if (dialogs.again) {
        dialogs.again = false;
        refreshDialogs(true);
      }
    });
  }

  // Asks for the dialogs. While they are being asked for, another ask is
  // made once they are answered.
  function refreshDialogs(own) {
    if (!$('login').hidden) { return; }
    var dialogs = dialogsState();
    if (dialogs.busy) { dialogs.again = true; return; }
    loadDialogs(own);
  }

  // What the page keeps for a row goes with the row: an error of a dialog
  // that no longer waits is shown where messages are, a draft is dropped.
  function settleDialogs() {
    var dialogs = dialogsState();
    var waiting = {};
    waitingDialogs().forEach(function (dialog) { waiting[dialog.number] = true; });
    Object.keys(dialogs.acting).forEach(function (number) {
      if (waiting[number]) { return; }
      var act = dialogs.acting[number];
      if (act.kind === 'error') { notify('dialog:' + number, 'Dialog ' + number, act.text, true); }
      if (act.kind !== 'wait') { delete dialogs.acting[number]; }
    });
    Object.keys(dialogs.drafts).forEach(function (number) {
      if (!waiting[number]) { delete dialogs.drafts[number]; }
    });
  }

  function renderDialogs() {
    var dialogs = dialogsState();
    var all = dialogs.list || [];
    var waiting = waitingDialogs();
    // The box that is being typed into keeps the cursor across a refresh.
    var active = document.activeElement;
    var typing = active && active.getAttribute ? active.getAttribute('data-dialog') : null;
    var caret = typing ? [active.selectionStart, active.selectionEnd] : null;

    $('dialogs-history').checked = dialogs.history;
    var error = $('dialogs-error');
    error.textContent = dialogs.error;
    show(error, dialogs.error !== '');
    var note = $('dialogs-note');
    var notes = [];
    if (state.status && !connected()) { notes.push('The avatar is not connected.'); }
    if (dialogs.list && waiting.length === 0) { notes.push('No dialog waits.'); }
    note.textContent = notes.join(' ');
    show(note, notes.length > 0);

    var list = $('dialogs-list');
    clear(list);
    // The one read last on top.
    waiting.slice().reverse().forEach(function (dialog) { list.appendChild(dialogNode(dialog)); });

    var closed = all.filter(function (dialog) { return dialog.state !== 'waiting'; });
    var closedList = $('dialogs-closed-list');
    clear(closedList);
    closed.slice().reverse().forEach(function (dialog) { closedList.appendChild(closedDialogNode(dialog)); });
    var closedNote = $('dialogs-closed-note');
    closedNote.textContent = closed.length === 0 ? 'No dialog was answered or ignored yet.' : '';
    show(closedNote, closed.length === 0);
    show($('dialogs-closed'), dialogs.history && dialogs.all);

    renderDialogRequests();
    show($('mark-dialogs'), waiting.length > 0 || requestsOn('dialogs').length > 0);
    if (typing) {
      var box = list.querySelector('input[data-dialog="' + typing + '"]');
      if (box) {
        box.focus();
        try { box.setSelectionRange(caret[0], caret[1]); } catch (e) { /* not a text field */ }
      }
    }
  }

  // The object, its owner and the channel, and the text.
  function dialogHead(dialog, row) {
    var head = el('div', 'head');
    head.appendChild(el('span', 'title', dialog.object || '(no name)'));
    var owner = dialog.group ? 'the group ' + dialog.owner : dialog.owner;
    var more = ' · dialog ' + dialog.number + ' · owned by ' + (owner || 'someone unknown') + ' · channel ' + dialog.channel;
    head.appendChild(el('span', 'more', more));
    row.appendChild(head);
    row.appendChild(el('p', 'text', dialog.message));
  }

  // The buttons three to a row and the rows from the bottom up, as a
  // viewer shows them: the first three are the bottom row.
  function dialogGrid(dialog, make) {
    var grid = el('div', 'choices3');
    var rows = [];
    for (var i = 0; i < dialog.buttons.length; i += 3) { rows.push(i); }
    rows.reverse().forEach(function (from) {
      for (var place = from; place < from + 3; place++) {
        // A row that is not full keeps its buttons at the left.
        grid.appendChild(place < dialog.buttons.length ? make(dialog.buttons[place], place) : el('span', 'gap'));
      }
    });
    return grid;
  }

  function dialogNode(dialog) {
    var dialogs = dialogsState();
    var row = el('li', 'dialog-row');
    dialogHead(dialog, row);
    var act = dialogs.acting[dialog.number];
    var busy = !!act && act.kind === 'wait';
    var controls = [];
    if (dialog.text) {
      var form = el('form', 'send');
      form.setAttribute('novalidate', '');
      var box = el('input');
      box.setAttribute('autocomplete', 'off');
      box.setAttribute('aria-label', 'Text for ' + (dialog.object || 'the object'));
      box.setAttribute('placeholder', 'Text to send');
      box.setAttribute('maxlength', '254');
      box.setAttribute('data-dialog', dialog.number);
      box.value = dialogs.drafts[dialog.number] || '';
      box.addEventListener('input', function () { dialogs.drafts[dialog.number] = box.value; });
      var send = el('button', null, 'Send');
      send.type = 'submit';
      form.appendChild(box);
      form.appendChild(send);
      form.addEventListener('submit', function (event) {
        event.preventDefault();
        dialogCommand(dialog, ['dialog', 'answer', dialog.number, box.value], 'Sending…');
      });
      controls.push(send);
      row.appendChild(form);
    } else {
      row.appendChild(dialogGrid(dialog, function (label, place) {
        var button = el('button', null, label);
        button.type = 'button';
        button.addEventListener('click', function () {
          // By its place: the label is not compared, whatever it holds.
          dialogCommand(dialog, ['dialog', 'answer', dialog.number, '', String(place)], 'Answering with ' + label + '…');
        });
        controls.push(button);
        return button;
      }));
    }
    var acts = el('div', 'acts');
    var ignore = el('button', 'small', 'Ignore');
    ignore.type = 'button';
    ignore.addEventListener('click', function () {
      dialogCommand(dialog, ['dialog', 'ignore', dialog.number], 'Ignoring…');
    });
    controls.push(ignore);
    acts.appendChild(ignore);
    row.appendChild(acts);
    controls.forEach(function (control) { control.disabled = busy; });
    if (act) {
      var result = el('p', 'result ' + act.kind, act.text);
      result.setAttribute('role', act.kind === 'error' ? 'alert' : 'status');
      row.appendChild(result);
    }
    return row;
  }

  // A dialog that was answered or ignored: what a waiting one shows, what
  // became of it, and nothing to press.
  function closedDialogNode(dialog) {
    var row = el('li', 'dialog-row closed');
    dialogHead(dialog, row);
    var answered = dialog.state === 'answered';
    if (!dialog.text) {
      var marked = false;
      row.appendChild(dialogGrid(dialog, function (label) {
        var sent = answered && !marked && label === dialog.sent;
        if (sent) { marked = true; }
        var node = el('span', 'label' + (sent ? ' sent' : ''), label);
        if (sent) { node.title = 'This was sent'; }
        return node;
      }));
    }
    var outcome = el('p', 'more');
    outcome.appendChild(el('span', 'state', answered ? 'Answered' : 'Ignored'));
    if (answered) {
      outcome.appendChild(document.createTextNode(dialog.sent === '' ? ' with an empty text.' : ' with:'));
    } else {
      outcome.appendChild(document.createTextNode(': nothing was sent.'));
    }
    row.appendChild(outcome);
    if (answered && dialog.sent !== '') { row.appendChild(el('p', 'sent-text', dialog.sent)); }
    return row;
  }

  // A command of a row: the row says that it is under way and sends no
  // other meanwhile; then it shows the error, or the answer is shown
  // where answers are; the dialogs are asked for again.
  function dialogCommand(dialog, args, doing) {
    var dialogs = dialogsState();
    var now = dialogs.acting[dialog.number];
    if (now && now.kind === 'wait') { return; }
    dismiss('dialog:' + dialog.number);
    dialogs.acting[dialog.number] = { text: doing, kind: 'wait' };
    renderDialogs();
    run(args, false).then(function (result) {
      if (state.dialogs !== dialogs) { return; }
      if (result.ok) {
        delete dialogs.acting[dialog.number];
        notify('dialog:' + dialog.number, 'Dialog ' + dialog.number, result.text || 'done', false);
      } else {
        dialogs.acting[dialog.number] = { text: result.text, kind: 'error' };
      }
      renderDialogs();
      refreshDialogs(true);
    });
  }

  function wireDialogs() {
    $('dialogs-history').addEventListener('change', function () {
      dialogsState().history = $('dialogs-history').checked;
      renderDialogs();
      refreshDialogs(true);
    });
    $('dialogs-refresh').addEventListener('click', function () {
      var button = $('dialogs-refresh');
      var dialogs = dialogsState();
      if (button.disabled || dialogs.busy) { return; }
      button.disabled = true;
      button.classList.add('busy');
      // The operator asked: an ordinary command.
      loadDialogs(false).then(function () {
        button.disabled = false;
        button.classList.remove('busy');
      });
    });
  }

  // ------------------------------------------------------------- inventory

  // What the sixth field of a listing line says the avatar may not do:
  // `nocopy`, `nomod` and `notransfer` as they apply, none for `-`, and
  // `?` alone where the grid did not say.
  function permsOf(field) {
    if (field === undefined || field === '?') { return ['?']; }
    return field.split(',').filter(function (word) { return word !== '' && word !== '-'; });
  }

  var PERM_LABELS = { nocopy: 'no copy', nomod: 'no modify', notransfer: 'no transfer' };

  // UUID, type, attach or wear point, `attached` or `-`, path, and what
  // the avatar may not do with it.
  function inventoryEntries(text, parent) {
    var entries = listing(text).map(function (f) {
      var names = pathNames(f[4] || '');
      return {
        id: f[0],
        type: f[1] || 'other',
        point: f[2] && f[2] !== '-' ? f[2] : '',
        attached: f[3] === 'attached',
        perms: permsOf(f[5]),
        path: names.join('/'),
        name: names.length ? names[names.length - 1] : '(unnamed)',
        parent: parent,
        open: false,
        children: null,
        loading: false,
        error: '',
        parts: freshParts()   // of an attached object: its child prims
      };
    });
    // Folders first, each kind in the order of the answer.
    var folders = entries.filter(function (entry) { return entry.type === 'folder'; });
    var items = entries.filter(function (entry) { return entry.type !== 'folder'; });
    return folders.concat(items);
  }

  // Lists a folder, or My Inventory itself for `null`: its direct entries
  // only. Folders that were open stay open, and are listed again as well.
  function loadFolder(node) {
    var inventory = state.inventory;
    var old = node ? node.children : inventory.root;
    var args = ['inventory', '-n'];
    if (node) { args.push(node.id); node.loading = true; }
    renderInventory();
    return run(args, false).then(function (result) {
      if (node) { node.loading = false; }
      if (!result.ok) {
        if (node) { node.error = result.text; } else { inventory.root = null; inventory.rootError = result.text; }
        renderInventory();
        return;
      }
      var entries = inventoryEntries(result.text, node);
      var reopen = [];
      (old || []).forEach(function (was) {
        if (!was.open) { return; }
        entries.forEach(function (entry) {
          if (entry.id === was.id && entry.type === 'folder') {
            entry.open = true;
            entry.children = was.children;
            reopen.push(entry);
          }
        });
      });
      keepParts(old, entries);
      if (node) { node.children = entries; node.error = ''; } else { inventory.root = entries; inventory.rootError = ''; }
      renderInventory();
      reopen.forEach(loadFolder);
    });
  }

  // An entry that was open to its parts stays so, with the parts it
  // showed, while the new listing gives it as attached; they are not
  // asked for again.
  function keepParts(old, entries) {
    (old || []).forEach(function (was) {
      if (!was.parts.open && !was.parts.loading) { return; }
      entries.forEach(function (entry) {
        if (entry.id === was.id && opensToParts(entry)) { entry.parts = was.parts; }
      });
    });
  }

  function opensToParts(entry) {
    return entry.type === 'object' && entry.attached;
  }

  function loadAttached() {
    var inventory = state.inventory;
    return run(['inventory', '-a'], false).then(function (result) {
      if (result.ok) {
        var entries = inventoryEntries(result.text, null);
        keepParts(inventory.attached, entries);
        inventory.attached = entries;
        inventory.attachedError = '';
      } else {
        inventory.attached = null;
        inventory.attachedError = result.text;
      }
      renderInventory();
    });
  }

  function reloadInventory() {
    return state.inventory.attachedOnly ? loadAttached() : loadFolder(null);
  }

  // What an entry can be asked to do: by its type and whether it is attached.
  function inventoryActions(entry) {
    if (entry.type === 'object') {
      return entry.attached ? [['Detach', 'detach'], ['Touch', 'touch']] : [['Attach', 'attach']];
    }
    if (entry.type === 'clothing' || entry.type === 'link') { return [['Wear', 'wear'], ['Take off', 'detach']]; }
    if (entry.type === 'bodypart') { return [['Wear', 'wear']]; }
    // Where the landmark points; a link to one is a link like any other.
    if (entry.type === 'landmark') { return [['Teleport', 'tplm']]; }
    return [];
  }

  // Whether an entry has a Give button: an item, not a link, not attached
  // now, and one the avatar may transfer as far as the listing says.
  function givable(entry) {
    return entry.type !== 'folder' && entry.type !== 'link' && !entry.attached && entry.perms.indexOf('notransfer') < 0;
  }

  // The giving mode begins: the Inventory tab with its bar and the tree.
  function startGiving(id, label) {
    var inventory = state.inventory;
    state.giving = { id: id, label: label };
    var wasAttached = inventory.attachedOnly;
    inventory.attachedOnly = false;
    renderInventory();
    // A tree the attached view kept from being read is read now; one that
    // was never shown is read as the tab is shown.
    if (wasAttached && inventory.started && !inventory.root) { loadFolder(null); }
    if (window.location.hash === '#inventory') { route(); } else { window.location.hash = '#inventory'; }
  }

  function stopGiving() {
    state.giving = null;
    renderInventory();
  }

  function renderGiving() {
    var giving = state.giving;
    show($('inventory-giving'), !!giving);
    $('inventory-giving-text').textContent = giving ? 'You are giving an item to ' + giving.label : '';
  }

  // Give on an entry: the recipient, from the bar or asked for; the
  // confirmation for an item that may not be copied; then `give`, and on
  // success the end of the mode and the entry's folder listed again.
  function giveEntry(button, entry) {
    if (button.disabled) { return; }
    var giving = state.giving;
    var asked = giving ? Promise.resolve({ arg: giving.id, label: giving.label }) : askRecipient(entry);
    asked.then(function (to) {
      if (!to) { return null; }
      var unknown = entry.perms.indexOf('?') >= 0;
      if (!unknown && entry.perms.indexOf('nocopy') < 0) { return to; }
      var question = unknown
        ? 'Give ' + entry.name + ' to ' + to.label + '? The bot does not know whether the avatar may copy it: it may keep no copy, and the item may leave its inventory.'
        : 'Give ' + entry.name + ' to ' + to.label + '? The avatar may not copy it: it keeps no copy, and the item leaves its inventory.';
      return confirmAction('Give an item that cannot be copied', question, [entry.path], 'Give').then(function (yes) {
        return yes ? to : null;
      });
    }).then(function (to) {
      if (!to) { return; }
      act(button, 'inv:' + entry.id, 'Give ' + entry.name, ['give', to.arg, entry.id], false).then(function (result) {
        if (!result || !result.ok) { return; }
        if (giving && state.giving === giving) { state.giving = null; }
        loadFolder(entry.parent);
      });
    });
  }

  // ---------------------------------------------- the recipient of a give

  var recipient = null;  // {resolve, chosen, entry} of the recipient dialog that is open

  // Asks for the avatar to give `entry` to: a name or a UUID typed, or a
  // friend chosen. Resolves with {arg, label}, or null when cancelled.
  function askRecipient(entry) {
    var dialog = $('give-dialog');
    if (typeof dialog.showModal !== 'function') {
      var typed = (window.prompt('Give ' + entry.name + ' to (a name or a UUID):') || '').trim();
      return Promise.resolve(typed ? { arg: typed, label: typed } : null);
    }
    var box = $('give-dialog-who');
    box.value = '';
    box.classList.remove('bad');
    $('give-dialog-text').textContent = 'Give ' + entry.name + ' to:';
    if (state.friends === null) { refreshFriends(true); }
    return new Promise(function (resolve) {
      recipient = { resolve: resolve, chosen: null, entry: entry, to: null };
      renderGiveFriends();
      dialog.returnValue = '';
      dialog.showModal();
      box.focus();
    });
  }

  function renderGiveFriends() {
    var list = $('give-dialog-friends');
    clear(list);
    (state.friends || []).forEach(function (friend) {
      list.appendChild(friendNode(friend, function () {
        if (!recipient) { return; }
        var box = $('give-dialog-who');
        box.value = friend.label;
        box.classList.remove('bad');
        recipient.chosen = { shown: friend.label, id: friend.id };
        renderGiveChosen();
        $('give-dialog-yes').focus();
      }));
    });
    var note = $('give-dialog-friends-note');
    var text = state.friends && state.friends.length === 0 ? 'No friends.' : !state.friends ? 'Reading the friend list…' : '';
    note.textContent = text;
    show(note, text !== '');
    renderGiveChosen();
  }

  // The friend chosen, while the box still shows it.
  function chosenRecipient() {
    var chosen = recipient && recipient.chosen;
    return chosen && chosen.shown === $('give-dialog-who').value ? chosen : null;
  }

  function renderGiveChosen() {
    var chosen = chosenRecipient();
    var note = $('give-dialog-chosen');
    note.textContent = chosen ? 'Given by the UUID ' + chosen.id : '';
    show(note, !!chosen);
  }

  function closeGiveDialog() {
    var dialog = $('give-dialog');
    if (dialog.open) { dialog.close('cancel'); }
  }

  function wireGiveDialog() {
    var dialog = $('give-dialog');
    var box = $('give-dialog-who');
    dialog.addEventListener('close', function () {
      var open = recipient;
      recipient = null;
      if (open) { open.resolve(dialog.returnValue === 'give' ? open.to : null); }
    });
    $('give-dialog-form').addEventListener('submit', function (event) {
      event.preventDefault();
      if (!recipient) { return; }
      var typed = box.value.trim();
      box.classList.toggle('bad', typed === '');
      if (typed === '') { box.focus(); return; }
      var chosen = chosenRecipient();
      recipient.to = chosen ? { arg: chosen.id, label: chosen.shown } : { arg: typed, label: typed };
      dialog.close('give');
    });
    box.addEventListener('input', function () {
      box.classList.remove('bad');
      renderGiveChosen();
    });
    $('give-dialog-cancel').addEventListener('click', function () { dialog.close('cancel'); });
    dialog.addEventListener('click', function (event) {
      if (event.target !== dialog) { return; }
      var rect = dialog.getBoundingClientRect();
      var inside = event.clientX >= rect.left && event.clientX <= rect.right && event.clientY >= rect.top && event.clientY <= rect.bottom;
      if (!inside) { dialog.close('cancel'); }
    });
  }

  function entryNode(entry, withPath) {
    var item = el('li');
    var inside = null;
    var row = el('div', 'entry' + (entry.type === 'folder' ? ' folder' : ''));
    if (entry.type === 'folder') {
      row.appendChild(el('span', 'twist', entry.open ? '▾' : '▸'));
      row.appendChild(el('span', 'name', entry.name));
      row.setAttribute('role', 'button');
      row.tabIndex = 0;
      var toggle = function () {
        entry.open = !entry.open;
        if (entry.open && entry.children === null) { loadFolder(entry); } else { renderInventory(); }
      };
      row.addEventListener('click', function (event) {
        if (event.target.tagName !== 'BUTTON') { toggle(); }
      });
      row.addEventListener('keydown', function (event) {
        if ((event.key === 'Enter' || event.key === ' ') && event.target === row) { event.preventDefault(); toggle(); }
      });
      if (entry.open) {
        var again = rowButton('List again', function () { loadFolder(entry); });
        var acts = el('span', 'acts');
        acts.appendChild(again);
        row.appendChild(acts);
      }
    } else {
      row.appendChild(el('span', 'twist', ''));
      row.appendChild(el('span', 'name', withPath ? entry.path : entry.name));
      row.appendChild(el('span', 'more', entry.type + (entry.point ? ' · ' + entry.point : '')));
      if (entry.attached) { row.appendChild(el('span', 'attached', 'attached')); }
      entry.perms.forEach(function (word) {
        if (PERM_LABELS[word]) { row.appendChild(el('span', 'perm', PERM_LABELS[word])); }
      });
      var buttons = el('span', 'acts');
      // An attached object opens to the child prims of the attachment.
      if (opensToParts(entry)) {
        inside = opener(entry.id, 'Parts', entry.name + ' has no parts.', entry.parts, renderInventory);
        buttons.appendChild(inside.button);
      }
      inventoryActions(entry).forEach(function (action) {
        buttons.appendChild(rowButton(action[0], function (button) {
          var key = 'inv:' + entry.id;
          act(button, key, action[0] + ' ' + entry.name, [action[1], entry.id], false).then(function (result) {
            if (!result || !result.ok) { return; }
            // A teleport changes nothing of the inventory.
            if (action[1] === 'tplm') { return; }
            // The entry shows what is attached now.
            if (state.inventory.attachedOnly) { loadAttached(); } else { loadFolder(entry.parent); }
          });
        }));
      });
      if (givable(entry)) {
        var give = rowButton('Give', function (button) { giveEntry(button, entry); });
        give.classList.add('give');
        buttons.appendChild(give);
      }
      row.appendChild(buttons);
    }
    item.appendChild(row);
    if (inside) { item.appendChild(inside.area); }
    if (entry.type === 'folder' && entry.open) {
      var inside = el('ul');
      if (entry.error) { inside.appendChild(el('li', 'error', entry.error)); }
      else if (entry.children === null || (entry.loading && entry.children.length === 0)) { inside.appendChild(el('li', 'more', 'Reading…')); }
      else if (entry.children.length === 0) { inside.appendChild(el('li', 'more', 'Empty.')); }
      else { entry.children.forEach(function (child) { inside.appendChild(entryNode(child, false)); }); }
      item.appendChild(inside);
    }
    return item;
  }

  function renderInventory() {
    var inventory = state.inventory;
    renderGiving();
    var tree = $('inventory-tree');
    var note = $('inventory-note');
    clear(tree);
    $('inventory-attached').checked = inventory.attachedOnly;
    var entries = inventory.attachedOnly ? inventory.attached : inventory.root;
    var error = inventory.attachedOnly ? inventory.attachedError : inventory.rootError;
    var text = '';
    if (error) { text = error; }
    else if (!inventory.started) { text = ''; }
    else if (!entries) { text = 'Reading…'; }
    else if (entries.length === 0) { text = inventory.attachedOnly ? 'Nothing is attached.' : 'The inventory is empty.'; }
    note.textContent = text;
    note.classList.toggle('error', !!error);
    show(note, text !== '');
    if (entries && !error) {
      entries.forEach(function (entry) { tree.appendChild(entryNode(entry, inventory.attachedOnly)); });
    }
  }

  function wireInventory() {
    $('inventory-attached').addEventListener('change', function () {
      state.inventory.attachedOnly = $('inventory-attached').checked;
      renderInventory();
      reloadInventory();
    });
    $('inventory-giving-cancel').addEventListener('click', stopGiving);
    wireGiveDialog();
    $('inventory-refresh').addEventListener('click', function () {
      var button = $('inventory-refresh');
      if (button.disabled) { return; }
      button.disabled = true;
      button.classList.add('busy');
      reloadInventory().then(function () {
        button.disabled = false;
        button.classList.remove('busy');
      });
    });
  }

  // ----------------------------------------------------------------- money

  // The web interface may pay while the status has a `limit` line: then
  // there is a Money tab and there are Pay buttons, and otherwise none.
  function canPay() {
    return !!state.status && state.status.limit !== undefined;
  }

  // While RLV holds back the descriptions of payments the status says so,
  // and the form says so in place of the description box.
  function descriptionBlocked() {
    return !!state.status && state.status['pay description'] !== undefined;
  }

  function renderDescription() {
    var blocked = descriptionBlocked();
    show($('pay-description-label'), !blocked);
    show($('pay-description-blocked'), blocked);
  }

  // The bytes `text` takes in UTF-8.
  function utf8Length(text) {
    return new TextEncoder().encode(text).length;
  }

  function renderImPay() {
    var conv = state.conv ? state.convs[state.conv] : null;
    show($('im-pay'), canPay() && !!conv && conv.kind === 'avatar');
  }

  // The buttons that ask an avatar for a teleport and offer it
  // friendship: for a conversation with an avatar whose UUID is known,
  // the second not for one the friend list has.
  function renderImButtons() {
    var conv = state.conv ? state.convs[state.conv] : null;
    var avatar = !!conv && conv.kind === 'avatar';
    var friend = avatar && (state.friends || []).some(function (known) { return known.id.toLowerCase() === conv.id; });
    show($('im-tp'), avatar);
    show($('im-friend'), avatar && !friend);
    show($('im-give'), avatar);
  }

  function renderPayControls() {
    var can = canPay();
    show($('tab-link-money'), can);
    var controls = document.querySelectorAll('.pay-control');
    for (var i = 0; i < controls.length; i++) { show(controls[i], can); }
    renderImPay();
    renderInvitations();
    if (!can) { closeDialog(); }
    // The Money tab's address shows the World tab without it, and the
    // Money tab again once it is there.
    if ((state.tab === 'money') !== (tabOfAddress() === 'money')) { route(); }
  }

  // `L$750 (renews to L$1000 on 2026-12-08T12:00:00Z)`, `L$1000`, `unlimited`.
  function parseLimit(text) {
    var found = /^(.*?) \(renews to (\S+) on (\S+)\)$/.exec(text);
    return found ? { left: found[1], renewsTo: found[2], on: found[3] } : { left: text, renewsTo: '', on: '' };
  }

  // A time of the bot's, in UTC, as the browser's time zone has it.
  function localTime(iso) {
    var date = new Date(iso);
    if (isNaN(date.getTime())) { return iso; }
    try {
      return date.toLocaleString(undefined, { dateStyle: 'long', timeStyle: 'short' });
    } catch (e) {
      return date.toLocaleString();
    }
  }

  function renderMoneyHeader() {
    var status = state.status || {};
    $('money-avatar').textContent = status.avatar || 'not known yet';
    var balance = status.balance;
    $('money-balance').textContent = !balance || balance === 'unknown' ? 'unknown' : balance;
    var limit = parseLimit(status.limit || '');
    $('money-left').textContent = limit.left === 'unlimited' ? 'no limit' : (limit.left || '?');
    var renews = $('money-renews');
    renews.textContent = limit.renewsTo ? '(renews to ' + limit.renewsTo + ' on ' + localTime(limit.on) + ')' : '';
    show(renews, limit.renewsTo !== '');
  }

  function setResult(node, text, kind) {
    node.textContent = text;
    node.className = 'result' + (kind ? ' ' + kind : '');
    show(node, text !== '');
  }

  // An amount box: its amount, or null when it holds no whole number
  // greater than zero written in digits, in which case the box is marked.
  function amountOf(input) {
    var text = input.value.trim();
    var good = /^\d+$/.test(text) && /[1-9]/.test(text);
    input.classList.toggle('bad', !good);
    return good ? text.replace(/^0+/, '') : null;
  }

  // ------------------------------------------------- the confirmation

  var confirming = null;  // resolves the confirmation that is open

  // Asks the operator before an action: true only when the button that
  // does it is pressed; cancelling, Escape and a click outside do nothing.
  // The cancelling button has the focus.
  function confirmAction(title, question, details, yes) {
    var dialog = $('confirm-dialog');
    if (typeof dialog.showModal !== 'function') {
      return Promise.resolve(window.confirm(question + '\n' + details.join('\n')));
    }
    closeDialog();
    $('confirm-dialog-title').textContent = title;
    $('confirm-dialog-text').textContent = question;
    var more = $('confirm-dialog-more');
    clear(more);
    details.forEach(function (line) { more.appendChild(el('div', null, line)); });
    $('confirm-dialog-yes').textContent = yes;
    return new Promise(function (resolve) {
      confirming = resolve;
      dialog.returnValue = '';
      dialog.showModal();
      $('confirm-dialog-cancel').focus();
    });
  }

  // Asks the operator before a payment. Nothing is paid unless the paying
  // button is pressed.
  function confirmPayment(question, details, amount) {
    return confirmAction('Confirm the payment', question, details, 'Pay L$' + amount);
  }

  function closeDialog() {
    var dialog = $('confirm-dialog');
    if (dialog.open) { dialog.close('cancel'); }
  }

  function wireDialog() {
    var dialog = $('confirm-dialog');
    dialog.addEventListener('close', function () {
      var resolve = confirming;
      confirming = null;
      if (resolve) { resolve(dialog.returnValue === 'yes'); }
    });
    $('confirm-dialog-cancel').addEventListener('click', function () { dialog.close('cancel'); });
    $('confirm-dialog-yes').addEventListener('click', function () { dialog.close('yes'); });
    // A click on the backdrop is a click on the dialog itself, outside its box.
    dialog.addEventListener('click', function (event) {
      if (event.target !== dialog) { return; }
      var box = dialog.getBoundingClientRect();
      var inside = event.clientX >= box.left && event.clientX <= box.right && event.clientY >= box.top && event.clientY <= box.bottom;
      if (!inside) { dialog.close('cancel'); }
    });
  }

  // ------------------------------------------------ the Send money form

  // A payee chosen from a list: the box shows its name, and it is paid by
  // `pay` (its UUID, or its name for a list entry without one).
  function choosePayee(shown, pay, id) {
    state.payee = { shown: shown, pay: pay, id: id || '' };
    var box = $('pay-payee');
    box.value = shown;
    box.classList.remove('bad');
    var note = $('pay-chosen');
    note.textContent = id ? 'Pays ' + shown + ' by the UUID ' + id + '.' : 'Pays ' + shown + ' by name.';
    show(note, true);
    if (state.tab === 'money') { $('pay-amount').focus(); }
  }

  function sendFromForm() {
    if (state.paying) { return; }
    var payeeBox = $('pay-payee');
    var amountBox = $('pay-amount');
    var descriptionBox = $('pay-description');
    var typed = payeeBox.value.trim();
    payeeBox.classList.toggle('bad', typed === '');
    var amount = amountOf(amountBox);
    var description = descriptionBlocked() ? '' : descriptionBox.value.trim();
    var tooLong = utf8Length(description) > 127;
    descriptionBox.classList.toggle('bad', tooLong);
    if (typed === '' || amount === null || tooLong) { return; }
    var chosen = state.payee && state.payee.shown === payeeBox.value ? state.payee : null;
    var to = chosen ? chosen.pay : typed;
    var label = chosen ? chosen.shown : typed;
    var details = chosen ? (chosen.id ? ['UUID: ' + chosen.id] : ['By the name the list gives.']) : ['As typed.'];
    if (description !== '') { details.push('Description: ' + description); }
    confirmPayment('Pay L$' + amount + ' to ' + label + '?', details, amount).then(function (yes) {
      if (!yes || state.paying) { return; }
      var button = $('pay-button');
      state.paying = true;
      button.disabled = true;
      button.classList.add('busy');
      setResult($('pay-result'), 'Paying L$' + amount + ' to ' + label + '; the grid confirms it within 15 seconds…', 'wait');
      var args = ['pay', amount, 'avatar', to];
      if (description !== '') { args.push('-d', description); }
      run(args, false).then(function (result) {
        state.paying = false;
        button.disabled = false;
        button.classList.remove('busy');
        if (result.ok) {
          amountBox.value = '';
          descriptionBox.value = '';
          setResult($('pay-result'), result.text || 'Paid.', 'ok');
        } else {
          setResult($('pay-result'), result.text, 'error');
        }
      });
    });
  }

  // ------------------------------------------------- the lists of payees

  // UUID or `?`, login name, `whitelist`, `unlimited` or both.
  function payeesAnswer(result) {
    if (result.ok) {
      state.payees = listing(result.text).map(function (f) {
        var id = UUID.test(f[0] || '') ? f[0].toLowerCase() : '';
        return { id: id, name: f[1] || id, lists: (f[2] || '').split(',') };
      }).filter(function (payee) { return payee.name !== ''; });
      state.payeesError = '';
    } else {
      state.payees = null;
      state.payeesError = result.text;
    }
    renderPayees();
  }

  function loadPayees(own) {
    state.payeesBusy = true;
    return run(['payees'], own).then(function (result) {
      state.payeesBusy = false;
      payeesAnswer(result);
    });
  }

  function refreshPayees(own) {
    if (state.payeesBusy || !$('login').hidden) { return; }
    loadPayees(own);
  }

  function renderPayees() {
    ['whitelist', 'unlimited'].forEach(function (name) {
      var list = $('money-' + name);
      clear(list);
      var entries = (state.payees || []).filter(function (payee) { return payee.lists.indexOf(name) >= 0; });
      entries.forEach(function (payee) {
        var item = el('li');
        item.appendChild(el('span', 'label', payee.name));
        if (!payee.id) { item.appendChild(el('span', 'more', 'by name')); }
        item.addEventListener('click', function () { choosePayee(payee.name, payee.id || payee.name, payee.id); });
        list.appendChild(item);
      });
      // No heading for a list without entries.
      show($('money-' + name + '-heading'), entries.length > 0);
    });
    var note = $('money-payees-note');
    note.textContent = state.payeesError ? 'The payment lists could not be read: ' + state.payeesError : '';
    note.classList.toggle('error', !!state.payeesError);
    show(note, !!state.payeesError);
  }

  // ------------------------------------------------- the transactions

  var KINDS = {
    paid: 'Paid',
    unconfirmed: 'Sent, not confirmed by the grid',
    failed: 'The payment failed',
    received: 'Received',
    spent: 'Spent'
  };

  // A row of the transactions file, as the event stream gives it.
  function transaction(f) {
    return {
      time: f[0] || '',
      kind: f[1] || '',
      amount: f[2] || '',
      balance: f[3] || '',
      counted: f[4] || '',
      type: f[5] || '',
      partyId: f[6] || '',
      avatarName: f[7] || '',
      displayName: f[8] || '',
      objectName: f[9] || '',
      objectId: f[10] || '',
      text: f[11] || ''
    };
  }

  function transactionNode(tx) {
    var odd = tx.kind === 'failed' || tx.kind === 'unconfirmed';
    var item = el('li', 'tx' + (odd ? ' ' + tx.kind : ''));
    var who = el('div', 'who');
    var head = el('div', 'title');
    head.appendChild(el('span', 'kind', KINDS[tx.kind] || tx.kind));
    head.appendChild(document.createTextNode(odd ? ': ' : ' '));
    head.appendChild(el('span', 'amount', 'L$' + tx.amount));
    who.appendChild(head);
    var parts = [];
    var party = avatarLabel(tx.avatarName, tx.displayName) || tx.partyId;
    if (party) { parts.push((tx.kind === 'received' ? 'from ' : tx.kind === 'failed' ? 'with ' : 'to ') + party); }
    if (tx.objectName || tx.objectId) { parts.push('object ' + (tx.objectName || tx.objectId)); }
    if (parts.length) { who.appendChild(el('div', null, parts.join(' · '))); }
    if (tx.text) { who.appendChild(el('div', 'more', tx.text)); }
    if (tx.balance !== '') { who.appendChild(el('div', 'more', 'Balance after: L$' + tx.balance)); }
    item.appendChild(who);
    var epoch = Date.parse(tx.time);
    item.appendChild(isNaN(epoch) ? el('span', 'time', tx.time) : timeNode(epoch / 1000));
    return item;
  }

  // Newest first.
  function addTransaction(tx) {
    var list = $('money-list');
    state.money.push(tx);
    list.insertBefore(transactionNode(tx), list.firstChild);
    while (state.money.length > MAX_TRANSACTIONS) {
      state.money.shift();
      if (list.lastChild) { list.removeChild(list.lastChild); }
    }
    show($('money-none'), false);
  }

  function renderTransactions() {
    var list = $('money-list');
    clear(list);
    for (var i = state.money.length - 1; i >= 0; i--) { list.appendChild(transactionNode(state.money[i])); }
    show($('money-none'), state.money.length === 0);
  }

  // ------------------------------------------- paying from the object scan

  // The answer of `prices`: `object`, `owner`, `prices` and `other amounts`.
  function pricesOf(text) {
    var info = { object: '', owner: '', ownerId: '', group: false, prices: [], other: false, suggested: '' };
    text.split('\n').forEach(function (line) {
      var colon = line.indexOf(': ');
      if (colon < 0) { return; }
      var name = line.slice(0, colon), value = line.slice(colon + 2).trim();
      if (name === 'object') {
        info.object = unescapeField(value);
      } else if (name === 'owner') {
        if (/^group /.test(value)) { info.group = true; info.ownerId = value.slice(6).trim(); }
        else if (UUID.test(value)) { info.ownerId = value; }
        else { info.owner = value; }
      } else if (name === 'prices') {
        info.prices = value === 'none' ? [] : value.split(/,\s*/).filter(function (amount) { return /^\d+$/.test(amount); });
      } else if (name === 'other amounts') {
        var other = /^yes(?:, suggested (\d+))?$/.exec(value);
        info.other = !!other;
        info.suggested = other && other[1] ? other[1] : '';
      }
    });
    return info;
  }

  function ownerText(info) {
    if (info.group) { return 'A group owns it: ' + info.ownerId; }
    return 'Owner: ' + (info.owner || info.ownerId || 'unknown');
  }

  function askPrices(button, area, id, rowName) {
    if (button.disabled) { return; }
    button.disabled = true;
    button.classList.add('busy');
    clear(area);
    area.appendChild(el('p', 'made', 'Asking the object what it takes…'));
    run(['prices', id], false).then(function (result) {
      button.disabled = false;
      button.classList.remove('busy');
      clear(area);
      if (!result.ok) {
        var error = el('p', 'result error', result.text);
        error.setAttribute('role', 'alert');
        area.appendChild(error);
        return;
      }
      renderPrices(area, id, pricesOf(result.text), rowName);
    });
  }

  function renderPrices(area, id, info, rowName) {
    var objectName = info.object || rowName;
    area.appendChild(el('div', 'more', ownerText(info)));
    if (info.prices.length === 0 && !info.other) {
      area.appendChild(el('p', 'made', 'The object offers no amount.'));
      return;
    }
    var form = el('form', 'fields');
    form.noValidate = true;
    form.setAttribute('autocomplete', 'off');
    var amounts = el('select', 'pay-amounts');
    amounts.setAttribute('aria-label', 'Amount');
    info.prices.forEach(function (amount) {
      var option = el('option', null, 'L$' + amount);
      option.value = amount;
      amounts.appendChild(option);
    });
    if (info.other) {
      var another = el('option', null, 'Another amount');
      another.value = OTHER_AMOUNT;
      amounts.appendChild(another);
    }
    form.appendChild(amounts);
    // A box for another amount only for an object that takes one, shown
    // while that entry is chosen.
    var other = null;
    if (info.other) {
      var otherLabel = el('label', null, 'L$ ');
      other = el('input', 'pay-other');
      other.setAttribute('inputmode', 'numeric');
      other.setAttribute('autocomplete', 'off');
      other.setAttribute('aria-label', 'Another amount');
      other.size = 7;
      other.value = info.suggested;
      otherLabel.appendChild(other);
      form.appendChild(otherLabel);
      var sync = function () { show(otherLabel, amounts.value === OTHER_AMOUNT); };
      amounts.addEventListener('change', function () {
        sync();
        if (amounts.value === OTHER_AMOUNT) { other.focus(); }
      });
      other.addEventListener('input', function () { other.classList.remove('bad'); });
      sync();
    }
    var send = el('button', 'pay-send', 'Pay the object');
    send.type = 'submit';
    form.appendChild(send);
    area.appendChild(form);
    var result = el('p', 'result');
    result.setAttribute('role', 'status');
    show(result, false);
    area.appendChild(result);
    form.addEventListener('submit', function (event) {
      event.preventDefault();
      if (send.disabled) { return; }
      var amount = other && amounts.value === OTHER_AMOUNT ? amountOf(other) : amounts.value;
      if (!amount) { return; }
      var details = ['Object UUID: ' + id, ownerText(info)];
      confirmPayment('Pay L$' + amount + ' to the object ' + objectName + '?', details, amount).then(function (yes) {
        if (!yes || send.disabled) { return; }
        send.disabled = true;
        send.classList.add('busy');
        setResult(result, 'Paying L$' + amount + '; the grid confirms it within 15 seconds…', 'wait');
        run(['pay', amount, 'object', id], false).then(function (answer) {
          send.disabled = false;
          send.classList.remove('busy');
          setResult(result, answer.ok ? (answer.text || 'Paid.') : answer.text, answer.ok ? 'ok' : 'error');
        });
      });
    });
  }

  function wireMoney() {
    wireDialog();
    $('pay-form').addEventListener('submit', function (event) {
      event.preventDefault();
      sendFromForm();
    });
    // Typing makes what is typed the payee again.
    $('pay-payee').addEventListener('input', function () {
      state.payee = null;
      show($('pay-chosen'), false);
      $('pay-payee').classList.remove('bad');
    });
    $('pay-amount').addEventListener('input', function () { $('pay-amount').classList.remove('bad'); });
    $('pay-description').addEventListener('input', function () { $('pay-description').classList.remove('bad'); });
    $('money-lists-refresh').addEventListener('click', function () {
      var button = $('money-lists-refresh');
      if (button.disabled) { return; }
      button.disabled = true;
      button.classList.add('busy');
      // The operator asked: ordinary commands.
      var jobs = [];
      if (!state.friendsBusy) {
        state.friendsBusy = true;
        jobs.push(run(['friends'], false).then(function (result) {
          state.friendsBusy = false;
          friendsAnswer(result);
        }));
      }
      if (!state.payeesBusy) { jobs.push(loadPayees(false)); }
      Promise.all(jobs).then(function () {
        button.disabled = false;
        button.classList.remove('busy');
      });
    });
  }

  // --------------------------------------------------------------- console

  // The prompt of a line of a body: a `>` for each open block.
  function bodyPrompt(depth) {
    return new Array(Math.max(1, depth) + 1).join('>');
  }

  // A console line `handler NAME action -` found the handler, or one
  // `sub NAME PARAM... -` was entered: the strip goes above the box, and
  // the box becomes a field for the whole body.
  function beginBody(body, out) {
    state.body = { handler: body.handler, opening: body.opening, whole: true, out: out, busy: false, error: null };
    $('console-strip-line').textContent = body.opening.join(' ') + ' -';
    $('console-cancel').title = 'Give up the body; nothing is set';
    show($('console-strip'), true);
    show($('console-line'), false);
    show($('console-field'), true);
    $('console-field').focus();
  }

  // A console line opened a block, or one was taken into the blocks that
  // are open: the strip shows the lines that opened them, the prompt a
  // `>` for each, and the box takes the next line. With no block left
  // open, the box takes commands again.
  function setBlocks(blocks, out) {
    if (blocks.depth === 0) { endBody(); return; }
    if (!state.body) { state.body = { whole: false, out: out, busy: false, error: null }; }
    var body = state.body;
    body.lines = blocks.lines;
    body.depth = blocks.depth;
    body.inBody = blocks.inBody;
    $('console-strip-line').textContent = blocks.lines.slice(0, blocks.heads).join('\n');
    $('console-cancel').title = blocks.inBody ? 'Give up the body; nothing is set' : 'Close the open blocks';
    show($('console-strip'), true);
    $('console-prompt').textContent = bodyPrompt(blocks.depth);
    show($('console-prompt'), true);
    $('console-line').focus();
  }

  // The box takes commands again.
  function endBody() {
    state.body = null;
    hideBody();
    $('console-line').focus();
  }

  function hideBody() {
    show($('console-strip'), false);
    show($('console-prompt'), false);
    show($('console-field'), false);
    show($('console-line'), true);
    $('console-field').value = '';
    $('console-line').value = '';
  }

  // The error of a line or of the field, under what was taken; the next
  // one takes its place.
  function bodyError(text) {
    var body = state.body;
    if (body.error) { body.error.parentNode.removeChild(body.error); }
    body.error = el('div', 'answer error', 'error: ' + text);
    body.out.appendChild(body.error);
  }

  function clearBodyError() {
    var body = state.body;
    if (body.error) { body.error.parentNode.removeChild(body.error); body.error = null; }
  }

  // The cancel control and the line `cancel`: every open block is closed,
  // and a body being written is given up.
  function giveUpBody() {
    if (!state.body) { return; }
    clearBodyError();
    var given = state.body.whole || state.body.inBody;
    state.body.out.appendChild(el('div', 'answer', given ? 'the body was given up; nothing was set' : 'the with blocks were closed'));
    endBody();
  }

  // A line in the open blocks: read by the web interface again with the
  // lines that opened them.
  function sendBodyLine(line) {
    var body = state.body;
    var out = $('console-out');
    if (line.trim() === 'cancel') { giveUpBody(); return; }
    body.busy = true;
    var fields = body.lines.concat([line]);
    post('/api/console/body', fields.map(escapeField).join('\t'), false).then(answerOf, unreachable).then(function (result) {
      body.busy = false;
      if (state.body !== body) { return; }
      var end = atEnd(out);
      if (result.blocks) {
        clearBodyError();
        body.out.appendChild(el('div', 'body-line', bodyPrompt(body.depth) + ' ' + line.trim()));
        $('console-line').value = '';
        if (result.head === 'ran') {
          // A command carried out, or the body closed: its answer.
          body.out.appendChild(el('div', 'answer' + (result.ok ? '' : ' error'),
            result.ok ? (result.text || 'ok') : 'error: ' + result.text));
        }
        setBlocks(result.blocks, body.out);
      } else {
        bodyError(result.text);
      }
      if (end) { scrollToEnd(out); }
    });
  }

  // The field of a whole body: sent with the button only, as the last
  // argument of `handler NAME action` or `sub NAME PARAM...`.
  function sendWholeBody() {
    var body = state.body;
    var field = $('console-field');
    var out = $('console-out');
    var text = field.value;
    if (text.trim() === '') { return; }
    body.busy = true;
    run(body.opening.concat([text]), false).then(function (result) {
      body.busy = false;
      if (state.body !== body) { return; }
      var end = atEnd(out);
      if (result.ok) {
        clearBodyError();
        body.out.appendChild(el('div', 'body-line', text.replace(/\s+$/, '')));
        body.out.appendChild(el('div', 'answer', result.text || 'ok'));
        endBody();
      } else {
        bodyError(result.text);
      }
      if (end) { scrollToEnd(out); }
    });
  }

  function wireConsole() {
    var input = $('console-line');
    var out = $('console-out');
    $('console-form').addEventListener('submit', function (event) {
      event.preventDefault();
      if (state.body) {
        if (state.body.busy) { return; }
        if (state.body.whole) { sendWholeBody(); return; }
        if (input.value.trim() === '') { return; }
        state.history.push(input.value);
        state.historyAt = -1;
        sendBodyLine(input.value);
        return;
      }
      var line = input.value;
      if (line.trim() === '') { return; }
      state.history.push(line);
      state.historyAt = -1;
      input.value = '';
      out.appendChild(el('div', 'sent', line));
      // The answer has its place under its line, whenever it comes.
      var answer = el('div', 'answer wait', '…');
      out.appendChild(answer);
      scrollToEnd(out);
      runLine(line).then(function (result) {
        var end = atEnd(out);
        if (result.body || result.blocks) {
          // The lines of the blocks go where the answer would.
          answer.className = 'answer';
          answer.textContent = '';
          if (result.body) { beginBody(result.body, answer); } else { setBlocks(result.blocks, answer); }
        } else {
          answer.className = 'answer' + (result.ok ? '' : ' error');
          answer.textContent = result.ok ? (result.text || 'ok') : 'error: ' + result.text;
        }
        if (end) { scrollToEnd(out); }
      });
    });
    $('console-cancel').addEventListener('click', function () { giveUpBody(); });
    input.addEventListener('keydown', function (event) {
      var history = state.history;
      if (event.key === 'ArrowUp' && history.length > 0) {
        event.preventDefault();
        state.historyAt = state.historyAt < 0 ? history.length - 1 : Math.max(0, state.historyAt - 1);
        input.value = history[state.historyAt];
      } else if (event.key === 'ArrowDown' && state.historyAt >= 0) {
        event.preventDefault();
        state.historyAt++;
        if (state.historyAt >= history.length) { state.historyAt = -1; input.value = ''; }
        else { input.value = history[state.historyAt]; }
      }
    });
  }

  // ----------------------------------------------------------------- dings

  // Dings are on in this browser unless it was told otherwise, kept as the
  // theme is.
  var DINGS_OFF = 'dings-off';
  // The choice of this page; read from the browser, or set on the Settings tab.
  var dingsChoice = null;

  function dingsOn() {
    if (dingsChoice === null) {
      try { dingsChoice = window.localStorage.getItem(DINGS_OFF) !== '1'; } catch (e) { dingsChoice = true; }
    }
    return dingsChoice;
  }

  // The browser refused a ding as the page has not been clicked yet: the
  // note says so until a click or a key.
  var dingsBlocked = false;

  function unblockDings() {
    if (!dingsBlocked) { return; }
    dingsBlocked = false;
    dismiss('dings');
  }

  // A fresh element each time, so that a ding plays over one still playing.
  function ding(file) {
    if (!dingsOn()) { return; }
    var played;
    try {
      played = new window.Audio('/sounds/' + encodeURIComponent(file)).play();
    } catch (e) { return; }
    if (!played || !played.catch) { return; }
    played.catch(function (error) {
      // A file the browser cannot play is no business of the note's.
      if (!error || error.name !== 'NotAllowedError' || !dingsOn() || dingsBlocked) { return; }
      dingsBlocked = true;
      notify('dings', 'Dings', 'The browser blocks sounds until you click this page.', true);
    });
  }

  function wireDings() {
    document.addEventListener('pointerdown', unblockDings, true);
    document.addEventListener('keydown', unblockDings, true);
    var on = $('dings-on');
    on.checked = dingsOn();
    on.addEventListener('change', function () {
      dingsChoice = on.checked;
      try {
        if (on.checked) { window.localStorage.removeItem(DINGS_OFF); }
        else { window.localStorage.setItem(DINGS_OFF, '1'); }
      } catch (e) { /* the choice lasts as long as the page */ }
      if (!on.checked) { unblockDings(); }
    });
  }

  // -------------------------------------------------------------- settings

  function wireSettings() {
    var stored = '';
    try { stored = window.localStorage.getItem('theme') || ''; } catch (e) { /* no storage */ }
    if (stored !== 'light' && stored !== 'dark') { stored = ''; }
    var choices = $('theme-choices').querySelectorAll('input[name="theme"]');
    for (var i = 0; i < choices.length; i++) {
      choices[i].checked = choices[i].value === stored;
      choices[i].addEventListener('change', function (event) {
        var theme = event.target.value;
        if (theme === '') { document.documentElement.removeAttribute('data-theme'); }
        else { document.documentElement.setAttribute('data-theme', theme); }
        try {
          if (theme === '') { window.localStorage.removeItem('theme'); }
          else { window.localStorage.setItem('theme', theme); }
        } catch (e) { /* the choice lasts as long as the page */ }
      });
    }
  }

  // --------------------------------------------------------------- scripts
  //
  // The Scripts tab: the globals, the subs and the handlers, read with the
  // commands the operator would type and parsed here. The lists are read
  // whenever the tab is shown after a change; an opened row reads what it
  // shows as well. Every change is a command of the operator's, logged as
  // one. A box the bot fills keeps what the operator typed over a re-read.

  var SECTIONS = ['globals', 'subs', 'handlers'];
  var NONE = {
    globals: 'No global variables.',
    subs: 'No subroutines.',
    handlers: 'No handlers.'
  };

  function freshScripts() {
    var section = function () { return { items: null, error: '', busy: false, rows: {} }; };
    return {
      asked: false,   // the tab was shown once: its lists were read
      stale: false,   // the scripts changed while the tab was not shown
      sections: { globals: section(), subs: section(), handlers: section() }
    };
  }

  function scriptsState() { return state.scripts; }

  // The lines of an answer, and the fields of a line: the bot writes the
  // values of variables as they are, with no escapes of their own.
  function answerLines(text) {
    return (text || '').split('\n');
  }

  function isMany(type) { return /^(list|set)</.test(type || ''); }

  function noValue(value) { return value === '(no value)'; }

  // A body as `show` gives it, indented by two blanks: the lines with the
  // two blanks taken away once.
  function unindent(lines) {
    return lines.map(function (line) { return line.slice(0, 2) === '  ' ? line.slice(2) : line; }).join('\n');
  }

  // --- boxes the bot fills

  // A box or a field filled with what the bot holds. A re-read fills it
  // only while it holds what it was last filled with; otherwise the
  // operator's text stays and the row says that the value changed
  // elsewhere, with a control that loads the new one.
  function keptBox(input) {
    var note = el('p', 'made elsewhere');
    note.hidden = true;
    note.appendChild(el('span', null, 'Changed elsewhere. '));
    var load = el('button', 'small', 'Load it');
    load.type = 'button';
    note.appendChild(load);
    var box = { input: input, note: note, filled: null, waiting: null };
    load.addEventListener('click', function () {
      if (box.waiting === null) { return; }
      box.input.value = box.waiting;
      box.filled = box.waiting;
      box.waiting = null;
      show(note, false);
    });
    return box;
  }

  function fill(box, value) {
    var typed = box.filled !== null && box.input.value !== box.filled;
    if (!typed) {
      box.input.value = value;
      box.filled = value;
      box.waiting = null;
      show(box.note, false);
    } else if (value === box.filled) {
      box.waiting = null;
      show(box.note, false);
    } else {
      box.waiting = value;
      show(box.note, true);
    }
  }

  // The box's text was sent and taken: it is what the bot holds now.
  function taken(box) {
    box.filled = box.input.value;
    box.waiting = null;
    show(box.note, false);
  }

  function input(cls, label, placeholder) {
    var node = el('input', cls);
    node.setAttribute('autocomplete', 'off');
    node.setAttribute('autocapitalize', 'off');
    node.spellcheck = false;
    node.setAttribute('aria-label', label);
    if (placeholder) { node.placeholder = placeholder; }
    return node;
  }

  function field(label, rows) {
    var node = el('textarea', 'body');
    node.rows = rows;
    node.setAttribute('autocomplete', 'off');
    node.setAttribute('autocapitalize', 'off');
    node.spellcheck = false;
    node.setAttribute('aria-label', label);
    return node;
  }

  function button(label, cls) {
    var node = el('button', cls || 'small', label);
    node.type = 'button';
    return node;
  }

  // --- commands

  // Sends a command of the operator's from a control of a row or a form:
  // the control is busy meanwhile, and the answer or the error is shown in
  // `result`. `then` runs on success, before the re-read.
  // Shows the answer of a command in `result`: an error stays until the
  // next command, an answer goes away by itself.
  function scriptResult(result, answer) {
    setResult(result, answer.text || (answer.ok ? 'done' : ''), answer.ok ? 'ok' : 'error');
    if (!answer.ok) { return; }
    var shown = result.textContent;
    window.setTimeout(function () {
      if (result.textContent === shown && result.className === 'result ok') { setResult(result, '', ''); }
    }, 6000);
  }

  function scriptCommand(control, result, args, then, reread) {
    if (control.disabled) { return Promise.resolve(null); }
    control.disabled = true;
    control.classList.add('busy');
    setResult(result, '', '');
    return run(args, false).then(function (answer) {
      control.disabled = false;
      control.classList.remove('busy');
      scriptResult(result, answer);
      if (answer.ok && then) { then(answer); }
      if (reread) { reread(); }
      return answer;
    });
  }

  // A line split as the console splits it: for the filter, whose
  // expression is many words.
  function scriptLine(control, result, line, reread) {
    if (control.disabled) { return; }
    control.disabled = true;
    control.classList.add('busy');
    setResult(result, '', '');
    runLine(line).then(function (answer) {
      control.disabled = false;
      control.classList.remove('busy');
      scriptResult(result, answer);
      reread(answer);
    });
  }

  // --- reading

  // Reads every section, and the rows open in them.
  function refreshScripts(own) {
    SECTIONS.forEach(function (key) { refreshSection(key, own); });
  }

  var LIST_COMMANDS = {
    globals: ['global'],
    subs: ['sub', 'list'],
    handlers: ['handler', 'list']
  };

  function refreshSection(key, own) {
    var section = scriptsState().sections[key];
    if (section.busy) { section.again = section.again || own; section.waits = true; return; }
    section.busy = true;
    var asked = state.scripts;
    run(LIST_COMMANDS[key], own).then(function (answer) {
      if (state.scripts !== asked) { return; }
      section.busy = false;
      if (answer.ok) {
        section.error = '';
        section.items = parseSection(key, answer.text);
      } else {
        section.error = answer.text;
      }
      renderSection(key);
      Object.keys(section.rows).forEach(function (name) {
        var row = section.rows[name];
        if (row.open && !row.gone) { row.read(own); }
      });
      if (section.waits) {
        var again = section.again;
        section.waits = false;
        section.again = false;
        refreshSection(key, again);
      }
    });
  }

  function parseSection(key, text) {
    if (/^there are no /.test(text) || text === '') { return []; }
    return answerLines(text).filter(function (line) { return line !== ''; }).map(function (line) {
      if (key === 'subs') {
        var space = line.indexOf(' ');
        return { name: space < 0 ? line : line.slice(0, space), line: line };
      }
      var f = line.split('\t');
      if (key === 'globals') { return { name: f[0], type: f[1] || '', value: f.slice(2).join('\t') }; }
      return { name: f[0], event: f[1] || '', state: f.slice(2).join('\t') };
    });
  }

  // The variables of a listing, `global` or `handler NAME param`.
  function parseVars(text) {
    if (/^there are no /.test(text) || / has no parameters$/.test(text) || text === '') { return []; }
    return parseSection('globals', text);
  }

  // --- the sections

  function renderSection(key) {
    var section = scriptsState().sections[key];
    var list = $(key + '-list');
    setResult($(key + '-error'), section.error, 'error');
    var note = $(key + '-note');
    var none = section.items !== null && section.items.length === 0;
    note.textContent = section.items === null ? '' : NONE[key];
    show(note, none);
    var items = section.items || [];
    var listed = {};
    var at = 0;
    var place = function (row) {
      if (list.children[at] !== row.node) { list.insertBefore(row.node, list.children[at] || null); }
      at++;
    };
    items.forEach(function (item) {
      var row = section.rows[item.name];
      if (!row) { row = section.rows[item.name] = makeRow(key, item.name); }
      listed[item.name] = true;
      row.item = item;
      row.gone = false;
      row.head();
      place(row);
    });
    Object.keys(section.rows).forEach(function (name) {
      if (listed[name]) { return; }
      var row = section.rows[name];
      if (row.open && section.items !== null) {
        row.gone = true;
        row.head();
        place(row);
      } else if (section.items !== null) {
        if (row.node.parentNode) { row.node.parentNode.removeChild(row.node); }
        delete section.rows[name];
      }
    });
  }

  function makeRow(key, name) {
    if (key === 'globals') { return varRow(globalPlace(), name); }
    if (key === 'subs') { return subRow(name); }
    return handlerRow(name);
  }

  // The frame of a row: a head that opens and closes it, the part shown
  // while it is open, and the line that says that the entry has gone.
  function rowFrame(row, onOpen) {
    var node = el('li', 'script-row');
    var head = el('div', 'head');
    var twist = button('▸', 'twist');
    twist.setAttribute('aria-expanded', 'false');
    var title = el('span', 'title');
    var more = el('span', 'more');
    head.appendChild(twist);
    head.appendChild(title);
    head.appendChild(more);
    var detail = el('div', 'detail');
    detail.hidden = true;
    var gone = el('p', 'result error');
    gone.hidden = true;
    node.appendChild(head);
    node.appendChild(gone);
    node.appendChild(detail);
    row.node = node;
    row.title = title;
    row.more = more;
    row.detail = detail;
    row.goneNote = gone;
    row.open = false;
    row.gone = false;
    twist.setAttribute('aria-label', 'Open ' + row.name);
    var toggle = function () {
      row.open = !row.open;
      twist.textContent = row.open ? '▾' : '▸';
      twist.setAttribute('aria-expanded', row.open ? 'true' : 'false');
      show(detail, row.open);
      if (row.open) { onOpen(); }
      else if (row.gone) { row.close(); }
    };
    twist.addEventListener('click', toggle);
    title.addEventListener('click', toggle);
    // A row that is gone and closed, or whose entry the tab deleted.
    row.close = function () {
      row.open = false;
      if (node.parentNode) { node.parentNode.removeChild(node); }
      if (row.forget) { row.forget(); }
    };
    row.showGone = function (what) {
      gone.textContent = what + ' no longer exists.';
      show(gone, row.gone);
    };
  }

  // --- variables: the globals, and the parameters of a handler

  function globalPlace() {
    return {
      what: function (name) { return 'The global ' + name; },
      words: function (name) { return ['global', name]; },
      // A global's value is read by `show`, as are its elements.
      showsScalars: true,
      rows: function () { return scriptsState().sections.globals.rows; },
      reread: function () { refreshSection('globals', true); },
      ownerOpen: function () { return true; }
    };
  }

  function varRow(place, name) {
    var row = { name: name, place: place, item: null, built: false };
    rowFrame(row, function () { buildVar(row); row.read(true); });
    row.forget = function () { delete place.rows()[name]; };
    row.head = function () {
      var item = row.item;
      row.title.textContent = name;
      if (!item) { row.more.textContent = ''; }
      else if (isMany(item.type)) {
        var count = Number(item.value) || 0;
        row.more.textContent = item.type + ' · ' + count + (count === 1 ? ' element' : ' elements');
      } else {
        row.more.textContent = item.type + ' · ' + (noValue(item.value) ? 'no value' : item.value);
      }
      row.showGone(place.what(name));
      if (row.built) { renderVar(row); }
    };
    row.read = function (own) {
      if (!row.open || row.gone || !row.item) { return; }
      if (!isMany(row.item.type) && !place.showsScalars) { row.shown = { value: row.item.value, elements: [] }; renderVar(row); return; }
      run(place.words(name).concat(['show']), own).then(function (answer) {
        if (!answer.ok) { setResult(row.result, answer.text, 'error'); return; }
        var lines = answerLines(answer.text);
        var head = (lines[0] || '').split('\t');
        row.shown = { value: head.slice(2).join('\t'), elements: lines.slice(1) };
        if (row.item) { row.item.type = head[1] || row.item.type; }
        renderVar(row);
      });
    };
    return row;
  }

  function buildVar(row) {
    if (row.built) { return; }
    row.built = true;
    var d = row.detail;
    var name = row.name;
    var place = row.place;
    var words = function () { return place.words(name); };
    var reread = function () { place.reread(); };
    row.result = el('p', 'result');
    row.result.hidden = true;
    row.result.setAttribute('role', 'status');

    // A scalar: its value in a box, and Set.
    row.scalar = el('div', 'send');
    row.valueBox = keptBox(input('value', 'Value of ' + name, 'no value'));
    var set = button('Set', null);
    row.scalar.appendChild(row.valueBox.input);
    row.scalar.appendChild(set);
    set.addEventListener('click', function () {
      var text = row.valueBox.input.value;
      scriptCommand(set, row.result, words().concat(['set', text]), function () { taken(row.valueBox); }, reread);
    });
    row.valueBox.input.addEventListener('keydown', function (event) {
      if (event.key === 'Enter') { event.preventDefault(); set.click(); }
    });

    // A list or a set: its elements, each with Remove, and a box to add.
    row.many = el('div', 'many');
    row.elements = el('ul', 'elements');
    row.empty = el('p', 'made', 'Empty.');
    var adding = el('div', 'send');
    var addBox = input('value', 'Element to add to ' + name, 'element');
    var add = button('Add', null);
    adding.appendChild(addBox);
    adding.appendChild(add);
    add.addEventListener('click', function () {
      if (addBox.value === '') { return; }
      scriptCommand(add, row.result, words().concat(['add', addBox.value]), function () { addBox.value = ''; }, reread);
    });
    addBox.addEventListener('keydown', function (event) {
      if (event.key === 'Enter') { event.preventDefault(); add.click(); }
    });
    row.many.appendChild(row.elements);
    row.many.appendChild(row.empty);
    row.many.appendChild(adding);

    var acts = el('div', 'acts');
    row.clearButton = button('Clear', 'small');
    var del = button('Delete', 'small');
    acts.appendChild(row.clearButton);
    acts.appendChild(del);
    row.clearButton.addEventListener('click', function () {
      var count = row.shown ? row.shown.elements.length : 0;
      confirmAction('Clear ' + name, 'Clear ' + place.what(name).replace(/^The /, 'the ') + '?',
        ['It holds ' + count + (count === 1 ? ' element.' : ' elements.')], 'Clear').then(function (yes) {
        if (yes) { scriptCommand(row.clearButton, row.result, words().concat(['clear']), null, reread); }
      });
    });
    del.addEventListener('click', function () {
      confirmAction('Delete ' + name, 'Delete ' + place.what(name).replace(/^The /, 'the ') + '?', [], 'Delete').then(function (yes) {
        if (yes) { scriptCommand(del, row.result, words().concat(['delete']), function () { row.close(); }, reread); }
      });
    });

    d.appendChild(row.scalar);
    d.appendChild(row.valueBox.note);
    d.appendChild(row.many);
    d.appendChild(acts);
    d.appendChild(row.result);
    renderVar(row);
  }

  function renderVar(row) {
    if (!row.built) { return; }
    var many = row.item ? isMany(row.item.type) : false;
    show(row.scalar, !many);
    show(row.many, many);
    var shown = row.shown;
    if (!shown || row.gone) {
      show(row.clearButton, false);
      return;
    }
    if (!many) {
      fill(row.valueBox, noValue(shown.value) ? '' : shown.value);
      show(row.clearButton, false);
      return;
    }
    var list = row.elements;
    clear(list);
    var words = row.place.words(row.name);
    shown.elements.forEach(function (element) {
      var li = el('li', null);
      li.appendChild(el('span', 'element', element));
      var remove = button('Remove', 'small');
      remove.addEventListener('click', function () {
        scriptCommand(remove, row.result, words.concat(['remove', element]), null, function () { row.place.reread(); });
      });
      li.appendChild(remove);
      list.appendChild(li);
    });
    show(row.empty, shown.elements.length === 0);
    show(row.clearButton, shown.elements.length > 0);
  }

  // The form that makes a variable: a name, a type, and Make.
  function wireVarForm(nameBox, typeBox, make, result, words, reread) {
    var send = function () {
      var name = nameBox.value.trim();
      var type = typeBox.value.trim();
      if (name === '' || type === '') {
        nameBox.classList.toggle('bad', name === '');
        typeBox.classList.toggle('bad', type === '');
        return;
      }
      nameBox.classList.remove('bad');
      typeBox.classList.remove('bad');
      scriptCommand(make, result, words(name).concat(['type', type]), function () {
        nameBox.value = '';
        typeBox.value = '';
      }, reread);
    };
    return send;
  }

  // --- subs

  function subRow(name) {
    var section = scriptsState().sections.subs;
    var row = { name: name, item: null, built: false };
    rowFrame(row, function () { buildSub(row); row.read(true); });
    row.forget = function () { delete section.rows[name]; };
    row.head = function () {
      row.title.textContent = row.item ? row.item.line : name;
      row.more.textContent = '';
      row.showGone('The sub ' + name);
    };
    row.read = function (own) {
      if (!row.open || row.gone) { return; }
      run(['sub', name, 'show'], own).then(function (answer) {
        if (!answer.ok) { setResult(row.result, answer.text, 'error'); return; }
        var lines = answerLines(answer.text);
        var opening = (lines[0] || '').replace(/^sub /, '');
        var end = lines.lastIndexOf('end sub');
        var body = lines.slice(1, end < 0 ? lines.length : end);
        fill(row.headBox, opening);
        fill(row.bodyBox, unindent(body));
      });
    };
    return row;
  }

  function buildSub(row) {
    if (row.built) { return; }
    row.built = true;
    var name = row.name;
    var d = row.detail;
    row.result = el('p', 'result');
    row.result.hidden = true;
    row.result.setAttribute('role', 'status');
    row.headBox = keptBox(input('sub-head', 'Name and parameters of ' + name));
    row.bodyBox = keptBox(field('Body of ' + name, 5));
    var acts = el('div', 'acts');
    var save = button('Save', null);
    var del = button('Delete', 'small');
    acts.appendChild(save);
    acts.appendChild(del);
    var reread = function () { refreshSection('subs', true); };
    save.addEventListener('click', function () {
      var words = row.headBox.input.value.trim().split(/\s+/).filter(Boolean);
      var body = row.bodyBox.input.value;
      if (!words.length || body.trim() === '') { return; }
      scriptCommand(save, row.result, ['sub'].concat(words, [body]), function () {
        taken(row.headBox);
        taken(row.bodyBox);
      }, reread);
    });
    del.addEventListener('click', function () {
      confirmAction('Delete ' + name, 'Delete the sub ' + name + '?', [], 'Delete').then(function (yes) {
        if (yes) { scriptCommand(del, row.result, ['sub', name, 'delete'], function () { row.close(); }, reread); }
      });
    });
    d.appendChild(row.headBox.input);
    d.appendChild(row.headBox.note);
    d.appendChild(row.bodyBox.input);
    d.appendChild(row.bodyBox.note);
    d.appendChild(acts);
    d.appendChild(row.result);
  }

  // --- handlers

  function stateKind(text) {
    if (/^enabled/.test(text)) { return 'enabled'; }
    if (/^disabled by its rate limit/.test(text)) { return 'limited'; }
    return 'disabled';
  }

  function handlerRow(name) {
    var section = scriptsState().sections.handlers;
    var row = { name: name, item: null, built: false, enabled: false, params: {} };
    rowFrame(row, function () { buildHandler(row); row.read(true); });
    row.forget = function () { delete section.rows[name]; };
    row.head = function () {
      var item = row.item;
      row.title.textContent = name;
      clear(row.more);
      if (item) {
        row.more.appendChild(el('span', 'event', item.event));
        row.more.appendChild(el('span', 'state ' + stateKind(item.state), item.state));
        row.enabled = stateKind(item.state) === 'enabled';
      }
      row.showGone('The handler ' + name);
      if (row.built) { renderHandlerLock(row); }
    };
    row.read = function (own) {
      if (!row.open || row.gone) { return; }
      run(['handler', name, 'show'], own).then(function (answer) {
        if (!answer.ok) { setResult(row.result, answer.text, 'error'); return; }
        renderShown(row, parseShown(answer.text, name));
      });
      readParams(row, own);
    };
    return row;
  }

  // What `handler NAME show` gives, in the parts the tab shows.
  function parseShown(text, name) {
    var shown = { state: '', filter: [], pause: '', key: '', running: '', rate: '', action: [], other: [] };
    var lines = answerLines(text);
    var part = '';
    var first = 'handler ' + name + ': ';
    lines.forEach(function (line, i) {
      var m;
      if (i === 0 && line.indexOf(first) === 0) {
        shown.state = line.slice(first.length);
        return;
      }
      if (/^  /.test(line) && part) {
        if (part === 'filter') {
          var entry = /^  (\d+)\. (.*)$/.exec(line);
          if (entry) { shown.filter.push({ n: entry[1], text: entry[2] }); }
        } else if (part === 'action') {
          shown.action.push(line);
        }
        return;
      }
      part = '';
      if (line === 'filter:') { part = 'filter'; return; }
      if (line === 'action:') { part = 'action'; return; }
      if (line === 'parameters:') { part = 'parameters'; return; }
      if (line === 'filter: none' || line === 'action: none' || line === 'parameters: none') { return; }
      if ((m = /^pause: (.*?), key: (.*?), running: (.*)$/.exec(line))) {
        shown.pause = m[1];
        shown.key = m[2];
        shown.running = m[3];
        return;
      }
      if ((m = /^rate limit: (.*)$/.exec(line))) { shown.rate = m[1]; return; }
      // The event is in the row's head already.
      if (line !== '' && !/^event: /.test(line)) { shown.other.push(line); }
    });
    return shown;
  }

  function handlerPlace(row) {
    return {
      what: function (param) { return 'The parameter ' + param + ' of ' + row.name; },
      words: function (param) { return ['handler', row.name, 'param', param]; },
      // A parameter's value comes in the listing; `show` is for elements.
      showsScalars: false,
      rows: function () { return row.params; },
      // The handler's row reads its parameters again with the rest.
      reread: function () { refreshSection('handlers', true); }
    };
  }

  function readParams(row, own) {
    if (!row.open || row.gone) { return; }
    run(['handler', row.name, 'param'], own).then(function (answer) {
      if (!answer.ok) { setResult(row.paramsError, answer.text, 'error'); return; }
      setResult(row.paramsError, '', '');
      var items = parseVars(answer.text);
      var list = row.paramsList;
      var listed = {};
      var at = 0;
      items.forEach(function (item) {
        var param = row.params[item.name];
        if (!param) { param = row.params[item.name] = varRow(row.place, item.name); }
        listed[item.name] = true;
        param.item = item;
        param.gone = false;
        param.head();
        if (list.children[at] !== param.node) { list.insertBefore(param.node, list.children[at] || null); }
        at++;
        if (param.open) { param.read(own); }
      });
      Object.keys(row.params).forEach(function (name) {
        if (listed[name]) { return; }
        var param = row.params[name];
        if (param.open) { param.gone = true; param.head(); }
        else {
          if (param.node.parentNode) { param.node.parentNode.removeChild(param.node); }
          delete row.params[name];
        }
      });
      show(row.paramsNone, items.length === 0);
    });
  }

  function buildHandler(row) {
    if (row.built) { return; }
    row.built = true;
    var name = row.name;
    var d = row.detail;
    var reread = function () { refreshSection('handlers', true); };
    row.place = handlerPlace(row);
    row.result = el('p', 'result');
    row.result.hidden = true;
    row.result.setAttribute('role', 'status');

    // Enable and Disable.
    var acts = el('div', 'acts');
    row.enable = button('Enable', 'small');
    row.disable = button('Disable', 'small');
    var del = button('Delete', 'small');
    acts.appendChild(row.enable);
    acts.appendChild(row.disable);
    acts.appendChild(del);
    row.enable.addEventListener('click', function () {
      scriptCommand(row.enable, row.result, ['handler', name, 'enable'], null, reread);
    });
    row.disable.addEventListener('click', function () {
      scriptCommand(row.disable, row.result, ['handler', name, 'disable'], null, reread);
    });
    del.addEventListener('click', function () {
      var family = Object.keys(scriptsState().sections.handlers.rows).filter(function (other) {
        return other.indexOf(name + ':') === 0;
      });
      var details = family.length ? ['Deleted with it: ' + family.join(', ') + '.'] : [];
      confirmAction('Delete ' + name, 'Delete the handler ' + name + '?', details, 'Delete').then(function (yes) {
        if (yes) {
          scriptCommand(del, row.result, ['handler', name, 'delete'], function () {
            var rows = scriptsState().sections.handlers.rows;
            Object.keys(rows).forEach(function (other) {
              if (other === name || other.indexOf(name + ':') === 0) { rows[other].close(); }
            });
          }, reread);
        }
      });
    });

    // Its parameters, as the globals are shown, and the form that makes one.
    var params = el('div', 'part');
    params.appendChild(el('h3', null, 'Parameters'));
    row.paramsError = el('p', 'result error');
    row.paramsError.hidden = true;
    row.paramsNone = el('p', 'made', 'No parameters.');
    row.paramsNone.hidden = true;
    row.paramsList = el('ul', 'rows script-rows');
    var paramForm = el('div', 'fields');
    var paramName = input('', 'Name of a new parameter of ' + name, 'name');
    paramName.size = 10;
    var paramType = input('', 'Type of the new parameter', 'type');
    paramType.size = 12;
    paramType.setAttribute('list', 'script-types');
    var paramMake = button('Make', 'small');
    paramForm.appendChild(paramName);
    paramForm.appendChild(paramType);
    paramForm.appendChild(paramMake);
    var paramResult = el('p', 'result');
    paramResult.hidden = true;
    var makeParam = wireVarForm(paramName, paramType, paramMake, paramResult, row.place.words, row.place.reread);
    paramMake.addEventListener('click', makeParam);
    [paramName, paramType].forEach(function (box) {
      box.addEventListener('keydown', function (event) {
        if (event.key === 'Enter') { event.preventDefault(); makeParam(); }
      });
    });
    params.appendChild(row.paramsError);
    params.appendChild(row.paramsNone);
    params.appendChild(row.paramsList);
    params.appendChild(paramForm);
    params.appendChild(paramResult);

    // Its filter.
    var filter = el('div', 'part');
    filter.appendChild(el('h3', null, 'Filter'));
    row.filterList = el('ol', 'filter');
    row.filterNone = el('p', 'made', 'No filter: every event is acted on.');
    row.filterNone.hidden = true;
    var filterAdd = el('div', 'send');
    row.filterBox = input('value', 'Test to add to the filter of ' + name, '$ev.offline == false');
    row.filterAddButton = button('Add', null);
    row.filterClear = button('Clear', 'small');
    filterAdd.appendChild(row.filterBox);
    filterAdd.appendChild(row.filterAddButton);
    filterAdd.appendChild(row.filterClear);
    row.filterResult = el('p', 'result');
    row.filterResult.hidden = true;
    var addTest = function () {
      var text = row.filterBox.value.trim();
      if (text === '' || row.filterAddButton.disabled) { return; }
      scriptLine(row.filterAddButton, row.filterResult, 'handler ' + name + ' filter expression ' + text, function (answer) {
        if (answer.ok) { row.filterBox.value = ''; }
        reread();
      });
    };
    row.filterAddButton.addEventListener('click', addTest);
    row.filterBox.addEventListener('keydown', function (event) {
      if (event.key === 'Enter') { event.preventDefault(); addTest(); }
    });
    row.filterClear.addEventListener('click', function () {
      confirmAction('Clear the filter', 'Clear the filter of the handler ' + name + '?', [], 'Clear').then(function (yes) {
        if (yes) { scriptCommand(row.filterClear, row.filterResult, ['handler', name, 'filter', 'clear'], null, reread); }
      });
    });
    filter.appendChild(row.filterList);
    filter.appendChild(row.filterNone);
    filter.appendChild(filterAdd);
    filter.appendChild(row.filterResult);

    // Its pause, and the rate limit, shown.
    var pause = el('div', 'part');
    pause.appendChild(el('h3', null, 'Pause'));
    var pausing = el('div', 'send');
    row.pauseBox = keptBox(input('value', 'Pause period of ' + name, '10m'));
    var pauseSet = button('Set', null);
    pausing.appendChild(row.pauseBox.input);
    pausing.appendChild(pauseSet);
    var pauseResult = el('p', 'result');
    pauseResult.hidden = true;
    var setPause = function () {
      var text = row.pauseBox.input.value.trim();
      if (text === '') { return; }
      scriptCommand(pauseSet, pauseResult, ['handler', name, 'pause', 'period', text], function () { taken(row.pauseBox); }, reread);
    };
    pauseSet.addEventListener('click', setPause);
    row.pauseBox.input.addEventListener('keydown', function (event) {
      if (event.key === 'Enter') { event.preventDefault(); setPause(); }
    });
    row.pauseMore = el('p', 'made');
    pause.appendChild(pausing);
    pause.appendChild(row.pauseBox.note);
    pause.appendChild(row.pauseMore);
    pause.appendChild(pauseResult);

    // Its action.
    var action = el('div', 'part');
    action.appendChild(el('h3', null, 'Action'));
    row.actionBox = keptBox(field('Action of ' + name, 6));
    row.actionSave = button('Save', null);
    var actionResult = el('p', 'result');
    actionResult.hidden = true;
    row.actionSave.addEventListener('click', function () {
      var body = row.actionBox.input.value;
      if (body.trim() === '') { return; }
      scriptCommand(row.actionSave, actionResult, ['handler', name, 'action', body], function () { taken(row.actionBox); }, reread);
    });
    action.appendChild(row.actionBox.input);
    action.appendChild(row.actionBox.note);
    var saving = el('div', 'buttons');
    saving.appendChild(row.actionSave);
    action.appendChild(saving);
    action.appendChild(actionResult);

    row.lock = el('p', 'made locked');
    row.other = el('p', 'made other');
    row.other.hidden = true;

    d.appendChild(acts);
    d.appendChild(row.result);
    d.appendChild(row.lock);
    d.appendChild(params);
    d.appendChild(filter);
    d.appendChild(pause);
    d.appendChild(action);
    d.appendChild(row.other);
    renderHandlerLock(row);
  }

  // An enabled handler: its filter and its action are not changed, and
  // the row says to disable it first.
  function renderHandlerLock(row) {
    var on = row.enabled;
    row.enable.disabled = on || row.gone;
    row.disable.disabled = !on || row.gone;
    row.lock.textContent = on ? 'Disable ' + row.name + ' first to change its filter or its action.' : '';
    show(row.lock, on);
    row.filterBox.disabled = on;
    row.filterAddButton.disabled = on;
    row.filterClear.disabled = on || row.filterList.children.length === 0;
    var removes = row.filterList.querySelectorAll('button');
    for (var i = 0; i < removes.length; i++) { removes[i].disabled = on; }
    row.actionBox.input.readOnly = on;
    row.actionSave.disabled = on;
  }

  function renderShown(row, shown) {
    if (!row.built) { return; }
    var name = row.name;
    if (row.item && shown.state) { row.item.state = shown.state; row.head(); }
    clear(row.filterList);
    shown.filter.forEach(function (entry) {
      var li = el('li', null);
      li.appendChild(el('span', 'n', entry.n + '.'));
      li.appendChild(el('span', 'test', entry.text));
      var remove = button('Remove', 'small');
      remove.addEventListener('click', function () {
        scriptCommand(remove, row.filterResult, ['handler', name, 'filter', 'remove', entry.n], null, function () { refreshSection('handlers', true); });
      });
      li.appendChild(remove);
      row.filterList.appendChild(li);
    });
    show(row.filterNone, shown.filter.length === 0);
    fill(row.pauseBox, shown.pause);
    var more = [];
    if (shown.key) { more.push('key: ' + shown.key); }
    if (shown.running) { more.push('running: ' + shown.running); }
    if (shown.rate) { more.push('rate limit: ' + shown.rate); }
    row.pauseMore.textContent = more.join(' · ');
    fill(row.actionBox, unindent(shown.action));
    row.other.textContent = shown.other.join('\n');
    show(row.other, shown.other.length > 0);
    renderHandlerLock(row);
  }

  // --- the tab

  function renderScripts() {
    SECTIONS.forEach(function (key) {
      clear($(key + '-list'));
      renderSection(key);
    });
  }

  // The scripts changed: read again now while the tab is shown, or when
  // it is shown next.
  function scriptsChanged() {
    if (state.tab === 'scripts' && !$('app').hidden) { refreshScripts(true); }
    else { scriptsState().stale = true; }
  }

  function showScripts() {
    var s = scriptsState();
    if (!s.asked || s.stale) {
      s.asked = true;
      s.stale = false;
      refreshScripts(true);
    }
  }

  function wireScripts() {
    SECTIONS.forEach(function (key) {
      $(key + '-refresh').addEventListener('click', function () { refreshSection(key, false); });
    });
    var makeGlobal = wireVarForm($('global-name'), $('global-type'), $('global-make'), $('global-result'),
      function (name) { return ['global', name]; }, function () { refreshSection('globals', true); });
    $('global-form').addEventListener('submit', function (event) { event.preventDefault(); makeGlobal(); });

    $('sub-form').addEventListener('submit', function (event) {
      event.preventDefault();
      var words = $('sub-head').value.trim().split(/\s+/).filter(Boolean);
      var body = $('sub-body').value;
      $('sub-head').classList.toggle('bad', !words.length);
      $('sub-body').classList.toggle('bad', body.trim() === '');
      if (!words.length || body.trim() === '') { return; }
      scriptCommand($('sub-make'), $('sub-result'), ['sub'].concat(words, [body]), function () {
        $('sub-head').value = '';
        $('sub-body').value = '';
      }, function () { refreshSection('subs', true); });
    });

    $('handler-form').addEventListener('submit', function (event) {
      event.preventDefault();
      var name = $('handler-name').value.trim();
      var what = $('handler-event').value.trim();
      $('handler-name').classList.toggle('bad', name === '');
      $('handler-event').classList.toggle('bad', what === '');
      if (name === '' || what === '') { return; }
      scriptCommand($('handler-make'), $('handler-result'), ['handler', name, 'event', what], function () {
        $('handler-name').value = '';
        $('handler-event').value = '';
      }, function () { refreshSection('handlers', true); });
    });
  }

  // ----------------------------------------------------------------- start

  function renderEverything() {
    renderStatus();
    renderChat();
    renderNearby('');
    renderConversations();
    renderConversation();
    renderFriends('');
    renderGroupList();
    renderGroupView();
    renderInvitations();
    renderDialogs();
    renderInventory();
    renderInventoryOffers();
    renderTransactions();
    renderPayees();
    renderDescription();
    renderScripts();
    $('sub-body').value = '';
    clear($('avatars-list'));
    clear($('objects-list'));
    show($('avatars-made'), false);
    show($('objects-made'), false);
    clear($('console-out'));
    hideBody();
    show($('mark-chat'), false);
    var inputs = document.querySelectorAll('#app input:not([type="radio"]):not([type="checkbox"])');
    for (var i = 0; i < inputs.length; i++) { inputs[i].value = ''; inputs[i].classList.remove('bad'); }
    show($('pay-chosen'), false);
    setResult($('pay-result'), '', '');
    renderPayControls();
  }

  function start() {
    state = freshState();
    wireLogin();
    wireWorld();
    wireChat();
    wireIm();
    wireGroups();
    wireDialogs();
    wireInventory();
    wireMoney();
    wireScripts();
    wireConsole();
    wireSettings();
    wireDings();
    renderEverything();
    window.addEventListener('hashchange', route);
    // The lists the page keeps up to date, while their tab is looked at.
    window.setInterval(function () {
      if (state.tab === 'chat' && document.visibilityState === 'visible' && !$('app').hidden && !state.lost) { refreshNearby(true); }
    }, NEARBY_EVERY);
    window.setInterval(function () {
      if ((state.tab === 'im' || state.tab === 'money') && document.visibilityState === 'visible' && !$('app').hidden && !state.lost) { refreshFriends(true); }
    }, FRIENDS_EVERY);
    begin();
  }

  if (document.readyState === 'loading') { document.addEventListener('DOMContentLoaded', start); }
  else { start(); }
})();
