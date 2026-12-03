## Rallypoint 1.1.0-beta.2

**Set up a multiplayer game from the Online page.** This should have been in beta.1 and was left behind by a slip in how it was merged.

- **Multiplayer card.** While connected, the room master picks the map, computer players (difficulty, general, team, start), starting cash, game speed and mod. Everyone in the room sees the same setup with a map preview, then Start launches the game on the relay.
- **Reuses the map viewer.** Pick a map with **Use for multiplayer**. The last setup is remembered, so a rematch is one click.
- **Missing map?** Guests without it get a warning and the send-a-map flow.
- **Stronger AI is shared.** Anyone in the room can now set the level and it syncs for everyone. The master can tick a lock so only they can change it.
- **Relay update needed for the lock.** An older relay still works, but hides the lock and lets only the master change the level. **Running your own relay? Update it** (`rallypoint update`).

## Rallypoint 1.1.0-beta.1

Fixes a crash when a unit fires from inside a building that has gone, makes Red Alert 2 high bridges drive at road speed without dipping, logs random draws during game setup to chase a Mac and Linux desync, and updates the relay's encryption library for a handshake flaw (RUSTSEC-2026-0626).

## Rallypoint 1.0.7

Red Alert 2 skirmish setup now matches the Generals map viewer (full-size map, click a start position, hover previews), Stronger AI levels take extra supplies and rebuild sooner, the spy plane flies a straight corridor, the minimap lost its black speckles, and ships sail to the nearest shore.
