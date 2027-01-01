# Parallel loops

`hc-par`, in `crates/search/par`, runs the parallel loops of the workspace on
scoped threads of the standard library. It depends on no crate and has no
`unsafe`. `hc-grep` splits a large buffer with it, as
[searcher-and-printer.md](searcher-and-printer.md) describes, `hrg` splits the
mapped files of its GNU search with it, as [hgrep.md](hgrep.md) describes,
`hashcrack` and `zipcrack` of `hc-crack` search their candidates with it, as
[cracking.md](cracking.md) describes, `jwt crack` of `hc-hash` searches its
wordlist with it, as [hashes-and-jwt.md](hashes-and-jwt.md) describes,
`enigma crack` of `hc-cipher` scans its jobs with it, as
[classic-ciphers.md](classic-ciphers.md) describes, `ec pohlig-hellman` of
`hc-math` computes its baby steps and searches its giant steps with it and
the elliptic curve method of `hc-math` runs its curves with it, as
[number-theory.md](number-theory.md) describes, `solve` of `hc-solve` maps
its rot, Caesar, rail-fence, and affine trials with it, as
[solving.md](solving.md) describes, and `hc-internal`
re-exports it as `hc_internal::par`.

```mermaid
flowchart TD
    find["find_map_any, find_map_any_init, find_map_chunks"] --> lease["lease: helpers under the thread count"]
    map["map, map_init"] --> lease
    run["run"] --> lease
    find --> scope["scope: std::thread::scope, marks helpers"]
    map --> scope
    run --> scope
    find --> part["Part: one range per worker, cut into blocks"]
    grep["hc-grep searcher"] --> run
    grep --> scope
    grep --> lease
    hrg["hrg GNU search"] --> map
    hrg --> find
    crack["hashcrack, zipcrack"] --> find
    jwt["jwt crack"] --> find
    enigma["enigma crack"] --> map
    ec["ec pohlig-hellman"] --> map
    ec --> find
    ecm["elliptic curve method"] --> map
    solve["solve classic trials"] --> map
```

## Threads and helpers

`threads` reads `std::thread::available_parallelism` once and returns it on
every later call, or 1 when the count is unknown. A loop runs on helper
threads that `std::thread::scope` starts for the loop and joins before the
loop returns, so the closures of a loop borrow the data of the caller.
`Scope::spawn` marks each helper in a thread local, and `on_helper` reads the
mark, so `Searcher::can_parallelize` of `hc-grep` does not split a buffer on
a helper.

`Scope::spawn` also takes two blocks of 16 bytes from the allocator before
the work of a helper and frees them after it. With glibc, the first small
block that a new thread allocates is one that the spawning thread allocated,
and the first blocks of the helpers of one loop sit next to each other. A
closure that writes into a small buffer for every index, such as the
candidate buffer of `hashcrack brute`, would then write into the same cache
lines from every helper, which made `brute` and `mask` run about 40% longer
than on threads that start from blocks of their own. The two blocks hold
those spawned blocks until the work ends.

`lease` takes helpers from one count of the whole process, which never
exceeds `threads`, and `Lease` gives them back when it is dropped. A search
or a map asks for as many helpers as the threads it can use and waits on the
calling thread while they work, as a caller outside a pool of threads does,
and gets fewer while other loops hold helpers. With fewer than 2 helpers it
gives them back and runs on the calling thread alone. When the walker threads
of `hrg` search several large files at once, the helpers of all their
searches together stay at the thread count.

## Searches

`find_map_any` calls a closure on the indices of `0..len` and returns a value
that the closure returned, or `None` when it returned none. The length is a
`usize`, a `u64`, or a `u128`, since the key spaces of `zipcrack` are `u128`.
The range is cut into one part per worker, in order, and each part into at
most 1024 blocks. A worker takes the blocks of its own part with `fetch_add`
on the counter of that part, so each worker starts at its own place in the
range, and then takes the blocks left in the next parts in turn. Every worker
reads a stop flag before each index. The worker that finds a value sets the
flag and keeps the value unless another worker kept one first, so the result
is some match and not necessarily the one at the lowest index. A worker that
panics also sets the flag, so the others stop, and the scope passes the panic
on.

`find_map_any_init` builds one state per worker with its first closure and
passes it to every call of that worker, as `zipcrack random` does with a
generator and two buffers. `find_map_chunks` searches the chunks of a slice of
a given size, the last one shorter, by their indices.

## Maps

`map` and `map_init` return the values of the closure for `0..len` in index
order. Each worker takes the next index from one counter, keeps the index
with the value, and appends them to a shared list when it runs out of
indices, which is sorted by index at the end. `map_init` builds the state of a
worker only when the worker takes its first index. `hrg` counts lines and
searches the parts of a mapped file with them, `enigma crack` scans its
jobs with `map`, and `solve` decrypts and scores its independent classic
ciphers with `map`.

`run` calls one closure on the calling thread and on up to one helper less
than the workers it is given, as `count_parallel` of `hc-grep` does. The
parallel search of `hc-grep` spawns its chunk workers with `scope` itself,
after a lease, because the calling thread feeds the sink instead of searching
chunks.

The unit tests in `crates/search/par/src/tests.rs` check that a search finds
its match, visits every index once when nothing matches, and builds at most
one state per thread, that maps keep the order, that a search and a map run
on the calling thread alone or on helpers alone, that leases stay under the
thread count, and that the parts and blocks cover a range up to `u128::MAX`
without gaps.
