# Exile Lens

A build planner for Path of Exile 2 that explains the numbers: why your damage is what it is,
what a given item would give you, and what you are missing compared to someone else's build.
An open-source alternative to Path of Building: faster and easier to read.

## What works today

- A start screen on the first launch: paste a build code, start a new build, open the example or
  one of your saved builds.
- One menu behind the build name holds everything done with the build as a whole (my builds, new
  build, open a code, level and ascendancy, notes, sharing, all numbers); the search field with
  Ctrl+K finds everything else.
- The Path of Building 2 engine runs inside the app, so the numbers match the original.
- Import and export of PoB2 build codes.
- A build from scratch: pick a class, an ascendancy and a level and start with an empty character.
  Level and ascendancy of an open build can be changed from the overview.
- My builds: a build saved under a name is written to disk after every change and opens again
  the next time you start the app. The list opens with a click on the build name in the header;
  builds can be renamed and deleted. A build that is not saved is marked in the header.
  Before unsaved changes would be lost (another build is opened or the window is closed) the app
  asks whether to save them.
- Overview: class art, damage by type, what holds your damage up and what would raise it,
  equipment laid out like on the character (with flasks, charms, jewels and both weapon sets),
  and a skills table. Clicking a skill makes it the main one.
- "What would strengthen the skill": the app tries every unique item in the game and the nearest
  notable tree nodes on your build and lists the best ones, with the damage gain and the cost of
  the swap. One button equips the item or takes the node with its path. Items are counted with
  average rolls; attribute requirements are not checked.
- Every number of the calculation on its own tab, with a filter.
- Passive tree: pan and zoom, node search, taking a node together with its path. The tooltip shows
  what a node gives before you click: "+37.9% damage per second".
- Attribute nodes: you choose whether new strength, dexterity and intelligence nodes give
  strength, dexterity or intelligence, and the tooltip counts the path with that choice. A right
  click on a taken node shows what each option would change; one button gives the same attribute
  to all of them. Taken attribute nodes are marked with the colour of their choice.
- Items: the slot list, the item card and the contribution of each of its lines. An item pasted
  as text can be tried on to see what it gives and what it takes away, and then equipped.
- Jewels: every taken jewel socket of the tree is an item slot. A jewel can be tried on, equipped
  and crafted like any other item, its contribution is shown line by line, the suggestions try
  unique jewels too, and the comparison carries jewels over together with their sockets. On the
  tree a socket with a jewel is marked, its tooltip names the jewel, and a jewel with a radius
  draws the ring it reaches.
- Skills: every gem group with its gems. Each support gem shows what it gives the skill; every
  support gem that fits the skill is tried on and listed from the most damage down, and one
  button adds it. Gem level and quality can be changed, a gem switched off without removing it,
  skills added and removed, any skill made the main one.
- Damage breakdown: the chain from the skill's base damage to damage per second, with the
  multiplier at every step. Below it, the sources: which item or tree node gives how many percent.
- Comparison: your build on the left, the other one on the right, the stats in the middle. Below,
  the path to the other build: steps ordered by damage gain, and each one can be taken over.
  Comparing does not change your build. Clicking an item opens its card on its own side; the tree
  opens in a window that shows which nodes both builds have, only you have, or only the other has.
- Viewing someone else's build: a code can be opened without replacing your own build. Every tab
  shows the other build; a bar under the header returns to yours or puts both into the comparison.
  Your build comes back exactly as it was.
- Undo: the arrows in the header and Ctrl+Z / Ctrl+Y undo and redo any change to the build: a tree
  node, an equipped item, a part taken from another build, the main skill, a combat condition.
  The tooltip names what will be undone. History keeps 100 steps and starts over when another
  build is opened.
- Search with Ctrl+K: one field finds a screen, an action, a skill, an item, a tree node, a combat
  condition or a calculation number and takes you there. A tree node is brought into view and
  circled. You can search in the chosen language and in English.
- Sharing: a card of the build in one picture (class art, damage, pools, resistances, gear and
  the taken part of the tree) that can be copied to the clipboard or saved to the Pictures
  folder, and the build code in one click.
- Notes: free text kept inside the build code, as in Path of Building. When you look at someone
  else's build you read the author's notes.
- Combat conditions: out of PoB's 571 settings only those relevant to the build are shown. Each
  switch says what it will change, and the strongest ones come first.
- Crafting your own item: a base, up to three prefixes and three suffixes, the tier of each from
  T1 and the position of the value within its range. Every property says what it will give; one
  button fills the item for damage.

Not there yet: importing a character straight from the game account. Path of Building does it
through the game's OAuth API under its own registered application; Exile Lens needs its own
registration with Grinding Gear Games before it can offer the same.

## Languages

The interface is English by default. In the header you can pick Ukrainian, Russian or any language
of the game itself: French, German, Spanish, Portuguese, Japanese, Korean, Thai, Simplified and
Traditional Chinese. The choice is remembered.

The texts live in `crates/app/assets/lang/<code>.txt`. They are generated from one table by
`tools/make_lang.py`: edit the table and run the script. A test checks that every language has
every text.

Texts that come from game data (item and node properties, names of bases, gems, classes and tree
nodes) use the game's official wording. The dictionaries are in `crates/app/assets/gamedata` and
are built by `tools/fetch_gamedata.py` from [RePoE](https://repoe-fork.github.io/poe2). They exist
for nine game languages. There is no open data for Ukrainian and Simplified Chinese, so game texts
stay English there. Setting names on the conditions screen and the internal names of calculation
numbers are English too: those are Path of Building texts, not game texts.

## Where your builds are kept

Saved builds live in the app's data folder (`%APPDATA%\Exile Lens\builds` on Windows), one JSON
file per build with its code inside. Nothing is sent anywhere.

## Item and gem pictures

Path of Building's data has no pictures of items and gems. The app downloads them from
[poe2db.tw](https://poe2db.tw) by the path from the game data and stores them in the app's data
folder (`%APPDATA%\Exile Lens\art` on Windows), so the network is needed only once. Only the
picture path is sent out. The environment variable `EXILE_LENS_NO_ART=1` turns downloading off.
Unique items show their own picture; the few that have none in the data show their base.

## Building

You need Rust, a C compiler and the `make` program: it builds LuaJIT.

```
git clone --recurse-submodules https://github.com/dvxzr/exile-lens
cargo run -p exile-lens
```

If the folder `vendor/PathOfBuilding-PoE2` is empty, fetch it: `git submodule update --init --depth 1`.

On Windows with the `x86_64-pc-windows-gnu` toolchain, `make` is usually called `mingw32-make.exe`.
Put a copy of it named `make.exe` into any folder on `PATH`. It is needed only for the first build
and after `cargo clean`.

## Running

| Command | What it does |
|---|---|
| `exile-lens` | a window with the example build |
| `exile-lens <code or file>` | a window with that build |
| `exile-lens stats <code or file>` | prints the calculation results without a window |
| `exile-lens --screenshot <file.png>` | saves a picture of the window and exits; your saved builds are not read or written unless `--builds-dir` is given |
| `--lang <code>` | language for this run: en, uk, ru, fr, de, es, pt, ja, ko, th, zh-cn, zh-tw |
| `--tree`, `--hover <node>`, `--take <node>` | for a screenshot: open the tree, show a node's tooltip, take a node |
| `--skills`, `--skill-group <number>` | for a screenshot: open the skills, pick a gem group |
| `--damage` | for a screenshot: open the damage breakdown |
| `--view <code or file>`, `--view-back` | for a screenshot: open someone else's build for viewing, return to your own right away |
| `--undo` | for a screenshot: undo the first change to the build, for example after `--take` |
| `--attr-menu <node>` | for a screenshot: open the options of a taken attribute node |
| `--share`, `--share-save` | for a screenshot: open the share window, save the build card (folder from `EXILE_LENS_SHARE_DIR`, by default Pictures) |
| `--notes`, `--notes-text <text>` | for a screenshot: open the notes, write this text into the build first |
| `--replace-demo` | for checks: after the first change ask to open the example, which brings up the unsaved-changes question |
| `--new-build <class:ascendancy:level>`, `--new-build-window`, `--character` | for checks: start an empty build by numbers (for example `10:2:70`), open the new build window, open the character window |
| `--home`, `--menu` | for a screenshot: show the start screen, open the build menu |
| `--builds-dir <folder>`, `--builds`, `--save-as <name>` | for checks: keep saved builds in this folder, open My builds, save the build under a name |
| `--search <query>`, `--search-go` | for a screenshot: open the search with a query, follow the first result |
| `--height <pixels>` | for a screenshot: window height, so a long screen fits in one picture |
| `--conditions`, `--switch <setting>` | for a screenshot: open combat conditions, turn a switch on |
| `--compare <code or file>`, `--take-part <part>` | for a screenshot: open the comparison, take a part of the other build |
| `--compare-slot <slot>`, `--compare-tree` | for a comparison screenshot: open the items of a slot, open the tree window |
| `--craft <base>`, `--craft-fill` | for a screenshot: open item crafting on this base, fill it for damage |
| `--items`, `--slot <slot>`, `--try <text or file>` | for a screenshot: open items, pick a slot, try an item on |

Checks: `cargo test --workspace`. The engine test loads the real Path of Building 2 from `vendor/`.

## How it is built

- `crates/engine`: the bridge to Path of Building. Its Lua code runs in LuaJIT (`mlua`); Rust
  handles startup, build codes and returning results. Slow parts will move to Rust one at a time,
  each checked against the original.
- `crates/app`: the window, on `egui` and `wgpu`. The engine runs in its own thread so the window
  never freezes.

## Licenses

- Exile Lens code: MIT, see `LICENSE`.
- Path of Building 2 is included as a git submodule, MIT license, by the Path of Building Community.
- Fonts Inter and Geologica: SIL Open Font License, texts are in `crates/app/assets/fonts`. The
  files are modified by `tools/make_fonts.py` (tabular digits and a different default weight, a
  smaller character set); the originals are in `tools/fonts`.
- Game data and images belong to Grinding Gear Games. This project is not affiliated with
  Grinding Gear Games.
