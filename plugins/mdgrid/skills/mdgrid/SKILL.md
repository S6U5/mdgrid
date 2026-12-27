---
name: mdgrid
description: Read, create and change Markdown notes as rows of a table with the mdgrid CLI — tasks, bookmarks, reading lists, any folder of notes with YAML front matter (an Obsidian vault, a .base view, a folder with a `.mdgrid/workspace.toml` marker). Use it whenever the user mentions mdgrid, or asks to list, count, filter, add or update notes or tasks kept as Markdown files, instead of reading and editing the .md files yourself — "list my tasks that are todo or doing", "add a task to buy milk due Friday", "mark these as done", "which notes have tag X", "export these notes to CSV", 「タスクを追加して」「todo のタスクを一覧にして」「これを完了にして」「mdgrid で見て」. Also for a file of note properties to hand to another AI or a spreadsheet.
---

# mdgrid

mdgrid reads the front matter of Markdown notes as a table: one row per note, one column per key. It also opens Obsidian Bases `.base` files and their views, and works without Obsidian running. Use its CLI instead of reading and editing the Markdown files yourself:

- One command filters and sorts every note in a folder, so you do not open hundreds of files to answer "what is due this week".
- The folder's own rules apply: column types, allowed values, required columns, follow-up values (marking a task done can fill in its done date), and for a new note its folder, the head of its name, the values filled in and the body template. Notes you make look like the ones the user makes on the screen.
- Writes are safe: only the changed values are written, a note that changed after you read it is refused, and if the user has limited which columns AI may write, the other changes become proposals for them to review. Nothing changes unless you pass `--new-note`, `--apply ... --propose` or `--apply ... --yes`.

Check that it is installed with `mdgrid --version`. If it is missing, tell the user it can be installed from https://github.com/S6U5/mdgrid (do not install it without asking).

## Export a table

```text
mdgrid <folder | .base | .md> ... --print [--format csv|tsv|json|md] [--with-path]
       [--view <name>] [--filter <expression>]... [--sort <column>[:desc]]...
```

- `--print` writes the table to standard output and exits; nothing on screen, no notes changed. Redirect it to a file with `>`.
- `--format`: `csv` (default) for spreadsheets, `md` for a Markdown table to read or paste into a chat, `json` for scripts (a list of objects), `tsv` for tab-separated.
- `--with-path` adds a first column `path` with each note's path. Add it whenever the result may be edited and applied back, or when the reader needs to open the notes. In `csv` and `json` it also adds a last column `_rev`, a short mark of each note's values at export time, which `--apply` uses to notice notes that changed after the export.
- `--filter` keeps rows where the expression is true. Repeat it to require all of them.
- `--sort column` sorts ascending, `column:desc` descending. Repeat it for tie-breakers.
- With a `.base`, `--view <name>` picks the view (its filters, columns and sort apply; `--filter` narrows it further). Without `--view`, the first view is used.
- A table can open on a view that hides some rows (a task table often opens on its open tasks, so a task you just marked done drops out). If a row seems to be missing, look at another view with `--view <name>`: a name that does not exist fails with one line that lists the views. `--with-path` shows which note each row is.
- In a folder with a marker `.mdgrid/workspace.toml` that lists several tables, `--table <name>` picks the table (the `name` of a `[[table]]`) for `--print`, `--count`, `--check` and `--new-note` alike; without it, the marker's `open` table is used. An unknown name fails with one line that lists the table names.
- Paths are folders (all notes below them), `.base` files, or single `.md` files. Several folders can be given. Don't mix a single `.md` file with folders: the other folders are then dropped from the output.
- Write output files outside the folder you are reading (or name them so they are not notes you scan), so the export doesn't become a note in the next run.

Examples (in a folder `tasks/` whose notes have `status`, `due` and `priority`):

```sh
# Tasks that are todo or doing, as a Markdown table with paths
mdgrid tasks --print --format md --with-path --filter 'status == "todo" || status == "doing"' > active.md

# Everything except done tasks, highest priority first, as CSV
mdgrid tasks --print --filter 'status != "done"' --sort priority:desc > open.csv

# Tasks due within the next 7 days, soonest first, as JSON
mdgrid tasks --print --format json --with-path --filter 'due <= today() + "7d"' --sort due > due-soon.json

# A view of an Obsidian .base file
mdgrid tasks.base --view Open --print --format md > open-view.md
```

Put the expression in single quotes so the shell keeps the double quotes inside it.

## Expressions

`--filter` takes the same expressions as Obsidian Bases filters:

- A front matter key by name: `status`, or `note["key with spaces"]`. A missing key is `null`.
- Comparisons and logic: `==` `!=` `<` `<=` `>` `>=` `&&` `||` `!`, parentheses.
- Strings in quotes: `status == "doing"`. Dates written `YYYY-MM-DD` compare as dates: `due < "2026-11-01"`, `due <= today() + "7d"`, `due >= today() - "2 weeks"`.
- Lists and strings: `tags.contains("work")`, `title.lower().contains("draft")`, `tags.isEmpty()`, `!status.isEmpty()`.
- Files: `file.inFolder("projects")`, `file.hasTag("urgent")`, `file.hasProperty("due")`, `file.basename == "todo-list"` (`file.name` includes `.md`), `file.mtime > now() - "1d"`.

The full list of operators, functions and methods is in https://github.com/S6U5/mdgrid/blob/main/docs/obsidian-bases.md. If an expression cannot be read, mdgrid prints the reason on one line and exits with code 2; fix the expression rather than falling back to parsing files yourself.

Find the available keys first when you don't know them: `mdgrid <folder> --print --format md` shows every key as a column (pipe it through `head` for large folders).

## Write values back

To change front matter values in bulk, export with `--with-path`, edit the file, then apply it. `--apply` reads CSV or JSON in the `--print --with-path` form and changes only the cells that differ.

```sh
# 1. Export the rows to change, with paths
mdgrid tasks --print --with-path --filter 'status == "doing"' > doing.csv

# 2. Edit doing.csv (here: mark them done)
sed 's/,doing,/,done,/' doing.csv > done.csv

# 3. Show the diff; nothing is written yet
mdgrid tasks --apply done.csv
```

Edit the file any way you like (by hand, a script); keep the `path` and `_rev` columns and the header, and don't rely on fixed column positions, which follow the keys of the notes (the `sed` above only works because `status` is the column after `path` here). Run `--apply` from the same directory and with the same folder or `.base` as the export, because the paths are relative to them. Step 3 prints a unified diff of the notes and writes nothing.

To make the change yourself, apply it with `--propose` and give the reason in one line:

```sh
# 4. Write the columns the ledger lets AI write (all by default); the rest, if any, become a proposal
mdgrid tasks --apply done.csv --propose "Mark the tasks in progress as done"
```

`--propose` writes the columns the ledger's `ai.write` setting allows (by default all of them), through the same safe path as a save in mdgrid. When the user has limited `ai.write` to some columns, every other changed cell is not written: it goes into a proposal file in the ledger's `.mdgrid/proposals/`, and a person reviews the diff and takes or discards it in mdgrid with **Show AI proposals** (the command palette, or the count in the bottom band). When you apply a change, the ledger's follow-up rules (`[rules.<column>.then]`, for example "setting status to done fills in the done date") run as they do on the screen and show up in the diff, so change only the column you mean and do not fill in such dates yourself. The command prints how many cells it wrote and proposed and the proposal file. Tell the user what was written and that the rest is waiting as a proposal.

A request to change values ("mark this as done", "set the due date") is a request for `--propose`, not for `--yes`: `--propose` is the way you write. Use `--yes` only when the user asks you, in those words, to write everything directly or to skip proposals: show them the diff from step 3 first and wait for their approval, then run the same command with `--yes` (`mdgrid tasks --apply done.csv --yes`). Never add `--yes` on your own. Either way, mdgrid writes only the changed values and leaves the rest of each note byte for byte as it was.

If someone (a person, a sync tool, another agent) changed a note after your export, `--apply` writes nothing, exits with code 2 and names the note: the row's `_rev` no longer matches, and writing your file would put the old values back over their change. Do not retry with `--yes`. Export it again, redo the same edit on the fresh export, and apply that (with `--propose` as before). Do not delete or invent `_rev` values to get past this.

## Change a note's body

To change the text below a note's front matter (a log, a notes section), do not edit the `.md` file yourself: give mdgrid a JSON list of edits on standard input with `--edit-body - --propose "<reason>"`. Each edit names the note by `path` (and `_rev` from a `--with-path` export, so a note that changed since is refused) and either replaces one exact text or adds lines at the end of the body or of the section under a heading:

```json
[{"path": "tasks/buy-milk.md", "_rev": "…", "replace": "old text", "with": "new text"},
 {"path": "tasks/buy-milk.md", "append": "- 2026-12-21 called the shop", "under": "## Log"}]
```

The replaced text must appear exactly once in the body; the whole body is never overwritten, and the front matter is never touched (change values with `--apply`). If any edit cannot be applied, nothing is written. Without `--propose` or `--yes` it only prints the diff. When the ledger's `ai.write` does not include `"_body"` (the default `["*"]` does), nothing is written: tell the user. `--check --template` lists notes whose body is missing headings of the table's body template or has them out of order.

## Create a note

To add a row (a task, a bookmark), create a note with `--new-note`. It uses the folder's new-note settings, so pass only the name and the values you want to set:

```sh
# The rules of the table: column types, allowed values and what a new note gets
mdgrid tasks --print-config --resolved > rules.toml

# Create tasks/Buy milk.md (or wherever the settings say) and print its path
mdgrid tasks --new-note "Buy milk" --set status=todo --set due=2026-12-20
```

- Read the rules first when you do not know the table. In the output, `[types]` gives the column types (write dates as `YYYY-MM-DD`), `[rules.<column>] values` the only values a column takes, and `[new_note]` what a new note gets: `folder`, `name` (a head such as today's date; with `name_head = "hide"` mdgrid adds it, so pass the name without it), `[new_note.set]` (values filled in for you, so set them only to override) and `required` (columns you must pass with `--set`).
- `--set <column>=<value>` can be repeated; separate the items of a list column with commas (`--set tags=home,shop`).
- It prints the path of the new note and never overwrites: if the name is taken, nothing is created and it says so. A value that does not fit the column type, or a missing required column, also creates nothing and says which column.
- A value outside a column's allowed values is still written. Run `mdgrid tasks --check` afterwards; it lists such values (`path:line: column: reason`), and you fix them. A note whose front matter cannot be read (broken YAML, for example) is listed as `path: _frontmatter: reason`.

## Repeat rules

A column of type `recurrence` (in `[types]` of the rules) holds a repeat rule on one line. Write it in English or in Japanese; both read the same, and mdgrid keeps the value as you wrote it:

| Rule | English | Japanese |
|---|---|---|
| every day | `daily` | `毎日` |
| those weekdays | `weekly mon thu` | `毎週 月 木` |
| Monday to Friday | `weekdays` | `平日` |
| those days of the month | `monthly 1 15`, `monthly last` | `毎月 1日 15日`, `毎月 末日` |
| a weekday's place in the month | `monthly 2nd tue`, `monthly last fri` | `毎月 第2火曜`, `毎月 最終金曜` |
| the first or last weekday of the month | `monthly 1st weekday`, `monthly last weekday` | `毎月 第1平日`, `毎月 最終平日` |
| chosen months | `yearly jun sep dec 15`, `yearly mar last fri` | `毎年 6月 9月 12月 15日`, `毎年 3月 最終金曜` |
| every N days, weeks, months or years | `every 3d`, `every 2w fri`, `every 3m 15`, `every 2y` | `3日ごと`, `2週ごと 金`, `3ヶ月ごと 15日`, `2年ごと` |
| every 2 or 3 months | `every 2m`, `quarterly` | `隔月`, `四半期ごと` |

The `every` forms count from the date in the `start` column, and a date in the `end` column stops the runs after it. A rule that can't be read is refused with the column, the value and examples, and a rule you write comes back with its next three dates.

```text
# CLI: create a routine with a rule, or change the rule of an existing one
mdgrid routines --new-note "Team meeting" --set repeat="monthly 2nd tue"
mdgrid routines --apply edited.csv --propose "Move the review to the last Friday"
```

With MCP, pass the rule as a value: `create` with `{"name": "Team meeting", "values": {"repeat": "monthly 2nd tue"}}`, or `update` with `{"changes": [{"path": "...", "_rev": "...", "repeat": "every 3m 15"}]}`. `describe` lists the columns of type `recurrence` and these forms. Use whichever the user prefers.

Not handled, so don't try to write them: moving a run to the business day before or after a weekend or holiday, the Nth business day, counting from the day a task was finished, ending after N runs (write the last date in `end`), two rules in one value (make two routines), and times of day.

## Handing results to another AI or a person

For a chat assistant or a person, `--format md` gives a readable table; attach the file or paste it. For a spreadsheet use `csv`. Keep `--with-path` if they should be able to find the notes, and drop it to share less.
