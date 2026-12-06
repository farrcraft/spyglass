//! Running the game's data generator, and the block behaviour report (ADR 0054), for the reports
//! a bundle needs. See `docs/specs/data-sources.md`.

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::bundler::Classpath;
use crate::stop::{self, Stop};

/// The generator's main class, run through the server jar's bundler.
pub const MAIN_CLASS: &str = "net.minecraft.data.Main";

/// How many trailing lines of the generator's output to keep when it fails.
const OUTPUT_TAIL: usize = 20;

/// How often to check whether a running program has exited or been stopped.
const POLL: Duration = Duration::from_millis(100);

/// The file in the working directory that a program's output goes to.
const OUTPUT_LOG: &str = "spyglass-output.log";

/// The block behaviour report's class (ADR 0054), compiled from `extractor-java/BlockReport.java`
/// by `cargo xtask java-report`.
const BLOCK_REPORT_CLASS: &[u8] = include_bytes!("../../../extractor-java/BlockReport.class");

/// The block behaviour report, relative to the generator's output directory, as in the bundle.
pub const BLOCK_BEHAVIOUR: &str = "reports/block_behaviour.json";

/// Why the data generator or the block report couldn't be run.
#[derive(Debug, thiserror::Error)]
pub enum DatagenError {
    /// Java couldn't be started, or the working directory couldn't be prepared.
    #[error("couldn't run {program}: {source}")]
    Io {
        /// The executable or directory involved.
        program: PathBuf,
        /// The underlying error.
        source: io::Error,
    },
    /// The program exited unsuccessfully.
    #[error("{what} failed ({status}); last output:\n{tail}")]
    Failed {
        /// Which program: the data generator or the block report.
        what: &'static str,
        /// How it exited.
        status: std::process::ExitStatus,
        /// The end of its combined output.
        tail: String,
    },
    /// The stop signal was given and the program was ended.
    #[error("stopped")]
    Stopped,
}

/// An I/O error running or preparing `program`, for `map_err`.
fn io_err(program: &Path) -> impl FnOnce(io::Error) -> DatagenError {
    let program = program.to_path_buf();
    move |source| DatagenError::Io { program, source }
}

/// Runs `java -DbundlerMainClass=net.minecraft.data.Main -jar <server_jar> --reports` with
/// `work_dir` as the working directory, and returns the output directory (`work_dir/generated`).
/// Giving `stop` ends Java.
///
/// The bundler unpacks the game and its libraries into the working directory and the game writes
/// `logs/` there, so `work_dir` should be a scratch directory.
pub fn run_reports(
    java: &Path,
    server_jar: &Path,
    work_dir: &Path,
    stop: Option<&Stop>,
) -> Result<PathBuf, DatagenError> {
    std::fs::create_dir_all(work_dir).map_err(io_err(work_dir))?;
    // The working directory changes, so a relative jar path would break.
    let server_jar = std::path::absolute(server_jar).map_err(io_err(server_jar))?;
    let out = work_dir.join("generated");
    let mut command = java_command(java);
    command
        .arg(format!("-DbundlerMainClass={MAIN_CLASS}"))
        .arg("-jar")
        .arg(&server_jar)
        .arg("--reports")
        .arg("--output")
        .arg(&out)
        .current_dir(work_dir);
    run(&mut command, work_dir, "the data generator", stop)?;
    Ok(out)
}

/// Runs the block behaviour report (ADR 0054) on the unpacked game, `classpath`, with
/// `work_dir` as the working directory, writing [`BLOCK_BEHAVIOUR`] under `reports_dir`. Giving
/// `stop` ends Java.
pub fn run_block_report(
    java: &Path,
    classpath: &Classpath,
    work_dir: &Path,
    reports_dir: &Path,
    stop: Option<&Stop>,
) -> Result<(), DatagenError> {
    let classes = work_dir.join("classes");
    std::fs::create_dir_all(&classes).map_err(io_err(&classes))?;
    let class = classes.join("BlockReport.class");
    std::fs::write(&class, BLOCK_REPORT_CLASS).map_err(io_err(&class))?;
    let out = reports_dir.join(BLOCK_BEHAVIOUR);
    let parent = out.parent().unwrap_or(reports_dir);
    std::fs::create_dir_all(parent).map_err(io_err(parent))?;
    let jars = std::iter::once(classes.as_path()).chain(classpath.jars());
    let jars: Vec<PathBuf> = jars
        .map(|p| std::path::absolute(p).map_err(io_err(p)))
        .collect::<Result<_, _>>()?;
    let joined = std::env::join_paths(&jars).map_err(|e| DatagenError::Io {
        program: classes.clone(),
        source: io::Error::new(io::ErrorKind::InvalidInput, e),
    })?;
    let out = std::path::absolute(&out).map_err(io_err(&out))?;
    let mut command = java_command(java);
    command
        .arg("-cp")
        .arg(joined)
        .arg("BlockReport")
        .arg(&out)
        .current_dir(work_dir);
    run(&mut command, work_dir, "the block report", stop)
}

/// A command running `java`.
fn java_command(java: &Path) -> Command {
    let command = Command::new(java);
    #[cfg(windows)]
    let command = {
        // No console window of its own: the viewer has none for it to share (ADR 0042).
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut command = command;
        command.creation_flags(CREATE_NO_WINDOW);
        command
    };
    command
}

/// Runs `command` in `work_dir`, `what` for errors, ending it if `stop` is given. Its output
/// goes to a file in `work_dir` rather than a pipe, so nothing has to drain it while it runs; a
/// failure keeps the end of that output, which is where Java puts the reason.
fn run(
    command: &mut Command,
    work_dir: &Path,
    what: &'static str,
    stop: Option<&Stop>,
) -> Result<(), DatagenError> {
    let program = PathBuf::from(command.get_program());
    let log_path = work_dir.join(OUTPUT_LOG);
    let log = File::create(&log_path).map_err(io_err(&log_path))?;
    let log_err = log.try_clone().map_err(io_err(&log_path))?;
    let mut child = command
        .stdin(Stdio::null())
        .stdout(log)
        .stderr(log_err)
        .spawn()
        .map_err(io_err(&program))?;
    let status = loop {
        if stop::given(stop) {
            // Already exited is fine; either way it's waited for, so it's gone before cleanup.
            let _ = child.kill();
            let _ = child.wait();
            return Err(DatagenError::Stopped);
        }
        match child.try_wait().map_err(io_err(&program))? {
            Some(status) => break status,
            None => std::thread::sleep(POLL),
        }
    };
    if !status.success() {
        let text = std::fs::read(&log_path).unwrap_or_default();
        let text = String::from_utf8_lossy(&text);
        let lines: Vec<_> = text.lines().collect();
        let tail = lines[lines.len().saturating_sub(OUTPUT_TAIL)..].join(
            "
",
        );
        return Err(DatagenError::Failed { what, status, tail });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A command that runs for about `seconds` and prints a line, on this platform.
    fn slow_command(seconds: u32) -> Command {
        if cfg!(windows) {
            let mut command = Command::new("powershell");
            command.args([
                "-NoProfile",
                "-Command",
                &format!("echo started; Start-Sleep -Seconds {seconds}"),
            ]);
            command
        } else {
            let mut command = Command::new("sh");
            command.args(["-c", &format!("echo started; sleep {seconds}")]);
            command
        }
    }

    #[test]
    fn a_stopped_program_is_ended() {
        let work = tempfile::tempdir().unwrap();
        let stop = Stop::new();
        let signal = stop.clone();
        let started = std::time::Instant::now();
        let stopper = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            signal.stop();
        });
        let err = run(&mut slow_command(30), work.path(), "a test", Some(&stop)).unwrap_err();
        stopper.join().unwrap();
        assert!(matches!(err, DatagenError::Stopped), "{err}");
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "it didn't wait it out"
        );
    }

    #[test]
    fn a_failure_keeps_the_end_of_the_output() {
        let work = tempfile::tempdir().unwrap();
        let mut command = if cfg!(windows) {
            let mut command = Command::new("powershell");
            command.args(["-NoProfile", "-Command", "echo first; echo last; exit 3"]);
            command
        } else {
            let mut command = Command::new("sh");
            command.args(["-c", "echo first; echo last; exit 3"]);
            command
        };
        let err = run(&mut command, work.path(), "a test", None).unwrap_err();
        let DatagenError::Failed { what, tail, .. } = err else {
            panic!("{err}");
        };
        assert_eq!(what, "a test");
        assert!(tail.ends_with("last"), "{tail:?}");
    }
}
