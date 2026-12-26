# How a Rust gh extension is built, released and installed

Research for [ticket 4](https://github.com/RMKruse/gh-spinne/issues/4), as of 2026-12-26. Source code of the GitHub CLI (`gh`) was read at [v2.108.0](https://github.com/cli/cli/tree/v2.108.0), the latest release on that day.

Each statement carries one of these marks:

- **[doc]**: written in official documentation.
- **[source]**: read from source code or a published workflow, not run.
- **[seen]**: observed directly on 2026-12-26, by looking at public files or API answers.
- **[assumed]**: my conclusion, not confirmed by a source or a test.

## Answer

`gh` needs a public repository whose name starts with `gh-` and a normal GitHub release with one bare executable per platform. Each file name must end in Go's platform name, for example `gh-spinne-darwin-arm64`. Rust's own target names do not work, and neither do archives.

- **Release:** pushing a version tag starts one GitHub Actions workflow. It builds every platform on its own runner, collects the files, and publishes them in a single `gh release create` call.
- **First platforms:** macOS arm64, Linux x86_64 and Linux arm64. The Linux files are linked statically with musl. Intel Macs and Windows can follow when somebody asks or tests.
- **macOS:** no Apple developer account is needed. `gh` sets no quarantine mark and signs arm64 files itself, on the user's machine.
- **crates.io and Homebrew:** not for version 1. Neither one gives the user `gh spinne`.
- **Before the first release:** a licence is the one open decision. The rest is small and listed [below](#what-has-to-exist-before-the-first-release).

Installing the repository today fails cleanly with `extension is not installable: no usable release artifact or script found in RMKruse/gh-spinne`.

## What `gh extension install` expects

### Repository

- The name must start with `gh-`, and the rest is the command. The repository needs either an executable of the same name at its root or executables attached to a release. **[doc]** ([Creating GitHub CLI extensions](https://docs.github.com/en/github-cli/github-cli/creating-github-cli-extensions))
- `gh` refuses a name that matches a built-in command or alias, or an extension that is already installed. **[source]** ([`command.go` L704-L726](https://github.com/cli/cli/blob/v2.108.0/pkg/cmd/extension/command.go#L704-L726)) `gh` v2.108.0 has no `spinne` command. **[source]** ([command list](https://github.com/cli/cli/tree/v2.108.0/pkg/cmd))
- Installing needs no `gh` login. **[source]** ([`command.go` L421](https://github.com/cli/cli/blob/v2.108.0/pkg/cmd/extension/command.go#L421))

### Names of the release files

The documented form is a name with the suffix `OS-ARCHITECTURE[EXTENSION]`, and the extension `.exe` is required on Windows. **[doc]** ([same page](https://docs.github.com/en/github-cli/github-cli/creating-github-cli-extensions#creating-a-precompiled-extension-manually))

| Platform | Rust target | File name for `gh-spinne` |
| --- | --- | --- |
| macOS, Apple silicon | `aarch64-apple-darwin` | `gh-spinne-darwin-arm64` |
| macOS, Intel | `x86_64-apple-darwin` | `gh-spinne-darwin-amd64` |
| Linux x86_64 | `x86_64-unknown-linux-musl` | `gh-spinne-linux-amd64` |
| Linux arm64 | `aarch64-unknown-linux-musl` | `gh-spinne-linux-arm64` |
| Windows x86_64 | `x86_64-pc-windows-msvc` | `gh-spinne-windows-amd64.exe` |
| Windows arm64 | `aarch64-pc-windows-msvc` | `gh-spinne-windows-arm64.exe` |

How `gh` picks a file **[source]** ([`installBin`, L286-L387](https://github.com/cli/cli/blob/v2.108.0/pkg/cmd/extension/manager.go#L286-L387)):

- It takes the first file whose name **ends** in the platform name. Only the ending counts, so a version in the middle is fine.
- It saves that file unchanged as the program. An archive such as `…-linux-amd64.tar.gz` therefore never matches, and nothing is unpacked.
- There is one name for all of Linux. `gh` cannot tell glibc from musl, so the `linux-amd64` file has to run on both. A file ending in `linux-amd64-musl` is never chosen.
- Extra files such as `SHA256SUMS` do no harm. `gh` does not check them, and it does not check build attestations either.

The recognised platform names are listed in [`possibleDists`, L823-L871](https://github.com/cli/cli/blob/v2.108.0/pkg/cmd/extension/manager.go#L823-L871). **[source]**

### Order of the checks

**[source]** ([`Install`, L258-L284](https://github.com/cli/cli/blob/v2.108.0/pkg/cmd/extension/manager.go#L258-L284))

1. Ask GitHub for the latest release. If any file in it matches any known platform, this is a binary extension.
2. Otherwise look for `gh-spinne` at the root of the repository. If it exists, clone the repository as a script extension.
3. Otherwise stop with "extension is not installable".

Three traps follow from this:

- **Pre-releases cannot be installed first.** GitHub's "latest release" leaves out drafts and pre-releases. **[doc]** ([REST API](https://docs.github.com/en/rest/releases/releases#get-the-latest-release)) Step 1 asks for the latest release even with `--pin`. So while only pre-releases exist, `gh extension install --pin v0.1.0-rc.1` should fail with "not installable". **[source]**, not run.
- **No top-level folder may be called `gh-spinne`.** Step 2 accepts any successful answer for that path, including a folder ([`hasScript`, L44-L65](https://github.com/cli/cli/blob/v2.108.0/pkg/cmd/extension/http.go#L44-L65)). A Cargo workspace with such a folder would be cloned and "installed" without a program as long as there is no matching release. **[source]**
- **A release without files counts as no release**, so publishing first and uploading later leaves a gap in which installs fail. **[source]**

### If the user's platform has no file

`gh` stops before it writes anything and prints **[source]** ([L331-L340](https://github.com/cli/cli/blob/v2.108.0/pkg/cmd/extension/manager.go#L331-L340)):

```text
gh-spinne unsupported for windows-amd64.

To request support for windows-amd64, open an issue on the extension's repo by running the following command:

	`gh issue create -R RMKruse/gh-spinne --title "Add support for the windows-amd64 architecture" --body "…"`
```

The one exception is an arm64 Mac without an arm64 file. There `gh` falls back to `darwin-amd64` if Rosetta 2 is installed, and otherwise tells the user how to install Rosetta ([L313-L329](https://github.com/cli/cli/blob/v2.108.0/pkg/cmd/extension/manager.go#L313-L329)). Windows on arm64 has no such fallback. **[source]**

### Installing gh-spinne today

There is no release and no `gh-spinne` at the root. Both API requests answer 404. **[seen]** So the install ends with the message quoted at the top, before anything is written to disk. **[source]** ([L275-L281](https://github.com/cli/cli/blob/v2.108.0/pkg/cmd/extension/manager.go#L275-L281)) I did not run the install.

## Upgrades and pinning

- `gh extension upgrade spinne` compares the installed tag with the tag of the latest release. Any difference counts as an update, because version numbers are not ordered. **[source]** ([`extension.go` L214-L222](https://github.com/cli/cli/blob/v2.108.0/pkg/cmd/extension/extension.go#L214-L222))
  - Replacing files under an existing tag reaches nobody who has that tag. A fix always needs a new tag.
  - If an older version becomes "latest", users are moved back to it. A later patch for an old line therefore needs `--latest=false`.
- `gh extension install … --pin v0.1.0` installs that tag. Upgrades then skip it unless `--force` is given, which installs the latest version and removes the pin. **[source]** ([L524-L553](https://github.com/cli/cli/blob/v2.108.0/pkg/cmd/extension/manager.go#L524-L553), [L574-L590](https://github.com/cli/cli/blob/v2.108.0/pkg/cmd/extension/manager.go#L574-L590))
- If a new release drops a platform, the upgrade fails for its users and the old version stays. **[source]** Adding a platform later is easy, but removing one strands people.
- `gh` announces new versions itself, after the extension ends. It checks at most once in 24 hours and says nothing if the extension ended with an error code. **[source]** ([`root/extension.go`](https://github.com/cli/cli/blob/v2.108.0/pkg/cmd/root/extension.go), [`update.go` L51-L80](https://github.com/cli/cli/blob/v2.108.0/internal/update/update.go#L51-L80)) gh-spinne needs no update check of its own.

## Building on GitHub Actions

Standard runners are free and unlimited for public repositories. **[doc]** ([runner reference](https://docs.github.com/en/actions/reference/runners/github-hosted-runners))

| File | Runner | Rust support level | Note |
| --- | --- | --- | --- |
| `darwin-arm64` | `macos-26` | Tier 1 | native |
| `darwin-amd64` | `macos-26`, as an extra target | Tier 2 | can be tested on `macos-26-intel` or `macos-15-intel` |
| `linux-amd64` | `ubuntu-24.04` | musl Tier 2, glibc Tier 1 | native |
| `linux-arm64` | `ubuntu-24.04-arm` | musl Tier 2, glibc Tier 1 | native |
| `windows-amd64.exe` | `windows-2025` | Tier 1 | native |
| `windows-arm64.exe` | `windows-11-arm` | Tier 1 | native |

Runner names are from the [runner reference](https://docs.github.com/en/actions/reference/runners/github-hosted-runners), support levels from [Rust's platform support page](https://doc.rust-lang.org/stable/rustc/platform-support.html). **[doc]** The images I checked (Ubuntu, macOS arm64, Windows x64) already contain Rust, `rustup` and `gh`. **[doc]** ([example](https://github.com/actions/runner-images/blob/main/images/ubuntu/Ubuntu2404-Readme.md))

### Linux: musl rather than glibc

- A program linked against glibc needs at least the version its symbols come from. Two published extensions built on `ubuntu-latest`, gh-board 1.5.0 and gh-news 0.19.0, ask for glibc 2.39. **[seen]** (version names inside the files) [Ubuntu 22.04](https://packages.ubuntu.com/jammy/libc6) ships 2.35 and [Debian 12](https://packages.debian.org/bookworm/libc6) ships 2.36, so both files should fail to start there. **[assumed]**
- The musl targets link statically by default, on [x86_64](https://github.com/rust-lang/rust/blob/stable/compiler/rustc_target/src/spec/targets/x86_64_unknown_linux_musl.rs) and [arm64](https://github.com/rust-lang/rust/blob/stable/compiler/rustc_target/src/spec/targets/aarch64_unknown_linux_musl.rs). **[source]** gh-ghq-cd ships such files, and they are indeed static. **[seen]** One file then covers glibc and musl systems. **[assumed]**
- The arm64 musl target comes through `rustup` and "requires no special configuration". **[doc]** ([rustc book](https://doc.rust-lang.org/rustc/platform-support/aarch64-unknown-linux-musl.html)) I expect the same for x86_64 as long as no dependency compiles C code. **[assumed]** A built-in HTTPS client would often bring C code in, whereas calling `gh` for the data avoids that.

### Intel Macs are being phased out

- Rust lowered `x86_64-apple-darwin` to Tier 2 in 1.90. **[doc]** ([Rust blog](https://blog.rust-lang.org/2025/08/19/demoting-x86-64-apple-darwin-to-tier-2-with-host-tools/))
- GitHub retires `macos-15-intel` on 2027-11-29. **[doc]** ([runner-images 15456](https://github.com/actions/runner-images/issues/15456)) I found no end date for `macos-26-intel`.
- Demand looks tiny. In the latest releases of gh-prism, gh-news and gh-board, arm64 Mac files had 635 downloads in total, against 5 for Intel Macs (offered by two of the three). **[seen]** These counts include automated installs.

### Windows

A Rust program built with MSVC should link the C runtime statically (`-C target-feature=+crt-static`, [Rust reference](https://doc.rust-lang.org/reference/linkage.html#static-and-dynamic-c-runtimes) **[doc]**), so that it does not depend on the Visual C++ package being installed. **[assumed]**, and [gh-ship](https://github.com/noirbizarre/gh-ship/blob/main/.github/workflows/publish-release.yaml) does it for that reason. The build is easy. The real work is testing keys, colours and Unicode in a Windows terminal.

## macOS: quarantine and signing

**Quarantine.** `gh` downloads with its own HTTP client and writes the file directly ([`downloadAsset`, L82-L106](https://github.com/cli/cli/blob/v2.108.0/pkg/cmd/extension/http.go#L82-L106)). The word "quarantine" does not occur in its Go code. **[source]** An app has to opt in for its files to be quarantined. **[doc]** ([`LSFileQuarantineEnabled`](https://developer.apple.com/documentation/bundleresources/information-property-list/lsfilequarantineenabled)) On macOS 26.6.2, files fetched with `gh release download` and with `curl` carried no `com.apple.quarantine` mark. **[seen]** They had only `com.apple.provenance`, which an empty file created locally had too. `gh extension install` itself was not run, but it writes files the same way. **[assumed]**

**Signing on arm64.** Apple silicon runs no native program without a signature, but "a simple ad-hoc signature is sufficient". Intel Macs and programs under Rosetta are exempt. **[doc]** ([macOS 11 release notes](https://developer.apple.com/documentation/macos-release-notes/macos-big-sur-11_0_1-universal-apps-release-notes)) This is covered twice:

- Apple's linker signs ad hoc while building. **[doc]** (same notes) The arm64 files of gh-board and gh-prism carry such a signature, and the Intel file of gh-prism has none. **[seen]**
- After downloading a `darwin-arm64` file, `gh` runs `codesign --sign - --force` on it. **[source]** ([L362-L366](https://github.com/cli/cli/blob/v2.108.0/pkg/cmd/extension/manager.go#L362-L366), [L878-L885](https://github.com/cli/cli/blob/v2.108.0/pkg/cmd/extension/manager.go#L878-L885))

**The limit.** Apple says ad-hoc signed programs "cannot pass through Gatekeeper". **[doc]** (same notes) Someone who downloads the file with a browser gets a quarantine mark and will be blocked. **[assumed]** The README should therefore name `gh extension install` as the way to install. Passing Gatekeeper would take a [Developer ID certificate and notarisation](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution) **[doc]**, which version 1 does not need.

## How existing Rust extensions release

All read on 2026-12-26. **[source]** The first three are terminal interfaces built with Ratatui.

| Extension | Files | How |
| --- | --- | --- |
| [gh-prism](https://github.com/kawarimidoll/gh-prism/blob/main/.github/workflows/publish.yml) | macOS and Linux, both on arm64 and x86_64 | Build jobs per platform, then one job with a single `gh release create`. Files are named just `darwin-arm64` and so on. |
| [gh-board](https://github.com/uzimaru0000/gh-board/blob/main/.github/workflows/release.yml) | macOS arm64, Linux arm64 and x86_64, Windows x86_64 | Build jobs, then one release job using a third-party action. |
| [gh-news](https://github.com/chmouel/gh-news/blob/main/.github/workflows/release.yml) | macOS arm64 and x86_64, Linux x86_64 | Runs `gh-extension-precompile` once per platform. |
| [gh-ghq-cd](https://github.com/cappyzawa/gh-ghq-cd/blob/main/.github/workflows/release.yml) | macOS arm64, Linux arm64 and x86_64 | Build jobs, then one release job. The Linux files use musl. |

**GitHub's own action.** `gh extension create --precompiled=other` sets up [`cli/gh-extension-precompile`](https://github.com/cli/gh-extension-precompile) with a build script that has to put its files in `dist/`. **[doc]** It fits Rust poorly **[source]** ([`action.yml`](https://github.com/cli/gh-extension-precompile/blob/5c97d245f74e0f4447700ce0f894f1f518ffbd2a/action.yml), [`build_and_release.sh`](https://github.com/cli/gh-extension-precompile/blob/5c97d245f74e0f4447700ce0f894f1f518ffbd2a/build_and_release.sh)):

- It always installs Go, even for other languages.
- One run builds on one machine, while native builds for macOS and Linux need several. Running it once per platform, as gh-news does, makes each job create or extend the same release. The release is then public before all files are there.

## crates.io and Homebrew

Both install a program called `gh-spinne` on the search path. `gh` looks for extensions only in its own folder ([`list`, L151-L203](https://github.com/cli/cli/blob/v2.108.0/pkg/cmd/extension/manager.go#L151-L203), [L607-L609](https://github.com/cli/cli/blob/v2.108.0/pkg/cmd/extension/manager.go#L607-L609)), so `gh spinne` would not work and `gh` would not announce updates. **[source]**

| | crates.io | Homebrew core | Own Homebrew tap |
| --- | --- | --- | --- |
| Possible now? | Once there is code, a description and a licence **[doc]** ([manifest](https://doc.rust-lang.org/cargo/reference/manifest.html)) | No. A project submitted by its owner needs 225 stars, 90 forks or 90 watchers, and an age of 30 days. **[doc]** ([policy](https://docs.brew.sh/Package-Acceptance-Policy)) | Yes, in a second repository **[doc]** ([taps](https://docs.brew.sh/How-to-Create-and-Maintain-a-Tap)) |
| User needs | A Rust toolchain, and time to compile | Homebrew | Homebrew |
| Cost | Published versions are permanent. **[doc]** ([publishing](https://doc.rust-lang.org/cargo/reference/publishing.html)) | Review by others | A formula to update with every release |

**Verdict:** not worth it for version 1. Developers on a platform without a file can still build with `cargo install --git https://github.com/RMKruse/gh-spinne` and start `gh-spinne` directly. **[assumed]** The crate name `gh-spinne` is free today **[seen]**, and names go to whoever comes first. **[doc]** ([publishing](https://doc.rust-lang.org/cargo/reference/publishing.html))

## Licences

**What is missing without one.** Default copyright applies: nobody may reproduce, distribute or change the code. On GitHub others may only view and fork it. **[doc]** ([GitHub](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/licensing-a-repository), [choosealicense.com](https://choosealicense.com/no-permission/)) `gh` does not check for a licence, so a release would work technically. **[source]** Users would still have no clear permission to use the program.

**Common choices for Rust tools:**

| Choice | Used by | In short |
| --- | --- | --- |
| MIT | [Ratatui](https://github.com/ratatui/ratatui), [gitui](https://github.com/extrawurst/gitui), [zoxide](https://github.com/ajeetdsouza/zoxide), gh-prism | Short. Requires keeping the copyright notice. |
| MIT or Apache-2.0, at the user's choice | [bat](https://github.com/sharkdp/bat), Rust itself | Recommended by the [Rust API guidelines](https://rust-lang.github.io/api-guidelines/necessities.html#crate-and-its-dependencies-have-a-permissive-license-c-permissive) for crates that want the widest compatibility. Apache-2.0 adds an explicit patent grant. |
| Apache-2.0 alone | gh-news | Same patent grant, longer text. |

This is the maintainer's decision, so nothing was added to the repository.

**Notices for dependencies.** The MIT licence asks for its notice in "all copies" of the software. **[doc]** ([text](https://choosealicense.com/licenses/mit/)) An installed extension is a single file with no room for a notice next to it. `gh` solves this with a [`gh licenses`](https://github.com/cli/cli/blob/v2.108.0/pkg/cmd/licenses/licenses.go) command, and [cargo-about](https://github.com/EmbarkStudios/cargo-about) can generate such a list for Rust. Whether gh-spinne needs the same is open.

## What has to exist before the first release

1. **A licence**: the file, and the `license` field in `Cargo.toml`. Open decision.
2. **A Cargo package that builds a program called `gh-spinne`**, with `Cargo.lock` committed and a `--version` option the workflow can check.
3. **The release workflow** outlined below.
4. **`/gh-spinne` in `.gitignore`.** For development, `gh extension install .` expects the program at the root of the clone, in a folder named `gh-spinne`. **[doc]** ([`gh extension install`](https://cli.github.com/manual/gh_extension_install)) A link to `target/release/gh-spinne` does the job **[assumed]**, but it must not be committed, or `gh` takes the repository for a script extension.
5. **Install instructions in the README**, naming `gh extension install RMKruse/gh-spinne`.
6. **The topic `gh-extension`** on the repository, so that `gh extension search` finds it. **[source]** ([`command.go`](https://github.com/cli/cli/blob/v2.108.0/pkg/cmd/extension/command.go)) It is not set today. **[seen]**

## Recommendation

### Platforms for version 1

Publish `darwin-arm64`, `linux-amd64` and `linux-arm64`.

- **Intel Mac:** leave out. It costs one line in the workflow, but it is a promise on a platform that Apple, Rust and GitHub are leaving. Users get a ready-made command to ask for it.
- **Windows:** compile it in the normal checks from the start, so the code stays portable. Publish it once somebody has tried it in a real Windows terminal.

### Release workflow in outline

A sketch that has not been run:

```yaml
on:
  push:
    tags: ["v*"]

jobs:
  build:
    strategy:
      matrix:
        include:
          - { target: aarch64-apple-darwin,       runner: macos-26,         asset: darwin-arm64 }
          - { target: x86_64-unknown-linux-musl,  runner: ubuntu-24.04,     asset: linux-amd64 }
          - { target: aarch64-unknown-linux-musl, runner: ubuntu-24.04-arm, asset: linux-arm64 }
    # 1. rustup target add <target>
    # 2. cargo test and cargo build --release, both with --locked --target <target>
    # 3. copy the program to dist/gh-spinne-<asset>
    # 4. run it with --version and compare the answer with the tag
    # 5. hand the file over to the next job

  release:
    needs: build        # only if every platform succeeded
    permissions: { contents: write }
    # gh release create "$TAG" --verify-tag --generate-notes dist/*
    # plus --prerelease if the tag contains a "-"

  try-install:
    needs: release      # skipped for pre-releases
    # on each runner: gh extension install RMKruse/gh-spinne && gh spinne --version
```

- **One `gh release create` with all files.** It creates a draft, uploads everything and then publishes, so nobody meets a half-filled release. **[source]** ([`create.go` L500-L516](https://github.com/cli/cli/blob/v2.108.0/pkg/cmd/release/create/create.go#L500-L516)) This is also the order GitHub recommends for [immutable releases](https://docs.github.com/en/code-security/concepts/supply-chain-security/immutable-releases). **[doc]**
- **Named runner versions instead of `-latest`.** GitHub's own pages disagree on what `ubuntu-latest` is today: the [runner reference](https://docs.github.com/en/actions/reference/runners/github-hosted-runners) links it to 24.04, the [image list](https://github.com/actions/runner-images#available-images) says 26.04. **[doc]**
- **First release as a normal one**, for example `v0.1.0`, because a pre-release cannot be installed on its own. Test the files beforehand from the build jobs.
- **Build attestations** are optional. They prove where a file was built, but `gh extension install` does not check them. **[source]**

## Still unsettled

- Whether the x86_64 musl build needs extra packages. That depends on the libraries chosen in [ticket 3](https://github.com/RMKruse/gh-spinne/issues/3) and on how data is fetched in [ticket 9](https://github.com/RMKruse/gh-spinne/issues/9).
- Whether quarantine marks can appear when `gh` runs inside a terminal app that is itself sandboxed. Not tested.
- The oldest `gh` version to support. Since [v2.101.0](https://github.com/cli/cli/pull/14282), released on 2026-09-15, `gh` tells an extension where `gh` itself is, through the variable `GH_PATH`. Older versions do not, so gh-spinne would have to look for `gh` on the search path. **[source]**
