//! Extracting bundles from the viewer (ADR 0042): the game versions to offer, and an extraction
//! on its own thread. The extracting is `spyglass_extract`'s, as the `spyglass-extract` command
//! does it.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use spyglass::CHECKED;
use spyglass_extract::cache::JarCache;
use spyglass_extract::extract::{self, ExtractError, Step};
use spyglass_extract::java::JavaNotFound;
use spyglass_extract::manifest::{self, VersionManifest};
use spyglass_extract::stop::Stop;

/// A game version that can be extracted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    /// The version's id, such as `26.3`.
    pub id: String,
    /// A release, not a snapshot.
    pub release: bool,
    /// Whether this build was checked against it (ADR 0039).
    pub checked: bool,
}

/// The versions worth offering, newest first: every release and snapshot from the newest down
/// to the oldest checked one. Older versions need an extractor this build doesn't have. If the
/// manifest doesn't list the oldest checked version, only the checked versions it lists.
pub fn offers(manifest: &VersionManifest) -> Vec<Offer> {
    let oldest = CHECKED.first().map(|c| c.id);
    let end = manifest
        .versions
        .iter()
        .position(|v| Some(v.id.as_str()) == oldest);
    let checked = |id: &str| CHECKED.iter().any(|c| c.id == id);
    manifest
        .versions
        .iter()
        .take(end.map_or(manifest.versions.len(), |i| i + 1))
        .filter(|v| v.kind == "release" || v.kind == "snapshot")
        .filter(|v| end.is_some() || checked(&v.id))
        .map(|v| Offer {
            id: v.id.clone(),
            release: v.kind == "release",
            checked: checked(&v.id),
        })
        .collect()
}

/// Downloads Mojang's version list and picks the [`offers`] from it.
pub fn fetch_offers() -> Result<Vec<Offer>, String> {
    let manifest = manifest::fetch_manifest()
        .map_err(|e| format!("couldn't get the list of game versions: {e}"))?;
    Ok(offers(&manifest))
}

/// The offer to preselect: the newest checked release, else the newest checked version, else
/// the newest.
pub fn preferred(offers: &[Offer]) -> Option<&Offer> {
    offers
        .iter()
        .find(|o| o.checked && o.release)
        .or_else(|| offers.iter().find(|o| o.checked))
        .or(offers.first())
}

/// What getting a version takes on this computer, as the welcome card says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Readiness {
    /// The version's id.
    pub version: String,
    /// The server jar's size in bytes, from the version's JSON.
    pub size: u64,
    /// The Java version that would run the data generator, or what to do without one.
    pub java: Result<String, JavaMissing>,
}

/// No Java runtime of the version needed was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JavaMissing {
    /// The major version needed, e.g. 25.
    pub required: u32,
    /// Where one comes from on this computer.
    pub advice: String,
}

impl From<&JavaNotFound> for JavaMissing {
    fn from(not_found: &JavaNotFound) -> Self {
        JavaMissing {
            required: not_found.required,
            advice: not_found.advice(),
        }
    }
}

/// Looks up `version` and looks for the Java it needs, without downloading the server.
pub fn readiness(version: &str) -> Result<Readiness, String> {
    let found = extract::readiness(version, None).map_err(|e| e.to_string())?;
    Ok(Readiness {
        version: found.server.version,
        size: found.server.download.size,
        java: found
            .java
            .as_ref()
            .map(|j| j.version.clone())
            .map_err(JavaMissing::from),
    })
}

/// How far an extraction has got, in the order the welcome card lists its steps.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Phase {
    /// Looking the version up and finding Java.
    #[default]
    Starting,
    /// Downloading the server, or finding it already downloaded.
    Downloading,
    /// Running the game's data generator.
    Generating,
    /// Writing the version's folder.
    Saving,
}

/// Where an extraction has got to.
#[derive(Debug, Clone, Default)]
pub struct Progress {
    /// The step under way.
    pub phase: Phase,
    /// The Java version found, once it is.
    pub java: Option<String>,
    /// Bytes of the server downloaded so far.
    pub received: u64,
    /// The server's size in bytes, once the version is looked up.
    pub size: u64,
    /// When the data generator started.
    pub generating_since: Option<Instant>,
}

/// How long the data generator is expected to take, for the progress bar while it runs.
const GENERATING_GUESS: Duration = Duration::from_secs(45);

impl Progress {
    /// How much of the whole is done, 0 to 1: the download is most of the first half and the
    /// data generator most of the second. The generator says nothing while it runs, so its part
    /// creeps on by time, slowing as it nears the end rather than stopping at a guess.
    pub fn fraction(&self, now: Instant) -> f32 {
        match self.phase {
            Phase::Starting => 0.02,
            Phase::Downloading => {
                let part = if self.size == 0 {
                    0.0
                } else {
                    self.received as f32 / self.size as f32
                };
                0.05 + 0.5 * part.min(1.0)
            }
            Phase::Generating => {
                let ran = self
                    .generating_since
                    .map_or(0.0, |since| now.duration_since(since).as_secs_f32());
                let guess = GENERATING_GUESS.as_secs_f32();
                0.55 + 0.4 * ran / (ran + guess)
            }
            Phase::Saving => 0.97,
        }
    }

    /// The step under way, in a few words, for the status bar and Settings.
    pub fn step(&self) -> String {
        match self.phase {
            Phase::Starting => "looking for Java".to_string(),
            Phase::Downloading if self.size > 0 => format!(
                "downloading, {} of {} MB",
                megabytes(self.received),
                megabytes(self.size)
            ),
            Phase::Downloading => "downloading".to_string(),
            Phase::Generating => "running the game's data generator".to_string(),
            Phase::Saving => "saving".to_string(),
        }
    }
}

/// `bytes` in whole megabytes, rounded: 58 for a 57.9 MB jar.
pub fn megabytes(bytes: u64) -> u64 {
    (bytes + 500_000) / 1_000_000
}

/// How an extraction ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    /// The version's folder is written.
    Done,
    /// It was stopped, and nothing of it is left.
    Stopped,
    /// It failed: why, for a person.
    Failed(String),
}

/// An extraction on its own thread.
pub struct Running {
    /// The version being extracted.
    pub version: String,
    /// Where it has got to.
    progress: Arc<Mutex<Progress>>,
    /// Stops it.
    stop: Stop,
    /// The outcome, sent when the thread ends.
    done: Receiver<Ended>,
}

impl Running {
    /// Starts extracting `version` into `out`; `repaint` is called whenever there's news.
    pub fn start(version: String, out: PathBuf, repaint: impl Fn() + Send + 'static) -> Running {
        let progress = Arc::new(Mutex::new(Progress::default()));
        let stop = Stop::new();
        let (send, done) = channel();
        {
            let (progress, version, stop) = (progress.clone(), version.clone(), stop.clone());
            thread::spawn(move || {
                let ended = run(&version, out, &stop, |step| {
                    let mut progress = progress.lock().unwrap_or_else(PoisonError::into_inner);
                    advance(&mut progress, step);
                    drop(progress);
                    repaint();
                });
                let _ = send.send(ended);
                repaint();
            });
        }
        Running {
            version,
            progress,
            stop,
            done,
        }
    }

    /// Where it has got to.
    pub fn progress(&self) -> Progress {
        self.progress
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The step under way, in a few words.
    pub fn step(&self) -> String {
        self.progress().step()
    }

    /// Asks it to stop; [`poll`](Self::poll) says when it has.
    pub fn stop(&self) {
        self.stop.stop();
    }

    /// Whether it has been asked to stop.
    pub fn stopping(&self) -> bool {
        self.stop.is_stopped()
    }

    /// The outcome, once it's finished.
    pub fn poll(&self) -> Option<Ended> {
        match self.done.try_recv() {
            Ok(ended) => Some(ended),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                Some(Ended::Failed("the extraction failed".to_string()))
            }
        }
    }
}

/// `progress` after `step` has started.
fn advance(progress: &mut Progress, step: Step<'_>) {
    match step {
        Step::Resolving(_) => progress.phase = Phase::Starting,
        Step::Java(java) => progress.java = Some(java.version.clone()),
        Step::Jar(server) => {
            progress.phase = Phase::Downloading;
            progress.size = server.download.size;
        }
        Step::Downloading { received, size } => {
            progress.received = received;
            progress.size = size;
        }
        Step::Datagen => {
            progress.phase = Phase::Generating;
            progress.generating_since = Some(Instant::now());
        }
        Step::Writing(_) => progress.phase = Phase::Saving,
    }
}

/// Extracts `version` into `out` with the shared jar cache, telling `step` each step.
fn run(version: &str, out: PathBuf, stop: &Stop, step: impl FnMut(Step<'_>)) -> Ended {
    let cache = match JarCache::open_default() {
        Ok(cache) => cache,
        Err(e) => return Ended::Failed(e.to_string()),
    };
    let options = extract::Options {
        version,
        cache: &cache,
        java: None,
        out: &out,
        replace: false,
        stop: Some(stop),
    };
    match extract::extract(&options, step) {
        Ok(_) => Ended::Done,
        Err(ExtractError::Stopped) => Ended::Stopped,
        Err(ExtractError::Java(not_found)) => {
            Ended::Failed(java_missing_text(&(&not_found).into()))
        }
        Err(e) => Ended::Failed(e.to_string()),
    }
}

/// What to say when Java is missing: which version, and where one comes from.
pub fn java_missing_text(missing: &JavaMissing) -> String {
    format!("No Java {} found. {}", missing.required, missing.advice)
}

#[cfg(test)]
mod tests {
    use super::*;
    use spyglass_extract::manifest::{Latest, VersionEntry};

    fn manifest(versions: &[(&str, &str)]) -> VersionManifest {
        VersionManifest {
            latest: Latest {
                release: String::new(),
                snapshot: String::new(),
            },
            versions: versions
                .iter()
                .map(|(id, kind)| VersionEntry {
                    id: (*id).to_string(),
                    kind: (*kind).to_string(),
                    url: String::new(),
                    sha1: String::new(),
                })
                .collect(),
        }
    }

    #[test]
    fn offers_stop_at_the_oldest_checked_version() {
        let oldest = CHECKED[0].id;
        let newest = CHECKED.last().unwrap().id;
        let found = offers(&manifest(&[
            ("99.1-snapshot-1", "snapshot"),
            (newest, "snapshot"),
            (oldest, "release"),
            ("1.21", "release"),
            ("b1.7", "old_beta"),
        ]));
        let ids: Vec<&str> = found.iter().map(|o| o.id.as_str()).collect();
        assert_eq!(ids, ["99.1-snapshot-1", newest, oldest]);
        assert!(!found[0].checked);
        assert!(found[2].checked && found[2].release);
        // The newest checked release, not the newest version.
        assert_eq!(preferred(&found).unwrap().id, oldest);
    }

    #[test]
    fn progress_moves_forward_through_the_steps() {
        let now = Instant::now();
        let mut progress = Progress::default();
        let mut last = progress.fraction(now);
        let mut check = |progress: &Progress| {
            let fraction = progress.fraction(now);
            assert!(
                fraction >= last && fraction <= 1.0,
                "{fraction} after {last}"
            );
            last = fraction;
        };
        progress.phase = Phase::Downloading;
        progress.size = 58_000_000;
        check(&progress);
        progress.received = 29_000_000;
        check(&progress);
        assert_eq!(progress.step(), "downloading, 29 of 58 MB");
        progress.received = 58_000_000;
        check(&progress);
        progress.phase = Phase::Generating;
        progress.generating_since = Some(now);
        check(&progress);
        // An hour in, the generator's part is still short of done.
        let start = progress.fraction(now);
        let late = progress.fraction(now + Duration::from_secs(3600));
        assert!(late > start && late < 0.95, "{late}");
        progress.phase = Phase::Saving;
        check(&progress);
    }

    #[test]
    fn without_java_the_advice_says_where_to_get_it() {
        let missing = JavaMissing::from(&JavaNotFound {
            required: 25,
            found: Vec::new(),
            searched: Vec::new(),
        });
        let text = java_missing_text(&missing);
        assert!(text.starts_with("No Java 25 found."), "{text}");
        // The guide's troubleshooting page says the same: the launcher, or Temurin.
        assert!(
            text.contains("launcher") && text.contains("https://adoptium.net"),
            "{text}"
        );
    }

    #[test]
    fn without_the_oldest_checked_version_only_checked_ones() {
        let newest = CHECKED.last().unwrap().id;
        let found = offers(&manifest(&[
            ("99.1", "release"),
            (newest, "snapshot"),
            ("1.21", "release"),
        ]));
        let ids: Vec<&str> = found.iter().map(|o| o.id.as_str()).collect();
        assert_eq!(ids, [newest]);
        assert_eq!(preferred(&found).unwrap().id, newest);
        assert_eq!(preferred(&[]), None);
    }
}
