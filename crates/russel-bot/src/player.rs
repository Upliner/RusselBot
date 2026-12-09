//! The player of the sink `local` of `ding`: plays a sound file on this
//! machine's default audio output device. One thread owns the device and
//! mixes what it is given, so that a ding that starts while another plays
//! plays over it. The device is opened at the first ding, and again after
//! it failed; nothing touches audio before.

use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Source};
use russel_core::ding::{Done, Player};
use russel_core::info;
use std::fs::File;
use std::io::BufReader;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;

/// What the player's thread is asked to play.
type Play = (PathBuf, Done);

pub struct LocalPlayer {
    plays: Sender<Play>,
}

impl LocalPlayer {
    /// Starts the player's thread. No device is opened yet.
    pub fn start() -> LocalPlayer {
        let (plays, incoming) = mpsc::channel();
        std::thread::Builder::new()
            .name("ding player".into())
            .spawn(move || serve(&incoming))
            .expect("cannot start the ding player's thread");
        LocalPlayer { plays }
    }
}

impl Player for LocalPlayer {
    fn play(&mut self, path: PathBuf, done: Done) {
        if let Err(mpsc::SendError((_, done))) = self.plays.send((path, done)) {
            done.send(Err("the audio player stopped".to_string()));
        }
    }
}

/// The player's thread: one ding after the other, each handed to the
/// device's mixer, which plays them together. A panic ends the thread,
/// and the dings after it are told so.
fn serve(incoming: &Receiver<Play>) {
    let mut device: Option<Device> = None;
    for (path, done) in incoming {
        let played = panic::catch_unwind(AssertUnwindSafe(|| play(&mut device, &path)));
        match played {
            Ok(result) => done.send(result),
            Err(_) => {
                info!("ding: the audio player stopped");
                done.send(Err("the audio player stopped".to_string()));
                return;
            }
        }
    }
}

/// The default output device as it was opened, and whether it has
/// failed since.
struct Device {
    sink: MixerDeviceSink,
    failed: Arc<AtomicBool>,
}

fn open() -> Result<Device, String> {
    let failed = Arc::new(AtomicBool::new(false));
    let noted = failed.clone();
    let builder = DeviceSinkBuilder::from_default_device().map_err(|e| match e {
        rodio::DeviceSinkError::NoDevice => "there is no audio device".to_string(),
        e => format!("cannot open the audio device: {e}"),
    })?;
    let mut sink = builder
        .with_error_callback(move |e| {
            info!("ding: the audio device failed: {e}");
            noted.store(true, Ordering::SeqCst);
        })
        .open_stream()
        .map_err(|e| format!("cannot open the audio device: {e}"))?;
    sink.log_on_drop(false);
    Ok(Device { sink, failed })
}

/// Plays the file on the device, opened first if it is not, or failed.
fn play(device: &mut Option<Device>, path: &Path) -> Result<(), String> {
    // Decoded first: a file that is no sound touches no device.
    let source = decode(path)?;
    if device.as_ref().is_some_and(|device| device.failed.load(Ordering::SeqCst)) {
        *device = None;
    }
    if device.is_none() {
        *device = Some(open()?);
    }
    if let Some(device) = device {
        device.sink.mixer().add(source);
    }
    Ok(())
}

/// The file as a sound to play: refused where it is no WAV or Ogg Vorbis
/// that can be decoded.
fn decode(path: &Path) -> Result<impl Source + Send + 'static, String> {
    let file = File::open(path).map_err(|e| format!("cannot open the file: {e}"))?;
    let decoder = Decoder::new(BufReader::new(file)).map_err(|e| format!("cannot decode the file: {e}"))?;
    Ok(Spanned(decoder))
}

/// A decoded file whose span is never empty. Before its first packet,
/// rodio 0.23's decoder of Ogg Vorbis says that its span holds no sample,
/// and a mixer reads that as the end of the sound: the file played as
/// silence. The file keeps its channels and its rate from one end to the
/// other, so its span is told as lasting to the end instead.
struct Spanned<S>(S);

impl<S: Source> Iterator for Spanned<S> {
    type Item = rodio::Sample;

    fn next(&mut self) -> Option<rodio::Sample> {
        self.0.next()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl<S: Source> Source for Spanned<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.0.current_span_len().filter(|&len| len > 0)
    }

    fn channels(&self) -> rodio::ChannelCount {
        self.0.channels()
    }

    fn sample_rate(&self) -> rodio::SampleRate {
        self.0.sample_rate()
    }

    fn total_duration(&self) -> Option<std::time::Duration> {
        self.0.total_duration()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sounds directory of this test's own.
    fn dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rslbot-player-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A tenth of a second of silence, as a 16-bit mono WAV file.
    fn wav() -> Vec<u8> {
        let (rate, samples) = (8000u32, 800u32);
        let data = samples * 2;
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + data).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes()); // PCM
        out.extend_from_slice(&1u16.to_le_bytes()); // mono
        out.extend_from_slice(&rate.to_le_bytes());
        out.extend_from_slice(&(rate * 2).to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&data.to_le_bytes());
        out.resize(out.len() + data as usize, 0);
        out
    }

    #[test]
    fn a_wav_file_decodes_and_text_does_not() {
        let dir = dir("decode");
        std::fs::write(dir.join("chime.wav"), wav()).unwrap();
        std::fs::write(dir.join("notes.ogg"), "these are not sounds\n").unwrap();
        let source = decode(&dir.join("chime.wav")).unwrap();
        assert_eq!(source.channels().get(), 1);
        assert_eq!(source.sample_rate().get(), 8000);
        let msg = decode(&dir.join("notes.ogg")).err().unwrap();
        assert!(msg.starts_with("cannot decode the file"), "{msg}");
        assert!(decode(&dir.join("gone.wav")).err().unwrap().starts_with("cannot open the file"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// What a mixer of two channels at 48 kHz, as a device has, plays of
    /// the file: the number of samples and the loudest of them.
    fn mixed(path: &Path) -> (usize, f32) {
        let two = rodio::ChannelCount::new(2).unwrap();
        let (mixer, out) = rodio::mixer::mixer(two, rodio::SampleRate::new(48_000).unwrap());
        mixer.add(decode(path).unwrap());
        out.fold((0, 0f32), |(count, peak), sample| (count + 1, peak.max(sample.abs())))
    }

    #[test]
    fn an_ogg_file_is_heard_through_the_mixer() {
        // A quarter of a second of a tone at 440 Hz and an eighth of full
        // scale, Ogg Vorbis.
        let dir = dir("ogg");
        std::fs::write(dir.join("tone.ogg"), include_bytes!("testdata/tone.ogg")).unwrap();
        let (count, peak) = mixed(&dir.join("tone.ogg"));
        assert!(count >= 2 * 48_000 / 5, "{count} samples");
        assert!(peak > 0.05, "peak {peak}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_file_that_is_no_sound_is_refused_before_any_device_is_opened() {
        let dir = dir("refused");
        std::fs::write(dir.join("notes.ogg"), "text").unwrap();
        let (events, incoming) = mpsc::channel();
        let mut player = LocalPlayer::start();
        player.play(dir.join("notes.ogg"), Done::new(events, 3));
        match incoming.recv_timeout(std::time::Duration::from_secs(5)) {
            Ok(russel_core::event::Event::Ding {
                id: 3,
                result: Err(reason),
            }) => {
                assert!(reason.starts_with("cannot decode the file"), "{reason}")
            }
            _ => panic!("no answer about the ding"),
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
