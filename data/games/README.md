# Game definitions

A game whose save reads as a plain tree (JSON, Easy Save 3, Unreal GVAS, MessagePack and the
like) can be described in a file here instead of in Rust. Every `*.toml` file in this folder is
embedded when the program is built and becomes one game screen, the same as the tables in
`src/game_ui/simple/`. Adding a game is adding one file; nothing else needs registering.

Definitions are checked after the Rust tables. Values are found by pointer and are left out of
the screen when a save does not have them.

## File format

```toml
name = "Example Game"               # shown as the screen's title; unique
tab = "Hero"                        # the tab label
color = "blue"                      # one of: rose, coral, copper, brass, leaf, jade,
                                    # teal, sky, blue, indigo, violet, orchid; leave out to have one picked
kind = "Easy Save 3 data"           # the kind name the reader gives the save; leave out for plain JSON
markers = ["/Hero/Gold", "/Force/Fire"]   # pointers that must all exist for the save to be this game's
subtitle = "Gold, level, skills and the stash."   # one line on what can be edited, up to about 110 characters
place = "save1.json from AppData\\LocalLow\\Studio\\Example Game."   # the save's file and folder, behind "Where is this file?"
# note = "Load the save once after a new chapter starts."   # only for something the player must know about this save
# plain = ["/Hero/Birth year"]      # years, seeds and other numbers shown without digit groups (1942, not 1,942)
tiles = [                           # the big figures at the top: [caption, pointer]
    ["Gold", "/Hero/Gold"],
]

[[sections]]                        # a panel of labelled values; repeat for more panels
title = "Hero"
rows = [
    ["Gold", "/Hero/Gold"],         # [label, pointer]
    ["Level", "/Hero/Level"],
]

[[lists]]                           # an item list with names (repeat for more lists)
title = "Stash"
path = "/Stash"                     # pointer of the array or object holding the items
shape = "array"                     # array | map | records | ids
id_key = "ItemId"                   # array: the key naming each item
qty_keys = ["Count"]                # array: the count's key, then keys of copies kept equal to it
# empty = ["0"]                     # array: ids that mark an unused slot (fixed-size boxes); not shown
# records: qty_key = "Count"        # an object of records keyed by id
# map: nothing more (an object of name: count)
# ids: an array of text ids, one per thing owned, shown as ticks by name (no max);
#      or an object whose keys are the ids and whose values are counts, of which only the named are shown:
#   free = ["RB01"]                 #   the ids the screen may add or take out (never story items)
#   keep = ["/Worn"]                #   pointers of arrays or slots (what is worn) whose ids stay owned;
#                                   #   "=opened" keeps what the save held when it was opened
names = [                           # [id, name]; ids without a name show as "Item <id>"
    ["Base_Carbon", "Carbon"],
]
# names_from = "Stash"              # instead of names: use the names of an earlier list in this file

[lists.max]                         # optional "Max crafting materials" button for this list
ids = ["Base_Carbon"]               # only these plain materials are raised (never key or story items)
cap = 9999                          # the game's own stack limit
caps = [["Base_Carbon", 500]]       # optional: ids whose cap differs
estimate = false                    # true when no public source states the cap
about = "What the button does, for its hover text."

[[tables]]                          # one row per entry of an array (party members, saved companies)
title = "Party"
path = "/Party"
name = ["/Name"]                    # pointers inside an entry whose text names the row
cols = [["Level", "/Level"]]        # editable columns: [heading, pointer inside the entry]
# only = ["Aria"]                   # optional: only rows with one of these names or ids
#                                   #   ("#2" is the second of rows without a name)
# names = [["id_7", "Aria"]]        # optional: names for rows whose name text is an id
#                                   #   ["#2", "Aria"] names the second row of rows without a name,
#                                   #   ["#", "Level {0}"] all rows with only a number
```

A play time is shown in hours and minutes when its label says what the save counts: "Play time (seconds)", also
minutes, hours, milliseconds, microseconds, ticks (100 nanoseconds) or "frames, 60 a second". The unit isn't shown.
One play time in the rows moves to the top of the screen by itself.

### Values with names

```toml
[[picks]]                           # ids shown as a drop-down of names; repeat for more groups
at = ["/weapon/*", "/party/*/item"] # pointers of the values; `*` stands for any key
names = [["0", "None"], ["3", "Pencil"]]   # [the value as the save keeps it, its name]
```

The values must also be in a section or a table. A value without a name is shown as it is and
stays until something is picked. Leave out things the game can't cope with (test items).

### Pointers

Pointers are JSON pointers into the decoded save (`/a/b/0/c`). Two extra steps help with
shapes that change order between saves: `/@123` selects the array entry whose `_Hash` is 123
(RE Engine saves), and `/=name` selects the entry whose `key` is `name`
(`/=?id=9` the one whose `id` is 9; write a `/` in the value as `~1`; `/=?0=gold/1` is the
second part of the pair that starts with `gold`). `/$` is the last entry of an array. `/+1` after
any of these is the entry behind the one found, for lists that put a name and its number in two
entries (`/=?value~1#text=Gold/+1/value`). `/**/name` finds the
first object at any depth (depth first, in file order) that holds `name` and steps into it, for
saves that keep their parts in lists whose order and nesting change (RE Engine managers);
`/**/?name/other` stops at that object and takes its `other` instead, to reach a field whose
own name also appears elsewhere.

`/$` is the last entry of an array, for saves that add a new state at the end, and `/$?name` the
last one that holds `name` (`/$?a~1b`: `b` inside its `a`), for saves that note only what changed. On an object,
`/=?name=value` stays where it is when the object's `name` holds that value and finds nothing
when it doesn't, so a marker can tell two games with the same layout apart
(`/=?saga_id=saga2/caravans`).

A table's path may hold a `*` step, for rows kept one level further down: `/chests/*/items`
lists the items of every chest, `/wagons/*/chests/*/items` those of every chest in every wagon, and `/journal/*/` the records kept inside every group of
`journal`. `*!player_` leaves out the entries whose key starts with
`player_`, and `*?side=0` keeps only those whose `side` is 0 (`/heroes/*?side=0`).
`/players/*?team=@teams?own=1#id` keeps the players whose `team` is the `id` of an entry of the
top-level list `teams` whose `own` is 1.

A table column's pointer that holds `{row}` starts at the top of the save instead of inside the
row, for saves that keep one list per value (`/Money/{row}` beside `/Level/{row}`).

A dictionary saved as two lists side by side (`keys` and `values`): `/^keys=Gold/values` is the
value whose key is `Gold`, and a table of `values` names its rows with `name = ["/^keys"]`.

### Limits

`../limits.tsv` holds the highest value a game allows for a field, for every screen: one line with
the screen's name, the pointer and the limit, with a tab between them. Add a line only when a
source states the game's own limit. A value that is already higher in a save stays as it is.

### Rules

- Each value is shown once. One that is a tile is left out of the panels, so it needs no row
  of its own.
- The subtitle has no file or folder names: those go in `place`.
- No text here says to close the game: the dialog before a save does, for every game.
- Unknown keys, a pointer that does not start with `/`, or a list without the keys its shape
  needs make the file invalid, and the tests fail.
- Every text in a file (subtitle, place, note, titles, labels, headings, `about`) must be translated in
  `src/i18n/*.txt` (English line, `= translation`, blank line, in all six languages). The
  translation tests list what is missing. Names of games and items stay as they are.
- A "Max crafting materials" list must only hold materials with a researched cap; leave the
  `[lists.max]` table out when the cap cannot be confirmed.
- Check a new game against a real save: it must open on its own screen, read sensibly and write
  back unchanged. Add the save's neutral sample entry to `tests/screen-samples.tsv` when one
  can be shared.

## Moving a Rust screen here

`DUMP_GAMES="Game name|Other game" cargo test --profile tests -p universal_save_editor --lib dump_definitions -- --ignored`
writes `data/games/<name>.toml` for the named Rust screens. Delete the Rust table afterwards
and run the full tests.
