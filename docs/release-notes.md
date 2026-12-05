## Rallypoint 1.1.0-beta.6

**Linux and Mac play the same game again, and the room setup is tidier.**

- **Linux/Mac desync fixed.** Linux silently failed to load the standard skirmish scripts (a wrong-case first folder in the file lookup) and played on with the map's script lists while macOS loaded the real ones, so every cross-platform game went out of sync within seconds. Both sides now load the same file.
- **In-game chat you can read.** Chat and beacon text crossed platforms garbled; it now travels the same way everywhere.
- **Linux LAN addresses.** The LAN lobby and Options IP box listed loopback only on some machines; they now list the real adapters. GPU-less machines get a software Vulkan fallback at setup.
- **Tidier setup.** The multiplayer setup and Online page were tidied, and the setup locks while a match runs.

## Rallypoint 1.1.0-beta.5

**Sync verdicts you can trust, and the lobby waits for everyone.**

- **No more false desyncs.** The relay compared a checksum left over from a previous game against the new game's and wrongly called healthy games out of sync. Each game now starts the comparison fresh.
- **The lobby waits for the room.** The game no longer presses Start or Accept for anyone: the host's setup waits, and guests take their place and press Accept themselves.
- **Your own colour and start.** Everyone picks their own general, team, start position and colour, and computer players get a colour too.
- **Crash fix.** A checksum check passed a player number where a slot number belongs and crashed on maps with several scripted players.
- **Red Alert 2.** Moves to any cell now reach the other players in network games, and Settings > Troubleshooting downloads RA2 debug logs.

## Rallypoint 1.1.0-beta.4

Start put the whole room straight into the same game from the Multiplayer page, anyone could set it up, and the room followed the chosen mod.

## Rallypoint 1.1.0-beta.3

Gave multiplayer its own page under Online (the room's setup on top, the map list below), trimmed help text across the launcher, and added Reset Rallypoint to take the launcher back to a first run.

