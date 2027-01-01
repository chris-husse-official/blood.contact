//! Edits a random Blood program step by step. After each edit, the strict x64 answer of the database that has seen all
//! edits must be that of a new database: the same tests that fail, with the same values, and a program that writes the
//! same. `just edits` runs it.

mod program;

use program::{LIBRARIES, Program, Rng, library};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use std::{env, fs, thread};

const USAGE: &str = "usage: edits --blood FILE --cargo-blood FILE --work DIR [--seed N] [--lanes N] [--steps N] [--seconds N] [--new-every N]";

struct Options {
    blood: PathBuf,
    cargo_blood: PathBuf,
    work: PathBuf,
    /// Lane `i` edits the program of seed `seed + i`.
    seed: u64,
    lanes: u64,
    steps: usize,
    seconds: u64,
    /// A new database takes most of the time and of the space, some 10 MB. After the other edits the old one is compared
    /// with one that has seen them all, too, but makes each image from nothing.
    new_every: usize,
}

impl Options {
    fn parse() -> Option<Options> {
        let mut o = Options {
            blood: PathBuf::new(),
            cargo_blood: PathBuf::new(),
            work: PathBuf::new(),
            seed: 1,
            lanes: 4,
            steps: 1000,
            seconds: 40,
            new_every: 1,
        };
        let mut args = env::args().skip(1);
        while let Some(name) = args.next() {
            let value = args.next()?;
            match name.as_str() {
                "--blood" => o.blood = value.into(),
                "--cargo-blood" => o.cargo_blood = value.into(),
                "--work" => o.work = value.into(),
                "--seed" => o.seed = value.parse().ok()?,
                "--lanes" => o.lanes = value.parse().ok()?,
                "--steps" => o.steps = value.parse().ok()?,
                "--seconds" => o.seconds = value.parse().ok()?,
                "--new-every" => o.new_every = value.parse().ok().filter(|&n| n > 0)?,
                _ => return None,
            }
        }
        let given = [&o.blood, &o.cargo_blood, &o.work].iter().all(|p| p.is_absolute());
        given.then_some(o)
    }
}

type Result<T> = std::result::Result<T, String>;

fn main() -> ExitCode {
    let Some(options) = Options::parse() else {
        eprintln!("{USAGE}\nThe paths have to be absolute.");
        return ExitCode::from(2);
    };
    match run(&options) {
        Ok(said) => {
            println!("{said}");
            ExitCode::SUCCESS
        }
        Err(said) => {
            println!("edits: FAILED\n{said}");
            ExitCode::FAILURE
        }
    }
}

fn run(o: &Options) -> Result<String> {
    let libraries = build_libraries(o)?;
    // The databases of an earlier run have seen more edits than one run makes, so they are used again.
    let run = o.work.join("lanes");
    let end = Instant::now() + Duration::from_secs(o.seconds);
    let stop = AtomicBool::new(false);
    let counts = Counts::default();
    let results: Vec<Result<()>> = thread::scope(|scope| {
        let lanes: Vec<_> = (0..o.lanes)
            .map(|i| {
                let lane = Lane { o, libraries: &libraries, dir: run.join(i.to_string()), counts: &counts };
                let (stop, seed) = (&stop, o.seed + i);
                scope.spawn(move || {
                    let result = lane.run(seed, || stop.load(Ordering::Relaxed) || Instant::now() > end);
                    if result.is_err() {
                        stop.store(true, Ordering::Relaxed);
                    }
                    result
                })
            })
            .collect();
        lanes.into_iter().map(|l| l.join().expect("a lane panicked")).collect()
    });
    let failed: Vec<String> = results.into_iter().filter_map(Result::err).collect();
    if !failed.is_empty() {
        return Err(failed.join("\n"));
    }
    let n = |c: &AtomicUsize| c.load(Ordering::Relaxed);
    let (steps, compared, refused) = (n(&counts.steps), n(&counts.compared), n(&counts.refused));
    if compared == 0 || refused * 4 > steps {
        return Err(format!(
            "{steps} edits, {compared} compared, {refused} refused: this says too little. See {}",
            run.display()
        ));
    }
    Ok(format!(
        "edits: {steps} edits in {} programs from seed {}, {compared} compared with what is made anew: the same. {refused} were refused; {} new images of the tests, {} of the program",
        o.lanes,
        o.seed,
        n(&counts.cold[0]),
        n(&counts.cold[1])
    ))
}

#[derive(Default)]
struct Counts {
    steps: AtomicUsize,
    compared: AtomicUsize,
    refused: AtomicUsize,
    /// Of the tests, and of the program.
    cold: [AtomicUsize; 2],
}

fn write(path: &Path, text: &str) -> Result<()> {
    // Untouched if it is the same, as an editor leaves it.
    if fs::read_to_string(path).is_ok_and(|old| old == text) {
        return Ok(());
    }
    fs::create_dir_all(path.parent().unwrap())
        .and_then(|()| fs::write(path, text))
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn copy(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to.parent().unwrap())
        .and_then(|()| fs::copy(from, to))
        .map_err(|e| format!("{}: {e}", to.display()))?;
    Ok(())
}

/// The directories with each build of the library.
fn build_libraries(o: &Options) -> Result<Vec<PathBuf>> {
    let root = o.work.join("library");
    write(
        &root.join("Cargo.toml"),
        "[package]\nname = \"edited\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\n[lints.rust]\nunexpected_cfgs = { level = \"allow\" }\n\n[workspace]\n",
    )?;
    let mut out = vec![];
    for build in 0..LIBRARIES {
        write(&root.join("src/lib.rs"), &library(build))?;
        let dir = root.join(format!("build-{build}"));
        let made = Command::new(&o.cargo_blood)
            .args(["blood", "build", "--out"])
            .arg(dir.join("rust-out"))
            .current_dir(&root)
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("{}: {e}", o.cargo_blood.display()))?;
        if !made.status.success() {
            return Err(format!("the library: {}", String::from_utf8_lossy(&made.stderr)));
        }
        for (from, to) in
            [("Cargo.toml", "Cargo.toml"), ("Cargo.lock", "Cargo.lock"), ("src/lib.rs", "lib.rs")]
        {
            copy(&root.join(from), &dir.join(to))?;
        }
        out.push(dir);
    }
    Ok(out)
}

struct Lane<'a> {
    o: &'a Options,
    libraries: &'a [PathBuf],
    dir: PathBuf,
    counts: &'a Counts,
}

impl Lane<'_> {
    fn run(&self, seed: u64, over: impl Fn() -> bool) -> Result<()> {
        let mut rng = Rng(seed);
        let mut program = Program::new(&mut rng, seed % 2 == 1);
        let mut past = vec![];
        let mut edits = vec!["the first version".to_string()];
        let mut library = usize::MAX;
        for step in 0..=self.o.steps {
            if step > 0 {
                // Between two answers a person changes one thing, or some.
                let n = [1, 1, 1, 2, 4][rng.below(5)];
                let what: Vec<String> = (0..n).map(|_| program.edit(&mut rng, &past)).collect();
                edits.push(what.join("; "));
            }
            // For who wants to know how it came to a difference: each version of the source.
            let [a, b] = program.files();
            for dir in [self.dir.join("package"), self.dir.join(format!("source-{step}"))] {
                write(
                    &dir.join("package.blood"),
                    "Package { name: \"app\", src: \"src\", ffi: Ffi { rust: Rust { dir: \"rust-out\" } } }\n",
                )?;
                write(&dir.join("src/a.blood"), &a)?;
                write(&dir.join("src/b.blood"), &b)?;
            }
            if library != program.library {
                library = program.library;
                // The view names the sources by their place next to its directory, and Blood looks whether they are the same.
                let made = &self.libraries[library];
                for file in ["view.bview.json", "libblood_rust.a"] {
                    copy(&made.join("rust-out").join(file), &self.dir.join("package/rust-out").join(file))?;
                }
                for (from, to) in
                    [("Cargo.toml", "Cargo.toml"), ("Cargo.lock", "Cargo.lock"), ("lib.rs", "src/lib.rs")]
                {
                    copy(&made.join(from), &self.dir.join(to))?;
                }
            }
            past.push(program.clone());
            if rng.one_in(6) {
                // A run of some tests has an image of its own, or takes over the one of all.
                self.blood("old", &["test", "--dev", "-k", "t1", "."], false)?;
            }
            if program.starts_over(&mut rng) {
                self.blood("old", &["test", "--dev", "."], true)?;
            }
            let new = if step % self.o.new_every == 0 {
                format!("new-{}-{step}", std::process::id())
            } else {
                "images".into()
            };
            // One of the two is enough for a new database: each has its own part of it.
            let parts = if rng.one_in(3) { [false, true] } else { [true, false] };
            let (old, new) = thread::scope(|scope| {
                let new = scope.spawn(|| self.answer(&new, parts));
                (self.answer("old", [true, true]), new.join().expect("a run panicked"))
            });
            let [tests, built] = old?;
            write(
                &self.dir.join(format!("source-{step}/said.txt")),
                &format!("{}\n{tests}\n{built}", edits[step]),
            )?;
            let old = if parts[0] { &tests } else { &built };
            let new = new?.concat();
            self.counts.steps.fetch_add(1, Ordering::Relaxed);
            if tests.contains("rejected") || tests.contains("unsupported") {
                self.counts.refused.fetch_add(1, Ordering::Relaxed);
            }
            if *old != new {
                let mut said = format!(
                    "seed {seed}, edit {step} ({}): the old database says other things than a new one. Sources: {}\n",
                    edits[step],
                    self.dir.display()
                );
                for (i, what) in edits.iter().enumerate().skip(step.saturating_sub(12)) {
                    said += &format!("  {i}: {what}\n");
                }
                let lines = |text: &str| text.lines().map(str::to_string).collect::<Vec<_>>();
                let (o, n) = (lines(old), lines(&new));
                said += &o
                    .iter()
                    .filter(|l| !n.contains(l))
                    .take(20)
                    .map(|l| format!("old: {l}\n"))
                    .collect::<String>();
                said += &n
                    .iter()
                    .filter(|l| !o.contains(l))
                    .take(20)
                    .map(|l| format!("new: {l}\n"))
                    .collect::<String>();
                write(&self.dir.join("old.txt"), old)?;
                write(&self.dir.join("new.txt"), &new)?;
                return Err(said);
            }
            self.counts.compared.fetch_add(1, Ordering::Relaxed);
            program.learn(&mut rng, |name| {
                let (_, rest) = tests.split_once(&format!("\n{name}="))?;
                rest.split_once(';')?.0.parse().ok()
            });
            if over() {
                break;
            }
        }
        Ok(())
    }

    /// What a database says of the package: the verdict of its tests, and what the program writes.
    fn answer(&self, db: &str, [tests, program]: [bool; 2]) -> Result<[String; 2]> {
        let tested =
            if tests { self.blood(db, &["test", "--dev", "."], db == "images")? } else { String::new() };
        if !program {
            return Ok([tested, String::new()]);
        }
        let out = self.dir.join(format!("{db}.exe"));
        let built =
            self.blood(db, &["build", "--dev", "app.main", "-o", out.to_str().unwrap()], db == "images")?;
        if !built.contains("status 0") {
            return Ok([tested, built]);
        }
        let ran = Command::new(&out)
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("{}: {e}", out.display()))?;
        let wrote = [ran.stdout, ran.stderr].concat();
        Ok([tested, format!("{}\n{}", plain(&String::from_utf8_lossy(&wrote)), ran.status)])
    }

    fn blood(&self, db: &str, args: &[&str], from_nothing: bool) -> Result<String> {
        let stats = self.dir.join(format!("{db}.stats"));
        write(&stats, "")?;
        for _ in 0..20 {
            let ran = Command::new(&self.o.blood)
                .args(args)
                .arg("--db")
                .arg(self.dir.join(db))
                .current_dir(self.dir.join("package"))
                .env("BLOOD_DEV_BACKEND", "x64")
                .env("BLOOD_DEV_STRICT", "1")
                .env("BLOOD_DEV_STATS", &stats)
                .env("BLOOD_DEV_FRESH", if from_nothing { "1" } else { "" })
                .stdin(Stdio::null())
                .output()
                .map_err(|e| format!("{}: {e}", self.o.blood.display()))?;
            let said =
                format!("{}{}", String::from_utf8_lossy(&ran.stdout), String::from_utf8_lossy(&ran.stderr));
            // About this machine, not about the program.
            if said.contains("worker pool busy") {
                thread::sleep(Duration::from_secs(1));
                continue;
            }
            if db == "old"
                && !from_nothing
                && fs::read_to_string(&stats).is_ok_and(|s| s.contains("mode=cold"))
            {
                self.counts.cold[(args[0] == "build") as usize].fetch_add(1, Ordering::Relaxed);
            }
            return Ok(format!("{}\nstatus {}\n", plain(&said), ran.status.code().unwrap_or(-1)));
        }
        Err("no x64 worker was free for 20 seconds".into())
    }
}

/// Without what differs between two runs of the same program: addresses, times, and how many verdicts were known.
fn plain(said: &str) -> String {
    said.lines()
        .filter(|l| !l.starts_with("  #") && !l.starts_with("ok: built") && !l.starts_with("wrote "))
        .map(|l| match l.split_once("listed=") {
            Some(_) => l
                .split(' ')
                .filter(|w| ["passed", "failed", "skipped", "refused"].iter().any(|k| w.starts_with(k)))
                .collect::<Vec<_>>()
                .join(" "),
            None => l.to_string(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}
