# The old discipline

How programs stayed small and smooth when a whole computer had a few megabytes.
None of it is obsolete. It went out of use because memory got cheap, and the
habits went with it. An app built this way still opens at once, never stalls
and can run all day without growing.

Use this when you design the app, and again when the scale says a reading is
over. Each section names the reading it moves. `../example-viewer/` is a
small program that uses most of these at once: it opens a 1 GB file in a
couple of megabytes.

## 1. Budget first, design second

Have the weight class settled before the first line (`classes.md`). Then split it:
write down what each part of the app may hold while idle and at its busiest.

```
document class: 25 MB at rest, 64 MB peak
  window, controls, fonts      3 MB
  the open document            what is on screen plus an index, not the file
  undo history                 capped at 4 MB
  everything else              0 until it is used
```

A feature that has no line in this table has no memory to spend. This is the
step modern apps skip, and it is why they end up at gigabytes: nobody ever
decided how much was enough.

## 2. Hold what is on screen, not what is on disk

*Moves: memory at rest, peak.*

The file can be any size. The window shows forty lines of it.

- **Lists and tables.** Never create one row object or one control per item.
  Use a virtual list (`LVS_OWNERDATA` and `LVN_GETDISPINFO` on Windows, the
  equivalent in any toolkit): the control asks for the rows it is about to
  draw, and you answer from your data. A million rows cost the same as forty.
- **Text.** Don't load a file into one string and copy it on every edit. Keep
  the original bytes where they are and record the edits (a piece table), or
  keep a gap at the cursor (a gap buffer). Index line starts as offsets.
- **Pictures.** Decode at the size you will draw, not at full size, unless the
  user is editing pixels. For very large images, decode the visible tiles.
- **Trees.** Load a folder's children when it is expanded, and drop them when
  it is collapsed and far from view.

## 3. Stream, don't slurp

*Moves: peak.*

Reading a whole file into memory and then parsing it holds the file twice at
the worst moment. Read in fixed-size chunks and hand each chunk on: parse as
you read, write as you produce. Peak memory then depends on the chunk size
you chose, not on the file the user happened to open.

For files you only read, map them (`CreateFileMapping` and `MapViewOfFile`,
`mmap` elsewhere) and let the system page them in and out. Those pages belong
to the system's file cache, it can drop them the moment memory is short, and
they are not private memory.

## 4. One copy of everything

*Moves: memory at rest, peak.*

Count the copies of the user's data. A common path makes four: the file's
bytes, a converted string, a parsed structure, and a display copy inside a
control. Decide which one is the real one and make the others temporary or
do without them. Converting between text encodings is the usual hidden
second copy.

## 5. Load when first used, not at startup

*Moves: memory at rest, startup.*

Everything one feature needs loads when that feature is first used: a dialog,
a parser, a lookup table, a font, a helper DLL (delay-load it). The first
window should need almost nothing. A settings dialog nobody opened costs zero.

## 6. Give it back

*Moves: kept.*

Closing a document must return memory to where it was before the document
was opened. Open and close a hundred files and the app should weigh what it
did at the start.

- **Free on close, in one go.** Keep everything that belongs to one document
  in one place (an arena, or one owner object) so that closing it frees all of
  it and nothing is forgotten.
- **Cap every cache.** A cache without a size limit is a leak with a good
  excuse. Give each one a limit in bytes and evict the oldest.
- **Cap history.** Undo steps, recent files, logs, clipboard history: each
  needs a maximum. Standard controls keep their own undo buffer; clear it
  when the document closes (`EM_EMPTYUNDOBUFFER` for a text box).
- **Let the pages go.** Freed memory only helps the rest of the machine if
  the allocator returns it. Large blocks usually go straight back; many small
  ones may not. One big allocation per document is returned more reliably
  than a million little ones.

The scale measures this directly: memory after the task, minus memory before
it. Don't trim the working set to make the number look good. That only moves
the pages to disk, and they come back the moment the app is touched.

## 7. Never freeze

*Moves: freeze.*

The thread that owns the window must always be able to answer within a blink.
A program that is working is fine. A window that does not respond is broken,
even if it finishes a second later.

- **Slice long work.** Do a few milliseconds of it, then go back to the
  message loop and continue when the queue is empty: handle everything that
  is waiting (`PeekMessage`), do one slice, repeat. Loading a large file
  becomes many small steps with the window alive between them. Don't drive
  the slices by posting yourself a message for each one: posted messages
  are handed out before keyboard, mouse and paint messages, so a stream of
  them starves the input they were meant to leave room for.
- **Or use a worker thread** for work that can't be sliced, and post results
  back to the window. Keep one worker and a queue, not a thread per job.
- **Never wait in the window procedure** on a disk, a network or another
  process.
- **Show first, fill in after.** Put the window and the first screen of
  content up at once, then load the rest.

The scale asks the window a question that needs no work, many times a second,
and reports the longest wait for an answer.

## 8. Small data

*Moves: memory at rest, peak.*

When the app holds many of something, the size of one item is the budget.

- Fixed-size records in one array, not an allocation per item. Every separate
  allocation carries bookkeeping and scatters memory.
- 32-bit indexes into that array instead of 64-bit pointers.
- Pack flags into bits and small ranges into small integers.
- Store each distinct string once and refer to it by number.

Do this where a measurement shows many items, not everywhere.

## 9. Idle is idle

*Moves: idle CPU.*

Sleep in the message loop and let the system wake you. No polling, no
animation timer that runs while nothing moves, no "check every second". Start
a timer when there is something to wait for and stop it when it has fired.

## 10. Decide what happens at the limit

Every design has an input too big for it. Decide what the app does there
before a user finds out: open it read-only in a streaming view, load the
first part and say so, or refuse with a clear message. Falling over, or
quietly taking two gigabytes, is not one of the options.

## How the readings map to the techniques

| Over on | Look at |
|---|---|
| memory at rest | 2, 4, 5, 8 |
| peak | 2, 3, 4 |
| kept | 6 |
| freeze | 7 |
| startup | 5, 7 (show first) |
| idle CPU | 9 |
| file | `diet.md` |
