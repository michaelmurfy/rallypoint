<div align="center">

<img src="launcher/ui/logo.png" alt="" width="128">

# Rallypoint

**Zero Hour and Red Alert 2 on the computer you have now.**<br>
Play *Command & Conquer: Generals Zero Hour* and *Red Alert 2 / Yuri's Revenge*<br>
on a Mac, a Windows PC or Linux, at any resolution, and online with friends.

### [Download Rallypoint](https://michaelmurfy.github.io/rallypoint/)

[Get started](#get-started) &nbsp;|&nbsp; [What works](#what-works) &nbsp;|&nbsp; [Mods](#mods) &nbsp;|&nbsp; [Maps](#maps) &nbsp;|&nbsp; [Play online](#play-online) &nbsp;|&nbsp; [Run a server](#run-a-server) &nbsp;|&nbsp; [Build it](#build-from-source)

</div>

<table>
<tr><th width="50%">Zero Hour</th><th width="50%">Red Alert 2 / Yuri's Revenge</th></tr>
<tr>
<td><img src="site/img/zero-hour.jpg" alt="A US base under attack in Zero Hour"></td>
<td><img src="site/img/red-alert-2.jpg" alt="An Allied base in Yuri's Revenge"></td>
</tr>
<tr>
<td><img src="site/img/launcher-zh-play.webp" alt="The Play page for Zero Hour"></td>
<td><img src="site/img/launcher-ra2-play.webp" alt="The Play page for Yuri's Revenge"></td>
</tr>
</table>

- **Bring your own games.** You need your own copy of each one, for example *C&C The Ultimate Collection* on Steam. Rallypoint ships no EA game data, and never will.
- **Playing over the internet needs a server.** One cheap one does for everyone, and [setting it up](#run-a-server) takes about ten minutes. Skirmishes, mods, maps and LAN games work without it.
- **Something broke?** [Your logs](#debug-logs) are the quickest way to get it fixed.

## Get started

1. **Download** it from the [website](https://michaelmurfy.github.io/rallypoint/), which picks the right file for your computer, or from [Releases](../../releases).
2. **Open Rallypoint.** The setup wizard finds or downloads your game files.
3. **Press Play**, or **Start skirmish** if you just want to blow something up in the next ten seconds.

| Your computer | File | The first time |
|---|---|---|
| **Mac** (Apple Silicon only) | `.dmg` | Drag Rallypoint to Applications. macOS blocks the first launch: choose **Open Anyway** in *System Settings → Privacy & Security*. |
| **Windows** | `-setup.exe` | Run it. If SmartScreen warns, choose **More info → Run anyway**. |
| **Linux** (64-bit PC) | `.deb`, `.rpm` or `.tar.gz` | See [Linux](#linux) below. |

Prefer a terminal on the Mac? `xattr -dr com.apple.quarantine /Applications/Rallypoint.app` does the same as **Open Anyway**.

### Linux

You need a Vulkan driver and **glibc 2.39 or newer**: Debian 13, Ubuntu 24.04, Fedora 40 or CachyOS. Debian 12 and Ubuntu 22.04 are too old.

**Debian and Ubuntu**

```bash
sudo apt install ./Rallypoint_<version>_amd64.deb
```

**Fedora**

```bash
sudo dnf install ./Rallypoint-*.x86_64.rpm
```

**CachyOS, Arch and friends**

```bash
curl -fsSL https://raw.githubusercontent.com/michaelmurfy/rallypoint/main/scripts/install-arch.sh | sh
```

That installs the libraries with pacman and puts Rallypoint in `~/.local`, so the program itself needs no root.

**Updates:** the Arch install updates itself from inside the app. A `.deb` or `.rpm` can't, because those folders need root, so it offers a **Download page** button and you install the new package like the first one.

<details>
<summary><b>More about the Arch script</b></summary>

<br>

The script is [`scripts/install-arch.sh`](scripts/install-arch.sh). It also installs a tarball you already downloaded, and removes the install again:

```bash
sh scripts/install-arch.sh path/to/rallypoint-<version>-linux-x86_64.tar.gz
sh scripts/install-arch.sh --uninstall
```

</details>

<details>
<summary><b>Install the <code>.tar.gz</code> by hand, on any distribution</b></summary>

<br>

These are the Arch commands. Elsewhere, install the same libraries under their names there.

```bash
sudo pacman -S --needed webkit2gtk-4.1 gtk3 libx11 freetype2 vulkan-icd-loader alsa-lib
mkdir -p ~/.local
tar xzf rallypoint-<version>-linux-x86_64.tar.gz --strip-components=1 -C ~/.local
~/.local/bin/generals-launcher
```

- **Menu entry:** after the first run Rallypoint is in your application menu. The entry starts the launcher by name, so it only works when `~/.local/bin` is on your PATH. The Arch script writes the full path instead, so its entry always works.
- **To remove it,** delete `~/.local/bin/generals-launcher`, `~/.local/lib/Rallypoint`, `~/.local/share/applications/Rallypoint.desktop` and the Rallypoint icons under `~/.local/share/icons`.

</details>

<details>
<summary><b>Graphics drivers and Wayland</b></summary>

<br>

- **AMD and Intel** use Mesa's Vulkan driver: `mesa-vulkan-drivers`, or `vulkan-radeon` and `vulkan-intel` on Arch.
- **NVIDIA** uses its own driver (`nvidia-utils` on Arch).
- **No GPU driver?** The game still starts on a software renderer, but slowly. On Arch, a machine with no GPU at all needs `vulkan-swrast`. That includes a QXL-only VM, which ships a Vulkan driver file for hardware it doesn't have.
- **Wayland:** the game window is an X11 window, so it runs through XWayland. KDE and GNOME both have it.

</details>

## What works

| | macOS | Windows | Linux |
|---|:---:|:---:|:---:|
| Launcher, engine, skirmish | ✅ | ✅ | ✅ |
| Widescreen, 4K, HiDPI | ✅ | ✅ | ✅ |
| Enhanced Zero Hour renderer (beta) | ✅ Metal | ✅ Vulkan, 64-bit | ✅ Vulkan |
| Mods (Shockwave, Chaos, Rise of the Reds, Cold War Crisis) | ✅ | ✅ | ✅ |
| Online through the relay | ✅ | ✅ | ✅ |
| Red Alert 2 / Yuri's Revenge (skirmish, online) | ✅ | ✅ | ✅ |
| Relay server | | | ✅ x86_64, arm64, armv7 |

Mac, Windows and Linux players can all join the same game. What doesn't work yet is under [Known limitations](#known-limitations).

## Your game files

You have to own the game. Rallypoint just needs to know where it lives: for Zero Hour, that's the folder with `INIZH.big` in it.

- **Windows and Linux:** Steam installs are found automatically, including the Flatpak Steam on Linux.
- **macOS and Linux:** open **Download them from Steam** in the setup wizard or *Settings → Game files*. It fetches Generals and Zero Hour (about 4 GB), and your account must own both.
- **Already have them?** Point to the folder in the same place.

<details>
<summary><b>What happens to my Steam password?</b></summary>

<br>

Rallypoint passes it to the open-source [DepotDownloader](https://github.com/SteamRE/DepotDownloader), and you approve the sign-in on your phone or type the code. The password is never saved. The sign-in token the downloader keeps is deleted when the download ends.

</details>

## Play

- **Play** opens the full game. With mods installed, pick which one beside it, and tick any extra mods below.
- **Start skirmish** starts a match straight away. Pick your general, the number of opponents (1 to 3) and how hard they are.
- **Change,** on the line under Play, sets the screen size. It starts at your screen's own.

**Widescreen and HiDPI are on by default.** Wide screens see more of the map instead of a zoomed-in one, and the menus, command bar and text scale together. Miss the stretched look? Set `GEN_STRETCH=1`.

**Want it prettier?** The Enhanced renderer, in beta, adds soft shadows, glowing explosions, shaded smoke and water reflections ([see the difference](https://michaelmurfy.github.io/rallypoint/#graphics)). Switch it on under *Settings → Graphics*; Linux always uses it. Windows needs a Vulkan 1.3 driver, and a Mac leaves out the soft shadows and reflections. Only the picture changes, so online games don't care who has it on.

*Settings → Graphics* has camera distance and the community's high-quality graphics settings. Your `Options.ini` is backed up first.

## Red Alert 2 / Yuri's Revenge

This is a native port of the original game, built from its decompiled code, so the gameplay is the original's. It reads **your** game files and ships none of them.

1. **Switch to Red Alert 2** with the game switcher in the sidebar. The whole launcher follows: Play, Maps, Online and Settings.
2. **Point Rallypoint at your game folder,** or let it find the Steam install. You need Yuri's Revenge.
3. **Press Play** for the game's own menu, or pick your country and press **Start skirmish**.

![The Maps page for Yuri's Revenge, with a preview of every map](site/img/launcher-ra2-maps.webp)

- **Campaign:** **Play** opens the game's own main menu, with the Allied and Soviet campaigns, saved games and options.
- **Skirmish:** press **Skirmish** on a map in **Maps** to set every seat, team and start position. You play the original game's own AI. **Stronger AI** (three levels) makes it build faster and cheaper, and play at least at Normal or Brutal.
- **Maps:** your game's maps and your own, with a preview, player count and start positions. You can [send them to friends](#maps) too.
- **Online:** the same encrypted server as Zero Hour (see [Play online](#play-online)). Players meet in the launcher's own lobby, pick sides and colours, and the host starts the game. Everyone needs the same Rallypoint version.
- **Graphics:** *Settings → Graphics* has the scaling filter, glow, dark corners, a colour look, interface size, map zoom, wheel zoom and sharper vehicles. Every option is off by default and only changes the picture. 4K and Retina screens are doubled automatically.

<details>
<summary><b>Which game files does it need?</b></summary>

<br>

`ra2.mix`, `ra2md.mix`, `language.mix`, `multimd.mix` and a supported `gamemd.exe`: the one from Steam, the EA app, or a CD patched to 1.001.

</details>

## Mods

1. On the **Mods** page press **Download page** under a mod and download it from its official page.
2. Press **Choose file…** or **Choose folder…**, or drop it on the window. It takes `.zip`, `.7z`, `.rar`, `.tar.gz` and installer `.exe` files.
3. Pick it on the Play page.

![The Mods page, with the mods Rallypoint can install](site/img/launcher-zh-mods.webp)

| Listed mod | How it plays |
|---|---|
| **Shockwave** | On its own, or with Chaos |
| **Shockwave Chaos** | An add-on, played on top of Shockwave |
| **Rise of the Reds** | On its own. The official 1.86 patch is applied once it's installed. |
| **Cold War Crisis** | On its own |

Anything else you add shows up as a tick box on top of the game.

**Why not download in the app?** Mod sites such as ModDB block automated downloads, so you fetch the file and Rallypoint does the installing. A small chore, but it keeps us on the right side of those sites.

<details>
<summary><b>Installers, limits and where mods live</b></summary>

<br>

- **Installers:** Rallypoint unpacks Shockwave's Windows installer itself, on Mac and PC, and never starts the mod's own launcher. Other installers need `innoextract` or 7-Zip (`brew install sevenzip innoextract`, `sudo apt install p7zip-full innoextract unzip`, or [7-Zip](https://www.7-zip.org/)).
- **What can't work:** a patched `generals.exe`, or features that live in a mod's own launcher. Mods without `.big` files aren't installed automatically yet.
- **Safety:** archives are checked before anything is written. Ones that try to escape their folder are refused.
- **Where they live:** the `Mods` folder of Rallypoint's data directory.
  - macOS: `~/Library/Application Support/GeneralsZH/`
  - Windows: `%APPDATA%\GeneralsZH\`
  - Linux: `~/.local/share/GeneralsZH/`

</details>

## Maps

![The Maps page, with a picture of every map](site/img/launcher-zh-maps.webp)

- **Get more:** one-click packs from [GenTool](https://www.gentool.net/download/) (all ranked maps, or the 1v1, 2v2 or 3v3 set), and the [Epic Showdown 707 pack](https://www.moddb.com/mods/cc-epic-showdown-707-mappack), which you download and then choose the file. Any other archive or folder works too.
- **Find one:** search, sort, and filter by pack and player count.
- **Switch them on or off:** big packs arrive switched off so they don't bury your list. Changes apply the next time the game starts.
- **Skirmish:** every map has a **Skirmish** button that sets up the whole match.
- **Send to room:** every map has a **Send** button while you're in a room. Your friends can accept, decline or block, and nothing moves until they accept.

<details>
<summary><b>Everything you can set in a skirmish</b></summary>

<br>

The map opens with its numbered start positions. Switch the game if you like, then set:

- **Each place:** a player (you, Easy, Medium or Brutal AI, or closed), a general read from the game or mod, a team and a start position. Click the map to assign one.
- **Starting money:** $5,000 to $250,000. The game's own setting until you change it.
- **Game speed:** 50% to 200%. Normal until you change it.
- **Stronger AI:** Sharper, Strong or Relentless, for faster building, extra supplies, quicker rebuilds and fiercer attacks.

Then press **Play skirmish**. These only apply to skirmishes. Online games use the host's money and the room's Stronger AI level, and run at the same speed for everyone.

</details>

<details>
<summary><b>Official maps, switched-off maps and sent maps</b></summary>

<br>

- **Official maps** are the ones that come with the game, and they're tagged. Zero Hour shows its own and the original Generals' maps, and a mod shows the ones it ships. They can't be switched off or deleted.
- **Switched-off maps** move to `<app data>/GeneralsZH/MapLibrary`. Nothing is deleted until you delete it.
- **Sent maps** are checked before they're installed. One with the same name as yours is saved beside it, never over it. The server has to be up to date for sending to work.

</details>

## Play online

You need a Rallypoint server for this. If a friend runs one, ask them for its address. If nobody does, [set one up](#run-a-server); it's quicker than it sounds.

1. **Open the Online page** and enter a room name, a room password and the server.
2. **Press Join.** Everyone in the room sees the same setup: the map, the game or mod, starting cash, the superweapon limit and any computer players. Each player picks their own general, team, colour and start. Clicking a free start on the map works too.
3. **Press Host the game or Join the game.** The game opens its LAN lobby with all of that filled in. Everyone accepts, then the host presses Start.

![An online room with two players and a computer player](site/img/launcher-room.webp)

- **Saved rooms:** a room you get into is kept on the Online page, so next time it's one click. Tick *Remember the password* to keep that too.
- **Lock the setup** stops the others changing it until you switch it off or leave. It also locks for everyone while a game is running.
- **Your name** is set on the same page or in *Settings → Game*. It starts as your computer's name.
- **Can't connect?** The page says what it tried and what to check: address, port, firewall (UDP), room password or a full room.
- **While connected,** the bottom-left corner shows ping, players in your room and packet loss. The Online page graphs them with the server's load.

<details>
<summary><b>How it's secured</b></summary>

<br>

- **Encrypted and authenticated:** everything between the launcher and the server (Noise over X25519 and ChaCha20-Poly1305).
- **The server's identity is remembered** the first time you connect. A different server answering later is refused until you say so.
- **To be sure the first time,** run `rallypoint key` on the server and compare its fingerprint with the one on the Online page.
- **Remembered passwords** are stored in Rallypoint's settings file, readable only by you, and never shown again.

</details>

<details>
<summary><b>How everyone stays in sync</b></summary>

<br>

- **Same sums everywhere:** the game only works if every machine does exactly the same sums, so Rallypoint makes a Mac and a PC do the same ones.
- **Checked before you start:** the lobby refuses a player whose game data or maths differs.
- **Checked while you play:** the server compares every player's game and tells everyone if they drift apart, with the frame and who is out of step.
- **Not built yet:** bringing a player back in step mid-game.

</details>

## Debug logs

If a game crashes or goes out of sync:

1. Both players switch on **Settings → Help → Record sync logs**.
2. Play again. The first ten seconds are logged frame by frame, then every 100 frames for the whole game.
3. Each player presses **Create…** beside **Debug logs** on the same page. You see what goes in first; passwords, keys, your Steam name and your user name in paths are left out, and the replay is added only if you tick it.
4. Send the zip. **Compare…** there shows where two games first differed.

*Settings → Help* checks your game files and shows the game's last crash report.

## Updates

- **Rallypoint checks GitHub for a newer release when it starts.** Switch that off in *Settings → Rallypoint*. *Changelog* there shows what changed.
- **Updates are signed.** The app installs one only if its signature matches the key built into the app.
- **Installers** are kept in a private folder, checked again right before they run, and cleaned up on the next start.

## Run a server

To play over the internet, someone has to run a Rallypoint server: a small program that passes the game's traffic between you and your friends. Everyone connects to the same one and meets in a room.

- **It runs on Linux:** a cheap rented VM or a Raspberry Pi.
- **It uses almost nothing:** a few megabytes of memory and a trickle of bandwidth, so the cheapest machine you can rent is plenty.

The fastest way is the Ansible playbook in [`deploy/ansible`](deploy/ansible). It sets up a blank server for you: updates, Docker, a firewall, protection against password guessing, automatic security updates, a login banner and the server itself. It also starts [Watchtower](https://github.com/nicholas-fedor/watchtower), which checks once a day for a newer version and restarts on it, so the server looks after itself.

Already have a Docker machine? Skip to [Doing it by hand](#doing-it-by-hand).

### 1. Rent a small server

- **System:** Debian 13 or Ubuntu 26.04 LTS. Older releases still work.
- **Size:** 1 CPU and 1 GB of memory.
- **Place:** the data centre **closest to your players**. Distance is the biggest part of lag.
- **Sign-in:** add your **SSH key** instead of using a password. Never made one? Run `ssh-keygen` and paste the contents of the `.pub` file it makes.

| Provider | Why you might pick it |
|---|---|
| [Quic Compute](https://www.quic.nz/cloud-compute/) (New Zealand) | The obvious choice if your players are in NZ: a local server means low ping. |
| [Vultr](https://www.vultr.com/) | The $5 a month plan on Debian is all you need, and it has data centres all over the world. |
| [Hetzner Cloud](https://www.hetzner.com/cloud) | Very good value if your players are in Europe or the US. |
| [DigitalOcean](https://www.digitalocean.com/) or [Linode](https://www.linode.com/) | Easy panels and plenty of regions. |
| A Raspberry Pi at home | Works well. Use a Pi 3, 4 or 5 with **64-bit Raspberry Pi OS Lite**. You'll need to forward the UDP port on your router, and your home internet is then part of everyone's game. |

### 2. Run the playbook

**It works on Debian and Ubuntu only,** which includes Raspberry Pi OS. Tested on Debian 12 and 13, and Ubuntu 24.04 and 26.04 LTS. For any other Linux, see [Doing it by hand](#doing-it-by-hand).

SSH in to the fresh server, as root or as a user that can `sudo`, and install Ansible and git. The playbook installs everything else:

```bash
sudo apt update && sudo apt install -y git ansible
```

Then clone the repo and run it:

```bash
git clone https://github.com/michaelmurfy/rallypoint && cd rallypoint/deploy/ansible
ansible-playbook -i localhost, -c local playbook.yml
```

It takes a few minutes and ends by printing the address to type into the app, the server's fingerprint, and its IP addresses. The same details are on the login banner. **Give players the IPv4 address:** the server accepts only IPv4 for now.

It's safe to run again whenever you like, and it takes a few options:

- **Only let some countries in:** add `-e rallypoint_countries=NZ,AU` (two-letter codes, comma separated).
- **A different port:** `-e rallypoint_port=7778`. Players then enter `your-server:7778`.
- **Keep SSH passwords on:** `-e harden_ssh=false`. By default the playbook turns passwords off, but only after checking that a key is installed, so it can't lock you out.

<details>
<summary><b>Not root, or running it from another machine</b></summary>

<br>

- **Not root?** It asks for your **sudo password** (or pass `-K`), and adds you to the `docker` group so `docker` works without sudo after your next login.
- **From another Linux machine over SSH:** copy `inventory.example.ini` to `inventory.ini`, put the server's address in it, and use `ansible-playbook -i inventory.ini playbook.yml`.
- **How it finds the addresses:** it works them out by itself. The public ones come from [icanhazip.com](https://icanhazip.com), IPv4 and IPv6.

</details>

### 3. Connect

1. In the app open **Online** and enter the address the playbook printed.
2. Choose a room name and password, and press **Connect**.
3. Compare the fingerprint on screen with the one the playbook printed. If they match, you're talking to your own server. The app remembers it from then on.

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

**Keep the server's `serials.key` safe** (it lives in Docker's data volume). A new key shows every player a changed identity.

<details>
<summary><b>How the server is locked down</b></summary>

<br>

What the playbook sets up, so you know what you're trusting:

- **Firewall:** everything coming in is blocked except SSH (rate limited) and the game's UDP port.
- **SSH:** keys only, no passwords, root can log in with a key but not a password, three tries per connection, no X11 or agent forwarding, and fail2ban bans addresses that keep guessing.
- **The server itself:** runs as an unprivileged user in a read-only container with every Linux capability dropped, a memory cap and no way to gain privileges. It only carries the game's own traffic, and each player has a packet limit, so a stranger can't use it for anything else.
- **Updates:** security patches install by themselves every night. Kernel patches need a restart; add `-e auto_reboot=true` to let the machine restart itself at 04:00, or reboot when you next log in.
- **Watchtower:** updates the Rallypoint server and itself, and touches nothing else. It is read-only, has no extra privileges, and talks only to Docker on the machine itself. Don't want it? `docker rm -f watchtower`, then use `rallypoint update` yourself.
- **Not done:** the playbook doesn't create a separate admin user, so you still log in as root with your key. To follow a release tag instead of the latest code, use `-e rallypoint_version=v0.5.7`.

</details>

### Doing it by hand

On any Linux machine with Docker (a Pi included), open one **UDP** port (7777 by default) and run:

```bash
git clone https://github.com/michaelmurfy/rallypoint && cd rallypoint
make up
```

`make up` pulls the released image, starts it and waits until it reports healthy. The image works on PCs, ARM servers and Raspberry Pis alike, and uses the host's network so game packets skip Docker's NAT.

| Command | What it does |
|---|---|
| `make config COUNTRIES=NZ` | Create `.env`, optionally limited to countries (`NZ,AU`) |
| `make up` / `down` / `restart` | Start, stop, apply changed settings |
| `make update` | Pull the newest image and country lists, restart |
| `make build` | Build the server from your checkout instead of pulling the release |
| `make logs` / `status` / `key` | Watch it, check it, show the identity fingerprint |

Settings live in `.env`: the port, and `ALLOWED_COUNTRIES` to accept only some countries. The country limit also refuses local-network addresses unless you set `ALLOW_PRIVATE=true`, for LAN-only servers.

<details>
<summary><b>Without Docker</b></summary>

<br>

Each release has `rallypoint-server-<version>-linux-x86_64`, `-linux-aarch64` and `-linux-armv7` downloads. Unpack one and run `rallypoint-server run`. Settings are environment variables (see [`.env.example`](.env.example)).

They run on Raspberry Pi OS Bookworm and newer. Pi Zero and Pi 1 (armv6) aren't covered.

</details>

## Build from source

```bash
git clone --depth 1 https://github.com/michaelmurfy/rallypoint
cd rallypoint
make test                                   # everything, including the engine-patch maths checks
cargo install tauri-cli --version "^2" --locked
cd launcher/src-tauri && cargo tauri build  # needs the engine in launcher/src-tauri/engine/
```

**The engine:** run `sh patches/apply.sh`, then follow `engine/README.md`.

- **macOS:** `cmake --preset apple-arm64-release`, target `z_generals`
- **Windows:** `cmake --preset win32`
- **Linux:** see [Linux packages](#linux-packages)

Releases are built when a `v*` tag is pushed (`make release VERSION=x.y.z`). More for contributors and AI agents in [`agent.md`](agent.md).

### Linux packages

It's a native engine (our own Vulkan renderer, an X11 window, ALSA sound), not Wine or Proton. To build the packages on Debian, Ubuntu, Fedora or Arch:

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

### What's in here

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

- No Intel Mac engine. Sorry, Intel Mac folks.
- Linux is x86_64 only, and there is no Flatpak yet.
- Mods and the Epic Showdown pack are downloaded in your browser, not inside the launcher.
- Game speed can be changed in skirmishes only, not in online games.
- Red Alert 2: Windows and macOS builds are checked by CI and play-tested; report anything odd with the debug logs.
- Not built yet: controlling allies' units, co-op, bringing an out-of-step player back mid-game.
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
