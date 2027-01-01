# Setup and maintenance

Build with `cargo build --release --locked` and type-check with `cargo check --locked`. Install or update with `cargo install --path . --locked`. Use `qref docs` for the full command reference.

The library defaults to `~/.local/share/qref`. Choose a separate folder with `--home` when trying an import. `qref status --json` shows the active directory, source list, timestamps and coverage. Imported files are dated by import time. Check provider terms before downloading. Only `fetch` without `--from`, `--rebuild` or `--dry-run` makes network requests.

Every successful install makes a generation containing `Sources/`, `manifest.json`, `qref.sqlite` and, for the Quran, the Tanzil notice. The library stays usable when a new download or validation fails. Keep enough space for both generations during an update.

To roll back, stop all qref commands, inspect the desired previous generation and replace CURRENT with its directory name alone, without a trailing newline. Verify with `qref status`. Remove obsolete generations only when no reader uses them. Never remove the active generation or edit a source in place.

[Scratch](scratch.md) describes the disposable workspace.
