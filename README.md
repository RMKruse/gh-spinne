# gh-spinne

See the GitHub tickets of a repository as a web, right in your terminal: what is ready to start now, what that frees next, and how one ticket hangs together with the others.

```text
owner/repo   ● 6 Ready   ◐ 2 In progress   ○ 10 Blocked

What can start now                         frees later │ ● #11 Decide the file format
▣ #10 Map: first release               ! waits for #31 │ Ready · enhancement · v1.0 · part of ▣ #10
  ● #11 Decide the file format                 1     2 │
  ● #12 Choose the test data                   ·     2 │ Frees 1 at once, 2 later
  ◐ #13 Set up the checks                      ·     · │   ○ #14 Write the reader
No Container                                           │
  ● #20 Shorten the help              ~#10     1     · │ After that 2
  ● #26 Umbrella: old reports            !     ·     · │   ○ #15 Compare both readers  after #12 #14
                                                       │   ○ #16 Publish the comparison    after #15
```

**Status:** version 1 is built but not released yet. Until `v0.1.0` is out, build it yourself as described under [Development](#development).

It has two views and changes nothing on GitHub:

- **Flow** lists what can start now, the ticket that frees the most first. `Space` treats a ticket as closed, in the display only, and shows what that would make ready.
- **Web** puts one ticket in the centre: what it waits for on the left, what it frees on the right, its Container above, its sub-tickets and the tickets its text names below. `Enter` leads from the Flow to the Web, and there to the next ticket.

It reads GitHub's own dependencies and sub-tickets. `?` lists all keys, and the [glossary](GLOSSARY.md) explains the terms.

## Install

```sh
gh extension install RMKruse/gh-spinne
```

Then start `gh spinne` in a clone of your repository. `GH_REPO=owner/repo gh spinne` shows another one.

**You need**

- [`gh`](https://cli.github.com) 2.46 or later, logged in with `gh auth login`
- macOS on Apple silicon, or Linux on x86_64 or arm64
- a terminal with UTF-8 and at least 60 x 16 characters

**Good to know**

- Only repositories on github.com work, not GitHub Enterprise.
- If columns do not line up, your terminal draws "ambiguous" characters such as `●` and `─` two columns wide. Most terminals have a setting for that, often called "ambiguous width". Set it to narrow.
- `NO_COLOR=1` switches all colours off. Nothing is said by colour alone.
- The tickets are saved in `~/.cache/gh-spinne`, or in `gh-spinne` under `XDG_CACHE_HOME`, so that the next start shows them at once. That includes private repositories. Only you can read the files, and those of a repository you have not opened for 30 days are deleted. You can delete the folder at any time.

## Development

The Rust version is fixed in `rust-toolchain.toml`. `cargo test` runs all checks and never talks to GitHub. To try your own build as an extension:

```sh
cargo build --release
ln -sf target/release/gh-spinne gh-spinne
gh extension install .
```

[docs/release.md](docs/release.md) describes a release.

## Licence

[MIT](LICENSE). `gh spinne --licenses` prints the notices of everything in the program.
