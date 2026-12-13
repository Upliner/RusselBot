//! The web interface: the bot serves a page over HTTP, carries out the
//! commands the page sends as the control socket's are carried out, and
//! sends the page what the avatar hears and where it is as it happens.
//!
//! A listener thread accepts connections and gives each a thread of its
//! own, which serves one request. Commands and pages that open their
//! event stream reach the main loop through the module's port; nothing
//! here ever makes the main loop wait.

mod auth;
mod http;
mod hub;

use auth::{Auth, Login};
use http::{Bad, Method, Route};
use russel_core::body::{Read as Did, Reader, StepCheck};
use russel_core::config::Secret;
use russel_core::control::{self, HandlerForm, HandlerRequest, Request, Response};
use russel_core::grouplog::GroupMessage;
use russel_core::module::{Asked, Change, Module, Port, View};
use russel_core::msglog::Record;
use russel_core::payments::Interface;
use russel_core::txlog::Transaction;
use std::any::Any;
use std::io::{Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender, SyncSender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

/// The `[web]` table: the web interface the bot serves itself.
#[derive(Debug, Clone, PartialEq)]
pub struct WebConfig {
    /// The address to listen on; `localhost` is 127.0.0.1.
    pub listen: SocketAddr,
    /// The password the page asks for, if any.
    pub password: Option<Secret>,
    /// The directory of the sound files `ding` plays, which the pages are
    /// served at `/sounds/`: the config's `sounds_dir`.
    pub sounds: Option<std::path::PathBuf>,
}

/// What the web interface asks of the main loop.
pub enum WebEvent {
    /// A command of a page, to be answered on `reply`. `own` when the page
    /// sent it by itself, to keep a list up to date.
    Command {
        request: Request,
        reply: Sender<Response>,
        own: bool,
    },
    /// A page opens its event stream, having got `last` as its last
    /// event.
    Subscribe { last: Option<String>, page: SyncSender<Arc<str>> },
    /// The word that the scripts changed, held back to one a second, is
    /// due.
    ScriptsDue,
}

/// How many connections are served at once, event streams included.
const MAX_CONNECTIONS: usize = 32;
/// How many of them may be event streams.
const MAX_STREAMS: usize = 8;
/// How many commands may wait for their answers at once.
pub const MAX_WAITING: usize = 16;
/// How long a command's answer is waited for, as on the control socket.
const ANSWER_LIMIT: Duration = Duration::from_secs(75);
/// How long a client may take to read what it is sent.
const WRITE_LIMIT: Duration = Duration::from_secs(10);
/// How often a quiet stream is written to, which is also how soon a page
/// that is gone, or a session that has ended, is noticed.
const KEEPALIVE_EVERY: Duration = Duration::from_secs(15);
/// How long answers still owed may hold up the bot's exit.
const STOP_LIMIT: Duration = Duration::from_secs(2);

const PAGE: &str = include_str!("assets/index.html");
const SCRIPT: &str = include_str!("assets/app.js");
const STYLE: &str = include_str!("assets/style.css");

struct Shared {
    auth: Auth,
    events: Port,
    /// Connection threads that are running.
    connections: AtomicUsize,
    streams: AtomicUsize,
    /// Commands whose answers are waited for.
    waiting: AtomicUsize,
    stopping: AtomicBool,
    /// The tags the page's three files are cached by.
    tags: [String; 3],
    /// The sounds directory, when there is one.
    sounds: Option<std::path::PathBuf>,
    limits: Limits,
    /// The check of a line of a body written on the console.
    check: StepCheck,
    #[cfg(test)]
    logged: std::sync::Mutex<Vec<String>>,
}

impl Shared {
    /// A line for the operator log.
    fn log(&self, line: String) {
        russel_core::info!("{line}");
        #[cfg(test)]
        self.logged.lock().unwrap().push(line);
    }
}

/// The two waits that tests shorten.
#[derive(Clone, Copy)]
struct Limits {
    /// How long a client has to send its request.
    request: Duration,
    /// How often a quiet stream is written to.
    keepalive: Duration,
}

/// The listening web interface. The listener thread lives until the
/// process exits.
pub struct Server {
    shared: Arc<Shared>,
    #[cfg_attr(not(test), allow(dead_code))]
    address: SocketAddr,
}

/// A tag for one of the page's files: the bot's version and the file
/// itself, so that a new build is seen by the browsers that kept the old.
fn tag(file: &str) -> String {
    // FNV-1a: nothing depends on it but a cache.
    let hash = file.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("\"{}-{hash:016x}\"", env!("CARGO_PKG_VERSION"))
}

/// The line the operator log gets when the web interface starts.
pub fn start_line(address: SocketAddr, password: bool) -> String {
    let asked = match password {
        true => "a password is asked for",
        false => "no password is asked for",
    };
    let open = match !password && !address.ip().is_loopback() {
        true => format!(
            "; WARNING: anyone who can reach port {} of this machine controls the avatar: \
             set `password` in the `[web]` table, or listen on 127.0.0.1",
            address.port()
        ),
        false => String::new(),
    };
    format!("web: listening on http://{address}/, {asked}{open}")
}

/// Starts listening on the address of `config`. Commands and pages
/// arrive on `events` as `WebEvent`s.
pub fn listen(config: &WebConfig, events: Port, check: StepCheck) -> Result<Server, String> {
    let limits = Limits {
        request: http::REQUEST_LIMIT,
        keepalive: KEEPALIVE_EVERY,
    };
    listen_with(config, events, limits, check)
}

fn listen_with(config: &WebConfig, events: Port, limits: Limits, check: StepCheck) -> Result<Server, String> {
    let listener = TcpListener::bind(config.listen).map_err(|e| format!("cannot listen on {}: {e}", config.listen))?;
    let address = listener
        .local_addr()
        .map_err(|e| format!("cannot listen on {}: {e}", config.listen))?;
    let shared = Arc::new(Shared {
        auth: Auth::new(config.password.clone(), address.port()),
        events,
        connections: AtomicUsize::new(0),
        streams: AtomicUsize::new(0),
        waiting: AtomicUsize::new(0),
        stopping: AtomicBool::new(false),
        tags: [tag(PAGE), tag(SCRIPT), tag(STYLE)],
        sounds: config.sounds.clone(),
        limits,
        check,
        #[cfg(test)]
        logged: std::sync::Mutex::new(Vec::new()),
    });
    shared.log(start_line(address, config.password.is_some()));
    let accepting = shared.clone();
    thread::spawn(move || accept(&listener, &accepting));
    Ok(Server { shared, address })
}

impl Server {
    /// The bot is done: no new request is served, and the answers still
    /// owed get a moment to be written. The pages' streams end when the
    /// hub is closed, which is the main loop's to do first.
    pub fn stop(&self) {
        self.shared.stopping.store(true, Ordering::SeqCst);
        let deadline = Instant::now() + STOP_LIMIT;
        while self.shared.connections.load(Ordering::SeqCst) > 0 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
    }
}

/// The web interface as the bot sees it: the listener, and what the
/// pages are sent.
pub struct Web {
    server: Server,
    hub: hub::Hub,
}

impl Web {
    /// Starts listening on the address of `config`, keeping for the
    /// pages what is recorded from `started` on, in seconds since the
    /// epoch. With `money`, the web interface may pay: the pages are
    /// sent the transactions, beginning with these. `check` checks a line
    /// of a body written on the console.
    pub fn start(config: &WebConfig, events: Port, started: u64, money: Option<&[Transaction]>, check: StepCheck) -> Result<Web, String> {
        Ok(Web::with(listen(config, events, check)?, started, money))
    }

    fn with(server: Server, started: u64, money: Option<&[Transaction]>) -> Web {
        let mut hub = hub::Hub::new(started);
        if let Some(kept) = money {
            hub.allow_money(kept);
        }
        Web { server, hub }
    }
}

impl Module for Web {
    fn interface(&self) -> Interface {
        Interface::Web
    }

    /// The bot is done: the pages' streams end, and the answers still
    /// owed get a moment to be written.
    fn stop(&mut self) {
        self.hub.close();
        self.server.stop();
    }

    fn message(&mut self, record: &Record, _now: Instant) {
        self.hub.record(record);
    }

    fn transaction(&mut self, transaction: &Transaction) {
        self.hub.transaction(transaction);
    }

    fn group_message(&mut self, message: &GroupMessage) {
        self.hub.group(message);
    }

    /// The pages get the word that the groups, the dialogs or the
    /// requests changed.
    fn changed(&mut self, change: &Change) {
        match change {
            Change::Groups(_) => self.hub.groups_changed(),
            Change::Dialogs => self.hub.dialogs_changed(),
            Change::Requests => self.hub.requests_changed(),
            Change::Scripts => {
                if let Some(wait) = self.hub.scripts_changed(Instant::now()) {
                    let events = self.server.shared.events.clone();
                    thread::spawn(move || {
                        thread::sleep(wait);
                        events.send(WebEvent::ScriptsDue);
                    });
                }
            }
            Change::DialogBegan(_) | Change::DialogClosed(..) => {}
        }
    }

    /// The open pages are told to play the file.
    fn ding(&mut self, file: &str) {
        self.hub.ding(file);
    }

    /// Sends the open pages the status when it has changed. Nothing is
    /// put together while no page is open.
    fn turn(&mut self, view: &dyn View) {
        if self.hub.watched() {
            self.hub.status(&view.status(Interface::Web));
        }
    }

    /// A page's command is carried out as the control socket's are, and
    /// a page that opens its stream gets what it missed and the status.
    fn event(&mut self, event: Box<dyn Any + Send>, view: &dyn View) -> Option<Asked> {
        let Ok(event) = event.downcast::<WebEvent>() else {
            russel_core::info!("web: an event that is not the web interface's was dropped");
            return None;
        };
        match *event {
            WebEvent::Command { request, reply, own } => Some(Asked {
                request,
                reply,
                own,
                at_once: false,
            }),
            WebEvent::Subscribe { last, page } => {
                self.hub.subscribe(last.as_deref(), page, &view.status(Interface::Web));
                None
            }
            WebEvent::ScriptsDue => {
                self.hub.scripts_due(Instant::now());
                None
            }
        }
    }

    fn as_any(&mut self) -> &mut dyn Any {
        self
    }
}

fn accept(listener: &TcpListener, shared: &Arc<Shared>) {
    for stream in listener.incoming() {
        let mut stream = match stream {
            Ok(stream) => stream,
            Err(e) => {
                shared.log(format!("web: cannot accept a connection: {e}"));
                // Whatever is wrong, do not spin on it.
                thread::sleep(Duration::from_secs(1));
                continue;
            }
        };
        if shared.stopping.load(Ordering::SeqCst) {
            continue;
        }
        if shared.connections.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
            shared.connections.fetch_sub(1, Ordering::SeqCst);
            // A few bytes into the socket's buffer: this does not wait.
            let _ = stream.set_write_timeout(Some(Duration::from_secs(1)));
            let busy = http::Response::text(503, "too many connections to the web interface; try again\n");
            let _ = stream.write_all(&busy.encode());
            let _ = stream.shutdown(Shutdown::Write);
            continue;
        }
        let shared = shared.clone();
        thread::spawn(move || {
            serve(stream, &shared);
            shared.connections.fetch_sub(1, Ordering::SeqCst);
        });
    }
}

/// Writes `response` and ends the connection. `more_coming` when the
/// client may still be sending what was refused: it is heard out briefly,
/// so that the answer is not lost to a reset.
fn send(stream: &mut TcpStream, response: &http::Response, more_coming: bool) {
    let _ = stream.set_write_timeout(Some(WRITE_LIMIT));
    if stream.write_all(&response.encode()).is_err() {
        return;
    }
    let _ = stream.shutdown(Shutdown::Write);
    if more_coming {
        let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
        let mut rest = [0; 4096];
        let mut left = 16 * http::MAX_BODY;
        while let Ok(count @ 1..) = stream.read(&mut rest) {
            left = left.saturating_sub(count);
            if left == 0 {
                break;
            }
        }
    }
}

/// What a request comes to.
enum Outcome {
    Answer(http::Response),
    /// The event stream, for a page that got `last` as its last event and
    /// has the session `token`.
    Stream {
        last: Option<String>,
        token: Option<String>,
    },
}

/// Handles one connection: one request in, one answer out.
fn serve(mut stream: TcpStream, shared: &Arc<Shared>) {
    let peer = stream.peer_addr().map_or_else(|_| "?".to_string(), |peer| peer.ip().to_string());
    let deadline = Instant::now() + shared.limits.request;
    let request = http::read_request(&mut stream, |stream| {
        let left = deadline.saturating_duration_since(Instant::now());
        !left.is_zero() && stream.set_read_timeout(Some(left)).is_ok()
    });
    let request = match request {
        Ok(request) => request,
        Err(Bad::Gone) => return,
        Err(Bad::Refused(status, why)) => return send(&mut stream, &http::Response::text(status, format!("{why}\n")), true),
    };
    match handle(&request, &peer, shared) {
        Outcome::Answer(response) => send(&mut stream, &response, false),
        Outcome::Stream { last, token } => events(stream, last, token, shared),
    }
}

/// A piece of a request for the operator log: short, and on one line.
fn shown(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(100).collect()
}

fn handle(request: &http::Request, peer: &str, shared: &Arc<Shared>) -> Outcome {
    let answer = Outcome::Answer;
    let host = request.header("host");
    // Without a password, a name someone made to point at this address is
    // not answered: a page of theirs would be the bot's own page to the
    // browser.
    if !shared.auth.has_password() && !http::host_is_address(host) {
        shared.log(format!(
            "web: refused a request from {peer} for \"{}\": without a password the web interface answers only to an IP address or localhost",
            shown(host.unwrap_or_default())
        ));
        return answer(http::Response::text(403, http::HOST_REFUSED));
    }
    let route = match http::route(request.method, &request.path, request.query.is_some()) {
        Ok(route) => route,
        Err(status) => return answer(http::Response::status(status)),
    };
    // What changes anything comes from the page itself: its script marks
    // it, which a form or a script of another site cannot.
    if request.method == Method::Post && !request.marked(http::MARKER) {
        shared.log(format!(
            "web: refused a request from {peer} for \"{}{}\": it was not sent by the page of the web interface",
            shown(host.unwrap_or_default()),
            shown(&request.path)
        ));
        return answer(http::Response::text(
            403,
            "this request was not sent by the page of the web interface\n",
        ));
    }
    let now = Instant::now();
    let token = shared.auth.token(request.header("cookie"));
    let allowed = shared.auth.allows(token, now);
    let etag = request.header("if-none-match");
    match route {
        Route::Page => answer(http::Response::file("text/html; charset=utf-8", PAGE, &shared.tags[0], etag)),
        Route::Script => answer(http::Response::file(
            "text/javascript; charset=utf-8",
            SCRIPT,
            &shared.tags[1],
            etag,
        )),
        Route::Style => answer(http::Response::file("text/css; charset=utf-8", STYLE, &shared.tags[2], etag)),
        Route::Session => answer(http::Response::text(
            200,
            match (shared.auth.has_password(), allowed) {
                (false, _) => "open\n",
                (true, true) => "in\n",
                (true, false) => "login\n",
            },
        )),
        Route::Login => answer(login(request, peer, shared, now)),
        Route::Logout => {
            if token.is_some_and(|token| shared.auth.logout(token)) {
                shared.log(format!("web: logout from {peer}"));
            }
            answer(http::Response::empty(204).with("Set-Cookie", shared.auth.clear_cookie()))
        }
        _ if !allowed => answer(http::Response::text(401, "log in first\n")),
        Route::Command | Route::Console | Route::ConsoleBody => answer(command(route, request, shared)),
        Route::Sound => answer(sound(request, shared)),
        Route::Events => Outcome::Stream {
            last: request.header("last-event-id").or(request.parameter("last")).map(str::to_string),
            token: token.map(str::to_string),
        },
    }
}

/// A sound file `ding` would play, for a page to play: by the same rule,
/// read on this connection's thread. Everything else, and every file
/// without a sounds directory, is not found. A request another site's
/// page made is refused, as the page of no other site plays it.
fn sound(request: &http::Request, shared: &Arc<Shared>) -> http::Response {
    if matches!(request.header("sec-fetch-site"), Some("cross-site" | "same-site")) {
        return http::Response::status(403);
    }
    let (Some(dir), Some(name)) = (
        &shared.sounds,
        request.path.strip_prefix("/sounds/").and_then(http::percent_decoded),
    ) else {
        return http::Response::status(404);
    };
    // The name is judged once decoded: `%2f` is a `/` like any other.
    let Ok((path, format)) = russel_core::ding::sound_file(dir, &name) else {
        return http::Response::status(404);
    };
    let read = std::fs::metadata(&path).and_then(|found| Ok((found.clone(), std::fs::read(&path)?)));
    match read {
        // Read up to its end, the file may have grown past the limit.
        Ok((found, body)) if body.len() as u64 <= russel_core::ding::MAX_SOUND_FILE => {
            let changed = found
                .modified()
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |since| since.as_nanos());
            let etag = format!("\"{}-{changed:x}\"", body.len());
            http::Response::sound(format.content_type(), body, &etag, request.header("if-none-match"))
        }
        _ => http::Response::status(404),
    }
}

fn login(request: &http::Request, peer: &str, shared: &Arc<Shared>, now: Instant) -> http::Response {
    if !shared.auth.has_password() {
        return http::Response::text(400, "this web interface asks for no password\n");
    }
    let given = String::from_utf8_lossy(&request.body);
    match shared.auth.login(&given, now) {
        Login::Session(token) => {
            shared.log(format!("web: login from {peer}"));
            http::Response::empty(204).with("Set-Cookie", shared.auth.set_cookie(&token))
        }
        Login::Wrong => {
            shared.log(format!("web: wrong password from {peer}"));
            http::Response::text(403, "wrong password\n")
        }
        Login::TooMany { first } => {
            if first {
                shared.log(format!(
                    "web: too many wrong passwords: logins are refused until {} s after the last of them",
                    auth::WRONG_WINDOW.as_secs()
                ));
            }
            http::Response::text(429, "too many attempts; try again in a minute\n")
        }
        Login::Failed(reason) => {
            shared.log(format!("web: {reason}"));
            http::Response::text(500, "the bot could not make a session\n")
        }
    }
}

/// A console line with no block open: the command it is, or its answer
/// when there is nothing to carry out. Read as the XMPP control contact
/// reads a line.
fn console(words: &[String], shared: &Shared) -> Result<Request, Response> {
    if words == ["help"] {
        return Err(Response::Ok(Some(control::help())));
    }
    Request::decode(control::request_line(words).as_bytes()).map_err(|reason| {
        shared.log(format!("web: bad command: {reason}"));
        Response::Error(reason)
    })
}

/// The console line `handler NAME action -` or `sub NAME PARAM... -`,
/// which turns the box into a field for the whole body: the words that
/// open the block.
fn whole_form(line: &str) -> Option<Vec<String>> {
    let mut args = control::split(line).ok()?;
    if args.last().map(String::as_str) != Some("-") {
        return None;
    }
    args.pop();
    let texts: Vec<&str> = args.iter().map(String::as_str).collect();
    let fits = match texts[..] {
        ["handler", _, "action"] => true,
        ["sub", "list"] => false,
        ["sub", _, ref params @ ..] => params.iter().all(|param| russel_core::body::is_param(param)),
        _ => false,
    };
    fits.then_some(args)
}

/// Whether the bot has the sub `name`: asked with the page's own `sub
/// NAME show`, which is not logged.
fn has_sub(name: &str, shared: &Shared) -> bool {
    let show = Request::Sub(control::SubRequest::Show(name.to_string()));
    matches!(carry(show, true, shared), Response::Ok(_))
}

/// `words` as the bot reads them: with `call` in front of a word that is
/// no command where the bot has a sub of that name.
fn settled(words: &[String], shared: &Shared) -> Vec<String> {
    let mut words = words.to_vec();
    if let Some(at) = control::bare_call(&words) {
        if has_sub(&words[at], shared) {
            words.insert(at, "call".to_string());
        }
    }
    words
}

/// Whether the bot has the handler `name`: asked with the page's own
/// `show`, which is not logged.
fn has_handler(name: &str, shared: &Shared) -> Result<(), Response> {
    let show = Request::Handler(HandlerRequest::On {
        name: name.to_string(),
        form: HandlerForm::Show,
    });
    match carry(show, true, shared) {
        Response::Ok(_) => Ok(()),
        refused => Err(refused),
    }
}

/// The answer that a line was taken into the blocks, and carried out
/// nothing: `more`, how many blocks are open, how many of the open lines
/// open blocks outside every body, for the strip, `body` when a body is
/// open and `with` when not, and the open lines the page sends with the
/// next line.
fn taken(reader: &Reader) -> String {
    let (depth, heads) = (reader.depth().to_string(), reader.heads().to_string());
    let lines = reader.open_lines();
    let mut fields = vec!["more", &depth, &heads, kind_of(reader)];
    fields.extend(lines.iter().map(String::as_str));
    control::line_of(&fields)
}

/// Whether a block is open that is sent when it closes, a body, a sub or
/// an `if` block, as the page is told it.
fn kind_of(reader: &Reader) -> &'static str {
    match reader.outer_block() {
        Some(_) => "body",
        None => "with",
    }
}

/// The answer to a line that carried out a command while blocks were
/// open: `ran`, as `taken` says, with the command's answer in front of
/// the open lines.
fn ran(reader: &Reader, response: Response) -> String {
    let (depth, heads) = (reader.depth().to_string(), reader.heads().to_string());
    let (status, text) = match response {
        Response::Ok(text) => ("ok", text.unwrap_or_default()),
        Response::Error(text) => ("error", text),
    };
    let lines = reader.open_lines();
    let mut fields = vec!["ran", &depth, &heads, kind_of(reader), status, &text];
    fields.extend(lines.iter().map(String::as_str));
    control::line_of(&fields)
}

/// A console line. The page sends with it the lines of the blocks it has
/// open, as the answer to the line before gave them, and they are read
/// again from the first, so that nothing is kept here between lines.
/// With no block open, a command is answered as the control socket
/// answers it. A line that opens a block, or is taken into one, is
/// answered as `taken` says; a command carried out while a block is open,
/// the line that closes a body among them, as `ran` says; and a line that
/// is wrong while a block is open, `refused` and the reason. The lines of
/// a body are checked here, and reach the bot only with the line that
/// closes it.
fn console_line(open: &[String], line: &str, shared: &Shared) -> String {
    let mut reader = Reader::new();
    for (number, open) in open.iter().enumerate() {
        if let Err(reason) = reader.feed(open) {
            return control::line_of(&["refused", &format!("line {} of the open blocks: {reason}", number + 1)]);
        }
    }
    let blocks = reader.depth() > 0;
    // Wrong while no block is open: an error, as a command's.
    let wrong = |reason: String| match blocks {
        true => control::line_of(&["refused", &reason]),
        false => Response::Error(reason).encode(),
    };
    if !blocks {
        if line.trim().is_empty() {
            return Response::Error("there is no command; send `help` for the list".to_string()).encode();
        }
        if let Some(opening) = whole_form(line) {
            let found = match opening[0].as_str() {
                "handler" => has_handler(&opening[1], shared),
                _ => Ok(()),
            };
            let mut fields = vec!["body", &opening[1], "whole"];
            fields.extend(opening.iter().map(String::as_str));
            return match found {
                Ok(()) => control::line_of(&fields),
                Err(refused) => refused.encode(),
            };
        }
    }
    let read = match reader.feed(line) {
        Ok(read) => read,
        Err(reason) => return wrong(reason),
    };
    // A word that is no command is a call where the bot has a sub of
    // that name.
    let checked = match &read {
        Did::Line { words, handler } => (shared.check)(handler, &settled(words, shared)),
        Did::Opened {
            words,
            around: Some(around),
        } => (shared.check)(around, words),
        // The line of a branch, or one that opens an `if` block: its
        // condition.
        Did::Branch { words, around } => (shared.check)(around.as_deref().unwrap_or_default(), words),
        Did::Block { words, around } if words[0] == "if" => (shared.check)(around.as_deref().unwrap_or_default(), words),
        _ => Ok(()),
    };
    if let Err(reason) = checked {
        return wrong(reason);
    }
    let response = match read {
        Did::Command(words) => match console(&words, shared) {
            Ok(command) => carry(command, false, shared),
            Err(response) => response,
        },
        Did::Opened { words, around: None } => match has_handler(&words[1], shared) {
            Ok(()) => return taken(&reader),
            Err(Response::Error(reason) | Response::Ok(Some(reason))) if blocks => return wrong(reason),
            Err(refused) => return refused.encode(),
        },
        // A sub or an `if` block opens with no question to the bot.
        Did::Block { around: None, .. } => return taken(&reader),
        Did::Closed(Some(command)) => match Request::decode(control::request_line(&command).as_bytes()) {
            Ok(set) => carry(set, false, shared),
            Err(reason) => Response::Error(reason),
        },
        Did::Nothing if !blocks => Response::Ok(None),
        _ => return taken(&reader),
    };
    match blocks || reader.depth() > 0 {
        true => ran(&reader, response),
        false => response.encode(),
    }
}

/// Hands a command to the main loop and waits for its answer.
fn carry(command: Request, own: bool, shared: &Shared) -> Response {
    if shared.waiting.fetch_add(1, Ordering::SeqCst) >= MAX_WAITING {
        shared.waiting.fetch_sub(1, Ordering::SeqCst);
        return Response::Error(format!("the bot is busy: {MAX_WAITING} commands wait for their answers; try again"));
    }
    let (reply, answered) = mpsc::channel();
    // A call and an `if` block are answered when they have ended, however
    // long that takes.
    let later = command.answered_later();
    let event = WebEvent::Command {
        request: command,
        reply,
        own,
    };
    let response = match shared.events.send(event) {
        true if later => answered
            .recv()
            .unwrap_or_else(|_| Response::Error("the bot did not answer".to_string())),
        true => answered
            .recv_timeout(ANSWER_LIMIT)
            .unwrap_or_else(|_| Response::Error("the bot did not answer".to_string())),
        false => Response::Error("the bot is shutting down".to_string()),
    };
    shared.waiting.fetch_sub(1, Ordering::SeqCst);
    response
}

/// Carries out a command of the page and gives its answer, as the line
/// the control socket would write.
fn command(route: Route, request: &http::Request, shared: &Arc<Shared>) -> http::Response {
    let answer = |response: Response| http::Response::text(200, response.encode());
    let text = std::str::from_utf8(&request.body);
    match (route, text) {
        (Route::ConsoleBody, Ok(text)) => {
            let mut fields = control::fields_of(text);
            let line = fields.pop().unwrap_or_default();
            return http::Response::text(200, console_line(&fields, &line, shared));
        }
        (Route::Console, Ok(line)) => return http::Response::text(200, console_line(&[], line, shared)),
        _ => {}
    }
    let decoded = match (route, text) {
        (_, Err(_)) => Err(Response::Error("the command is not valid UTF-8".to_string())),
        (_, Ok(line)) => Request::decode(line.as_bytes()).map_err(|reason| {
            shared.log(format!("web: bad command: {reason}"));
            Response::Error(reason)
        }),
    };
    let command = match decoded {
        Ok(command) => command,
        Err(response) => return answer(response),
    };
    let own = request.marked(http::OWN_MARKER);
    if own && !http::may_be_own(&command) {
        let reason = format!(
            "`{}` cannot be sent as the page's own; only `scan avatars`, `friends`, `payees`, `group list`, `group invitations`, `dialog list`, `dialog list all`, `perms waiting`, `global`, `global NAME show`, `sub list`, `sub NAME show`, `handler list`, `handler NAME show`, `handler NAME param` and `handler NAME param PARAM show` can",
            command.name()
        );
        shared.log(format!("web: bad command: {reason}"));
        return answer(Response::Error(reason));
    }
    answer(carry(command, own, shared))
}

/// Serves a page's event stream until the page is gone, its session has
/// ended, it does not keep up, or the bot stops.
fn events(mut stream: TcpStream, last: Option<String>, token: Option<String>, shared: &Arc<Shared>) {
    if shared.streams.fetch_add(1, Ordering::SeqCst) >= MAX_STREAMS {
        shared.streams.fetch_sub(1, Ordering::SeqCst);
        return send(&mut stream, &http::Response::text(503, "too many open pages; try again\n"), false);
    }
    let (page, queue) = mpsc::sync_channel(hub::QUEUE);
    let subscribed = shared.events.send(WebEvent::Subscribe { last, page });
    let _ = stream.set_write_timeout(Some(WRITE_LIMIT));
    let mut alive = subscribed && stream.write_all(&http::stream_head()).is_ok();
    while alive {
        let written = match queue.recv_timeout(shared.limits.keepalive) {
            Ok(event) => stream.write_all(event.as_bytes()),
            Err(RecvTimeoutError::Timeout) => stream.write_all(hub::KEEPALIVE.as_bytes()),
            // The hub let the page go: it did not keep up, or the bot stops.
            Err(RecvTimeoutError::Disconnected) => break,
        };
        alive = written.is_ok() && stream.flush().is_ok() && shared.auth.allows(token.as_deref(), Instant::now());
    }
    shared.streams.fetch_sub(1, Ordering::SeqCst);
}

#[cfg(test)]
mod bot_tests;
#[cfg(test)]
pub(crate) mod tests;
