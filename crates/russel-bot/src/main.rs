//! rslbot: logs an avatar in to a Second Life or OpenSimulator grid, gets it
//! to a target region, sits it on a target object and keeps it there.

mod config;
mod ctl;
#[cfg(feature = "local-sound")]
mod player;

use russel_core::bot::{self, open_logs, wall_clock, Bot, EXIT_FATAL, EXIT_OK};
use russel_core::event::Event;
use russel_core::module::Module;
#[cfg(any(feature = "web", feature = "xmpp"))]
use russel_core::module::Port;
#[cfg(any(feature = "web", feature = "xmpp"))]
use russel_core::payments::Interface;
#[cfg(feature = "web")]
use russel_core::payments::PaymentsConfig;
use russel_core::{control, info, log};
use russel_protocol::login;
#[cfg(feature = "web")]
use russel_web::{Web, WebConfig};
#[cfg(feature = "xmpp")]
use russel_xmpp::gateway::Gateway;
use std::io::{BufRead, IsTerminal};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::time::Instant;

const EXIT_CONFIG: i32 = 2;

const USAGE: &str = "\
Usage: rslbot [--verbose] [CONFIG]
       rslbot hash
       rslbot ctl [COMMAND [ARGUMENT...]]

Runs the bot from CONFIG (default: russelbot.toml).
`rslbot hash` reads a password from standard input and prints the value to
put in the config as `password_hash`.
`rslbot ctl` sends a command to a running bot, and without one takes
commands at a prompt or from standard input; see `rslbot ctl --help`.

Options:
  -v, --verbose   also log individual simulator packets
  -h, --help      show this help";

fn main() {
    std::process::exit(run_cli(std::env::args().skip(1).collect()));
}

/// The arguments of a `ctl` invocation. Everything after `ctl` belongs to
/// the command, whatever it looks like.
fn ctl_arguments(args: &[String]) -> Option<&[String]> {
    match args.split_first() {
        Some((first, rest)) if first == "ctl" => Some(rest),
        _ => None,
    }
}

fn run_cli(args: Vec<String>) -> i32 {
    if let Some(command) = ctl_arguments(&args) {
        if command.is_empty() {
            return shell_command();
        }
        if let Some((opening, whole)) = ctl::body_form(command) {
            return body_command(opening, whole);
        }
        return control::client(command, control::address(), &mut std::io::stdout(), &mut std::io::stderr());
    }
    let mut positional = Vec::new();
    for arg in &args {
        match arg.as_str() {
            "-v" | "--verbose" => log::set_verbose(true),
            "-h" | "--help" => {
                println!("{USAGE}");
                return EXIT_OK;
            }
            option if option.starts_with('-') => {
                eprintln!("rslbot: unknown option {option}\n\n{USAGE}");
                return EXIT_CONFIG;
            }
            _ => positional.push(arg.as_str()),
        }
    }
    match positional[..] {
        [] => run_bot(Path::new(config::DEFAULT_CONFIG_PATH)),
        ["hash"] => hash_command(),
        [path] => run_bot(Path::new(path)),
        _ => {
            eprintln!("rslbot: too many arguments\n\n{USAGE}");
            EXIT_CONFIG
        }
    }
}

/// `rslbot ctl handler NAME action` or `rslbot ctl sub NAME PARAM...`,
/// the block `opening` opens, with `-` when `whole`: the body asked for in
/// a terminal, read line by line from a pipe, or read whole.
fn body_command(opening: &[String], whole: bool) -> i32 {
    let address = control::address();
    let mut ask = |args: &[String]| control::ask(args, address.clone());
    let (mut out, mut err) = (std::io::stdout(), std::io::stderr());
    let stdin = std::io::stdin();
    if whole {
        return ctl::read_body(opening, &mut stdin.lock(), &mut ask, &mut out, &mut err);
    }
    if !stdin.is_terminal() {
        let input = ctl::Input::Pipe(&mut stdin.lock());
        return ctl::write_body(opening, input, ctl::step_check(), &mut ask, &mut out, &mut err);
    }
    let mut terminal = match ctl::Terminal::new() {
        Ok(terminal) => terminal,
        Err(reason) => {
            eprintln!("rslbot: {reason}");
            return 1;
        }
    };
    let input = ctl::Input::Terminal(&mut terminal);
    ctl::write_body(opening, input, ctl::step_check(), &mut ask, &mut out, &mut err)
}

/// `rslbot ctl` with no command: the prompt in a terminal, a script
/// from anything else.
fn shell_command() -> i32 {
    let address = control::address();
    let mut ask = |args: &[String]| control::ask(args, address.clone());
    let (mut out, mut err) = (std::io::stdout(), std::io::stderr());
    let stdin = std::io::stdin();
    if !stdin.is_terminal() {
        let mut clock = ctl::Clock::new(false);
        let input = ctl::Input::Pipe(&mut stdin.lock());
        return ctl::shell(input, ctl::step_check(), &mut ask, &mut clock, &mut out, &mut err);
    }
    let mut terminal = match ctl::Terminal::new() {
        Ok(terminal) => terminal,
        Err(reason) => {
            eprintln!("rslbot: {reason}");
            return 1;
        }
    };
    let mut clock = ctl::Clock::new(true);
    let input = ctl::Input::Terminal(&mut terminal);
    ctl::shell(input, ctl::step_check(), &mut ask, &mut clock, &mut out, &mut err)
}

/// Reads a password from standard input and prints its hash.
fn hash_command() -> i32 {
    let stdin = std::io::stdin();
    let password = if stdin.is_terminal() {
        rpassword::prompt_password("Password: ")
    } else {
        let mut line = String::new();
        stdin.lock().read_line(&mut line).map(|_| line)
    };
    let password = match password {
        Ok(password) => password,
        Err(e) => {
            eprintln!("rslbot: cannot read the password: {e}");
            return EXIT_FATAL;
        }
    };
    let password = password.strip_suffix('\n').unwrap_or(&password);
    let password = password.strip_suffix('\r').unwrap_or(password);
    if password.is_empty() {
        eprintln!("rslbot: the password is empty");
        return EXIT_FATAL;
    }
    println!("{}", login::hash_password(password));
    EXIT_OK
}

fn install_signal_handler(events: Sender<Event>) {
    let seen = AtomicBool::new(false);
    let result = ctrlc::set_handler(move || {
        // A second signal during shutdown exits at once.
        if seen.swap(true, Ordering::SeqCst) || events.send(Event::Signal).is_err() {
            std::process::exit(EXIT_OK);
        }
    });
    if let Err(e) = result {
        info!("cannot install the signal handler: {e}");
    }
}

/// What the bot writes when it starts with a web interface that may pay
/// and asks for no password.
#[cfg(feature = "web")]
fn open_web_warning(payments: Option<&PaymentsConfig>, web: Option<&WebConfig>) -> Option<&'static str> {
    let pays = payments.is_some_and(|payments| payments.may(Interface::Web));
    let open = web.is_some_and(|web| web.password.is_none());
    (pays && open).then_some(
        "warning: `web` may pay and `[web]` has no `password`: whoever reaches the web interface \
         can pay; set `web.password`",
    )
}

/// Dings on this machine, in a build that has them: the device is
/// opened at the first one. Without them the sink `local` is refused.
fn give_player(bot: &mut Bot) {
    #[cfg(feature = "local-sound")]
    bot.set_player(Box::new(player::LocalPlayer::start()));
    #[cfg(not(feature = "local-sound"))]
    let _ = bot;
}

fn run_bot(config_path: &Path) -> i32 {
    let config::Loaded {
        config,
        #[cfg(feature = "xmpp")]
        xmpp,
        #[cfg(feature = "web")]
        web,
        deprecated,
    } = match config::load(config_path) {
        Ok(loaded) => loaded,
        Err(e) => {
            eprintln!("rslbot: {e}");
            return EXIT_CONFIG;
        }
    };
    // Before anything touches the network: a log that cannot be written,
    // or a transactions file that is something else, is a config error.
    let (logs, back) = match open_logs(&config) {
        Ok(opened) => opened,
        Err(e) => {
            eprintln!("rslbot: {}: {e}", config_path.display());
            return EXIT_CONFIG;
        }
    };
    let (events, incoming) = mpsc::channel();
    // Held until the bot is done: dropping it removes the socket file.
    let _control = if config.socket {
        match control::address().and_then(|address| control::listen(&address, events.clone())) {
            Ok(server) => Some(server),
            Err(e) => {
                eprintln!("rslbot: {}: `socket`: {e}", config_path.display());
                return EXIT_CONFIG;
            }
        }
    } else {
        None
    };
    // The modules the config asks for, of those the program is built
    // with: the XMPP gateway before the web interface. The web interface
    // listens from here on, and its address is likewise a config error
    // when it cannot be listened on.
    #[cfg_attr(not(any(feature = "web", feature = "xmpp")), allow(unused_mut))]
    let mut modules: Vec<Box<dyn Module>> = Vec::new();
    #[cfg(feature = "xmpp")]
    if let Some(xmpp) = &xmpp {
        let port = Port::new(events.clone(), Interface::Xmpp);
        modules.push(Box::new(Gateway::new(xmpp, port, ctl::step_check())));
    }
    // The pages are served the files `ding` plays.
    #[cfg(feature = "web")]
    let web = web.map(|web| WebConfig {
        sounds: config.sounds_dir.clone(),
        ..web
    });
    #[cfg(feature = "web")]
    if let Some(web) = &web {
        let port = Port::new(events.clone(), Interface::Web);
        // With `web` among the interfaces that may pay, the pages are
        // sent the transactions, beginning with the ones on file.
        let pays = config.payments.as_ref().is_some_and(|payments| payments.may(Interface::Web));
        match Web::start(web, port, wall_clock(), pays.then(|| back.newest()), ctl::step_check()) {
            Ok(web) => modules.push(Box::new(web)),
            Err(e) => {
                eprintln!("rslbot: {}: `web.listen`: {e}", config_path.display());
                return EXIT_CONFIG;
            }
        }
    }
    install_signal_handler(events.clone());
    for note in &deprecated {
        info!("{}: {note}", config_path.display());
    }
    #[cfg(feature = "web")]
    let warning = open_web_warning(config.payments.as_ref(), web.as_ref());
    // The handlers are in every build: the commands they answer are
    // no module's.
    let handlers = russel_handlers::all(&config);
    let mut bot = Bot::new(config, logs, events, modules, handlers);
    give_player(&mut bot);
    bot.start_payments(&back, wall_clock());
    #[cfg(feature = "web")]
    if let Some(warning) = warning {
        info!("{warning}");
    }
    // Still before anything touches the network: a setting command of the
    // startup script that is refused is a config error.
    if let Err(e) = bot.startup_head(Instant::now()) {
        let key = bot.startup_key();
        eprintln!("rslbot: {}: `{key}`: line {}: {}", config_path.display(), e.line, e.reason);
        return EXIT_CONFIG;
    }
    bot::run(&mut bot, &incoming)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ACCOUNT: &str = "user = \"Sit Bot\"\npassword = \"secret\"\n";

    fn strings(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| word.to_string()).collect()
    }

    #[cfg(feature = "web")]
    #[test]
    fn an_open_web_interface_that_may_pay_is_warned_of() {
        let loaded = |text: &str| config::parse(&format!("{ACCOUNT}{text}")).unwrap();
        let warning = |text: &str| {
            let loaded = loaded(text);
            open_web_warning(loaded.payments.as_ref(), loaded.web.as_ref())
        };
        let pays = "[payments]\nlimit = \"unlimited\"\nperms = [\"ctl\", \"web\"]\n";
        let open = "[web]\nlisten = \"127.0.0.1:8080\"\n";
        assert!(warning(&format!("{pays}{open}")).unwrap().contains("web.password"));
        // A password is asked for, `web` may not pay, or there is no
        // web interface.
        assert_eq!(warning(&format!("{pays}{open}password = \"p\"\n")), None);
        assert_eq!(
            warning(&format!("[payments]\nlimit = \"unlimited\"\nperms = [\"ctl\"]\n{open}")),
            None
        );
        assert_eq!(warning(pays), None);
        assert_eq!(warning(open), None);
    }

    #[test]
    fn everything_after_ctl_belongs_to_the_command() {
        let args = strings(&["ctl", "say", "-v", "/1", "x", "--help"]);
        assert_eq!(ctl_arguments(&args), Some(&args[1..]));
        assert_eq!(ctl_arguments(&strings(&["ctl"])), Some(&[][..]));
        // Only as the first argument.
        assert_eq!(ctl_arguments(&strings(&["-v", "ctl", "say", "x"])), None);
        assert_eq!(ctl_arguments(&strings(&["bot.toml"])), None);
        assert_eq!(ctl_arguments(&[]), None);
    }

    /// The answer to `ding` with these arguments, through a bot that has
    /// the player of this build and a sounds directory whose `bell.ogg`
    /// is text, and no web interface.
    fn ding_answer(name: &str, args: &str) -> russel_core::control::Response {
        use russel_core::control::{Request, Response};
        let dir = temp_dir(name);
        std::fs::write(dir.join("bell.ogg"), "not a sound").unwrap();
        let config = russel_core::config::Config {
            sounds_dir: Some(dir.clone()),
            ..russel_core::config::testing::bare()
        };
        let (events, incoming) = mpsc::channel();
        let mut bot = Bot::new(config, russel_core::msglog::Logs::none(), events, Vec::new(), Vec::new());
        give_player(&mut bot);
        let (reply, answer) = mpsc::channel();
        let request = Request::decode(format!("ding\t{args}").replace(' ', "\t").as_bytes()).unwrap();
        bot.control(request, reply, Instant::now());
        // A ding for this machine waits for the player's word.
        let response = answer.try_recv().unwrap_or_else(|_| {
            let word = incoming.recv_timeout(std::time::Duration::from_secs(10)).unwrap();
            bot.handle(word);
            answer.try_recv().unwrap()
        });
        std::fs::remove_dir_all(dir).unwrap();
        assert!(matches!(response, Response::Ok(_) | Response::Error(_)));
        response
    }

    fn ding_error(name: &str, args: &str) -> String {
        match ding_answer(name, args) {
            russel_core::control::Response::Error(reason) => reason,
            other => panic!("{args}: expected an error, got {other:?}"),
        }
    }

    #[cfg(not(feature = "local-sound"))]
    #[test]
    fn a_build_without_local_sounds_refuses_the_local_sink_only() {
        let reason = ding_error("no-local", "bell.ogg local");
        assert!(reason.contains("built without") && reason.contains("`local-sound`"), "{reason}");
        // `web` is refused for the missing `[web]` table, not for this.
        let reason = ding_error("no-local-web", "bell.ogg web");
        assert!(reason.contains("`[web]`") && !reason.contains("local-sound"), "{reason}");
    }

    #[cfg(feature = "local-sound")]
    #[test]
    fn a_build_with_local_sounds_hands_the_file_to_its_player() {
        // The player decodes the file before it opens any device.
        let reason = ding_error("local", "bell.ogg local");
        assert!(reason.starts_with("`bell.ogg`: cannot decode the file"), "{reason}");
    }

    #[test]
    fn a_number_sign_from_the_shell_is_an_argument() {
        // Scenario "Number sign as an argument": the words after `ctl`
        // are sent as they are, with no comment read in them.
        let args = strings(&["say", "#1", "is", "here", "#", "too"]);
        let request = control::Request::decode(control::request_line(&args).as_bytes());
        assert_eq!(request, Ok(control::Request::Say("#1 is here # too".to_string())));
    }

    #[test]
    fn the_usage_names_the_shell() {
        // Scenario "Usage" of `control-socket`: the help of `ctl`.
        assert!(USAGE.contains("rslbot ctl [COMMAND [ARGUMENT...]]"));
        let usage = control::CTL_USAGE;
        assert!(usage.starts_with("Usage: rslbot ctl\n"), "{usage}");
        for word in ["rslbot ctl shutdown", "`with WORDS...`", "comment", "`exit`", "`help`", "`sleep"] {
            assert!(usage.contains(word), "{word}");
        }
    }

    // ------------------------------------------- config errors at start

    /// A temporary directory of this test's own.
    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("rslbot-start-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn exit_of(name: &str, config: &str) -> i32 {
        let dir = temp_dir(name);
        let path = dir.join("russelbot.toml");
        std::fs::write(&path, config).unwrap();
        let code = run_bot(&path);
        std::fs::remove_dir_all(dir).unwrap();
        code
    }

    #[test]
    fn a_log_that_cannot_be_opened_stops_the_bot_before_the_network() {
        let missing = std::env::temp_dir().join(format!("rslbot-no-such-dir-{}", std::process::id()));
        let new = format!("{ACCOUNT}[logs]\nim = \"{}/im.tsv\"\n", missing.display());
        let old = format!("{ACCOUNT}log_im = \"{}/im.tsv\"\n", missing.display());
        assert_eq!(exit_of("new-key", &new), EXIT_CONFIG);
        assert_eq!(exit_of("old-key", &old), EXIT_CONFIG);
        let error = |text: &str| open_logs(&config::parse(text).unwrap()).err().unwrap();
        assert!(error(&new).starts_with("`logs.im`: cannot open"), "{}", error(&new));
        assert!(error(&old).starts_with("`log_im`: cannot open"), "{}", error(&old));
    }

    #[test]
    fn a_transactions_file_that_is_something_else_stops_the_bot() {
        let dir = temp_dir("not-tx");
        let path = dir.join("chat.tsv");
        std::fs::write(&path, russel_core::msglog::header()).unwrap();
        let text = format!("{ACCOUNT}[logs]\ntransactions = \"{}\"\n", path.display());
        let error = open_logs(&config::parse(&text).unwrap()).err().unwrap();
        assert!(error.starts_with("`logs.transactions`:") && error.contains("chat.tsv"), "{error}");
        assert_eq!(exit_of("not-tx-run", &text), EXIT_CONFIG);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A table of a module the program is built without: refused before
    /// anything is listened on or logged in to.
    #[cfg(not(all(feature = "web", feature = "xmpp")))]
    #[test]
    fn a_table_of_a_module_left_out_stops_the_bot_before_the_network() {
        let table = match cfg!(feature = "xmpp") {
            true => "[web]\nlisten = \"127.0.0.1:1\"\n",
            false => "[xmpp]\ncomponent = \"bot.rig.test\"\nsecret = \"s\"\nowners = [\"me@rig.test\"]\n",
        };
        // A login URL nothing listens on: reaching it would not end here.
        let text = format!("{ACCOUNT}login_url = \"http://127.0.0.1:1/\"\n{table}");
        assert_eq!(exit_of("left-out", &text), EXIT_CONFIG);
    }
}
