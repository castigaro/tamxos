# ADR 0069 – Domains

Status: accepted (M53)

## Context

Since M52 every core schedules programs, but the kernel itself still runs
on the first core alone: a service of a program on another core goes
back to the first core, and so does every shell command, every packet
and every compile. A `build` holds the first core for as long as it
takes, and the network stands still meanwhile. The kernel's code reaches
3269 statics that no lock protects; it is safe only because one core
runs it. The roadmap asks for kernel parts that run on any core, one
core at a time, with the checker making sure no part reaches another's
statics.

## Decision

- **A domain is a part of the kernel that one core runs at a time.**
  `domain fs` declares it, `domain net after fs` also declares that code
  of `net` may enter `fs`, never the other way round. The checker
  refuses an unknown domain after `after` and a cycle in the order. The
  declaration makes a static of the domain's name, a `u64` that holds
  who is inside.
- **Its statics and procedures.** `static x : T in fs` belongs to the
  domain, and so does `proc f() in fs`. Code in `fs` reaches only the
  domain's statics, `shared` statics through their address, statics
  `guarded by` a lock inside `locked`, its own procedures and the `any`
  procedures that are safe for it: those that reach nothing else, worked
  out over the calls as for core-safety (ADR 0052). Code outside the
  domain reaches neither its statics nor its procedures.
- **`enter fs do ... end`** runs its body in the domain: the parser
  makes it `domain_enter(&fs)`, the body, `domain_leave(&fs)`, the same
  way it makes `locked` (ADR 0066), and the body is checked in the
  context `fs`. Locals of the code around it stay usable; `break`,
  `continue` and `return` cannot leave it. Code may enter a domain from
  `boot`, `thread`, `core`, `worker` and `any`, and from a domain only
  one that comes before it in the order, so two cores can never wait
  for each other. Interrupt handlers never enter.
- **A lifetime can be a domain.** The compiler's procedures already run
  in the lifetime `compile` of its arenas; `domain compile` makes that
  lifetime a domain too, so its arenas and its procedures stay as they
  are and only its plain statics get `in compile`.
- **Procedure values carry the domain.** A call through a value of type
  `proc(...) in fs` is allowed only in `fs`, and an `any` procedure no
  longer fits such a type, since it may reach anything. `trust` may now
  also convert a procedure value to the same signature in another
  context; like every `trust` it is counted.
- **Programs may use domains too.** Their threads keep shared state in a
  domain instead of a lock of their own; `lib/thread.tmxl` gives
  `domain_enter` and `domain_leave`, and `sys` stays usable inside a
  domain, since the services are safe from every thread.
- **The rest of the kernel is the first core's.** Statics without a
  domain, `boot`, `thread` and `irq` code stay with the first core, as
  before. A domain whose code needs something of the rest asks the first
  core: a request in a shared record, answered by the first core's main
  loop (a *first call*). On the first core itself the domain calls
  directly.
- **The parts in this order**, each a round of its own with its PR:
  M53 the domains in both compilers and the compiler, with `build` on a
  core of its own; M53b the file system with the disks; M53c the
  network; M53d the desktop and its input. Services move to the core
  of their caller as the domain they need becomes one.
- **The first core never waits for a domain whose holder waits for the
  first core.** Until the file system is a domain, the compiler on
  another core reads and writes files through first calls. So the
  first core starts a compile on another core only when no compile
  runs, and it enters `compile` itself only while none runs elsewhere;
  a shell meanwhile waits, a service blocks.

## Consequences

- The checker proves that no kernel part reaches another part's or the
  first core's statics by name. A pointer handed into a domain is not
  traced; whoever hands it in vouches for it, as for core code today.
- A compile on another core leaves the first core free: the network,
  the desktop and the other shells go on during a `build`.
- A domain's code may not log through `serial_*` or reach the frame
  allocator directly; each such need is either a first call or a domain
  of its own.
- Until the file system is a domain, a build away still holds the first
  core while it reads a source or writes a piece of 64 KiB of its
  outputs, about 60 ms at most on `tamxos-next`.
- A bootstrap from before M53 does not know `domain` and `enter` and
  cannot build the kernel; the Lenovo takes the seed's image once.
- The roadmap's "a service moves its thread to the domain's core"
  becomes "a service runs on its caller's core inside the domain": a
  domain has no home core but a lock in a fixed order, which needs no
  messages and no core kept free.
