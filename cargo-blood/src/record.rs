//! What the last build was made from.
//!
//! Cargo compares the content of what rustc has read, but it runs a build script again only if a file is
//! newer than the last run. A file that was put back with its old time is not. So the inputs of each run are
//! kept beside what the script printed, and a script whose inputs differ is made to run again. All crates that
//! are built in one directory share the scripts of their dependencies, and so they share what is known of them.

use crate::Result;
use crate::sources::Script;
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Files with their digests.
pub type Digests = BTreeMap<PathBuf, String>;

/// Where to look before the next build of the same crate.
#[derive(Default)]
pub struct Record {
    pub files: Vec<PathBuf>,
    pub scripts: Vec<Script>,
}

/// A run of a build script and what it has read.
#[derive(PartialEq)]
pub struct Run {
    /// Differs for every run, whoever started it: when cargo wrote the script's output.
    stamp: String,
    pub inputs: Digests,
}

impl Record {
    /// Empty if there is none.
    pub fn read(path: &Path) -> Result<Record> {
        // A damaged record costs time, but claims nothing that is wrong.
        let mut record = Record::default();
        for line in lines(path)? {
            match line.iter().map(String::as_str).collect::<Vec<_>>()[..] {
                ["file", file] => record.files.push(file.into()),
                ["script", manifest, output] => {
                    record.scripts.push(Script { manifest: manifest.into(), output: output.into() });
                }
                _ => {}
            }
        }
        Ok(record)
    }

    pub fn write(&self, path: &Path) -> Result<()> {
        let files = self.files.iter().map(|f| vec![Some("file"), f.to_str()]);
        let scripts = self.scripts.iter();
        let scripts = scripts.map(|s| vec![Some("script"), s.manifest.to_str(), s.output.to_str()]);
        write_lines(path, files.chain(scripts))
    }
}

impl Run {
    /// The last run of a script, on the assumption that it has read these inputs.
    pub fn new(script: &Script, inputs: Digests) -> Result<Run> {
        let time = script.output.metadata().and_then(|m| m.modified());
        let time = time.map_err(|e| format!("cannot read {}: {e}", script.output.display()))?;
        Ok(Run { stamp: stamp(time), inputs })
    }

    /// Whether this is still the run that [`expire`] has marked.
    pub fn is_expired(&self) -> bool {
        self.stamp == stamp(expired())
    }

    /// Whether [`Self::record`] has recorded the same: this run, and these inputs.
    pub fn is_recorded(&self, script: &Script) -> Result<bool> {
        let mut lines = lines(&record_of(script))?.into_iter();
        let stamp = lines.next().and_then(|line| line.into_iter().next());
        let inputs = lines.filter_map(|line| match &line[..] {
            [digest, file] => Some((file.into(), digest.clone())),
            _ => None,
        });
        Ok(stamp.is_some_and(|stamp| *self == Run { stamp, inputs: inputs.collect() }))
    }

    /// Only for a run that is certain to have read these inputs.
    pub fn record(&self, script: &Script) -> Result<()> {
        let inputs = self.inputs.iter().map(|(file, digest)| vec![Some(&**digest), file.to_str()]);
        write_lines(&record_of(script), std::iter::once(vec![Some(&*self.stamp)]).chain(inputs))
    }
}

fn record_of(script: &Script) -> PathBuf {
    script.output.with_file_name("blood-inputs")
}

fn stamp(time: SystemTime) -> String {
    format!("{:?}", time.duration_since(UNIX_EPOCH).unwrap_or_default())
}

/// Older than everything that a script depends on.
fn expired() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1)
}

/// Makes cargo run the script again, and nothing else: `cargo clean` would also remove the programs and
/// libraries that the user has built from the package. [`Run::is_expired`] tells whether that has worked.
pub fn expire(script: &Script) -> Result<()> {
    let output = std::fs::File::options().write(true).open(&script.output);
    output
        .and_then(|f| f.set_modified(expired()))
        .map_err(|e| format!("cannot change the time of {}: {e}", script.output.display()))
}

/// The fields of each line, or nothing if there is no such file.
fn lines(path: &Path) -> Result<Vec<Vec<String>>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(text.lines().map(|l| l.split('\t').map(str::to_string).collect()).collect()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(format!("cannot read {}: {e}", path.display())),
    }
}

/// Writes nothing if a field is not UTF-8 or does not fit into a line. The next build then does more than it
/// has to, and that is all.
fn write_lines<'a>(path: &Path, lines: impl Iterator<Item = Vec<Option<&'a str>>>) -> Result<()> {
    let mut text = String::new();
    for fields in lines {
        let fields: Option<Vec<&str>> = fields.into_iter().collect();
        let Some(fields) = fields.filter(|f| f.iter().all(|f| !f.contains(['\t', '\n']))) else {
            return Ok(());
        };
        text += &(fields.join("\t") + "\n");
    }
    std::fs::write(path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))
}
