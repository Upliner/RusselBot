//! `ding`: a sound file of the sounds directory played once on this
//! machine (`local`) or in the open pages of the web interface (`web`),
//! to get the operator's attention. The bot checks the file and the sinks
//! and hands the file on; a module plays it in its pages, and a `Player`
//! the program gives the bot plays it here. Neither decoding nor an audio
//! device is any concern of this crate.

use crate::event::Event;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

/// The largest sound file `ding` plays or the web interface serves.
pub const MAX_SOUND_FILE: u64 = 8 * 1024 * 1024;

/// How long a ding waits for the player to say that the sound plays.
pub const PLAYER_DEADLINE: std::time::Duration = std::time::Duration::from_secs(5);

/// Where a ding is played.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sink {
    /// The default audio output device of this machine.
    Local,
    /// The open pages of the web interface.
    Web,
}

impl Sink {
    /// The sink a word names.
    pub fn read(word: &str) -> Result<Sink, String> {
        match word {
            "local" => Ok(Sink::Local),
            "web" => Ok(Sink::Web),
            other => Err(format!("`{other}` is no sink of `ding`: the sinks are `local` and `web`")),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Sink::Local => "local",
            Sink::Web => "web",
        }
    }
}

/// What `ding` takes.
pub const FORM: &str = "`ding` takes a file and at least one sink: `ding FILE SINK [SINK...]`, a sink being `local` or `web`";

/// The sinks these words name, each once, in the order first given; at
/// least one.
pub fn sinks<S: AsRef<str>>(words: &[S]) -> Result<Vec<Sink>, String> {
    if words.is_empty() {
        return Err(FORM.to_string());
    }
    let mut sinks = Vec::new();
    for word in words {
        let sink = Sink::read(word.as_ref())?;
        if !sinks.contains(&sink) {
            sinks.push(sink);
        }
    }
    Ok(sinks)
}

/// The sinks as an answer and the operator log name them.
pub fn listed(sinks: &[Sink]) -> String {
    sinks.iter().map(|sink| sink.name()).collect::<Vec<_>>().join(", ")
}

/// The formats `ding` plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Wav,
    Ogg,
}

impl Format {
    /// The content type the web interface serves a file of it with.
    pub fn content_type(self) -> &'static str {
        match self {
            Format::Wav => "audio/wav",
            Format::Ogg => "audio/ogg",
        }
    }
}

/// The format of a file name `ding` takes, without looking at any file:
/// one name, not a path, not hidden, ending in `.wav`, `.ogg` or `.oga`
/// in any letter case.
pub fn format_of(name: &str) -> Result<Format, String> {
    if name.is_empty() {
        return Err("FILE is empty: name a file of the sounds directory".to_string());
    }
    if name.contains(['/', '\\']) || name == ".." {
        return Err(format!("`{name}`: FILE is a file name in the sounds directory, not a path"));
    }
    if name.starts_with('.') {
        return Err(format!("`{name}`: FILE cannot start with `.`"));
    }
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".wav") {
        Ok(Format::Wav)
    } else if lower.ends_with(".ogg") || lower.ends_with(".oga") {
        Ok(Format::Ogg)
    } else {
        Err(format!("`{name}`: a sound file ends in `.wav`, `.ogg` or `.oga`"))
    }
}

/// The file `name` stands for in `dir`, and its format: refused, with the
/// reason, where `ding` refuses it. Only that one entry of `dir` is
/// looked at.
pub fn sound_file(dir: &Path, name: &str) -> Result<(PathBuf, Format), String> {
    let format = format_of(name)?;
    let path = dir.join(name);
    // A link is followed: the operator chose what is in the directory.
    let found = match std::fs::metadata(&path) {
        Ok(found) => found,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(format!("`{name}` is not in the sounds directory"));
        }
        Err(e) => return Err(format!("`{name}`: cannot read it: {e}")),
    };
    if !found.is_file() {
        return Err(format!("`{name}` in the sounds directory is not a file"));
    }
    if found.len() > MAX_SOUND_FILE {
        return Err(format!("`{name}` is {} bytes long; the limit is 8 MiB", found.len()));
    }
    Ok((path, format))
}

/// What plays a ding on this machine. `play` hands the file on and
/// returns at once; `done` is told when the sound plays, or why it does
/// not.
pub trait Player: Send {
    fn play(&mut self, path: PathBuf, done: Done);
}

/// The way a player tells the bot that a ding plays, or why it does not.
/// Only the first word of a ding counts: a late one is dropped.
pub struct Done {
    events: Sender<Event>,
    id: u64,
}

impl Done {
    pub fn new(events: Sender<Event>, id: u64) -> Done {
        Done { events, id }
    }

    /// The ding this is about.
    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn send(self, result: Result<(), String>) {
        // The bot may be gone; nothing waits then.
        let _ = self.events.send(Event::Ding { id: self.id, result });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> Vec<String> {
        text.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn sinks_are_read_once_each_in_order() {
        assert_eq!(sinks(&words("local web")), Ok(vec![Sink::Local, Sink::Web]));
        assert_eq!(sinks(&words("web local web")), Ok(vec![Sink::Web, Sink::Local]));
        assert_eq!(sinks(&words("local local")), Ok(vec![Sink::Local]));
        assert_eq!(sinks::<String>(&[]), Err(FORM.to_string()));
        let msg = sinks(&words("local phone")).unwrap_err();
        assert!(msg.contains("`phone`") && msg.contains("`local`") && msg.contains("`web`"), "{msg}");
        // Written as they are: no other letter case.
        assert!(sinks(&words("Local")).is_err());
        assert_eq!(listed(&[Sink::Local, Sink::Web]), "local, web");
    }

    #[test]
    fn a_file_name_is_one_name_of_a_sound_format() {
        assert_eq!(format_of("bell.ogg"), Ok(Format::Ogg));
        assert_eq!(format_of("x.oga"), Ok(Format::Ogg));
        assert_eq!(format_of("camera-shutter.wav"), Ok(Format::Wav));
        assert_eq!(format_of("Alert.WAV"), Ok(Format::Wav));
        assert_eq!(format_of("with space.OgG"), Ok(Format::Ogg));
        for path in [
            "../../../etc/passwd",
            "/usr/share/sounds/oxygen/stereo/bell.ogg",
            "a\\b.ogg",
            "..",
            "sub/bell.ogg",
        ] {
            assert!(format_of(path).unwrap_err().contains("not a path"), "{path}");
        }
        assert!(format_of(".hidden.ogg").unwrap_err().contains("cannot start with `.`"));
        assert!(format_of("").is_err());
        for other in ["tune.mp3", "notes.txt", "bell", "bell.ogg.bak"] {
            let msg = format_of(other).unwrap_err();
            assert!(msg.contains("`.wav`, `.ogg` or `.oga`"), "{other}: {msg}");
        }
        assert_eq!(Format::Wav.content_type(), "audio/wav");
        assert_eq!(Format::Ogg.content_type(), "audio/ogg");
    }

    /// A sounds directory of this test's own.
    struct Dir(PathBuf);

    impl Dir {
        fn new(name: &str) -> Dir {
            let dir = std::env::temp_dir().join(format!("rslbot-ding-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Dir(dir)
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_sound_file_is_a_file_of_the_directory() {
        let dir = Dir::new("files");
        std::fs::write(dir.0.join("bell.ogg"), b"OggS").unwrap();
        std::fs::write(dir.0.join("Alert.WAV"), b"RIFF").unwrap();
        std::fs::write(dir.0.join("tune.mp3"), b"ID3").unwrap();
        std::fs::create_dir(dir.0.join("folder.ogg")).unwrap();
        assert_eq!(sound_file(&dir.0, "bell.ogg"), Ok((dir.0.join("bell.ogg"), Format::Ogg)));
        assert_eq!(sound_file(&dir.0, "Alert.WAV"), Ok((dir.0.join("Alert.WAV"), Format::Wav)));
        assert!(sound_file(&dir.0, "tune.mp3").unwrap_err().contains("`.wav`, `.ogg` or `.oga`"));
        assert_eq!(
            sound_file(&dir.0, "nope.ogg"),
            Err("`nope.ogg` is not in the sounds directory".to_string())
        );
        assert!(sound_file(&dir.0, "folder.ogg").unwrap_err().contains("is not a file"));
        // A file next to the directory is out of reach.
        let outside = dir
            .0
            .parent()
            .unwrap()
            .join(format!("rslbot-ding-outside-{}.ogg", std::process::id()));
        std::fs::write(&outside, b"OggS").unwrap();
        let name = format!("../{}", outside.file_name().unwrap().to_string_lossy());
        assert!(sound_file(&dir.0, &name).unwrap_err().contains("not a path"));
        std::fs::remove_file(&outside).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_a_file_is_followed() {
        let dir = Dir::new("link");
        let target = dir.0.join("real.wav");
        std::fs::write(&target, b"RIFF").unwrap();
        std::os::unix::fs::symlink(&target, dir.0.join("chime.wav")).unwrap();
        std::os::unix::fs::symlink(dir.0.join("gone.wav"), dir.0.join("broken.wav")).unwrap();
        assert!(sound_file(&dir.0, "chime.wav").is_ok());
        assert!(sound_file(&dir.0, "broken.wav")
            .unwrap_err()
            .contains("not in the sounds directory"));
    }

    #[test]
    fn a_file_over_eight_mebibytes_is_refused() {
        let dir = Dir::new("big");
        let file = std::fs::File::create(dir.0.join("long.wav")).unwrap();
        file.set_len(MAX_SOUND_FILE).unwrap();
        assert!(sound_file(&dir.0, "long.wav").is_ok());
        file.set_len(MAX_SOUND_FILE + 1).unwrap();
        let msg = sound_file(&dir.0, "long.wav").unwrap_err();
        assert!(msg.contains("8 MiB"), "{msg}");
    }

    #[test]
    fn a_player_answers_through_the_main_loop() {
        let (events, incoming) = std::sync::mpsc::channel();
        let done = Done::new(events, 7);
        assert_eq!(done.id(), 7);
        done.send(Err("no audio device".to_string()));
        match incoming.try_recv() {
            Ok(Event::Ding { id: 7, result }) => assert_eq!(result, Err("no audio device".to_string())),
            _ => panic!("not the ding's answer"),
        }
    }
}
