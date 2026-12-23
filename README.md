<div align="center">

<img src="docs/icon.png" width="112" alt="Exile Lens icon">

# Exile Lens

**A build planner for Path of Exile 2 that explains the numbers.**

Why your damage is what it is, what a given item would give you,
and what you are missing compared to someone else's build.

[![Release](https://img.shields.io/github/v/release/dvxzr/exile-lens?color=e3d58a&label=release)](https://github.com/dvxzr/exile-lens/releases/latest)
[![CI](https://github.com/dvxzr/exile-lens/actions/workflows/ci.yml/badge.svg)](https://github.com/dvxzr/exile-lens/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-86e0ae)](LICENSE)

[Download](#download) · [Features](#features) · [Screenshots](#screenshots) · [Building](#building-from-source)

<img src="docs/screenshots/overview.png" alt="Overview of a build in Exile Lens">

</div>

Exile Lens is an open-source alternative to Path of Building for Path of Exile 2. The Path of
Building 2 engine runs inside the app, so the numbers match the original and PoB2 build codes
work both ways. What is different is everything around the numbers: each screen answers a
question a player actually has.

## Download

1. Get `exile-lens-<version>-windows-x64.zip` from the [latest release](https://github.com/dvxzr/exile-lens/releases/latest).
2. Unpack it anywhere.
3. Run `exile-lens.exe`.

There is no installer and nothing is written outside the app's own data folder. Keep the `vendor`
folder next to the program: it holds the Path of Building 2 engine and the game data.

Windows may show a SmartScreen warning on the first start because the program is not signed:
choose "More info", then "Run anyway".

Windows 10 or 11, 64-bit. Linux and macOS builds are not published yet; the code builds there
from source.

## Features

**Understand your damage**

- The damage breakdown walks the chain from the skill's base damage to damage per second and
  shows the multiplier at every step, then lists where each multiplier comes from: which item or
  tree node gives how many percent.
- The overview shows what holds your damage up (what you would lose without each item and the
  tree) and what would raise it.
- Every number of the calculation is available on its own tab, with a filter.

**See what a change gives before you make it**

- Hovering a passive node shows what taking it would do: "+37.9% damage per second". Taking a
  node takes its path too.
- Every item shows what it gives your build as a whole and what each of its lines contributes.
  Paste an item copied from the game to try it on, then equip it.
- Craft your own item: a base, prefixes and suffixes, the tier of each and the roll within its
  range. One button fills the item for damage.
- Every support gem that fits a skill is tried on and listed from the most damage down.
- "What would strengthen the skill" tries every unique item in the game and the nearest notable
  nodes on your build and lists the best ones with their cost.
- Combat conditions: out of Path of Building's 571 settings only those relevant to the build are
  shown, each with what it will change.

**Catch up with another build**

- Comparison puts your build on the left, the other one on the right and the stats in between.
- Below is the path to the other build: steps ordered by damage gain, each of which can be taken
  over with one button. Comparing does not change your build until you take something.
- Any build code can be opened just to look at, without replacing your own build.

**Everything else a planner needs**

- Import and export of Path of Building 2 codes; builds from scratch with a class, ascendancy
  and level.
- Passive tree with pan, zoom and search; attribute nodes with a choice of attribute; jewels in
  tree sockets with their radius.
- Equipment laid out like on the character, with flasks, charms, jewels and both weapon sets.
- Skills with gem level, quality and an on/off switch for every gem.
- Saved builds that survive a restart, undo and redo for every change, notes inside the build.
- Search with Ctrl+K: one field finds a screen, an action, a skill, an item, a tree node, a
  combat condition or a calculation number.
- Sharing: a card of the build as one picture, or the build code in one click.

Not there yet: importing a character straight from the game account. That needs the project's
own registration with Grinding Gear Games.

## Screenshots

| Items: what each line gives | Skills: every support tried on |
|---|---|
| ![Items](docs/screenshots/items.png) | ![Skills](docs/screenshots/skills.png) |

| Damage: the chain step by step | Comparison: the path to another build |
|---|---|
| ![Damage](docs/screenshots/damage.png) | ![Comparison](docs/screenshots/compare.png) |

| Passive tree: the gain before the click | Combat conditions: what each switch changes |
|---|---|
| ![Passive tree](docs/screenshots/tree.png) | ![Conditions](docs/screenshots/conditions.png) |

## Languages

English by default. Ukrainian, Russian and every language of the game itself can be picked in
the header: French, German, Spanish, Portuguese, Japanese, Korean, Thai, Simplified and
Traditional Chinese. The choice is remembered.

Texts that come from game data (item and node properties, names of bases, gems, classes and tree
nodes) use the game's official wording, built from [RePoE](https://repoe-fork.github.io/poe2).
There is no open data for Ukrainian and Simplified Chinese, so game texts stay English there.
Setting names on the conditions screen are English too: those are Path of Building texts.

## Privacy

- Saved builds live in the app's data folder (`%APPDATA%\Exile Lens\builds` on Windows), one
  JSON file per build. Nothing is sent anywhere.
- Path of Building's data has no pictures of items and gems, so the app downloads them from
  [poe2db.tw](https://poe2db.tw) and keeps them in `%APPDATA%\Exile Lens\art`. Only the picture
  path is sent out. Set `EXILE_LENS_NO_ART=1` to turn downloading off.

## Building from source

You need Rust, a C compiler and `make` (it builds LuaJIT).

```
git clone --recurse-submodules https://github.com/dvxzr/exile-lens
cd exile-lens
cargo run --release -p exile-lens
```

If the folder `vendor/PathOfBuilding-PoE2` is empty, fetch it with
`git submodule update --init --depth 1`.

On Windows with the `x86_64-pc-windows-gnu` toolchain, `make` is usually called
`mingw32-make.exe`. Put a copy of it named `make.exe` into any folder on `PATH`.

Checks: `cargo test --workspace`. The engine test loads the real Path of Building 2 from
`vendor/`. Command-line flags, including the ones that save a picture of any screen, are listed
in [docs/cli.md](docs/cli.md).

## How it is built

- `crates/engine`: the bridge to Path of Building. Its Lua code runs in LuaJIT through `mlua`;
  Rust handles startup, build codes and returning results.
- `crates/app`: the window, on `egui` and `wgpu`. The engine runs in its own thread, so the
  window never freezes.
- Interface texts are generated from one table by `tools/make_lang.py`; game dictionaries by
  `tools/fetch_gamedata.py`; the release archive by `tools/package.py`.

## Contributing

Issues and pull requests are welcome. Before sending a change, run `cargo fmt`,
`cargo clippy --workspace --all-targets` and `cargo test --workspace`.

## Licenses

- Exile Lens code: MIT, see [LICENSE](LICENSE).
- [Path of Building 2](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2) by the
  Path of Building Community is included as a git submodule and shipped in releases, MIT license.
- Fonts Inter and Geologica: SIL Open Font License, texts are in `crates/app/assets/fonts`. The
  files are modified by `tools/make_fonts.py`; the originals are in `tools/fonts`.
- Game data and images belong to Grinding Gear Games. This project is not affiliated with or
  endorsed by Grinding Gear Games.
