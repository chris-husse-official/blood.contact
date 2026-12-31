//! The program of `demo/grep` in Rust, to compare the two.

use regex::Regex;
use std::fmt::Write;

/// Every line of `text` that matches, with its number, and with each match in brackets.
fn marked_lines(regex: &Regex, text: &str) -> String {
    let mut out = String::new();
    for (i, line) in text.lines().enumerate() {
        let (mut from, mut found) = (0, false);
        for m in regex.find_iter(line) {
            if !found {
                write!(out, "{}:", i + 1).unwrap();
            }
            found = true;
            out += &line[from..m.start()];
            out += "[";
            out += m.as_str();
            out += "]";
            from = m.end();
        }
        if found {
            out += &line[from..];
            out += "\n";
        }
    }
    out
}

/// How many matches `text` has, and how many bytes they have together.
fn count(regex: &Regex, text: &str) -> String {
    let (mut matches, mut bytes) = (0, 0);
    for m in regex.find_iter(text) {
        matches += 1;
        bytes += m.as_str().len();
    }
    format!("{matches} matches, {bytes} bytes\n")
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let only_count = args.len() == 4 && args[3] == "--count";
    if args.len() != 3 && !only_count {
        eprintln!("usage: grep PATTERN FILE [--count]");
        std::process::exit(2);
    }
    let regex = Regex::new(&args[1]).unwrap_or_else(|e| fail(&e.to_string()));
    let text = std::fs::read_to_string(&args[2]).unwrap_or_else(|e| fail(&e.to_string()));
    print!("{}", if only_count { count(&regex, &text) } else { marked_lines(&regex, &text) });
}

fn fail(why: &str) -> ! {
    eprintln!("{why}");
    std::process::exit(2);
}
