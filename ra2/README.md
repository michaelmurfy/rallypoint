# Red Alert 2 / Yuri's Revenge engine

Rallypoint plays Red Alert 2 and Yuri's Revenge with **redalert2-modern** (github.com/meastes/redalert2-modern, GPL-3.0-or-later):
a native port built from the redalert2-decomp decompilation, so the original game logic runs as the original wrote it.
It sits on an SDL3 platform layer and reads its data tables out of the player's own `gamemd.exe` at run time.
Nothing of EA's is in this repository or in a release: the player brings their game files.

## Layout

- `native/`: a pristine copy of redalert2-modern (commit `fd085ba`). Never commit edits in it.
- `native-patches/`: our changes, `sh ra2/native-patches/apply.sh` applies them to `native/` (idempotent; the rules are those of
  `patches/apply.sh`, see the root `CLAUDE.md`). Regenerate one: edit the tree, then
  `git add -N <new files> && git diff --relative=ra2/native -- ra2/native/<paths> > ra2/native-patches/NNNN-name.patch`,
  restore (`git checkout ra2/native && git clean -fd ra2/native`) and re-apply. `native-patches/README.md` has the Linux
  build commands and what the scripted tests assume.
- `third-party/SDL3-3.4.2.tar.gz`: the SDL release the port builds from source.

## What ships

The release workflow builds Yuri's Revenge for each OS and the launcher bundles it as the resource folder `ra2engine/`:

| OS | File | Notes |
|---|---|---|
| Linux x86_64 | `ra2engine/yr-native` | clang, libc++ and SDL3 linked statically; needs only zlib and the system's X11/Wayland, ALSA/Pulse. |
| Windows x64 | `ra2engine/YRNative.exe` | Cross-built with llvm-mingw; GUI subsystem (no console window), SDL linked in. |
| macOS arm64 | `ra2engine/RA2.app` | The launcher starts `RA2.app/Contents/MacOS/RA2`. Not verified: written without a Mac. |

Classic Red Alert 2 (`ra2-native`, `RA2Native.exe`) builds too, but the launcher's RA2 pages are Yuri's Revenge's (its
maps and countries), so it is not shipped.

## Supported game builds

The port reads its tables out of `gamemd.exe`, so the file has to be a build it knows (`native/port/include/ra2port/game_builds.hpp`):
the retail 1.001 build (with the official patch; an installer overlay or the two-byte no-CD change are fine) or the Steam
Ultimate Collection one. `launcher/core/src/ra2exe.rs` checks the same rule (the PE section table, then the SHA-256 of the
code, read-only data, data and resource sections) before the launcher accepts a folder, and says to install the official 1.001
patch for a CD build. The result is kept per file.

## Launcher interface

Command line (any order):

| Argument / variable | Meaning |
|---|---|
| `--data <dir>` or `RA2_INSTALL_DIR` | Folder with the Yuri's Revenge files (`ra2.mix`, `ra2md.mix`, `language.mix`, `multimd.mix`, `gamemd.exe`, ...). |
| `--launch <file.ini>` | Start the game described in the file (below): no menu, no lobby. Without it the game opens its own main menu (campaigns, loading); the window options and the write folder work the same. |
| `--width <w> --height <h>` | Window size (the game's own resolution setting). Absent is the display's native pixel size (patch 0121), or that divided by 2 to 4 with exact pixel blocks on a fullscreen display of 1700 lines or more when no `uisize` or `mapzoom` is sent (patch 0125). |
| `--fullscreen` / `--windowed` | Desktop (borderless) fullscreen, or a window. |
| `--title <text>` or `RA2_WINDOW_TITLE` | Window title. |
| `--no-audio` | Silent. |
| `--extract-maps <dir>` | Write every multiplayer map as plain INI under `<dir>` (created if missing) and an `index.json` of `{file, name, source ("MULTIMD.MIX/XMP29U2.MAP", a `.yro` pack, or `loose`), map (the `Map=` value), players}`. No window; the process exits when done. |
| `RA2_NATIVE_ENHANCEMENTS` | The port's own Enhancements for one run, `key=value,key=value` (`native/platform/sdl/enhancements.cpp`: `uisize`, `mapzoom`, `scaling`, `vsync`, `menufill`, `queuefive`, `controls`, ...). The launcher sets `uisize` (Settings > Display > Interface size: small 1, medium 1.5, large 2) `mapzoom` (World zoom: 1, 1.5 or 2), `hdvehicles` (2 or 3) and `zoomgestures=on` (wheel zoom). |
| `RA2_GFX` | Picture settings of Settings > Graphics, passed through for the graphics work on the port. |

The port's own logs are in `$XDG_STATE_HOME/RA2Native/Logs` (Linux), `%LOCALAPPDATA%\RA2Native\Logs` (Windows) and
`~/Library/Logs/RA2Native` (macOS); its settings and saved games in the matching data folder. The launcher keeps the
engine's stdout and stderr in `<app data>/GeneralsZH/ra2/engine.log` (the game before it as `.1`) and the debug bundle
(Settings > Rallypoint > Troubleshooting) zips both.

### The launch file

An INI file (the engine's own parser: names are case-insensitive, `;` starts a comment, so no value can contain
one). Every machine of a network game gets the same file except `LocalPlayer` (the rest must agree, `Seed`
included, or the games go out of sync).

```ini
[Game]
Mode=skirmish        ; skirmish (one human, the rest AI) or network
Map=xmp01t4.map      ; a map of the game (multimd.mix, expansion mix, .yro pack), or a path to a .map/.mpr/.yrm file (any '/' or '\' makes it a path)
Seed=123456789       ; required for network; skirmish picks one when absent
LocalPlayer=0        ; the [PlayerN] this machine plays (default: the first human)
Credits=10000
GameSpeed=1          ; 0 fastest .. 6 slowest
UnitCount=10         ; 0..10
TechLevel=10         ; 1..10
GameMode=1           ; MPModesMD.ini index: 1 Battle, 2 Free For All, ...
ShortGame=yes
SuperWeapons=yes
Crates=yes
CrateMinimum=8       ; optional floor when Crates=yes (CnCNet Increased=8, Extreme=40); absent = rules
AlliesAllowed=yes    ; mid-game alliances; absent = the GameMode's own AlliesAllowed
AutoRepair=yes       ; AI auto-repair (CnCNet [IQ] RepairSell=0); absent = rules RepairSell
AIBoost=2            ; optional 1..3 stronger computer players (native-patches 0101); absent / 0 = stock
BuildOffAlly=yes
MCVRedeploy=yes
AITakeover=no        ; network: a player who drops is taken over by the AI instead of defeated

[Tunnel]             ; network only
Address=127.0.0.1
Port=50000
Version=2            ; 2 = CnCNet tunnel v2 header (the Rallypoint agent), 3 = v3
Token=a1b2...        ; 32 hex digits from the agent (`arm_tunnel`); required for the Rallypoint agent

[Player0]            ; up to [Player7]; slot 0 must be human in a network game: it is the host (lockstep master)
Type=human           ; human, ai, or closed (a missing section is closed)
Name=Alice
Country=Americans    ; Americans..Russians, YuriCountry (index 9), an index 0-9, or random
Color=0              ; 0..7 or random
Start=1              ; 1..8 (the map's start waypoints) or random
Team=A               ; A..D (or 1..4) or none
TunnelId=3           ; network, humans: this player's tunnel id (Rallypoint: last octet of the 10.77.0.x address)

[Player1]
Type=ai
AI=brutal            ; easy, medium, brutal
Country=Russians
```

Random countries, colours and starts are resolved from `Seed`, the same on every machine. A map given as a path is
copied into the game's write folder as `RPC_<NAME>.<EXT>` and listed under the name inside it (`[Basic] Name`, else the file
name); a game mode that does not allow the map (the game's own map list per mode) is refused. A launch file the game cannot play (bad value, unknown or too small map) ends the
process with exit code 2 and says why on stderr (`launch: ...`); a match that ends (score screen closed with Continue, or the
in-game menu's Abort Mission and Quit) ends it with 0.

## Network play

Through the Rallypoint agent there is no LAN. The port carries the original game's IPX network code as UDP
(`port/src/wsock32.cpp`) and, with the tunnel switched on, through the agent (patch 0070). The launcher's pre-game lobby
(`ra2lobby.rs`) agrees the setup, then every machine starts the engine with the same launch file apart from `LocalPlayer`.

The game's IPX socket becomes the tunnel socket
(`port/src/rp_tunnel.cpp`, `ra2port/rp_tunnel.h`):

- Switched on by `rp_tunnel_configure(...)` or by `RA2_TUNNEL_ADDR=127.0.0.1:<agent port>` and `RA2_TUNNEL_ID=<id>`, with
  `RA2_TUNNEL_TOKEN` (32 hex digits) and `RA2_TUNNEL_PEERS=<id>,<id>` (the other players, which a broadcast reaches).
- The socket is connected to the agent, so only the agent can talk to it. It sends the token (`FFFFFFFF RPAU` + 16
  bytes) until the agent answers, then a keep-alive every 5 s, and answers pings. Every game datagram is
  `[u16 BE own id][u16 BE receiver id][the game's [u32 CRC][packet]]`.
- A player is the fake IPX node `10.200.<id high>.<id low>`, port 26300 (or `RA2_NATIVE_IPX_PORT`): that is the address
  the game sees as the sender of every datagram and is what it unicasts to. A broadcast (the lobby,
  `FF:FF:FF:FF:FF:FF`) goes to every peer; ids heard from are added to the peers. The launch file code fills the same
  port into the player addresses (patch 0074), so the game recognises the senders.
- What the game sends: `[u32 CRC][CommHeader: magic u16, code u8, router mask u8, packet id u32, 6 bytes of forwarding]`.
  Global channel (magic 0x1236) and lobby channel (0xCDEF) carry the 2-byte product id after the header (16 bytes); the
  private channels use the product id as their magic (0xAA03 Red Alert 2, 0xAA04 Yuri's Revenge) with the 14-byte header.
  The CRC is `crc = rotl1(crc) + word` over the packet. The datagram is at most 4 + 639 bytes (the engine sends at most
  550). `is_ra2_game_packet` (shared) accepts exactly those four magics; on the private channels the third byte is
  connection state the game leaves alone (not a router mask), so the filter ignores it. **A relay and agents from before
  this change drop 0xAA03 and 0xCDEF packets, and every private packet with that byte set: the relay must be redeployed
  with the launcher.**
- Test without the game: `sh ra2/native/tests/tunnel_test.sh <dir>` builds a stand-in game that drives the real
  `wsock32.cpp` and `rp_tunnel.cpp`; `cargo run -p generals-core --example ra2n_tunnel_run -- <dir>/tunnel_driver` runs two of
  them through two agents and a relay. With `--env-dir <dir>` it writes the environments for
  `ra2/native/tests/lan_pair.py --tunnel-env-a/--tunnel-env-b`, which plays a whole game through the menus.

## Licence

The port is GPL-3.0-or-later and is built from a decompilation of EA's game; the patches in `native-patches/` are under the
same terms. The launcher talks to it only as a separate process. No EA game data, Miles or Bink ships: the port reads the
player's own installation.

## Not verified

- The launcher contract (`--launch`, `--extract-maps`, the tunnel) compiles and its parts are tested, but a whole game
  started by the launcher on the native engine has not been played.
- `AIBoost`, `AutoRepair`, `CrateMinimum` and `AITakeover` are Rallypoint additions (patch 0101, Yuri's Revenge only); `ra2/native-patches/README.md` says what each does.
- macOS is built only by CI and has not been run.
