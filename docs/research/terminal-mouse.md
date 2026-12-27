# What terminals do with mouse clicks

Research for [issue 20](https://github.com/RMKruse/gh-spinne/issues/20), done on 2026-12-27. It feeds [issue 24](https://github.com/RMKruse/gh-spinne/issues/24) (moving, choosing and clicking) and [issue 26](https://github.com/RMKruse/gh-spinne/issues/26) (keys).

Findings are marked by how we know them: **tried** (we ran it), **documented** (read in the documentation or source code, linked) or **assumed** (our judgement, not checked).

"Tried" here means a small test program in a pseudo terminal. It uses the locked Ratatui 0.30.2 and `crossterm` 0.29.0 and sets the terminal up like `src/main.rs`. We wrote the bytes of a click into it by hand. **Nobody clicked in a real terminal window.**

## Answer

**The Graph can receive clicks, and it costs little.** Switch them on when the Graph opens and off when it closes. Every common terminal reports them.

1. **Ask for clicks alone, with two sequences of our own:** `CSI ?1000h` and `CSI ?1006h`. `crossterm`'s `EnableMouseCapture` also asks for every movement of the mouse, and 0.29.0 has no smaller choice.
2. **Switch them off in three places:** when the Graph closes, before every normal end, and in the panic hook. Ratatui's `restore` does not do it.
3. **Choose on `Down(Left)`.** Ignore releases, other buttons and any position outside the picture.
4. **On by default, without a setting.** It concerns one view, and the keys must do everything a click does.
5. **Say in the help how to mark text:** hold `Shift`, in iTerm2 `Option`. Leaving the Graph also brings it back.
6. **Do nothing special for the click that brings the window to the front.** Some terminals pass it on and some do not. Choosing a dot does no harm.

What it costs the user: in the Graph, marking text needs an extra key, and the wheel no longer arrives as arrow keys.

## The terminals

All of them send columns beyond 223 once `?1006h` is on. For Apple's Terminal we have that only second-hand.

| Terminal, version read | Key that marks text | Does the click that activates the window reach the tool? | Switch for the user |
|---|---|---|---|
| Ghostty 1.4.0 | [`Shift`](https://github.com/ghostty-org/ghostty/blob/v1.4.0/src/config/Config.zig#L973) | macOS: [no, on purpose](https://github.com/ghostty-org/ghostty/blob/v1.4.0/macos/Sources/Ghostty/Surface%20View/SurfaceView_AppKit.swift#L376-L381). Linux: not checked | [`mouse-reporting`](https://github.com/ghostty-org/ghostty/blob/v1.4.0/src/config/Config.zig#L985), on |
| iTerm2 3.6.9 | [`Option`](https://github.com/gnachman/iTerm2/blob/v3.6.9/sources/PTYMouseHandler.m#L1352) | [No](https://github.com/gnachman/iTerm2/blob/v3.6.9/sources/PTYMouseHandler.m#L1360), unless [`reportOnFirstMouse`](https://github.com/gnachman/iTerm2/blob/v3.6.9/sources/iTermAdvancedSettingsModel.m#L344) is set | ["Enable mouse reporting"](https://iterm2.com/documentation-preferences-profiles-terminal.html) |
| Apple's Terminal 2.15 | `Fn` (assumed). Safe: [`Cmd+R`](https://support.apple.com/guide/terminal/trmlshtcts/mac) switches reporting off | Not known | ["Allow Mouse Reporting"](https://support.apple.com/guide/terminal/trmlc69728a5/mac), on |
| kitty 0.51.1 | [`Shift`](https://sw.kovidgoyal.net/kitty/overview/) | macOS: [yes](https://github.com/kovidgoyal/kitty/blob/v0.51.1/glfw/cocoa_window.m#L1043). Linux: assumed yes | [`mouse_map`](https://sw.kovidgoyal.net/kitty/conf/) |
| WezTerm, main of 2026-12-23 | [`Shift`](https://wezterm.org/config/lua/config/bypass_mouse_reporting_modifiers.html), can be changed | [macOS: no. Others: yes](https://wezterm.org/config/lua/config/swallow_mouse_click_on_window_focus.html), can be changed | [`mouse_bindings`](https://wezterm.org/config/mouse.html), per button |
| Alacritty 0.17.0 | [`Shift`](https://github.com/alacritty/alacritty/blob/v0.17.0/extra/man/alacritty.5.scd#L643) | macOS: [yes](https://github.com/rust-windowing/winit/blob/v0.30.13/src/platform_impl/macos/window_delegate.rs#L73), the default of its window library. Linux: assumed yes | None found |
| GNOME Terminal (VTE, master of 2026-12-20) | [`Shift`](https://github.com/GNOME/vte/blob/392b1a73da3a9e12fa4df978ea1c15bf543a76e7/src/vte.cc#L7505-L7512) | Assumed yes | None found |
| Windows Terminal 1.25 | [`Shift`](https://learn.microsoft.com/en-us/windows/terminal/selection) | Assumed yes | None found |
| VS Code 1.151.1 | Linux and Windows: `Shift`. macOS: [`Option`, but only with a setting that is off by default](https://github.com/microsoft/vscode/blob/1.151.1/src/vs/workbench/contrib/terminal/common/terminalConfiguration.ts#L150-L154) | macOS: [yes](https://github.com/microsoft/vscode/blob/1.151.1/src/vs/workbench/electron-browser/desktop.contribution.ts#L314-L318), can be changed. Others: assumed yes | None found |

Everything linked is documented. "None found" means that we met none in the parts we read. More on single cells:

- **VS Code on macOS is the one hard case.** Without `terminal.integrated.macOptionClickForcesSelection` no key marks text while the Graph is open. The rule is in [xterm.js](https://github.com/xtermjs/xterm.js/blob/196f7bca6f8c60137c8ee7dbfdbb7859c5b2fe7b/src/browser/services/SelectionService.ts#L437-L447), the terminal inside VS Code. The code shipped with 1.151.1 has the same rule (tried: read in the installed app).
- **Apple's Terminal is the least certain.** Apple documents the menu item and `Cmd+R`, but no key to hold. That `Fn` works comes from the [notes of the pager `moor`](https://github.com/walles/moor/blob/v2.19.3/MOUSE.md). A view on macOS [ignores the activating click by default](https://developer.apple.com/documentation/appkit/nsview/acceptsfirstmouse%28for:%29). Terminal's program file names that method (tried), so it may answer differently.
- **Columns beyond 223:** read for [Ghostty](https://github.com/ghostty-org/ghostty/blob/v1.4.0/src/input/mouse_encode.zig#L149), [iTerm2](https://github.com/gnachman/iTerm2/blob/v3.6.9/sources/VT100Output.m#L773), [kitty](https://github.com/kovidgoyal/kitty/blob/v0.51.1/kitty/mouse.c#L101), [WezTerm](https://github.com/wezterm/wezterm/blob/5bd1a6af071cb65279e1bd0bd2aa2b455adb0050/term/src/terminalstate/mouse.rs#L80), [Alacritty](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/input/mod.rs#L607), [VTE](https://github.com/GNOME/vte/blob/392b1a73da3a9e12fa4df978ea1c15bf543a76e7/src/vte.cc#L6288), [Windows Terminal](https://github.com/microsoft/terminal/blob/v1.25.3551.0/src/terminal/input/mouseInput.cpp#L471) and [xterm.js](https://github.com/xtermjs/xterm.js/blob/6.0.0/src/common/services/CoreMouseService.ts#L143). For Apple's Terminal, [ncurses lists it since macOS 10.13](https://invisible-island.net/ncurses/terminfo.src.html#tic-nsterm-build400).

## What to ask the terminal for

[xterm's documentation](https://invisible-island.net/xterm/ctlseqs/ctlseqs.html#h2-Mouse-Tracking) defines the modes (documented):

| Mode | Reports | Graph |
|---|---|---|
| `?1000` | Press and release of a button, and the wheel | **Yes** |
| `?1002` | Also movement while a button is held | Only if dragging is to move the picture as you drag |
| `?1003` | Also every other movement | No |
| `?1006` | Nothing by itself. Writes positions as numbers, so there is no limit at column 223 | **Yes** |
| `?1015` | An older form of `?1006`. xterm advises against it | No |
| `?1016` | Positions in pixels | No, `crossterm` cannot read it |

- **How exact:** one character cell. Two dots drawn in the same cell cannot be told apart by a click.
- **The wheel comes with `?1000`** and cannot be left out. Without it, some terminals turn the wheel into arrow keys in a full-screen tool, for example [Alacritty](https://github.com/alacritty/alacritty/blob/v0.17.0/alacritty/src/input/mod.rs#L796-L812) and [Ghostty](https://github.com/ghostty-org/ghostty/blob/v1.4.0/src/Surface.zig#L3692-L3698) (documented). With it, the tool gets `ScrollUp` and `ScrollDown` and must handle them, or the wheel is dead in the Graph.

## What `crossterm` 0.29.0 does

- **Documented:** [`EnableMouseCapture`](https://github.com/crossterm-rs/crossterm/blob/0.29/src/event.rs#L321-L335) sends `?1000h ?1002h ?1003h ?1015h ?1006h`. So it asks for every movement. Tried: these five arrive at the terminal.
- **Documented:** there is no way to ask for less. An [open request](https://github.com/crossterm-rs/crossterm/pull/1046) adds levels for click, drag and hover. It would change `EnableMouseCapture` in a breaking way.
- **Tried:** with only `?1000h ?1006h`, its reader still understands every event: press, release, wheel, `Ctrl` and `Shift`, and column 300. It counts from 0, so column 300 becomes 299.
- **Documented:** it reports [button, column, row and modifier keys](https://github.com/crossterm-rs/crossterm/blob/0.29/src/event.rs#L777-L817). It has no double click. We would have to time two presses ourselves.
- **Tried:** a click reported at column 0 ends a debug build with an overflow in [its reader](https://github.com/crossterm-rs/crossterm/blob/0.29/src/event/sys/unix/parse.rs#L737). A release build reports column 65535. A [comment in xterm.js](https://github.com/xtermjs/xterm.js/blob/6.0.0/src/common/services/CoreMouseService.ts#L127-L137) says that xterm sends 0 for positions beyond 223 when `?1006` is missing. So check the position before using it.

Our own commands, about 30 lines:

```rust
struct EnableClicks;

impl Command for EnableClicks {
    fn write_ansi(&self, f: &mut impl fmt::Write) -> fmt::Result {
        f.write_str("\x1b[?1000h\x1b[?1006h")
    }
    #[cfg(windows)]
    fn execute_winapi(&self) -> std::io::Result<()> {
        event::EnableMouseCapture.execute_winapi()
    }
    #[cfg(windows)]
    fn is_ansi_code_supported(&self) -> bool {
        false
    }
}
```

`DisableClicks` is the same with `?1006l`, `?1000l` and `DisableMouseCapture`.

**Windows**, which the checks only compile for:

- **Tried:** the commands above pass `cargo check` for `x86_64-pc-windows-msvc`. Without `execute_winapi` they do not compile there.
- **Documented:** on Windows `crossterm` sends no sequences. It sets a [console mode](https://github.com/crossterm-rs/crossterm/blob/0.29/src/event/sys/windows.rs#L36-L48) that [includes movement](https://learn.microsoft.com/en-us/windows/console/setconsolemode). Clicks alone are not possible there. We would ignore the movements.
- **Documented:** there, [switching off without having switched on is an error](https://github.com/crossterm-rs/crossterm/blob/0.29/src/event/sys/windows.rs#L30-L48). Ignore the result of `DisableClicks`.

## On, off, and what goes wrong

Tried in the pseudo terminal:

| What happens | Are clicks switched off again? |
|---|---|
| On and off several times while running | Yes, each time |
| Normal end, with `DisableClicks` before `ratatui::restore` | Yes |
| Panic, with the hooks `src/main.rs` has today | **No.** Only the full-screen mode ends |
| Panic in any thread, with `DisableClicks` added to our hook | Yes |
| `SIGTERM`, `SIGINT` or `SIGHUP` from outside, `kill -9` | **No.** Nothing is sent |
| Stopped from outside (`SIGSTOP`) | **No.** Nothing is sent |

- **`Ctrl+C`** arrives as a key, not as a signal (tried). The tool ends normally, so nothing extra is needed.
- **`Ctrl+Z`** also arrives as a key (tried). The tool ignores it today, so it cannot be suspended that way. If that ever changes, copy `btop`: it [restores the terminal, stops, and sets it up again](https://github.com/aristocratos/btop/blob/v1.4.8/src/btop.cpp#L263-L274).
- **The place in the panic hook** is `hold_the_terminal_on_a_panic`, before `restore(info)`. [Ratatui's `restore`](https://github.com/ratatui/ratatui/blob/ratatui-v0.30.2/ratatui/src/init.rs#L554) only ends raw mode and leaves the full-screen mode (documented and tried).
- **If clicks stay on** after a kill, each click types something like `0;10;5M` into the shell (assumed). `reset` sends a full reset (tried: macOS's terminal database has `ESC c` for it). That this ends the mouse mode in every terminal is assumed. iTerm2 [notices the problem itself](https://github.com/gnachman/iTerm2/blob/v3.6.9/sources/iTermAdvancedSettingsModel.m#L343).
- **This gap is not new.** A kill already leaves raw mode and the full-screen mode on today.

## `tmux`, `screen` and `ssh`

**`tmux` 3.8a** (tried, own build without a settings file):

- Clicks arrive with `mouse` on and with `mouse` off, also at column 300. No setting is needed. `tmux` [says so itself](https://github.com/tmux/tmux/blob/3.8a/options-table.c#L942-L948).
- `mouse` is [on by default since 3.8](https://github.com/tmux/tmux/blob/3.8a/CHANGES#L236). It was off before.
- With `mouse` off, `tmux` passes our `?1000h` on, but only while our pane is the active one.
- With `mouse` on, `tmux` always asks the terminal for `?1000` and `?1002`. Marking text needs the extra key then anyway. A click on our pane from another pane activates it **and** reaches the tool.
- Detaching switches everything off.
- After `kill -9` the pane still counts as asking for clicks. So they go to the shell (assumed).

**`screen`** (tried with both versions, no settings file):

- Clicks arrive without any setting. The setting `mousetrack` is only for `screen`'s own regions (documented in its manual).
- 5.0.4 passes on both sequences. `?1006` is supported [since 4.7.0](https://ftp.gnu.org/gnu/screen/), according to its `ChangeLog`.
- 4.00.03, which macOS still ships, passes on `?1000h` but swallows `?1006h`. Clicks work up to column 223.

**`ssh`** only carries the bytes, so nothing changes (assumed). If the connection breaks while clicks are on, the tool cannot switch them off any more (assumed).

## Other tools (documented)

| Tool | By default | Switching off | Asks for |
|---|---|---|---|
| `lazygit` 0.69.0 | On | [`gui.mouseEvents: false`](https://github.com/jesseduffield/lazygit/blob/v0.69.0/docs/Config.md#L67-L70), and it warns that marking text gets harder | Not checked |
| `htop` 3.5.3 | [On](https://github.com/htop-dev/htop/blob/3.5.3/CommandLine.c#L134) | [`--no-mouse`](https://github.com/htop-dev/htop/blob/3.5.3/CommandLine.c#L64) | [Releases and the wheel](https://github.com/htop-dev/htop/blob/3.5.3/CRT.c#L1120-L1130), through ncurses |
| `btop` 1.4.8 | On | [`disable_mouse`](https://github.com/aristocratos/btop/blob/v1.4.8/src/btop_config.cpp#L100) | [`?1002 ?1015 ?1006`](https://github.com/aristocratos/btop/blob/v1.4.8/src/btop_tools.cpp#L764) |

All three have it on everywhere and offer a switch. We need it in one view only, so leaving the view is the switch. If users ask for more, add an option later.

## Questions this raises

For [issue 24](https://github.com/RMKruse/gh-spinne/issues/24):

- **Several tickets in one cell.** A click cannot separate them. The Graph needs a rule, for example the nearest dot and a second click for the next one.
- **The wheel** has to get a meaning, or it is dead in the Graph.
- **Dragging** the picture needs `?1002h` instead of `?1000h`. That still sends nothing while no button is held.
- **A double click** needs our own timing. `Enter` already opens the ticket.

For [issue 26](https://github.com/RMKruse/gh-spinne/issues/26): the help should name the key for marking text.

Possibly a ticket of its own: restore the terminal on `SIGTERM` and `SIGHUP`. The gap exists today, and clicks make it more visible.

## Not checked

- A real click in a real terminal window, for every terminal in the table. Worth five minutes by hand once the prototype exists, above all in Apple's Terminal: does `Fn` mark text, and does the first click arrive?
- The first click on Linux and Windows.
- `ssh` and a broken connection, `mosh`, and `tmux` before 3.8.
- `lazygit`, `htop` and `btop` were read, not run.
- Running on Windows.
