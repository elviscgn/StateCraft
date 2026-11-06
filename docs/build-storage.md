# Development build storage

Normal dev/test builds disable debug information and incremental compilation.
The previous defaults retained full debug symbols and incremental objects across
many builds; the measured target directory reached 58 GB during this session.
That directory is compiler output, separate from game assets (292 MB) and the
previous packaged debug application (681 MB). These are measurements of those
artifacts, not a promised final download or installed size.

Use `cargo build -j 2` and `./scripts/bundle-macos.sh --debug`. The change preserves
the existing development optimization levels. It trades source-level debugger
information and incremental rebuild speed for disk space. For a specific debugging
session, `CARGO_PROFILE_DEV_DEBUG=1 cargo build -j 2` restores limited symbols;
clean the resulting artifacts after that session if space matters. There is no
runtime network access or change to simulation rules.
