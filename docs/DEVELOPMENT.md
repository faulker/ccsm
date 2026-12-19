# ccsm development

Build, test, and release notes.

[Back to README](../README.md)

## Build & test

```sh
cargo build --release
cargo test
```

macOS release binaries are codesigned and notarized when the Apple secrets are set in the release workflow; without them the release still ships unsigned. See [macos-signing.md](macos-signing.md).
