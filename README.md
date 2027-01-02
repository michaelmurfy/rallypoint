<p align="center"><img src="launcher/ui/logo.png" alt="Rallypoint" width="112"></p>

# Rallypoint

Play **Command & Conquer: Generals – Zero Hour** and **Red Alert 2 / Yuri's Revenge** on a Mac, a Windows PC or Linux, at any resolution, and play them online with friends.

**[Download it from the website](https://michaelmurfy.github.io/rallypoint/)**: it picks the right file for your computer.

| Zero Hour | Red Alert 2 / Yuri's Revenge |
|---|---|
| ![A US base under attack in Zero Hour](site/img/zero-hour.jpg) | ![An Allied base in Yuri's Revenge](site/img/red-alert-2.jpg) |
| ![The Play page for Zero Hour](site/img/launcher-zero-hour.webp) | ![The Play page for Yuri's Revenge](site/img/launcher-red-alert-2.webp) |

You need your own copy of each game (for example *C&C The Ultimate Collection* on Steam). Rallypoint ships no EA game data, and never will.

**Playing over the internet needs a Rallypoint server.** It's a small program that passes the game's traffic between you and your friends, and one cheap server is enough for everyone. Setting one up takes about ten minutes: see [Run a server](#run-a-server). Skirmishes, mods and maps work without one, and so does a LAN game on the same network.

**Where it stands (Red Alert 2):** skirmish, maps and online play all work, on macOS, Windows and Linux. See [Red Alert 2](#red-alert-2--yuris-revenge).

**Where it stands (Zero Hour):** single player works on macOS, Windows and Linux, and online games have been played Windows against Windows, Mac against Windows, and Linux against the others. It isn't perfect. Some long games still drift out of sync, and we're hunting that down (see [Debug logs](#debug-logs)). If you hit one, your logs are how you help.

## Get started

1. Download the installer from [Releases](../../releases).
2. Open Rallypoint. The setup wizard finds or downloads your game files.
3. Press **Play**, or **Start skirmish** if you just want to blow something up in the next ten seconds.

- **macOS (Apple Silicon only):** open the `.dmg`, drag Rallypoint to Applications. The first launch is blocked by Gatekeeper: choose **Open Anyway** in System Settings → **Privacy & Security**, or run `xattr -dr com.apple.quarantine /Applications/Rallypoint.app`.
- **Windows:** run the `-setup.exe`. If SmartScreen warns, choose **More info → Run anyway**.
- **Linux:** pick your distribution below. You need a 64-bit PC, a Vulkan driver and **glibc 2.39 or newer** (Debian 13, Ubuntu 24.04, Fedora 40, CachyOS). Debian 12 and Ubuntu 22.04 are too old.

### Linux

Each release has three Linux downloads: a `.deb`, an `.rpm` and a `.tar.gz`. The game window is an X11 window, so on Wayland it runs through XWayland (KDE and GNOME both have it).

**Graphics:** AMD and Intel use Mesa's Vulkan driver (`mesa-vulkan-drivers`). NVIDIA uses its own driver. With no GPU driver the game still starts on a software renderer, but slowly.

**Debian and Ubuntu**

```bash
sudo apt install ./Rallypoint_<version>_amd64.deb
```

**Fedora**

```bash
sudo dnf install ./Rallypoint-*.x86_64.rpm
```

**CachyOS and other Arch-based systems:** install the libraries and Rallypoint in one line:

```bash
curl -fsSL https://raw.githubusercontent.com/michaelmurfy/rallypoint/main/scripts/install-arch.sh | sh
```

It installs the libraries with pacman and puts Rallypoint in `~/.local`, so no root is needed for the program itself. The script is `scripts/install-arch.sh` in the repository. It also installs a tarball you already downloaded, and removes the install again:

```bash
sh scripts/install-arch.sh path/to/rallypoint-<version>-linux-x86_64.tar.gz
sh scripts/install-arch.sh --uninstall
```

To do it yourself instead:

```bash
sudo pacman -S --needed webkit2gtk-4.1 gtk3 libx11 freetype2 vulkan-icd-loader alsa-lib
mkdir -p ~/.local
tar xzf rallypoint-<version>-linux-x86_64.tar.gz --strip-components=1 -C ~/.local
~/.local/bin/generals-launcher
```

Add `vulkan-radeon` (AMD), `vulkan-intel` or `nvidia-utils` for your GPU if it isn't installed yet. A machine with no GPU at all (a QXL-only VM, which even ships a Vulkan driver file for hardware it doesn't have) gets `vulkan-swrast` instead, so the game renders in software. After the first run Rallypoint is in your application menu.

The menu entry inside the tarball starts the launcher by name, so it only works when `~/.local/bin` is on your PATH. The installer script rewrites that line to the full path, so the menu entry always works.

The `.tar.gz` works on any other distribution too: install the same libraries under their names there. To remove it, delete `~/.local/bin/generals-launcher`, `~/.local/lib/Rallypoint`, `~/.local/share/applications/Rallypoint.desktop` and the Rallypoint icons under `~/.local/share/icons`.

**Updates on Linux:** a CachyOS or Arch install in `~/.local` updates itself and restarts from inside the app. A `.deb` or `.rpm` system install cannot, because those folders need root, so it offers a **Download page** button and you install the new package the same way as the first one.

## What works

| | macOS | Windows | Linux |
|---|---|---|---|
| Launcher, engine, skirmish | ✅ | ✅ | ✅ (tried on Debian 13) |
| Widescreen, 4K, HiDPI | ✅ | ✅ | ✅ |
| Mods (Shockwave, Chaos, Rise of the Reds, Cold War Crisis) | ✅ | ✅ | ✅ |
| Online through the relay | ✅ | ✅ | ✅ |
| Red Alert 2 / Yuri's Revenge (skirmish, online) | ✅ | ✅ | ✅ |
| Packages | `.dmg` | `-setup.exe` | `.deb`, `.rpm`, `.tar.gz` |
| Relay server | – | – | ✅ x86_64, arm64, armv7 (Debian and Ubuntu setup script) |

## Your game files

Rallypoint needs the folder with `INIZH.big` (that's Zero Hour's main data file). You have to own the game; Rallypoint just needs to know where it lives.

- **Windows and Linux:** Steam installs are found automatically (Linux: the normal Steam and the Flatpak one).
- **macOS and Linux:** in *Settings → Game files* (or the setup wizard) open **Download them from Steam**. Enter your Steam account and password. Rallypoint downloads Generals and Zero Hour (about 4 GB) with the open-source [DepotDownloader](https://github.com/SteamRE/DepotDownloader). Approve the sign-in on your phone or type the code. The password is never saved, and the sign-in token the downloader keeps is deleted when the download ends. The account must own both games.
- **Already have them?** Point to the folder in the wizard or in *Settings → Game files*.

## Play

On the **Play** page:

- **Play** opens the full game. With mods installed, pick which one beside it, and tick any extra mods below.
- **Start skirmish** starts a match straight away. Pick your general, the number of opponents (1 to 3) and how hard they are.
- The line under Play says which screen size it starts at (your screen's own by default). **Change** takes you to it.

**Widescreen and HiDPI** are on by default: wide screens see more of the map instead of a zoomed-in one, and the menus, command bar and text scale together. Set `GEN_STRETCH=1` to get the original stretched look back. *Settings → Graphics* has camera distance and the community's high-quality graphics settings (your `Options.ini` is backed up first).

## Red Alert 2 / Yuri's Revenge

Rallypoint plays Red Alert 2 and Yuri's Revenge on a native port of the original game, built from its decompiled code, so the gameplay is the original's. It reads **your** game files and ships none of them.

1. Switch to Red Alert 2 with the game switcher in the sidebar. The whole launcher follows: Play, Maps, Online and Settings.
2. Point Rallypoint at your game folder, or let it find the Steam install. It needs Yuri's Revenge: `ra2.mix`, `ra2md.mix`, `language.mix`, `multimd.mix` and a supported `gamemd.exe` (Steam, the EA app, or a CD patched to 1.001).
3. Press **Play** for the game's own menu, or pick your country right there and press **Start skirmish**. **Skirmish** on a map in **Maps** has every seat, team and start position.

- **Skirmish:** every start position, team and computer level, played by the original game's own AI. **Stronger AI** (three levels) makes the computer build faster and cheaper and play at least at Normal or Brutal, using the game's own settings.
- **Campaign:** **Play** opens the game's own main menu: the Allied and Soviet campaigns, saved games and the game's own options.
- **Maps:** your game's maps and your own, with a preview, player count and start positions.
- **Online:** Red Alert 2 rooms use the same encrypted relay server as Zero Hour (see [Play online](#play-online)). Players meet in the launcher's own lobby, pick sides and colours, and the host starts the game. Everyone needs the same Rallypoint version.
- **Send a map:** see [Maps](#maps). It works for both games.
- **Graphics:** *Settings → Graphics* has the scaling filter, glow, dark corners and a colour look, plus interface size, map zoom, wheel zoom and sharper vehicles. 4K and Retina screens are doubled automatically. Every option is off by default and only changes the picture.

## Mods

1. On the **Mods** page press **Download page** under a mod and download it from its official page.
2. Press **Choose file…** (`.zip`, `.7z`, `.rar`, `.tar.gz`, or an installer `.exe`) or **Choose folder…**. You can also drop it on the window.
3. Pick it on the Play page.

![The Mods page, with the mods Rallypoint can install](site/img/launcher-mods.webp)

Listed mods: **Shockwave**, its add-on **Shockwave Chaos** (played on top of Shockwave), **Rise of the Reds** with its official 1.86 patch (applied automatically once installed), and **Cold War Crisis**. Rise of the Reds and Cold War Crisis are total conversions: each plays on its own, not with Shockwave, Chaos or each other. Anything else you add shows up as a tick box on top of the game.

- **Why not download in the app?** Mod sites such as ModDB block automated downloads, so you fetch the file yourself and Rallypoint does the installing. A small chore, but it keeps us on the right side of those sites.
- **Installers:** Shockwave's Windows installer is unpacked by Rallypoint itself, on Mac and PC, and its own launcher is never started. For other installers, `innoextract` or 7-Zip does the same job (`brew install sevenzip innoextract`, `sudo apt install p7zip-full innoextract unzip`, or [7-Zip](https://www.7-zip.org/)).
- **What can't work:** a patched `generals.exe`, or features that live in a mod's own launcher. Mods without `.big` files aren't installed automatically yet.
- **Safety:** archives are checked before anything is written; ones that try to escape their folder are refused.

Mods live in the `Mods` folder of Rallypoint's data directory (macOS `~/Library/Application Support/GeneralsZH/`, Windows `%APPDATA%\GeneralsZH\`, Linux `~/.local/share/GeneralsZH/`).

## Maps

The **Maps** page has two parts.

![The Maps page, with a picture of every map](site/img/launcher-maps.webp)

- **Get more maps:** one-click packs from [GenTool](https://www.gentool.net/download/) (all ranked maps, or the 1v1, 2v2 or 3v3 set) and the [Epic Showdown 707 pack](https://www.moddb.com/mods/cc-epic-showdown-707-mappack) (download it, then choose the file). Any other archive or folder works too.
- **Maps:** the skirmish maps that come with the game are listed too, tagged **Official**. They differ by game: Zero Hour shows its own (and the original Generals' maps), and a mod shows the ones it ships. They can't be switched off or deleted. Search, filter by pack (tick one or several) and player count, sort, and switch maps on or off. Big packs arrive switched off so they don't bury your list. Switched-off maps move to `<app data>/GeneralsZH/MapLibrary`; nothing is deleted until you delete it. Changes apply the next time the game starts.
- **Send to room:** every map has a **Send** button when you are connected to a room. Pick who gets it. They see who sent it and can accept, decline or block that player; nothing moves until they accept. Maps are checked before they are installed, and one with the same name as yours is saved beside it, never over it. Needs a relay server that has been updated to this release.
- **Skirmish** (on every map in the list) opens the map with its numbered start positions. Set up the whole match: switch the game, then give each place a player (you, Easy/Medium/Brutal AI or closed), a general read from the game or mod, a team and a start position (click the map to assign one). Pick the **starting money** ($5,000 to $250,000; the game's own setting until you change it), a game speed (50% to 200%; normal until you change it) and a **Stronger AI** level (Sharper, Strong or Relentless: faster building, extra supplies, quicker rebuilds and fiercer attacks) beside the button, then press **Play skirmish**. They only apply to skirmishes: online games use the host's money and run at the same speed for everyone, with the room's Stronger AI level.

## Play online

You need a Rallypoint server for this. If a friend runs one, ask them for its address. If nobody does, [set one up](#run-a-server); it's quicker than it sounds.

1. Open the **Online** page and enter a room name, a room password and the server.
2. Press **Join** (or Enter). Everyone in the room sees the same setup: the map, the game or mod, starting cash, the superweapon limit and any computer players. Each player picks their own general, team, start and colour (or clicks a free start on the map).
3. Press **Host the game** or **Join the game**. The game opens its LAN lobby with all of that filled in: everyone accepts, then the host presses Start.

![An online room with two players and a computer player](site/img/launcher-online.webp)

- **Saved rooms:** a room you get into is kept on the Online page, so next time it's one click. Tick *Remember the password* to keep the password too (stored in Rallypoint's settings file, readable only by you, never shown again).
- **Lock the setup** (bottom of the setup) stops the others changing it until you switch it off or leave.
- **While a game is running,** the setup is locked for everyone. It opens again when the game ends.
- **Your name** in the lobby is set on the same page or in *Settings → Game* (default: your computer's name).
- **If it can't connect,** the page says what it tried and what to check: address, port, firewall (UDP), room password, full room.
- **While connected,** the bottom-left corner shows ping, players in your room and packet loss, and the Online page graphs them with the server's load.

**Security:** everything between the launcher and the server is encrypted and authenticated (Noise over X25519 and ChaCha20-Poly1305). The first time you connect, the launcher remembers the server's identity; a different server answering later is refused until you say so. Compare the fingerprint from `rallypoint key` (run on the server) with the one on the Online page to be sure the first time.

**Staying in sync:** a lockstep game only works if every machine does exactly the same sums, so Rallypoint makes a Mac and a PC do the same sums. The lobby refuses a player whose game data or maths differs. The relay also compares every player's simulation checksum and tells everyone, with the frame and who is out of step, if they diverge. Bringing a player back in step mid-game isn't built yet.

## Debug logs

If a game crashes or goes out of sync:

1. Both players switch on **Settings → Help → Record sync logs**.
2. Play again. The first ten seconds are logged frame by frame, then every 100 frames for the whole game.
3. Each player presses **Create…** beside **Debug logs** on the same page. You see what goes in first; passwords, keys, your Steam name and your user name in paths are left out, and the replay is added only if you tick it.
4. Send the zip. **Compare…** there shows where two games first differed.

*Settings → Help* checks your game files and shows the game's last crash report.

## Updates

Rallypoint checks GitHub for a newer release when it starts (switch that off in *Settings → Rallypoint*), and *Changelog* there shows what changed. Updates are signed: the app installs one only if its signature matches the key built into the app. Installers are kept in a private folder, checked again right before they run, and cleaned up on the next start.

## Run a server

To play over the internet, someone has to run a Rallypoint server. It runs on Linux: a cheap rented VM or a Raspberry Pi. It uses almost nothing (a few megabytes of memory and a trickle of bandwidth), so the cheapest machine you can rent is plenty. Everyone who plays connects to the same server and meets in a room.

The fastest way is the Ansible playbook in [`deploy/ansible`](deploy/ansible). It sets up a blank server for you: updates, Docker, a firewall, protection against password guessing, automatic security updates, a login banner and the server itself. It also starts [Watchtower](https://github.com/nicholas-fedor/watchtower), which checks once a day for a newer Rallypoint server and restarts it on the new version, so the server looks after itself.

### 1. Rent a small server

You want a **Debian 13 or Ubuntu 26.04 LTS** machine (older releases still work) with 1 CPU and 1 GB of memory. Pick the data centre **closest to your players**, because distance is the biggest part of lag. When it asks, add your **SSH key** instead of using a password. If you've never made one, run `ssh-keygen` and paste the contents of the `.pub` file it makes.

| Provider | Why you might pick it |
|---|---|
| [Quic Compute](https://www.quic.nz/cloud-compute/) (New Zealand) | The obvious choice if your players are in NZ: a local server means low ping. |
| [Vultr](https://www.vultr.com/) | The $5 a month plan on Debian is all you need, and it has data centres all over the world. |
| [Hetzner Cloud](https://www.hetzner.com/cloud) | Very good value if your players are in Europe or the US. |
| [DigitalOcean](https://www.digitalocean.com/) or [Linode](https://www.linode.com/) | Easy panels and plenty of regions. |
| A Raspberry Pi at home | Works well. Use a Pi 3, 4 or 5 with **64-bit Raspberry Pi OS Lite**. You'll need to forward the UDP port on your router, and your home internet is then part of everyone's game. |

### 2. Run the playbook

**The playbook is for Debian and Ubuntu only**, which includes Raspberry Pi OS. It has been tested on **Debian 12, Debian 13, Ubuntu 24.04 LTS and Ubuntu 26.04 LTS**. The server is meant to run on a Linux VM or a Raspberry Pi, not on a Mac or Windows PC. On any other Linux, use the plain Docker steps further down.

The easiest way is to run it on the fresh server itself, so SSH in (as root, or as a user that can `sudo`) and install Ansible and git first (the playbook installs everything else):

```bash
sudo apt update && sudo apt install -y git ansible
```

Then clone the repo and run it against the machine you are on:

```bash
git clone https://github.com/michaelmurfy/rallypoint && cd rallypoint/deploy/ansible
ansible-playbook -i localhost, -c local playbook.yml
```

If you are not root, it asks for your **sudo password** (or pass `-K`), and adds you to the `docker` group so `docker` works without sudo after your next login. It works out the server's public address by itself. Prefer to run it from another Linux machine over SSH? Copy `inventory.example.ini` to `inventory.ini`, put the server's address in it, and use `ansible-playbook -i inventory.ini playbook.yml`.

It takes a few minutes and ends by printing the address to type into the app, the server's fingerprint, and its public and private IP addresses (the public ones come from [icanhazip.com](https://icanhazip.com), IPv4 and IPv6). The same details are on the login banner. The server accepts IPv4 connections only for now, so give players the IPv4 address. It's safe to run again whenever you like.

- **Only let some countries in:** add `-e rallypoint_countries=NZ,AU` (two-letter codes, comma separated).
- **A different port:** `-e rallypoint_port=7778`. Players then enter `your-server:7778`.
- **Keep SSH passwords on:** `-e harden_ssh=false`. By default the playbook turns passwords off, but only after checking that a key is installed, so it can't lock you out.

### 3. Connect

In the Rallypoint app open **Online**, enter the address the playbook printed, choose a room name and password, and press **Connect**. The first time, the app remembers the server's identity; if the fingerprint on screen matches the one the playbook printed, you're talking to your own server.

### Looking after it

Log in to the server over SSH and use the `rallypoint` command:

| Command | What it does |
|---|---|
| `rallypoint status` | Is it running, and which port do players use |
| `rallypoint update` | Get the newest release and restart right now. Watchtower does this for you once a day, so you only need it when you're impatient. |
| `rallypoint logs` | Watch what it's doing (Ctrl+C to leave) |
| `rallypoint key` | Show the identity fingerprint |
| `rallypoint countries` | A menu to choose which countries can connect (or `rallypoint countries NZ,AU`; `none` lets everyone in) |
| `rallypoint stop` / `start` / `restart` | Does what it says |

Keep the server's `serials.key` safe (it lives in Docker's data volume). A new key shows every player a changed identity. The relay carries only the game's own traffic, and each player has a packet limit, so a stranger can't use it for anything else.

### How the server is locked down

What the playbook sets up, so you know what you're trusting:

- **Firewall:** everything coming in is blocked except SSH (rate limited) and the game's UDP port.
- **SSH:** keys only, no passwords, root can log in with a key but not a password, three tries per connection, no X11 or agent forwarding, and fail2ban bans addresses that keep guessing.
- **The server itself:** runs as an unprivileged user in a read-only container with every Linux capability dropped, a memory cap and no way to gain privileges. It only carries the game's own traffic.
- **Updates:** security patches install by themselves every night. Kernel patches need a restart; add `-e auto_reboot=true` to let the machine restart itself at 04:00, or reboot when you next log in.
- **Watchtower:** checks once a day for a new Rallypoint server image and restarts the server on it. It also updates itself, so a fix for a bug in Watchtower arrives on its own. It only touches those two containers, is read-only and has no extra privileges. It talks to Docker on the machine itself and nothing else, so on a server that only does this job it's a sensible way to stay up to date. Don't want it? `docker rm -f watchtower`, then use `rallypoint update` yourself.
- **Not done:** the playbook doesn't create a separate admin user, so you still log in as root with your key. To follow a release tag instead of the latest code, use `-e rallypoint_version=v0.5.7`.

### Doing it by hand

On any Linux machine with Docker (a Pi included), open one **UDP** port (7777 by default) and run:

```bash
git clone https://github.com/michaelmurfy/rallypoint && cd rallypoint
make up
```

`make up` pulls the released image, starts it and waits until the container reports healthy. The image works on PCs, ARM servers and Raspberry Pis alike, and uses the host's network so game packets skip Docker's NAT.

| Command | What it does |
|---|---|
| `make config COUNTRIES=NZ` | Create `.env`, optionally limited to countries (`NZ,AU`) |
| `make up` / `down` / `restart` | Start, stop, apply changed settings |
| `make update` | Pull the newest image and country lists, restart |
| `make build` | Build the server from your checkout instead of pulling the release |
| `make logs` / `status` / `key` | Watch it, check it, show the identity fingerprint |

**Without Docker:** each release has `rallypoint-server-<version>-linux-x86_64`, `-linux-aarch64` and `-linux-armv7` downloads. Unpack and run `rallypoint-server run`; settings are environment variables (see [`.env.example`](.env.example)). Linux builds run on Raspberry Pi OS Bookworm and newer. Pi Zero and Pi 1 (armv6) aren't covered.

Settings live in `.env`: the port, and `ALLOWED_COUNTRIES` to accept only some countries. Local-network addresses are refused by the country limit unless `ALLOW_PRIVATE=true` (LAN-only servers).

## Linux

The Linux install steps are under [Get started](#linux). It is a native engine (our own Vulkan renderer, an X11 window, ALSA sound), not Wine or Proton. To build the packages yourself, on Debian, Ubuntu, Fedora or Arch:

```bash
git clone --depth 1 https://github.com/michaelmurfy/rallypoint && cd rallypoint
sh scripts/linux-deps.sh                      # compilers, libraries and Rust, with apt, dnf or pacman
sh patches/apply.sh
(cd engine && cmake --preset linux-x64 && cmake --build build/linux-x64 --target z_generals)
sh scripts/package-linux.sh engine out        # strips the engine and adds its font and assets
cp -R out/engine/. launcher/src-tauri/engine/
make linux-client                             # .deb and .rpm in target/release/bundle/
```

`sh scripts/package-linux.sh tarball <version> <the .deb> .` makes the `.tar.gz` from the `.deb`.

## Build from source

```bash
git clone --depth 1 https://github.com/michaelmurfy/rallypoint
cd rallypoint
make test                                   # everything, including the engine-patch maths checks
cargo install tauri-cli --version "^2" --locked
cd launcher/src-tauri && cargo tauri build  # needs the engine in launcher/src-tauri/engine/
```

Engine: `sh patches/apply.sh`, then follow `engine/README.md` (macOS: `cmake --preset apple-arm64-release`, target `z_generals`; Windows: `cmake --preset win32`; Linux: see [Linux](#linux-1)). Releases are built when a `v*` tag is pushed (`make release VERSION=x.y.z`). More for contributors and AI agents in [`agent.md`](agent.md).

| Path | What |
|---|---|
| `launcher/` | Tauri 2 app: `core/` (logic, tested), `src-tauri/` (thin shell), `ui/` (plain HTML) |
| `server/`, `shared/` | Relay server and the wire protocol |
| `deploy/` | Ansible playbook and the `rallypoint` command for setting up a server |
| `engine/` | The macOS, Windows and Linux engine port (trimmed copy; our changes are `patches/`) |
| `third-party/` | Code the engine build needs, kept in-tree so nothing is fetched (see its README) |
| `patches/` | Our engine changes, applied with `patches/apply.sh` |
| `mods/` | Mod and map-pack lists |

## Known limitations

- Some long online games drift out of sync. We're on it, and sync logs and debug logs are how you can help.
- No Intel Mac engine. Sorry, Intel Mac folks.
- Linux is x86_64 only and new: it has had one tester on one machine, including mods and online play. There is no Flatpak yet.
- Mods and the Epic Showdown pack are downloaded in your browser, not inside the launcher.
- Game speed can be changed in skirmishes only, not in online games.
- Red Alert 2: Windows and macOS builds are checked by CI and play-tested; report anything odd with the debug logs.
- Not built yet: save and load in multiplayer, controlling allies' units, co-op, bringing an out-of-step player back mid-game.
- The first connection to a relay trusts whoever answers (like SSH); after that its identity is checked.

## Credits and legal

Rallypoint is built on other people's work. Every line of source a release is built from is in this repository at its tag.

**Generals and Zero Hour engine** (`engine/`, `patches/`, `third-party/`): GPL-3.0 with EA's additional terms (`engine/LICENSE.md`, [`patches/LICENSE.md`](patches/LICENSE.md)).

- [Electronic Arts' GPL release](https://github.com/electronicarts/CnC_Generals_Zero_Hour) of the source.
- [TheSuperHackers/GeneralsGameCode](https://github.com/TheSuperHackers/GeneralsGameCode), the community engine it grew into.
- The macOS port by **dvcdsys** ([GeneralsGameCode-macOS](https://github.com/dvcdsys/GeneralsGameCode-macOS)), which `engine/` is a copy of.
- [ModernGeneralsZH](https://github.com/JaChriCaeTob/ModernGeneralsZH) by JaChriCaeTob: the 64-bit Windows build and the Enhanced (Vulkan) renderer.
- Bundled with it: [DXVK](https://github.com/doitsujin/dxvk) (zlib), [miniaudio](https://github.com/mackron/miniaudio) (public domain), the [Vulkan headers](https://github.com/KhronosGroup/Vulkan-Headers) (Apache-2.0 or MIT), FFmpeg (LGPL, from vcpkg), [FreeType](https://freetype.org/) and the [DejaVu Sans](https://dejavu-fonts.github.io/) font (`fonts/LICENSE`). `third-party/README.md` lists each piece.

**Red Alert 2 and Yuri's Revenge engine** (`ra2/native/`, `ra2/native-patches/`, `ra2/third-party/`): GPL-3.0-or-later.

- [redalert2-modern](https://github.com/meastes/redalert2-modern) by meastes, the native port `ra2/native/` is a copy of.
- [redalert2-decomp](https://github.com/meastes/redalert2-decomp), the decompilation it builds from, and the projects that work draws on: mischa85's RedAlert2, gibbo101's ra2-decomp and the OpenTS Tiberian Sun reconstruction.
- Bundled with it: [SDL](https://libsdl.org/) (zlib) and the mingw-w64 Windows headers (public domain, some files ZPL or LGPL). `ra2/third-party/README.md` lists each piece.

**Rallypoint's own code** (launcher, relay server, scripts): MIT ([`LICENSE`](LICENSE)). The launcher runs each engine as a separate program.

**Downloaded when used, never bundled:** [DepotDownloader](https://github.com/SteamRE/DepotDownloader) (GPL-2.0) for Steam downloads.

**Game files:** none are included. Both engines read your own copy of the games.

Not endorsed by or affiliated with Electronic Arts. *Command & Conquer*, *Generals* and *Red Alert* are trademarks of EA.
