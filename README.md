# tmpf-helper

`tmpf` creates a temporary file, holds an exclusive lock marker beside it, optionally writes stdin or `--contents`, runs a command with the path appended, and removes the file on exit.

```console
$ cargo run -- --command cat --contents "audit ready"
audit ready
```

The command receives the temp path as its final argument, so `cat`, `sha256sum`, or a local checker can read the file without extra shell quoting.

## Install

Build from a checkout with a stable Rust toolchain:

```console
cargo build --release
./target/release/tmpf --help
```

## How it works

- A unique name combines the prefix, process id, nanosecond timestamp, and a process-local counter.
- Creation uses `create_new(true)` for both the payload and a sibling `.lock` file. If either exists, `tmpf` retries with a new name.
- The lock marker is removed on drop. The payload is removed too unless `--keep` is set.
- `--keep` leaves the payload in place for later inspection and releases the lock marker.
- Commands are split on whitespace; the first token is the executable and the rest become leading arguments.

## Options

| Flag | Meaning |
| --- | --- |
| `--keep` | Retain the temp file after the process exits. |
| `--command CMD` | Run `CMD` with the temp path appended. |
| `--contents TEXT` | Write text to the file instead of reading stdin. |
| `--prefix NAME` | Use a filename prefix other than `tmpf`. |
| `--dir DIR` | Create the file in `DIR` instead of the system temp directory. |
| `--path` | Print the temp path before running the command. |
| `--help` | Print usage and exit with status 2. |

## Examples

Read stdin, hash it, and clean up automatically:

```console
$ printf 'region=us-east' | cargo run -- --command sha256sum
9c4d...  /tmp/tmpf-...
```

Keep a payload for an environment audit:

```console
$ cargo run -- --keep --prefix env-audit --contents "PATH=/usr/bin"
/tmp/env-audit-4812-...
```

The path printed without `--command` is the retained or soon-to-be-removed payload. Use `--path` when a command's output does not include the filename.

## Development and tests

```console
cargo fmt --check
cargo test
```

Unit tests live inline in `src/temp.rs` and `src/main.rs`. They cover cleanup on drop, retained payloads, unique path allocation, argument defaults, and option rejection.

## Limitations

- Locking is cooperative: `tmpf` prevents its own name collisions with a sibling lock marker, not arbitrary writers that ignore the marker.
- Command strings are split on whitespace, so quoted arguments with spaces are not preserved. Pass a small wrapper script if you need complex commands.
- The tool does not fsync payloads; use it for transient audit artifacts, not durable records.

## License

MIT. See `LICENSE`.
