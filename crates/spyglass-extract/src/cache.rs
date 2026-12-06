//! Per-user cache of downloaded server jars, verified by size and SHA-1.
//!
//! Jars are stored by content as `<cache>/jars/<sha1>.jar`, so a cache directory can be shared
//! between versions, tools and CI runs. Jars are never written inside the repo. See
//! `docs/specs/data-sources.md`.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use spyglass_data::bundle;

use crate::manifest::Download;
use crate::stop::{self, Stop};

/// How many bytes to copy between checks of the stop signal and reports of progress.
const CHUNK: usize = 64 * 1024;

/// Why a jar couldn't be provided.
#[derive(Debug, thiserror::Error)]
pub enum CacheError {
    /// The platform has no per-user cache folder (e.g. no home directory).
    #[error("no per-user cache directory on this platform; pass one explicitly")]
    NoCacheDir,
    /// Reading or writing a file failed.
    #[error("I/O error on {path}: {source}")]
    Io {
        /// The file.
        path: PathBuf,
        /// The underlying error.
        source: io::Error,
    },
    /// The download failed.
    #[error("download of {url} failed: {source}")]
    Http {
        /// What was being downloaded.
        url: String,
        /// The underlying error.
        source: ureq::Error,
    },
    /// The version JSON's SHA-1 isn't 40 hex digits, so it can't name a cache file.
    #[error("{url}: malformed SHA-1 {sha1:?}")]
    BadSha1 {
        /// The jar's download URL.
        url: String,
        /// The SHA-1 as given.
        sha1: String,
    },
    /// A jar's size or SHA-1 didn't match the version JSON.
    #[error("{url}: expected {expected}, got {actual}")]
    Mismatch {
        /// The jar's download URL.
        url: String,
        /// The expected size or SHA-1.
        expected: String,
        /// What the file had.
        actual: String,
    },
    /// The download was stopped; nothing of it is left.
    #[error("stopped")]
    Stopped,
}

/// An I/O error at `path`, for `map_err`.
fn io_err(path: &Path) -> impl FnOnce(io::Error) -> CacheError + '_ {
    move |source| CacheError::Io {
        path: path.to_path_buf(),
        source,
    }
}

/// The default cache directory: the platform's per-user cache folder for spyglass.
pub fn default_dir() -> Result<PathBuf, CacheError> {
    directories::ProjectDirs::from("", "", "spyglass")
        .map(|dirs| dirs.cache_dir().to_path_buf())
        .ok_or(CacheError::NoCacheDir)
}

/// A directory of verified server jars, keyed by SHA-1.
#[derive(Debug)]
pub struct JarCache {
    /// Where the jars are kept.
    dir: PathBuf,
}

impl JarCache {
    /// A cache in `dir`. Nothing is created until a jar is fetched.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        JarCache { dir: dir.into() }
    }

    /// A cache in [`default_dir`].
    pub fn open_default() -> Result<Self, CacheError> {
        Ok(Self::new(default_dir()?))
    }

    /// The cache directory.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Where the jar for `download` is (or would be) stored.
    pub fn path_for(&self, download: &Download) -> PathBuf {
        self.dir
            .join("jars")
            .join(format!("{}.jar", download.sha1.to_ascii_lowercase()))
    }

    /// The verified jar for `download`, downloading it first if it's missing or doesn't verify.
    pub fn get(&self, download: &Download) -> Result<PathBuf, CacheError> {
        self.fetch(download, None, |_| {})
    }

    /// [`get`](Self::get), stopping if `stop` is given and telling `progress` how many bytes have
    /// arrived as the download goes. A stopped download leaves no partial file.
    pub fn fetch(
        &self,
        download: &Download,
        stop: Option<&Stop>,
        mut progress: impl FnMut(u64),
    ) -> Result<PathBuf, CacheError> {
        self.get_with(download, |out| {
            let mut response =
                crate::manifest::agent()
                    .get(&download.url)
                    .call()
                    .map_err(|source| CacheError::Http {
                        url: download.url.clone(),
                        source,
                    })?;
            // One byte over the expected size is enough to fail verification.
            let limit = download.size.saturating_add(1);
            let mut body = response.body_mut().with_config().limit(limit).reader();
            copy_stoppable(&mut body, out, stop, &mut progress).map_err(|err| match err {
                Copy::Stopped => CacheError::Stopped,
                Copy::Io(source) => CacheError::Http {
                    url: download.url.clone(),
                    source: source.into(),
                },
            })
        })
    }

    /// [`get`](Self::get) with the download step supplied by the caller, so tests need no network.
    fn get_with(
        &self,
        download: &Download,
        fetch: impl FnOnce(&mut dyn Write) -> Result<(), CacheError>,
    ) -> Result<PathBuf, CacheError> {
        if download.sha1.len() != 40 || !download.sha1.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(CacheError::BadSha1 {
                url: download.url.clone(),
                sha1: download.sha1.clone(),
            });
        }
        let path = self.path_for(download);
        if path.is_file() && verify(&path, download).is_ok() {
            return Ok(path);
        }
        let parent = path.parent().expect("jar paths have a parent");
        fs::create_dir_all(parent).map_err(io_err(parent))?;

        // Download beside the final path, then rename, so a half-written jar is never used.
        let partial = path.with_extension("jar.part");
        let mut file = File::create(&partial).map_err(io_err(&partial))?;
        let fetched = fetch(&mut file).and_then(|()| file.flush().map_err(io_err(&partial)));
        drop(file);
        if let Err(err) = fetched {
            let _ = fs::remove_file(&partial);
            return Err(err);
        }
        if let Err(err) = verify(&partial, download) {
            let _ = fs::remove_file(&partial);
            return Err(err);
        }
        fs::rename(&partial, &path).map_err(io_err(&path))?;
        Ok(path)
    }
}

/// Why [`copy_stoppable`] ended early.
#[derive(Debug)]
enum Copy {
    /// The stop signal was given.
    Stopped,
    /// Reading or writing failed.
    Io(io::Error),
}

/// Copies `from` into `to` a chunk at a time, checking `stop` and telling `progress` the bytes
/// copied so far after each chunk.
fn copy_stoppable(
    from: &mut dyn Read,
    to: &mut dyn Write,
    stop: Option<&Stop>,
    progress: &mut dyn FnMut(u64),
) -> Result<(), Copy> {
    let mut buffer = vec![0; CHUNK];
    let mut copied = 0u64;
    loop {
        if stop::given(stop) {
            return Err(Copy::Stopped);
        }
        let read = match from.read(&mut buffer) {
            Ok(0) => return Ok(()),
            Ok(read) => read,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(Copy::Io(e)),
        };
        to.write_all(&buffer[..read]).map_err(Copy::Io)?;
        copied += read as u64;
        progress(copied);
    }
}

/// Checks a file's size and SHA-1 against `download`.
pub fn verify(path: &Path, download: &Download) -> Result<(), CacheError> {
    let mismatch = |expected: String, actual: String| CacheError::Mismatch {
        url: download.url.clone(),
        expected,
        actual,
    };
    let size = fs::metadata(path).map_err(io_err(path))?.len();
    if size != download.size {
        return Err(mismatch(
            format!("{} bytes", download.size),
            format!("{size} bytes"),
        ));
    }
    let sha1 = sha1_hex(path)?;
    if !sha1.eq_ignore_ascii_case(&download.sha1) {
        return Err(mismatch(
            format!("SHA-1 {}", download.sha1),
            format!("SHA-1 {sha1}"),
        ));
    }
    Ok(())
}

/// Lower-case hex SHA-1 of a file.
pub fn sha1_hex(path: &Path) -> Result<String, CacheError> {
    File::open(path)
        .and_then(bundle::sha1_hex)
        .map_err(io_err(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONTENT: &[u8] = b"not really a jar";
    // Not CONTENT's SHA-1.
    const WRONG_SHA1: &str = "ed3ac4ac1e1fc4a1a3a6d0e0ee6c7d1a1e2d3d1b";

    fn download(sha1: &str) -> Download {
        Download {
            sha1: sha1.to_string(),
            size: CONTENT.len() as u64,
            url: "https://example.invalid/server.jar".to_string(),
        }
    }

    fn write_content(out: &mut dyn Write) -> Result<(), CacheError> {
        out.write_all(CONTENT).unwrap();
        Ok(())
    }

    fn real_sha1() -> String {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("f");
        fs::write(&path, CONTENT).unwrap();
        sha1_hex(&path).unwrap()
    }

    #[test]
    fn hashes_files() {
        // Known answer: SHA-1("abc").
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("abc");
        fs::write(&path, b"abc").unwrap();
        assert_eq!(
            sha1_hex(&path).unwrap(),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
    }

    #[test]
    fn downloads_once_then_reuses() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = JarCache::new(tmp.path());
        let dl = download(&real_sha1());

        let path = cache.get_with(&dl, write_content).unwrap();
        assert_eq!(fs::read(&path).unwrap(), CONTENT);
        assert_eq!(path, cache.path_for(&dl));

        let again = cache
            .get_with(&dl, |_| panic!("a verified jar must not be fetched again"))
            .unwrap();
        assert_eq!(again, path);
    }

    #[test]
    fn redownloads_a_corrupt_jar() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = JarCache::new(tmp.path());
        let dl = download(&real_sha1());
        let path = cache.path_for(&dl);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, b"corrupt jar data").unwrap();

        cache.get_with(&dl, write_content).unwrap();
        assert_eq!(fs::read(&path).unwrap(), CONTENT);
    }

    #[test]
    fn refuses_a_malformed_sha1() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = JarCache::new(tmp.path());
        for sha1 in ["../../evil", "abc", &"g".repeat(40)] {
            let err = cache
                .get_with(&download(sha1), |_| panic!("nothing is fetched"))
                .unwrap_err();
            assert!(matches!(err, CacheError::BadSha1 { .. }), "{err}");
        }
    }

    #[test]
    fn copies_with_progress_and_stops_between_chunks() {
        let data = vec![7u8; CHUNK * 2 + 10];
        let mut out = Vec::new();
        let mut seen = Vec::new();
        copy_stoppable(&mut data.as_slice(), &mut out, None, &mut |n| seen.push(n)).unwrap();
        assert_eq!(out, data);
        assert_eq!(seen.last(), Some(&(data.len() as u64)));

        let stop = Stop::new();
        let mut out = Vec::new();
        let err = copy_stoppable(&mut data.as_slice(), &mut out, Some(&stop), &mut |_| {
            stop.stop();
        })
        .unwrap_err();
        assert!(matches!(err, Copy::Stopped));
        assert_eq!(out.len(), CHUNK, "one chunk, then the signal is seen");
    }

    #[test]
    fn a_stopped_download_leaves_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = JarCache::new(tmp.path());
        let dl = download(&real_sha1());

        let err = cache
            .get_with(&dl, |out| {
                out.write_all(&CONTENT[..4]).unwrap();
                Err(CacheError::Stopped)
            })
            .unwrap_err();
        assert!(matches!(err, CacheError::Stopped), "{err}");
        assert!(!cache.path_for(&dl).exists());
        assert!(!cache.path_for(&dl).with_extension("jar.part").exists());
    }

    #[test]
    fn rejects_a_bad_download_and_leaves_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = JarCache::new(tmp.path());
        let dl = download(WRONG_SHA1);

        let err = cache.get_with(&dl, write_content).unwrap_err();
        assert!(matches!(err, CacheError::Mismatch { .. }), "{err}");
        assert!(!cache.path_for(&dl).exists());
        assert!(!cache.path_for(&dl).with_extension("jar.part").exists());
    }
}
