# Filnfol

Filnfol ("Files 'n' Folders") is a small Windows app for browsing a drive and inspecting its files and folders. It is a single exe that needs no installation.

- **Properties**: type, size, size on disk and MS-DOS name of a file or folder, and the capacity, free space and clusters of a drive. Folders are counted as soon as you select them.
- **Attributes**: see and change archive, hidden, read-only and system.
- **Dates**: see and change when a file or folder was created, modified and last accessed.

Filnfol does not open, copy, move or delete anything.

## Building

You need Windows, [Rust](https://rustup.rs/) and the Visual Studio C++ build tools.

```
cargo build --release
```

The app is then in `target\release\filnfol.exe`.

Run the tests with `cargo test`.

## Structure

- `crates/filnfol-core` reads and changes drives, folders and files. It has no UI.
- `crates/filnfol` is the app, built with [GPUI Kit](https://gpui-kit.com/).

## License

[MIT](LICENSE)
