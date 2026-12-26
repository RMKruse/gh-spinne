# Release

A tag such as `v0.1.0` starts the [release workflow](../.github/workflows/release.yml). It builds and tests on macOS arm64, Linux x86_64 and Linux arm64, and publishes the three files only if everything succeeds.

## Before the tag

The checks on GitHub cover the rules, the pictures and the start in a simulated terminal. These need a person:

- [ ] Both views in a terminal with a **light** theme: every state, link and mark can be read, and the chosen row stands out.
- [ ] The same with a **dark** theme.
- [ ] `o` opens the chosen ticket in the browser, from both views.
- [ ] One start in a **private** repository.
- [ ] One start **offline**, with saved tickets: they appear, and the bottom line says "refresh failed: no network".
- [ ] The last runs of Checks and Real query on `main` are green.

## Publish

1. Set `version` in `Cargo.toml`, run `cargo check` so that `Cargo.lock` follows, and commit both. The workflow stops if the tag and the version differ.
2. `git tag v0.1.0 && git push origin v0.1.0`
3. Afterwards, on a computer without a clone: `gh extension install RMKruse/gh-spinne`, then `gh spinne --version`.

- It must be a normal release. `gh` cannot install a pre-release unless its tag is named.
- Never replace the files of a release that is out. `gh extension upgrade` compares only the tags, so nobody who has that tag would get them. A fix needs a new tag.
- Only for the first release: remove the status line from the README, and give the repository the topic `gh-extension`, so that `gh extension search` finds it.

## Licences of the packages

`NOTICES.txt` is part of the program and appears with `gh spinne --licenses`. Whenever `Cargo.lock` changes, create it again:

```sh
cargo install cargo-about --version 0.9.3 --locked --features cli
cargo about generate --locked about.hbs -o NOTICES.txt
```

- `about.toml` lists the licences that may be in the program. `cargo about` stops at any other.
- The notices of Rust's own library and of musl stand in `about.hbs` and were added by hand. Look at them when `rust-toolchain.toml` changes: `$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html` has those of the library.

## Pictures and recordings for the tests

- After a wanted change of the interface, `cargo insta review` or `INSTA_UPDATE=always cargo test` accepts the new pictures. Look at every one, and put them into the same commit.
- `cargo test new_recording -- --ignored` takes a new recording of `RMKruse/vennabers`. The expected order in the tests then has to be worked out again by hand.
