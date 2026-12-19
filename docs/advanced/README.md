# TamXL for the advanced

The [course](../course/README.md) teaches TamXL from the first program
to processes with windows and the bounds of arrays. This series goes on
where it ends, with the parts of the language that are not for the
first weeks: each lesson takes one larger subject that a program needs
once it does real work. It grows when TamXL gains such a subject.

It assumes the course, or the same knowledge: procedures and contexts,
pointers, arrays, procedure values and programs started with `start`.

## Running the examples

The same as in the course ([README](../course/README.md#running-the-examples)):
every example is a complete file under [`examples/`](examples/), named
`NN-<name>.tmxl` by its lesson, whose first line ends with the expected
result. The programs `use "/lib/..."`, so on the developer machine run
`tamxlc` from the repository's root:

```
cargo run -q --release --manifest-path seed/Cargo.toml -- run --restricted docs/advanced/examples/01-halves.tmxl
```

On TamXOs upload the file and `start` it; `ps` shows the result once the
program is `done`, and `log <id>` what it printed:

```
scp -O -P 2222 docs/advanced/examples/01-halves.tmxl tam@<homeserver>:adv/01-halves.tmxl
ssh -p 2222 tam@<homeserver> "start adv/01-halves.tmxl"
```

The examples give the same result on both machines. `tamxlc` runs them on
one thread, since every service answers 0 there; they say so by doing the
work themselves when no thread starts.

## Lessons

| Lesson | Topic |
| --- | --- |
| [1 – Threads](01-threads.md) | `thread_start` and `thread_join`, the context `worker` and worker-safe procedures, `shared` statics and `atomic`, locks with `guarded by` and `locked`, `par_for`, channels, faults in threads, what the checker does not see |
| [2 – Domains](02-domains.md) | `domain` and `enter`, statics and procedures of a domain, helpers that are safe in it, two domains in the order of `after`, domains beside locks and atomics, the kernel's own domains |

The series is complete. Later language features have no lesson of
their own; the language manual specifies them, among them floating
point, `f64` and `f32` with [`lib/math.tmxl`](../../lib/math.tmxl) (M80,
[types.md](../language/types.md#floating-point),
[intrinsics.md](../language/intrinsics.md#float)), and compound
assignment such as `+=` and labelled loops with `break name` and
`continue name` (M105,
[statements.md](../language/statements.md#compound-assignment)), and
`match` on integers and bools with values and ranges, `..=` and `for`
with `by` and `reverse` (M106,
[statements.md](../language/statements.md#match-on-integers-and-bools)),
and the signed `i8` and `i16` (M107,
[types.md](../language/types.md#integers)).
The rounds of [roadmap 9](../roadmap9.md) add the others.

## Exercises and solutions

Every lesson ends with exercises, numbered by lesson (exercise 1.2 is the
second of lesson 1). [appendix-solutions.md](appendix-solutions.md) gives
every solution with a short explanation; the same solutions are files
under [`solutions/`](solutions/), named `NN-exercise-M.tmxl`.
