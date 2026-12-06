//! Building a version bundle end to end: manifest, verified server jar, Java runtime, data
//! generator, bundle. See `docs/specs/data-sources.md` and `docs/specs/bundle-format.md`.

use std::path::{Path, PathBuf};

use spyglass_data::bundle::{Kind, Manifest};

use crate::bundler::{Bundler, BundlerError};
use crate::cache::{CacheError, JarCache};
use crate::datagen::{self, DatagenError};
use crate::java::{self, JavaInstall, JavaNotFound};
use crate::manifest::{self, Download, ManifestError};
use crate::stop::{self, Stop};
use crate::write::{self, WriteError};

/// Why a bundle couldn't be extracted.
#[derive(Debug, thiserror::Error)]
pub enum ExtractError {
    /// The version manifest or version JSON.
    #[error(transparent)]
    Manifest(#[from] ManifestError),
    /// The version has no server jar or no Java requirement, so it can't be extracted.
    #[error("version {0} can't be extracted: {1}")]
    Unsupported(String, &'static str),
    /// Downloading or verifying the server jar.
    #[error(transparent)]
    Cache(CacheError),
    /// No matching Java runtime.
    #[error(transparent)]
    Java(#[from] JavaNotFound),
    /// Unpacking the game jar.
    #[error(transparent)]
    Bundler(#[from] BundlerError),
    /// Running the data generator.
    #[error(transparent)]
    Datagen(DatagenError),
    /// Writing the bundle.
    #[error(transparent)]
    Write(WriteError),
    /// Creating the scratch directory.
    #[error("couldn't create a scratch directory: {0}")]
    Scratch(std::io::Error),
    /// The stop signal was given. Nothing is left of the extraction: no partial jar, no scratch
    /// files and no version folder.
    #[error("stopped")]
    Stopped,
}

impl From<CacheError> for ExtractError {
    fn from(err: CacheError) -> Self {
        match err {
            CacheError::Stopped => ExtractError::Stopped,
            err => ExtractError::Cache(err),
        }
    }
}

impl From<WriteError> for ExtractError {
    fn from(err: WriteError) -> Self {
        match err {
            WriteError::Stopped => ExtractError::Stopped,
            err => ExtractError::Write(err),
        }
    }
}

impl From<DatagenError> for ExtractError {
    fn from(err: DatagenError) -> Self {
        match err {
            DatagenError::Stopped => ExtractError::Stopped,
            err => ExtractError::Datagen(err),
        }
    }
}

/// What to extract and where.
#[derive(Debug, Clone)]
pub struct Options<'a> {
    /// A version id, `latest` or `latest-snapshot`.
    pub version: &'a str,
    /// Where server jars are cached.
    pub cache: &'a JarCache,
    /// A Java home or executable to try first (`--java`).
    pub java: Option<&'a Path>,
    /// The bundles directory; the bundle goes in `<out>/<version id>`.
    pub out: &'a Path,
    /// Replace an existing bundle.
    pub replace: bool,
    /// A signal that stops the extraction part-way, if it may be stopped.
    pub stop: Option<&'a Stop>,
}

/// A step of [`extract`], reported as it starts.
#[derive(Debug)]
pub enum Step<'a> {
    /// Resolving the version in the manifest.
    Resolving(&'a str),
    /// Using this Java runtime, found before anything is downloaded.
    Java(&'a JavaInstall),
    /// Fetching (or reusing) the verified server jar.
    Jar(&'a Server),
    /// Part of the server jar has arrived: `received` of its `size` bytes. Not reported when
    /// the cache already has the jar.
    Downloading {
        /// Bytes so far.
        received: u64,
        /// The jar's size.
        size: u64,
    },
    /// Running the data generator.
    Datagen,
    /// Writing the bundle here.
    Writing(&'a Path),
}

/// A finished extraction.
#[derive(Debug, Clone)]
pub struct Extracted {
    /// The bundle directory.
    pub dir: PathBuf,
    /// Its manifest.
    pub manifest: Manifest,
}

/// A version's server jar and the Java runtime it needs, from the version manifest.
#[derive(Debug, Clone)]
pub struct Server {
    /// The version id, e.g. `26.3`.
    pub version: String,
    /// Release or snapshot, from the version manifest's `type`.
    pub kind: Kind,
    /// The server jar's download: URL, size and SHA-1.
    pub download: Download,
    /// `javaVersion.majorVersion`.
    pub java_major: u32,
}

/// Resolves `version` (an id, `latest` or `latest-snapshot`) to its server jar and Java
/// version. Downloads only the manifests, not the jar.
pub fn resolve(version: &str) -> Result<Server, ExtractError> {
    let entry = manifest::fetch_manifest()?.resolve(version)?.clone();
    let json = manifest::fetch_version(&entry)?;
    let download = json
        .downloads
        .server
        .clone()
        .ok_or(ExtractError::Unsupported(json.id.clone(), "no server jar"))?;
    let java_major = json
        .java_version
        .as_ref()
        .ok_or(ExtractError::Unsupported(
            json.id.clone(),
            "no Java version in its version JSON",
        ))?
        .major_version;
    Ok(Server {
        version: json.id,
        kind: Kind::from_manifest_type(&entry.kind),
        download,
        java_major,
    })
}

/// What getting a version would take on this computer: its server download and the Java runtime
/// it needs, found or not.
#[derive(Debug)]
pub struct Readiness {
    /// The version's server jar and Java version.
    pub server: Server,
    /// The runtime that would run the data generator, or where one was looked for.
    pub java: Result<JavaInstall, JavaNotFound>,
}

/// Whether `version` (as for [`resolve`]) can be extracted here, looking for Java as [`extract`]
/// would, with `java` tried first. Downloads only the manifests, so it can be asked before
/// anything large is fetched.
pub fn readiness(version: &str, java: Option<&Path>) -> Result<Readiness, ExtractError> {
    let server = resolve(version)?;
    let java = java::find(java, server.java_major);
    Ok(Readiness { server, java })
}

/// Builds the bundle for `options.version`, calling `progress` as each step starts. Java is
/// found before the jar is downloaded, so a missing runtime costs no download. Giving
/// `options.stop` ends it at the next check, leaving nothing behind.
pub fn extract(
    options: &Options<'_>,
    mut progress: impl FnMut(Step<'_>),
) -> Result<Extracted, ExtractError> {
    let stopped = || {
        if stop::given(options.stop) {
            Err(ExtractError::Stopped)
        } else {
            Ok(())
        }
    };
    progress(Step::Resolving(options.version));
    let server = resolve(options.version)?;
    stopped()?;

    let java = java::find(options.java, server.java_major)?;
    progress(Step::Java(&java));

    progress(Step::Jar(&server));
    let size = server.download.size;
    let server_jar = options
        .cache
        .fetch(&server.download, options.stop, |received| {
            progress(Step::Downloading { received, size });
        })?;
    stopped()?;

    let scratch = tempfile::Builder::new()
        .prefix("spyglass-extract-")
        .tempdir()
        .map_err(ExtractError::Scratch)?;
    let classpath = Bundler::open(&server_jar)?.unpack(&scratch.path().join("game"))?;
    let game_jar = classpath.game.clone();
    stopped()?;
    progress(Step::Datagen);
    let reports_dir = datagen::run_reports(
        &java.executable,
        &server_jar,
        &scratch.path().join("datagen"),
        options.stop,
    )?;
    datagen::run_block_report(
        &java.executable,
        &classpath,
        &scratch.path().join("block-report"),
        &reports_dir,
        options.stop,
    )?;
    stopped()?;

    let dir = options.out.join(&server.version);
    progress(Step::Writing(&dir));
    let manifest = write::write(
        &dir,
        &write::Sources {
            game_jar: &game_jar,
            reports_dir: &reports_dir,
            version: &server.version,
            kind: server.kind,
            jar_sha1: &server.download.sha1,
            java_version: &java.version,
            stop: options.stop,
        },
        options.replace,
    )?;
    Ok(Extracted { dir, manifest })
}
