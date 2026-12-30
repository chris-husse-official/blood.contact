//! What the last build was made from.
//!
//! Cargo compares the content of what rustc has read, but it runs a build script again only if a file is
//! newer than the last run. A file that was put back with its old time is not. So the inputs of each run are
//! kept in cargo's target directory, and a script whose inputs differ is made to run again.

use crate::Result;
use crate::sources::Script;
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// Files with their digests.
pub type Digests = BTreeMap<PathBuf, String>;

#[derive(Default)]
pub struct Record {
    pub files: Vec<PathBuf>,
    /// Each script, with its last run if the inputs of that are known for certain.
    pub scripts: Vec<(Script, Option<Run>)>,
}

#[derive(PartialEq)]
pub struct Run {
    /// Differs for every run, whoever started it: when cargo wrote the script's output.
    pub stamp: String,
    pub inputs: Digests,
}

impl Run {
    pub fn stamp(script: &Script) -> Result<String> {
        let time = script.output.metadata().and_then(|m| m.modified());
        let time = time.map_err(|e| format!("cannot read {}: {e}", script.output.display()))?;
        Ok(format!("{:?}", time.duration_since(std::time::UNIX_EPOCH).unwrap_or_default()))
    }
}

/// Without a record nothing is certain.
pub fn read(path: &Path) -> Result<Record> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Record::default()),
        Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
    };
    // A damaged record costs time, but claims nothing that is wrong.
    let mut record = Record::default();
    for line in text.lines() {
        match line.split('\t').collect::<Vec<_>>()[..] {
            ["file", file] => record.files.push(file.into()),
            ["script", package, manifest, output, stamp] => {
                let script =
                    Script { package: package.into(), manifest: manifest.into(), output: output.into() };
                let run = Run { stamp: stamp.into(), inputs: Digests::new() };
                record.scripts.push((script, Some(run)));
            }
            ["input", digest, file] => {
                if let Some((_, Some(run))) = record.scripts.last_mut() {
                    run.inputs.insert(file.into(), digest.into());
                }
            }
            _ => {}
        }
    }
    Ok(record)
}

impl Record {
    /// Writes only the scripts whose last run is certain.
    pub fn write(&self, path: &Path) -> Result<()> {
        // Without a record the next build does more than it has to, and that is all.
        let Some(text) = self.text() else { return Ok(()) };
        std::fs::write(path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))
    }

    /// `None` if a name does not fit into a line.
    fn text(&self) -> Option<String> {
        let mut text = String::new();
        let mut line = |fields: &[&str]| {
            text += &(fields.join("\t") + "\n");
            fields.iter().all(|f| !f.contains(['\t', '\n'])).then_some(())
        };
        for file in &self.files {
            line(&["file", file.to_str()?])?;
        }
        for (script, run) in &self.scripts {
            let Some(run) = run else { continue };
            let (manifest, output) = (script.manifest.to_str()?, script.output.to_str()?);
            line(&["script", &script.package, manifest, output, &run.stamp])?;
            for (file, digest) in &run.inputs {
                line(&["input", digest, file.to_str()?])?;
            }
        }
        Some(text)
    }
}
