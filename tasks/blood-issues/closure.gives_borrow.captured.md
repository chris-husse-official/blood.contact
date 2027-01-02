# A function type cannot say that its result borrows from its arguments only

A Rust function `fn each(f: impl Fn(&Row) -> &str)` may call `f` with a row that lives as long as the program, and keep the
answer for as long. So the answer may be a part of the row, and must not be a part of what the closure captures.

What Blood can say today, for a parameter `f`:

| Type of `f` | The result may hold | The closure may capture |
|---|---|---|
| `view Row -> view str` | the arguments and what it captures | yes |
| `view Row -> view str from { f }` | what it captures | yes |
| `view Row -> view str from {}` | a constant | yes |
| `fn(view Row) -> view str` | the arguments | no |

There is no type for "the arguments, but not what it captures", while the closure captures. `from` names parameters of the
function that `f` is passed to, and the arguments of `f` have no names there.

```
fn each(row: str, f: view str -> view str from { ??? }) -> str { f(row).to_owned() }

test "a closure that captures gives a part of its argument" {
    let n: u64 = 2
    assert each("abcd", { row => row[n..] }) == "cd"
}
```

What would do: names for the arguments in a closure type, `(row: view str) -> view str from { row }`. The checker knows
already which captures a result holds, as it refuses them for `from {}`.

What stands for it: the importer writes `fn(view Row) -> view str`, so a closure that captures something is refused with
`second_class_closure`. The same is the reason why a closure that Rust keeps (`Box<dyn Fn(&Row) -> &str>`, whose state is its
first argument) can only lend if it is called once.
