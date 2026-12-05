## Rallypoint 1.1.0

**Multiplayer, set up in the launcher.** Pick the map, the rules and the computer players on a page of its own, and the whole room goes into the same game. Everything from the 1.1.0 betas, plus a few things found on the way.

- **A Multiplayer page.** While you're connected, a page under Online shows the room's setup on top and the map list below. Anyone can set it up: map, mod, starting cash, superweapon limit and computer players. Everyone sees the same thing with a map preview.
- **Your own place.** Everyone picks their own general, team, start and colour. Click a free start on the map to take it, and nobody can pick one that's taken.
- **One click into the game.** Host the game opens the host's game with the room's setup; everyone else presses Join, then Accept in the host's game when ready. The launcher no longer presses anything for you.
- **You can see when it starts.** Once the host's game is open the room says so, the setup stays put, and anyone who turns up later can't join it. It opens again when the host's game closes.
- **The host is in charge.** Only the host can lock the setup. If someone else beat the real host to choosing a map, **Host this game** hands it over.
- **Stronger AI is the room's.** The level is shared by everyone in the room, and the room master can lock it.
- **Linux and Mac play the same game.** Linux silently failed to load the standard skirmish scripts, so every game between Linux and a Mac went out of sync within seconds. Fixed, and chat and beacon text no longer arrive garbled across platforms.
- **No more false desync warnings.** The relay compared a checksum left over from the last game with the new one and called healthy games out of sync.
- **Crash fixes.** Firing from inside a building that had gone, and a checksum check on maps with several scripted players, both crashed the game.
- **Linux LAN addresses.** The LAN lobby and the Options IP box show your real network adapters again, and machines without a GPU get a software Vulkan fallback at setup.
- **Reset Rallypoint.** Settings can take the launcher back to a first run. Your game install and your maps stay.
- **Red Alert 2.** High bridges drive at road speed without dipping into the water, moves reach the other players in network games, and Troubleshooting can download debug logs.
- **Relay security update.** The relay's encryption library had a flaw that let anyone knock a connection over before signing in (RUSTSEC-2026-0626). **Running your own relay? Update it** (`rallypoint update`). The shared Stronger AI lock also needs the new relay.

## Rallypoint 1.0.7

Red Alert 2 skirmish setup now matches the Generals map viewer (full-size map, click a start position, hover previews), Stronger AI levels take extra supplies and rebuild sooner, the spy plane flies a straight corridor, the minimap lost its black speckles, and ships sail to the nearest shore.

## Rallypoint 1.0.6

Softer shadows with the Enhanced renderer on Linux and Windows 64-bit, with a new Cloud shadow strength setting, a higher sun, a Linux debug bundle that is a real zip, and enemy building health on hover in Red Alert 2.
