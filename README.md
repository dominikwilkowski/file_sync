# file_sync

A small macOS app that compares two folders and copies what is missing from one to the other.
Built for my parents so they can check that a folder of photos and its backup on a NAS hold the same files.
The interface is in German on a German system and in English everywhere else.

![The result of a comparison](assets/screenshot.png)

## What it does

- **Compare mode**: lists files that are missing in the target, differ, or exist only in the target
- **Sync mode**: after a comparison, copies missing and differing files from the source to the target

## Develop

```sh
cargo run     # start the app
cargo fmt     # format with the project's rustfmt.toml
make test     # format check, clippy and tests, exactly as the CI runs them
```

`src/engine` scans, compares and copies and knows nothing about the screen.
`src/ui` is the [GPUI](https://www.gpui.rs) screen.

### Screenshots

To look at every state of the screen without clicking through the app, render them to PNG files:

```sh
cargo run --example screenshots --features preview -- screenshots
```

## Release

Pushing a tag builds, signs and notarises the app on GitHub and publishes it as a release with `file_sync.zip` attached.

1. Set `version` in `Cargo.toml` and commit.
2. Tag that commit with the same number and push the tag, e.g. `v1.2.3`.

The workflow is [release.yml](.github/workflows/release.yml).
It first runs the checks in [testing.yml](.github/workflows/testing.yml) (formatting, clippy, tests) and only builds if they pass.
The release needs these repository secrets, which belong to the Apple developer team and can be shared with other apps:

| Secret                             | Value                                                                |
| ---------------------------------- | -------------------------------------------------------------------- |
| `PROD_MACOS_CERTIFICATE`           | The "Developer ID Application" certificate as `.p12`, base64-encoded |
| `PROD_MACOS_CERTIFICATE_PWD`       | The password of that `.p12`                                          |
| `PROD_MACOS_CERTIFICATE_NAME`      | The certificate's full name, `Developer ID Application: … (TEAMID)`  |
| `PROD_MACOS_CI_KEYCHAIN_PWD`       | Any random string                                                    |
| `PROD_MACOS_NOTARIZATION_APPLE_ID` | The Apple ID                                                         |
| `PROD_MACOS_NOTARIZATION_TEAM_ID`  | The team ID                                                          |
| `PROD_MACOS_NOTARIZATION_PWD`      | An app-specific password for that Apple ID                           |

## Build the app locally

One-time setup:

```sh
cargo install cargo-bundle
```

Build `file_sync.app` with its icon, sign it for local use and pack it as `file_sync.zip`:

```sh
make zip
```

💡_A local build is not notarised_
