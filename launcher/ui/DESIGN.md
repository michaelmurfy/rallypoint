# Rallypoint launcher: design contract

Every page and the setup wizard use these tokens from `style.css`. Add a token here before using a new value.

## Direction

A game launcher for a military RTS: dark by default, with a light theme when the system asks. **Quiet chrome, the game's own pictures.** The colour and the drama come from the player's files: the title screen across the top of Play, the portraits of the generals, the loading screens of the countries, the maps. Nothing of it is shipped or saved, and every page works without it. Everything around it is flat: warm near-black grounds (navy for Red Alert 2), one signal red for the action, the icon's gold as the second brand colour. No glows, no gradients on surfaces, no coloured shadows. The one fade is the mask that lets a picture run out into the ground. The rank chevron from the icon appears once, as the setup wizard's step marker.

It uses the platform's own UI font on purpose (a desktop app should look native). Hierarchy comes from size and colour, not weight: 40px on the hero (32px in a narrow window), 24px page titles, 16px sections, 14px body; 400 and 500, with 600 for headings and nothing heavier.

## Color roles

| Token | Dark | Light | Job |
|---|---|---|---|
| `--bg` | `#130d0d` | `#f5f1f0` | page ground (dominant) |
| `--surface` | `#1b1313` | `#ffffff` | sidebar, panels, the wizard |
| `--surface-2` | `#2a1f1f` | `#ece4e2` | controls, selected nav, chips |
| `--line` / `--line-strong` | text at 9% / 20% | 12% / 28% | hairlines / a control's edge under the pointer |
| `--text` / `--muted` | `#f4eeec` / `#b5a4a1` | `#261716` / `#6a5452` | body and secondary text (AA or better on every surface) |
| `--accent` | `#c9302c` | `#b3231f` | the primary action, the live wizard step, the switch when on; `--accent-ink` is its text |
| `--rose` | `#ec938c` | `#a3322f` | secondary: links |
| `--gold` | `#e0b04a` | `#8a5a00` | the brand line and the rule under the current game. Not for actions or state |
| `--c-play` `--c-mods` `--c-maps` `--c-online` `--c-music` `--c-settings` | coral, amber, green, blue, teal, steel | darker | one hue per section, on the current nav icon, the live tab and the empty state only. `main[data-page]` exposes it as `--page` |
| `--ok-ink` `--warn-ink` `--bad-ink` | green, gold, light coral | darker | state text and dots only |

State colors stay off the red scale on purpose, so "installed", "waiting" and "failed" are not confused with the theme.

## Shape and depth

- Radii by role: fields and buttons 8px, panels 12px, floating dialogs 16px.
- Panels have a hairline border and no shadow. Shadows are for things that float: dialogs and toasts.
- The ground is flat. The backdrop picture lies on it, never under a card's text.
- No colored side stripes, no glass.
- **Spacing** is on a 4px scale: 16 between cards, 20 inside them, 12 above and below a setting row. An empty status line takes no room.

## Components

- **Status**: a dot and text (`.status`) for ambient state in the sidebar. A capsule (`.pill`) only for the state of one thing, such as a mod being installed, waiting for its download, or needing another mod.
- **Buttons**: one `primary` per view. Labels name the action ("Use these game files", "Install this file", "Send code"), not "Next" or "Submit".
- **Dialogs** (`openDialog(dialogBox(cls, head, body, foot))`): the one shell for anything over the page. It names itself by its first heading, traps Tab, closes on Escape or the backdrop (a question with `dismiss: "answer"` only on Escape, the wizard on neither), starts on the primary button and hands the focus back.
- **Feedback**: it appears where the action happened. A button's result goes in `liveStatus()` right beside it (spinner while working, then the answer; good news clears itself, errors stay). Page-wide actions use `say()`, which writes to the line under the page title. Toasts are only the fallback inside the setup wizard.
- **Lists**: map packs and similar rows are separated by hairlines, not boxed in cards.
- **Filterable lists** (`mapList()`, both games): filters sit above the list (a `.searchbox` with its icon and clear button, a menu, a segmented control, then chips). The list is one bordered box: its `.listhead` has the result count and Clear filters on the left and a compact labelled sort on the right, its `.listfoot` the bulk actions, and the empty state (`.listempty`) sits inside it with a way out. A count inside a chip is a small badge, never bare digits next to the label.
- **Things that cannot be undone** (`armed(button, text, action)`): the button itself asks for a second click within four seconds. No dialog.
- **Backdrop** (`backdrop()`, both games): a picture from the game across the top of the page, on Play and on Online outside a room. It belongs to the page, not to a card, and fades out to the left and downwards; `--fade` and `--clear` say how much of it is left behind the text. Text on it needs 4.5 to 1 (3 to 1 for the title) at every width in both schemes: measure it against the real pictures. In the light scheme it is a dark band, because the pictures are dark. No picture: the plain ground, and a shorter one.
- **Play** (`hero()`, both games): over the backdrop, the game's name, Play (the game's own menu), the game picker when there is a mod to pick, and one line with the screen it starts on, with Change. Below it `skirmishCard()`: Play and Start skirmish are the only two ways to start something.
- **Side picker** (`sidePicker()`, both games): the general or country you play in a skirmish, as a row of faces (a radio group, so arrow keys work), with the big portrait, the name and what they are good at. Random comes first and is the default. The names, texts and pictures are the game's or the mod's. A side without a picture gets its initials. The choice is remembered, and it is the one the skirmish dialog starts with.
- **Faces** (`withFace()`): the same portrait, small, beside any menu that picks a general: the skirmish dialog and the lobby. Red Alert 2 has its flags there.
- **Map gallery**: maps are pictures first, a list second (Pictures and List in the list head, remembered). A picture is read only when its tile comes into view. A map that is switched off is dimmed.
- **Starting screen** (`busyOverlay(text, art)`): the picture fills the window while the game starts, with the name and one line of status.
- **Copy**: sentence case, no arrow glyphs, no filler adjectives.
- **Motion**: 120-240ms ease-out, no overshoot, nothing under `prefers-reduced-motion: reduce`. Pages rise in once with a 30ms stagger, wizard steps slide in, toasts fade out, the waiting dot pulses. Only elements built once per visit animate: anything that re-renders while you watch it (the mod list, sidebar status) must not, or it replays on every refresh.
- **Online** is one page: the form to join a room, or the room itself (lobby, maps, and a Connection card that opens when something is wrong). There is no page that comes and goes.
- **Settings** is one page with the same four tabs for both games (`tabbed()`): Game, Graphics, Help, Rallypoint. Each setting lives in one place; other pages link to it with `openSettings(tab)`. Arrow keys move between tabs, and the last one is remembered while the launcher is open.
- **Setting rows** (`setting()` inside a `.settings` wrapper): the name and one sentence on the left, one control on the right, hairlines between. Every on/off or pick-one option uses this, on any page. A row whose effect depends on another one that is off is dimmed and says what it needs.
- **Choice tiles** (`.choice`, a radio group): for a choice between two or three things that each deserve a sentence, such as the renderer. Not for plain lists of values, which stay a `select` or a segmented control.
- **Grouped options**: more than about eight related options are grouped by what they change (Picture, Light and glow, ...), in two columns, with a preset as a segmented control above them.
- **Music** (`music.js`): a nav item above Settings on both games. The page is one player card (a visualiser stage with Bars, Scope and Radar, the title with its album, a seek line, the controls) over the track list grouped by album. The visualisers draw in `--c-music` only. While a track is loaded, a now-playing card sits at the foot of the sidebar above the status box, built like it (bars, title, album, play, next, the position as a hairline along its bottom edge); below 760px only its play button stays.
- **Brand block** (`.brand`): the icon at 36px, the name, and "Command & Conquer" in gold under it. Below 760px only the icon stays.
- **Sidebar foot**: only what needs saying. Missing game files, the room you are in with its ping, and the version.
- **Mod tile** (`.modtile`): the mod's own title picture once it is installed and has one. Otherwise two letters, on one of six colours picked from the mod's name (`modHue`), so a mod keeps its colour: a tint before it is installed, solid after. The Mods page lists what is installed first, then what can be installed.
- **Mods**: one list for what is installed, one for what can be. The two steps are in order on the right (Download page, then Choose file); the relation to another mod is a pill only for add-ons, and a warning line only when the base is missing; how to install, and choosing a folder instead, are behind "How to install".

## Rules for new pages

1. Use the tokens above; do not introduce hex values in `app.js`.
2. Build DOM with `h()`; no `innerHTML` and no inline `style` (the CSP forbids it).
3. Check changes in the browser preview (`scripts/ui-preview/`) in both color schemes.
4. If the icon palette changes, regenerate it with `scripts/make_icons.py` and update this file.

## Red Alert 2 mode

- **Same product, its own palette.** RA2 pages use the same components, type scale and section hues. `data-game="ra2"` on `<html>` swaps the ground and the action colour: navy grounds and a cobalt action instead of warm black and signal red, gold kept as the brand colour. Both schemes have values (`:root[data-game="ra2"]` in `style.css`). Faction colours stay in the player swatches.
- **Game switch** (`.gameswitch`): two games, so a two-part control under the brand, always in view at every width (`ZH` / `RA2` below 760px). The pressed part has the gold rule. Ctrl or Command with 1 or 2 switches from anywhere. No menu, no extra column: with two games either would be wasted space. The choice is saved (`set_game`).
- **First run** asks which game the setup is for (`wizardGamePick`) and the Ready step offers the other game's setup.
- **Play**: the same backdrop, hero and skirmish card, with the title screen and the countries' loading screens. Your country is picked there and nowhere else.
- **Match rules** (`ra2Rules()`, one component for the skirmish, the host and the guest): credits, speed and crates as a row of fields, then Superweapons and Allies as two switches (`.rulesw`). A guest sees the same grid with the host's values as text. No Stronger AI and no AI repairs: RA2 games start with the computer at normal strength, repairing its buildings as the game does.
- **Lobby**: for a guest who is not ready, Ready up is the primary button.
- **Maps**: one card. The community packs are a line under its title and a button beside Look again, not a card of their own. Rows put the name first; the player count and size are muted.
- **Empty states** (`emptyState()`): an icon in the page hue, what is missing, one way forward. Loading uses `.skeleton` blocks, errors a `.callout` with Try again.
- **Seat tables** (`.skgrid.ra2`, `.lobby`): the Generals skirmish rows with Side and Colour columns (and Status in the lobby). The swatch is the player's RA2 colour mapped to the nearest place colour (`RA2_PC`); a hollow ring means "any colour". Other players' seats are text, never disabled selects.
