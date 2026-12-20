# file_sync

A small macOS app that compares two folders and copies what is missing from one
to the other. Built for checking that a folder of photos and its backup on a NAS
hold the same files. The interface is in German on a German system and in
English everywhere else.

![The result of a comparison](assets/screenshot.png)

## What it does

- **Compare**: lists files that are missing in the target, differ, or exist
  only in the target. A folder that one side lacks entirely is one line.
  Hidden files (names starting with a dot) and system files are ignored.
- **Copy**: after a comparison, copies missing and differing files from the
  source to the target. The source is only read and nothing is ever deleted.
- "Compare" judges files by path, size and date. "Check thoroughly" also
  reads every byte, which takes hours on large folders.
- The two folders are remembered. If a drive is not connected, the app waits
  for it.
- From the second comparison of the same folders on, the app knows roughly
  how many files to expect and shows how far along it is.

## Develop

```sh
cargo run     # start the app
cargo test    # run the tests
cargo fmt     # format with the project's rustfmt.toml
```

`src/engine` scans, compares and copies and knows nothing about the screen.
`src/ui` is the [GPUI](https://www.gpui.rs) screen.

### Languages

Every word the user reads is in `src/ui/texts`. A language is one type that
implements the `Language` trait (`german.rs`, `english.rs`), so the compiler
reports any phrase a language is missing. `Locale` picks the first of the
user's preferred languages that the app speaks, and English otherwise.

To add a language: add a file with a new type implementing `Language`, list
it in `Locale::LANGUAGES`, and add a `localizations` table for it in
`Cargo.toml`. That table holds the texts macOS shows when it asks for access
to a folder, and tells macOS to show its own dialogs in that language.

To look at every state of the screen without clicking through the app, render
them to PNG files:

```sh
cargo run --example screenshots --features preview -- screenshots
```

## Release

Pushing a tag builds, signs and notarises the app on GitHub and publishes it
as a release with `file_sync.zip` attached. A notarised app opens on any Mac
without a warning, however it gets there.

1. Set `version` in `Cargo.toml` and commit.
2. Tag that commit with the same number and push the tag, e.g. `v1.2.3`.

The workflow is `.github/workflows/release.yml`. It first runs the checks in
`.github/workflows/testing.yml` (formatting, clippy, tests) and only builds
if they pass. The same checks run on every push to `main` and on pull
requests. The release needs these repository
secrets, which belong to the Apple developer team and can be shared with other
apps:

| Secret | Value |
|---|---|
| `PROD_MACOS_CERTIFICATE` | The "Developer ID Application" certificate as `.p12`, base64-encoded |
| `PROD_MACOS_CERTIFICATE_PWD` | The password of that `.p12` |
| `PROD_MACOS_CERTIFICATE_NAME` | The certificate's full name, `Developer ID Application: … (TEAMID)` |
| `PROD_MACOS_CI_KEYCHAIN_PWD` | Any random string |
| `PROD_MACOS_NOTARIZATION_APPLE_ID` | The Apple ID |
| `PROD_MACOS_NOTARIZATION_TEAM_ID` | The team ID |
| `PROD_MACOS_NOTARIZATION_PWD` | An app-specific password for that Apple ID |

Everything the workflow uses is pinned: the runner image and Xcode in the
workflow file, Rust in `rust-toolchain.toml`, crates in `Cargo.lock`, actions
by commit hash.

## Build the app locally

One-time setup:

```sh
cargo install cargo-bundle
```

Build `file_sync.app` with its icon, then sign it for use on this Mac:

```sh
cargo bundle --release --format osx
codesign --force --deep -s - target/release/bundle/osx/file_sync.app
```

A local build is not notarised. Moved to another Mac by USB stick or network
share it opens normally; sent by AirDrop, mail or download, macOS blocks it
until it is allowed under Systemeinstellungen → Datenschutz & Sicherheit →
"Dennoch öffnen". Use a release for anything you hand to someone else.

The icon is `assets/icon.icns`, drawn in `assets/icon.svg`.

### Other processors

The release is built for Apple Silicon. For an Intel Mac, or one app for both:

```sh
rustup target add x86_64-apple-darwin
cargo bundle --release --format osx --target x86_64-apple-darwin
cargo bundle --release --format osx --target aarch64-apple-darwin --target x86_64-apple-darwin
```

The second command builds for Intel only, the third a universal app.
`cargo bundle` prints where it wrote the app. The Intel build has not been
tried for this app.

## Where things are stored

The two remembered folders and their last file counts are in
`~/Library/Application Support/file_sync/folders.txt`. Delete the file to start
fresh.
