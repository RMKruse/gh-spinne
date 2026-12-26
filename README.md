# gh-spinne

See what you can start now, what it frees next, and how your GitHub tickets depend on each other, right in your terminal.

`gh-spinne` is an extension for the GitHub CLI `gh`. It shows the open issues of a repository, here called tickets, in two views, and changes nothing on GitHub.

## Flow: what can start now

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

The ticket that frees the most comes first. The two numbers say how many tickets it frees at once and how many later. On the right you see which ones. `Space` treats a ticket as closed, in the display only, and shows what that would make ready.

## Web: one ticket and its links

```text
                                   ▣ #10 Map: first release
                                     │
                                     │
                                   ┏━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓
Waits for 2 · 1 implied            ┃ ○ #15  Blocked             ┃
    ● #12 Choose the test da… ─╮   ┃ Compare both readers       ┃     Frees 1
2 › ○ #14 Write the reader ────┴─▸ ┃                            ┃───▸ ○ #16 Publish the comparison
                                   ┃                            ┃
                                   ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
```

The chosen ticket stands in the centre: what it waits for on the left, what it frees on the right, and the ticket it is a part of above. Below are its sub-tickets, and the tickets that are linked with it only by text, in either direction. `Enter` leads from the Flow to the Web, and there to the next ticket.

## What the marks mean

| Mark | Meaning |
| --- | --- |
| `●` | **Ready**: can start now |
| `◐` | **In progress**: someone is assigned |
| `○` | **Blocked**: waits for another open ticket |
| `▣` | **Container**: has open sub-tickets, which come first |
| `!` | **Hint**: something about the links or the state of this ticket does not fit together |
| `~#10` | The text links to #10. That blocks nothing |
| `2 ›` | In the Web: 2 more tickets lie beyond this one |

The [glossary](GLOSSARY.md) explains all terms.

## Install

```sh
gh extension install RMKruse/gh-spinne
```

Then start `gh spinne` in a clone of your repository. `GH_REPO=owner/repo gh spinne` shows another one.

**You need**

- [`gh`](https://cli.github.com) 2.46 or later, logged in with `gh auth login`
- macOS on Apple silicon, or Linux on x86_64 or arm64
- a terminal with UTF-8 and at least 60 x 16 characters

**Update or remove it**

```sh
gh extension upgrade spinne
gh extension remove spinne
```

## Prepare your repository

The views are only as good as the links between your tickets. `gh-spinne` reads two kinds that GitHub records itself:

- **[Dependencies](https://docs.github.com/en/issues/tracking-your-work-with-issues/using-issues/creating-issue-dependencies)** say that one ticket is blocked by another.
- **[Sub-issues](https://docs.github.com/en/issues/tracking-your-work-with-issues/using-issues/adding-sub-issues)** split a large ticket into smaller ones.

A sentence such as "Blocked by #12" in the text is shown, but it blocks nothing. Without dependencies and sub-issues, every ticket nobody is assigned to counts as Ready.

## Keys

| Key | What it does |
| --- | --- |
| `↑` `↓` `←` `→` | Move between the tickets, also with `h` `j` `k` `l` |
| `Enter` | Open the chosen ticket in the Web, or make it the centre there |
| `Backspace` | In the Web: back to the previous centre |
| `Esc` | In the Web: back to the Flow |
| `Space` | In the Flow: pretend the chosen ticket is closed. `u` undoes it |
| `L` | In the Flow: limit the list to labels and a milestone |
| `/` | Find any ticket |
| `o` | Open the chosen ticket in the browser |
| `?` | Show all keys |
| `q` | Quit |

## Good to know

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
