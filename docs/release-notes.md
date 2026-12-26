## Rallypoint 1.4.0

The launcher has been rebuilt around the games' own art, with one place for each setting. Red Alert 2 no longer dies on 4K screens, both games look better on big and wide displays, and the relay is harder to disturb.

**A new launcher**
- **Pick your general on Play.** A menu with the generals of the game or mod you are playing, or your country in Red Alert 2. Start skirmish uses your pick. In Zero Hour it was always random before.
- **The games' own title art** runs across Play and Online, and fills the window while a game starts. With a mod selected you see the mod's. All of it is read from your own files.
- **Maps are a gallery.** The old list is one click away.
- **Each setting lives in one place.** Settings has the same four tabs for both games: Game, Graphics, Help and Rallypoint. Screen settings moved there from Play.
- **Online is one page:** join a room, or see the room you are in.
- "Higher camera" on Play is gone, because it quietly overruled Camera distance in Settings. If you had it on, you keep the higher view.
- The command bar picker follows a custom resolution, and right-click works in text fields.

**Red Alert 2**
- **Fixed a crash while loading on tall screens.** On 4K, 5K and MacBook Pro sized displays the game closed during loading. It now starts and plays.
- **4K and Retina screens are doubled automatically**, with crisp pixels, so units and the sidebar are no longer tiny. Menus and loading screens fill the screen's height.
- **Linux: starts without extra packages.** It needed libc++, which our packages neither had nor asked for, so on many systems it did not start.
- **New in Settings > Graphics:** HD vehicles (double or triple detail, off by default, it costs frame rate) and Wheel zoom. Three settings that did nothing are gone.

**Zero Hour, big and wide screens**
- Health bars, rank icons, group numbers and the selection box grow with the screen instead of staying hair thin at 4K.
- Scrolling at 4K is as fast as at 1080p. It was half speed.
- Menu backgrounds keep their shape on ultrawide screens instead of being stretched.
- Linux: the game's mouse cursor is drawn twice as big on high resolution screens.

**Zero Hour, Enhanced renderer**
- Shadows follow the map's own sun and sky light, and ground, buildings and units show the detail of their textures.
- **Cloud shadows look like clouds:** soft with a detailed edge, none at night, and off means off. The big dark patches some players saw with them off were the game's own cloud texture. Windows and Linux only.
- Smoother edges, and bright fires keep their colour.

**Online**
- **A stranger can no longer push you out of a game** with forged or repeated packets, and one player can no longer hold every room or flood the relay.
- A forged reply no longer stops the launcher's connection for good. It warns you and keeps trying the server it knows.
- **If you run a relay, update it.** That is where most of these fixes live. Older launchers keep working with it.

The new launcher and the graphics changes have had little time on real Windows PCs and Macs. If something looks off, **Debug logs** in Settings > Help bundles what a report needs.

## Rallypoint 1.3.1

Linux music no longer jumps or crackles, and radiation, toxin pools and China's mine lights show again with the Enhanced renderer.

## Rallypoint 1.3.0

Red Alert 2 now runs on the original game's own code: Yuri's Revenge, natively on Windows, macOS and Linux, with Play, Maps and Online like Zero Hour, and online matches that stay in sync. Zero Hour plays any official map on any mod, clicks land in big games, and the music list covers every mod.
