# The `main` of a program that runs the tests which `tests.awk` listed: a seeded one with the seeds 0 to 7.
BEGIN { layers = "std.sys.Host, " crate ".Rust" }
$3 && !(", " layers ", " ~ ", " $3 ", ") { layers = layers ", " $3 }
$1 == "seeded" { body = body "            if !" $2 "(seed) { failed += 1 }\n" }
$1 == "once" { body = body "            if seed == 0 && !" $2 "() { failed += 1 }\n" }
END {
    print "namespace " app "\n"
    print "/// Says which test runs, so that a trap is that of the last one."
    print "pub fn begin(name: str) needs { std.sys.Stdio } fails { std.sys.IoError } { std.sys.Stdio.write_out(\"$name\\n\")? }\n"
    print "pub fn main() -> u8 fails { std.sys.IoError } {"
    print "    provide { " layers " } {"
    print "        let failed: u64 = 0"
    print "        for seed in 0u64..8 {"
    printf "%s", body
    print "        }"
    print "        std.sys.Stdio.write_out(\"" NR " tests, $failed failed\\n\")?"
    print "        if failed == 0 { 0 } else { 1 }"
    print "    }\n}"
}
