## Rallypoint 1.1.2

**Music player fixes.** Three things 1.1.1's player got wrong, now sorted.

- **Linux no longer crashes when a song starts.** Without GStreamer's good plugins the launcher's window gave up and took the whole app with it. Now it **tells you what to install** (`gst-plugins-good` on Arch and CachyOS, `gstreamer1.0-plugins-good` on Debian and Ubuntu, `gstreamer1-plugins-good` on Fedora), and the packages pull it in for you.
- **The song list stays put.** Leave the Music page and come back, and the list is still there.
- **Mute is instant.** Mute and volume used to lag behind by a moment. They now take effect straight away.

## Rallypoint 1.1.1

A music player for both games, playing the soundtrack from your own game files with the real song names, visualisations and a now-playing card in the sidebar. The version number and a Settings row now link to GitHub, and the LAN host's cash list shows the real starting cash.

## Rallypoint 1.1.0

Multiplayer set up in the launcher: a Multiplayer page under Online where the room picks the map, rules and computer players, everyone picks their own general, team, start and colour, and one click opens the host's game. Linux and Mac stay in sync now, false desync warnings are gone, two crashes are fixed, and the relay had a security update (update yours with `rallypoint update`).

