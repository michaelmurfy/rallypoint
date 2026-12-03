## Rallypoint 1.1.0-beta.1

**A crash fix, smoother Red Alert 2 bridges, and a trace to hunt down a Mac and Linux desync.** A beta: switch on Settings > Updates > Get beta releases to get it.

- **No more crash firing from inside a building.** A unit whose container had gone (sold, destroyed or swapped without letting it out properly) crashed the game the moment it fired. It now fires from where it stands.
- **Red Alert 2: high bridges drive properly.** Units no longer dip into the water and pop back up at each end of a high bridge, and they cross the deck at road speed instead of half speed. This changes play, so everyone in a Red Alert 2 game needs this build.
- **Desync hunting.** Two players with the same game seed sometimes part ways before the first frame. `engine.log` now lists every random draw while a game sets up (`[rng]` lines), so comparing two players' logs shows exactly where they split. If you hit an out-of-sync game, please send the debug logs from both sides (Settings > Multiplayer sync logs > Download debug logs).
- **Relay handshake fix.** The encryption library behind the relay had a flaw that let anyone knock a connection over before signing in (RUSTSEC-2026-0626). Updated, along with a related curve library. **Running your own relay? Update it** (`rallypoint update`).
- **Under the hood.** Dependency updates for the launcher, the relay's container image and the build.

## Rallypoint 1.0.7

Red Alert 2 skirmish setup now matches the Generals map viewer (full-size map, click a start position, hover previews), Stronger AI levels take extra supplies and rebuild sooner, the spy plane flies a straight corridor, the minimap lost its black speckles, and ships sail to the nearest shore.

## Rallypoint 1.0.6

Enhanced renderer shadows are softer on Linux and Windows 64-bit, with a new Cloud shadow strength setting. The Linux debug bundle is a real zip, and Red Alert 2 shows enemy building health on hover.
