//! Logs an avatar in and prints the local chat it hears, with nothing but
//! this library: no config file, no control socket and no log file.
//!
//! ```sh
//! echo secret | cargo run -p russel-protocol --example hear -- \
//!     http://127.0.0.1:9000/ "Sit Bot" 60
//! ```
//!
//! The password is read from standard input. The avatar goes where it was
//! last and is logged out after the seconds given; without them it stays
//! until the simulator lets go of it.

use russel_protocol::caps;
use russel_protocol::login::{self, Credentials, Outcome, Start};
use russel_protocol::net::{NetEvent, RealNet, Sink};
use russel_protocol::session::{Session, SessionEvent, Source};
use std::io::BufRead;
use std::process::ExitCode;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

const USAGE: &str = "usage: hear LOGIN_URL \"FIRST LAST\" [SECONDS]   (the password on standard input)";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (login_url, name, seconds) = match &args[..] {
        [url, name] => (url, name, None),
        [url, name, seconds] => match seconds.parse::<u64>() {
            Ok(seconds) => (url, name, Some(seconds)),
            Err(_) => return usage(),
        },
        _ => return usage(),
    };
    let (first_name, last_name) = name.split_once(' ').unwrap_or((name, "Resident"));
    let mut password = String::new();
    if std::io::stdin().lock().read_line(&mut password).is_err() {
        return usage();
    }
    let credentials = Credentials {
        login_url: login_url.clone(),
        first_name: first_name.to_string(),
        last_name: last_name.to_string(),
        password_hash: login::hash_password(password.trim_end_matches(['\r', '\n'])),
    };

    // The login: one HTTP request, answered with where the simulator is.
    let agent = caps::http_agent(Duration::from_secs(30));
    let info = match login::login(&agent, &credentials, Start::Last, None) {
        Outcome::Success(info) => info,
        Outcome::NeedsOperator(failure) | Outcome::Refused(failure) | Outcome::Temporary(failure) => {
            eprintln!("login failed ({}): {}", failure.reason, failure.message);
            return ExitCode::FAILURE;
        }
    };

    // The session: its threads report on a channel, and whoever holds the
    // session hands it what arrives and lets it keep its timers.
    let (events, incoming) = mpsc::channel::<NetEvent>();
    let net = RealNet::new(Sink::channel(events));
    let mut session = Session::new(net, &info, name, None, false, 1, Instant::now());
    let leave_at = seconds.map(|seconds| Instant::now() + Duration::from_secs(seconds));
    let mut leaving = false;
    loop {
        let now = Instant::now();
        session.tick(now);
        for event in session.take_events() {
            match event {
                SessionEvent::RegionEntered(region) => println!("* in {region}"),
                SessionEvent::Chat(message) => println!("{}: {}", speaker(&message.source), message.text),
                SessionEvent::LoggedOut => {
                    println!("* logged out");
                    return ExitCode::SUCCESS;
                }
                SessionEvent::Lost(reason) => {
                    eprintln!("the simulator is gone: {reason}");
                    return ExitCode::FAILURE;
                }
                _ => {}
            }
        }
        if !leaving && leave_at.is_some_and(|at| now >= at) {
            session.start_logout(now);
            leaving = true;
        }
        let mut wake = session.next_deadline();
        if let (Some(at), false) = (leave_at, leaving) {
            wake = wake.min(at);
        }
        match incoming.recv_timeout(wake.saturating_duration_since(Instant::now())) {
            Ok(NetEvent::Datagram { generation, data }) => session.handle_datagram(generation, &data, Instant::now()),
            Ok(NetEvent::Caps { generation, event }) => session.handle_caps(generation, event, Instant::now()),
            // The answers of the workers that ask the grid over HTTP,
            // which this program does not start.
            Ok(_) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return ExitCode::FAILURE,
        }
    }
}

fn usage() -> ExitCode {
    eprintln!("{USAGE}");
    ExitCode::from(2)
}

fn speaker(source: &Source) -> &str {
    match source {
        Source::Avatar { name, .. } | Source::Object { name, .. } | Source::System { name } => name,
    }
}
