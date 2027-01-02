# The ownership check after lowering ties a result to every argument, not to the ones in `from`

**What is wrong.** A call that says what its result borrows from is checked twice. The checker of the source ties the result to the parameters in
`from`. The check of the lowered code (`verify_bir_own`, by `own_call_input_loans`) reads the result as a borrow of each place that is passed and
could lend to it. So a program that the first one accepts is refused in `lower`, without a way to say it better.

**Smallest example**, without any import:

```
fn pick(text: str, other: str) -> view str from { text } { text }

test "unrelated" {
    let text = "a text that is too long to stand in a word, number ${5u64}"
    let other = "a text that is too long to stand in a word, number ${3u64}"
    let got = pick(text, other)
    other = ""              // BIR ownership rule LenderKilled
    assert got == text
}
```

It is the same if `other` is moved instead, in the other order of the parameters, and without `from`, where the body says it. It is fine if `other` is the element of a
list made for the call, or ends with a block around the call.

**Where it is known.** The comment on `plan_view_def_loans_safe` in `compiler/own/plan/borrows/lent.blood` says so, and works around it for one rewrite.

**What it does to imports.** `let data = memory.data(store)` borrows from the store alone. `memory.release()` while `data` lives is refused.

**What Blood would need.** The summary of the callee, which the first check has, in the second one as well: loans of the arguments that `from` names.

**What was tried.** Nothing in the compiler itself. The cases above were run with the compiler of `blood-fork/` on 2027-01-01.
