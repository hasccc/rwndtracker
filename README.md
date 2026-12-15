# RWND Tracker

A scoreboard and on-demand overlay for RWND.

As of now the tracker doesn't work on live matches because of a **WebSocket** constraint, reads your **latest** published ranked match, including the map, teams, score and round winners. Player columns show season stats. Public results may appear after a match finishes. **No live roster or current attack/defense assignment is available yet.** Attackers and Defenders label the first and second published teams. These labels do not confirm actual round sides yet. If the profile or match cannot be resolved, the app shows labeled public standings.

## Install


| Download | How to use it |
| --- | --- |
| `*-windows-x64.msi` | Run the installer, then open **RWND Tracker** from Start. It creates one Start menu shortcut for the current user. |
| `*-windows-x64-portable.zip` | Extract the whole archive and run `rwnd-tracker.exe`. |
| `*-source.zip` | For building the app yourself. |

Both the installed app and portable EXE request administrator access at launch so Shift+Tab can work with RWND as it elevates itself, the tracker uses its own DX12 window alongside the DX11 game.

The binaries are unsigned. Windows may display a publisher warning. To check download integrity, compare the SHA-256 value with the entry in `SHA256SUMS.txt` from the same release.

```powershell
Get-FileHash .\RWND-Tracker-1.0.0-windows-x64.msi -Algorithm SHA256
```

## Desktop and game

1. Open **RWND Tracker** from Start or run the portable EXE. On the desktop you get a normal window. **Scoreboard** refreshes your latest published result, **Ranks** opens public standings and **Players** searches public profiles. Select a player for notes. Streamer mode hides your identity and disables search.
2. Use borderless or windowed mode. Fullscreen will be added as soon as I get the WebSocket to connect this to actual matches.
3. Leaving the game removes the topmost overlay. Open the minimized desktop window from the taskbar. Returning to the game keeps the overlay hidden until requested. **Esc** minimizes the desktop or hides a focused overlay.
4. The tracker checks the public profile for a new result every 90 seconds while the game is focused and the scoreboard is selected. It uses the latest published teams and never guesses a live roster. Narrow layouts hide secondary columns.

## Data and limitations

- The tracker checks RWND instance folders in %localappdata% and the RWND and RWND-Data folders at the root drive. Matching copies of one profile count once. If several distinct profiles exist, the tracker skips automatic selection. This identifies an installed account and cannot confirm launcher sign-in yet.
- The tracker requests public profiles, published match results and standings from [RWND](https://rwnd.gg/leaderboard). Avatars and badges may load from RWND, Discord and Steam. Changes to public pages can interrupt lookups. Streamer mode affects display only.
- Settings live in `%APPDATA%\rwnd-tracker\config.toml`. Notes live in `%LOCALAPPDATA%\rwnd-tracker\rwnd.db`. Back up these folders before removing them.
- The overlay does not read game memory, inject code or hook game rendering.

## Build from source

Install stable [Rust with rustup](https://rustup.rs/) for x64 MSVC, [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with **Desktop development with C++** and the Windows SDK, and [CMake](https://cmake.org/download/). Open PowerShell in the extracted repository root.

```powershell
cargo build --locked --release --manifest-path .\rwnd-overlay\Cargo.toml -p rwnd-app --bin rwnd-tracker
.\rwnd-overlay\target\release\rwnd-tracker.exe --show
```

Fonts and icons are bundled. Node.js is optional and only needed to regenerate the icon atlas.

## License

[MIT](LICENSE). Font and icon licenses are included with the source.
