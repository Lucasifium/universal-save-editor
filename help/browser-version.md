# Browser version

The [browser version](https://universalsaveeditor.com/app/) is the same editor compiled to WebAssembly. It runs inside the page on your own computer, and the save is never uploaded. Saving downloads the edited file.

## Saving in place

In Chrome and Edge, *File > Open to save in place* opens a file so that *Save* writes back to that same file once you allow it in the browser's prompt. If you say no, it downloads the file as usual. Chrome refuses some system folders in that picker, so use *Open* for those.

## Kept originals

Before each in-place save, the file as it is then is kept in the browser's own storage, not in a folder on your disk. It is skipped if it is just what the page saved there last. *Backups > Originals kept in this browser* downloads those copies again. The 10 newest are kept, up to 200 MB in all, and clearing the site's data in the browser removes them.

If the file changed on disk since the page read or wrote it (the game saved, say), nothing is written. The page asks whether to reload the newer file, save anyway (keeping that newer file first) or cancel.

## Offline use

After the first visit the page and the program are kept by the browser, so it also opens with no connection. Chrome and Edge can install it as an app from their menu.

## What it can't do

It can't search your folders (*Find my game's saves*), keep backups the way the app does, or open database saves (SQLite), Flash saves, or saves packed with a compression library that comes with a game, such as those of Palworld, Hogwarts Legacy, Atomic Heart and Deathloop. Japanese, Korean and Chinese names may show as boxes, because the page can't reach system fonts. Files over 512 MB don't open at all, and very large saves may open in the hex view only. Use the downloaded app for those.
