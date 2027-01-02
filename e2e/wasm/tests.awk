# The tests of a Blood file as functions, for a program that runs them. A test that starts a process of its own, or in
# which one thread waits for another (`// needs threads`), or that needs what only unix has (`// needs unix`), is left out: `left_out` names it.
/^namespace / { ns = $2 }
# A test may have no documentation, but neither may a comment that documents nothing.
{ sub(/^\/\/\/ /, "// ") }
# The time that a test may take is for `blood test`. Here the whole program has a limit.
/^@timeout\(/ { next }
/^test "/ {
    name = $0; sub(/^test "/, "", name); sub(/".*/, "", name)
    seeded = /\(seed: u64\)/; body = ""; needs = ""; pool = 0; inside = 1
    next
}
# A test provides what it uses. Here the program does, and the function says that it needs it.
inside && /^    provide \{ .* \} \{$/ {
    needs = $0; sub(/^    provide \{ /, "", needs); sub(/ \} \{$/, "", needs)
    sub(/provide .*/, "{")
    # What a function needs is named after the service, not after the pool that is behind it.
    pool = sub(/std\.tasks\.PoolTasks/, "std.tasks.Tasks", needs)
}
# The `}` in a raw text over several lines ends no test.
inside && !raw && /r#"/ && !/r#".*"#/ { raw = 1; body = body $0 "\n"; next }
inside && raw { if (/"#/) raw = 0; body = body $0 "\n"; next }
inside && /^}/ {
    inside = 0
    if ((needs body) ~ /TrapChild/ || body ~ /\/\/ needs (threads|unix)/) { print name >> left_out; next }
    # A part of the test may provide this one. A function may do so only if it has it.
    if (body ~ /std\.Unsafe/ && needs !~ /std\.Unsafe/) needs = needs (needs ? ", " : "") "std.Unsafe"
    call = sprintf("test_%s_%d", file, ++n)
    print (seeded ? "seeded" : "once"), ns "." call, (pool ? "std.tasks.PoolTasks" : ""), (needs ~ /std\.Unsafe/ ? "std.Unsafe" : "") >> calls
    printf "pub fn %s(%s) -> bool needs { std.sys.Stdio, std.test.Asserts, %s } {\n", call, (seeded ? "seed: u64" : ""), needs
    printf "    try {\n    %s.begin(\"%s\")?\n%s    true\n    } catch { _ => false }\n}\n", app, name, body
    next
}
# A test that ends early has failed.
inside { sub(/return \}/, "return false }"); body = body $0 "\n"; next }
{ print }
