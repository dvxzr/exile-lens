# Command line

Exile Lens is a window application, but it also has a few commands and a set of flags that open
a given screen and save a picture of the window. The flags are what the project uses to check
its own interface.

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
