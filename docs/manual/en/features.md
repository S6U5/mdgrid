# What mdgrid can do

[日本語](../ja/features.md) · [Contents](index.md)

One screen and a few lines per feature. The how-to is behind each link. [Ways to see your notes](views.md) lists the screens; this page lists what you can do with them.

## By use case

Four starters are built in, and each one is a sample of a way to use mdgrid. The screens below open the sample ledgers made from them (`examples/tasks` and so on).

![The tasks starter](images/starter-tasks.svg)

Tasks. One note per task, with status tabs (Open, Overdue, Doing, Waiting, Done), due date, priority and tags. A new note asks for the start date, the due date, the priority, a URL and tags; the status and the created date are filled in for you. The name of a new note starts with today's date, like `20261118_`, so you can make a task with the same title on another day; the table and the name field hide that date, so you type only the title and the date is added for you. Setting the status to `done` fills the done date (`done_at`) with today. Setting it to `doing` fills the start date (`start`) with today when it is empty, so a task you began without planning a start still gets a bar in the Gantt; a start date you planned stays as it is. Next to the due date, the "Time left" column says how near it is: "in 3 days", "5 days ago". With its `start` and `due` columns, `C` shows it as a Gantt too.

![The tree screen](images/tree.svg)

Bookmarks. One note per bookmark, with its place written as `folder: bar > Dev > Web`; `T` shows them as a folder tree, and `o` on the tree screen opens the URL in your browser. On the tree screen you can also move a bookmark to another folder with `m` and reorder with `K` and `J`; saving writes the new `folder` and `order` values. In the table, `O` does the same. With the mouse, click a URL cell to select it and click it again to open it; a URL cut short with `…` by the column width still opens in full.

![The reading starter](images/starter-reading.svg)

Reading. Books, articles, films and talks, one note each, with the tabs Queue, Now and Done, and columns for kind, author and rating.

![The people starter: relation map](images/starter-people.svg)

People and meetings. Two linked tables, people (role, organization, contact) and meetings (date, attendees, next actions), with `R` for the relation map.

[Create a ledger from a starter](tasks.md#create-a-ledger-from-a-starter)

## Edit values in place

![Pick a value](images/edit-list.svg)

`Enter` on a cell. Text columns offer the values other notes use, and typing narrows them. You can order the choices by name, by how often they are used or by how recently they changed, and keep finished tasks out of the parent choices. Dates get a calendar, tags toggle on and off, checkboxes flip. A value that does not fit the column's type is shown with a `!` and left alone.

[Edit values and save](tasks.md#edit-values-and-save)

## Review the diff and save

![Review the diff, then save](images/save.svg)

Edits are held as pending changes until `Ctrl+S`, which shows a diff per file before writing. Only the lines with changed values are written; other keys, their order, comments and the body stay byte for byte.

[Edit values and save](tasks.md#edit-values-and-save), [Write-back safety](../../safety.md)

## Undo a save

![After undoing a save](images/save-undo.svg)

Spotted a mistake right after saving? Press `u`. Every file that save wrote goes back to its bytes from before the save, and your edits stay in the table as unsaved changes, so you can fix one value and press `Ctrl+S` again, or keep pressing `u` to take the edits back too. `Ctrl+R` writes the saved content again. If your editor or a sync tool wrote one of those files after the save, mdgrid leaves every file as it is and tells you which one changed. Only saves made since you opened the table can be undone.

[Edit values and save](tasks.md#edit-values-and-save)

## Edit many rows at once

![Set one value on many rows](images/bulk-set.svg)

Mark rows with `Space` and set one value on all of them. Tags can be added or removed in bulk the same way, and marked rows can be handed to the next command.

[Edit many rows at once](tasks.md#edit-many-rows-at-once)

## Replace with a regex

![Replace with a regex](images/regex-replace.svg)

Drop a `draft-` prefix, or turn `2025-meeting` into `meeting (2025)`: mark the rows and choose "Replace with a regex" from the palette (`:`) or the action menu (`x`). Type the regex and the replacement (`$1` for a group), and the column changes on the marked rows. Lists such as tags change item by item. Nothing is written until you save, so the `Ctrl+S` diff shows every change first.

[Edit many rows at once](tasks.md#edit-many-rows-at-once)

## Type dates in words

![Type a date in words](images/date-words.svg)

Type `tomorrow`, `next fri`, `eom` or `+2w` in a due date cell and you get that day, without counting on the calendar. As you type, the date it reads as appears next to the field, such as `2026-10-16 (Fri)`, and the calendar moves there, so you can check it before pressing Enter. Japanese words such as `明日` and `来週の金曜` work too, whatever language the screen is in. The same words work when you edit many rows at once and in filter values.

[Type dates in words](tasks.md#type-dates-in-words)

## Find, filter and sort

![Quick filter](images/quick-filter.svg)

`\` narrows the rows as you type, `/` searches, `s` sorts by the column. Keep only the rows with the same value, count a column's values and keep one (`%`), hide the columns you do not need.

When a table has an order of its own, like news newest first, write it once in the workspace marker: views without a `sort`, a table without views, `--print` and the kanban cards all follow it. Sort by status from a heading and each status group stays in that order. The sort window marks those rules "default · marker", and "Back to default" brings the order back.

[Find, filter and sort](tasks.md#find-filter-and-sort), [default sort of a table](../../config.md)

## Go back one filter step

![Go back one filter step](images/filter-back.svg)

Search for "booking", keep only todo with `,`, then only the rows with problems with `E`. Went too far? `Ctrl+O` goes back one step. Even after `Esc` cleared everything, `Ctrl+O` brings back what you had. The message line says how many steps are left.

[Find, filter and sort](tasks.md#find-filter-and-sort)

## Filter with named conditions

![Narrow with a named condition](images/conditions.svg)

Give a name to a condition such as "due within a week" and write it once in the config. One digit key then keeps only the matching rows, `Esc` clears them all at once, and `cond("name")` works in any expression. You can also hide rows you rarely need, such as plans far in the future, in every table. `mdgrid --count` prints how many rows match.

[Filter with named conditions](tasks.md#filter-with-named-conditions)

## Conditions and notices per ledger

![The ledger's condition on 1](images/ledger-conditions.svg)

"Not contacted lately" for a people ledger, "payment due soon" for a money ledger: write the conditions, notices and notifications one ledger needs in its marker, and they travel with the ledger. Digit keys start at 1 with the ledger's conditions, and the task conditions in your config stay out of ledgers that have no due date or owner columns. Put them in a starter's marker and every ledger made from it has them.

[Filter with named conditions](tasks.md#filter-with-named-conditions)

## Notices above the table

![The notice box](images/notices.svg)

Show how many tasks are overdue, or a few lines you wrote yourself, in a small box above the header. Only people who write it in the config see it. Jump from the box straight to the rows, and print the same notices with `mdgrid --notices` for a tmux status line.

[Notices above the table](tasks.md#notices-above-the-table)

## Get notified when a row matches

![Get notified when a row matches](images/notify.svg)

Get an OS or terminal notification when a reminder time or a due date comes. Each row that starts to match a named condition is notified once, and rows that keep matching stay quiet. Register `mdgrid --notify` with your OS scheduler, and notifications arrive while mdgrid is closed too.

[Get notified when a row matches](tasks.md#get-notified-when-a-row-matches)

## Create routine runs

![Create routine runs](images/routine.svg)

Write your recurring work (a weekly review, the invoices at the end of the month) as routine notes with a rule like `weekly mon`, and mdgrid makes the note for each run in another folder: "Weekly review 2026-11-23", linked back to its routine. The open screen shows the names and asks first; `mdgrid --runs` from your OS scheduler makes them while mdgrid is closed. Only the latest run is made, and nothing is overwritten.

[Create routine runs](tasks.md#create-routine-runs)

## Search across the workspace

![Search across the workspace](images/across.svg)

Was that estimate in a task, or in a project note? Instead of opening one table after another, type the word into "Search across the workspace" in the palette. The matching rows from every table in the workspace show up per table, with the column and value that matched, and picking one opens its table with that row selected. The command is there only for people who turn it on in the config.

[Search across the workspace](tasks.md#search-across-the-workspace)

## Create a note

![Create a note](images/new-note.svg)

`a` (or "+ New" at the right end of the view bar) opens a form with the name and one field per column and writes one note. The fields take the same candidates and keys as editing a cell, so a link column such as a quote's source lets you pick from the notes of the linked table. The folder, the file name and the body template come from the workspace marker. It can also start the file name with today's date or a short id (`{uid}`), and put a UUID (`{uuid}`) in the frontmatter. Keep several body templates in a folder and the form lets you pick one.

[Create a note](tasks.md#create-a-note)

## Delete a note and bring it back

![Restore from the trash](images/trash-restore.svg)

Press `u` right after creating a note by mistake and it moves to the trash; `Ctrl+R` brings it back. "Delete the note" does the same for a note that was already there. The file is never erased, so "Restore from the trash" still returns it to its place after you close mdgrid.

[Delete a note and bring it back](tasks.md#delete-a-note-and-bring-it-back)

## Shape a view and save it

![View settings](images/view-settings.svg)

`o` sets the columns, filters, sorting, grouping and display; save it under a name and it becomes a tab. The sections are numbered, so `3` takes you straight to sorting. Choose "Set as default view" and the folder opens on that view next time.

Group by status and the groups come in the order of the column's allowed values (todo, doing, waiting, done), not the alphabet. Give those values a glyph and a name (`icons`, `labels`) and the headings, the kanban lanes, the cells and the detail view all read "○ To do". When you edit, each choice shows the value after its name ("○ To do todo"), so you see what gets written. The notes and `--print` keep `todo`. In a grouped table the rows sit one step in from the group heading, so headings and rows are easy to tell apart; with parent and child rows on, children go one step further in.

Change a column's width by dragging its edge, in the header or in any row, or with `<` and `>`. The note column on the left (the file names) uses `{` and `}`. `=` drops the widths you set by hand and goes back to automatic ones. To fix a width in the ledger itself, say "always give the description more room", write `column_width = { description = 50 }` in the settings. When there are many groups or rows with children, `_` folds them all, and pressing it again unfolds them all.

[Shape a view and save it](tasks.md#shape-a-view-and-save-it), [Column rules](../../config.md#rules), [Column widths](../../config.md#displaycolumn_width)

## Subtotals per group and number formats

![Subtotals in group headings](images/group-totals.svg)

Put summaries on a view grouped by month or by category, and each group heading shows that group's total on its right, lined up with the column. Folded groups keep it, so folding them all leaves a list of spending per month. The summary row under the table stays the grand total. Write `prefix = "¥"` and `thousands = true` under `[format.amount]` and the cells, the total and the subtotals all read `¥98,000`, while the notes and `--print` keep `98000`. To call "Filled 13" "Books 13", add `summary_labels` to the view.

[Number formats](../../config.md#format), [Summaries](../../obsidian-bases.md#summaries)

## See the schedule as a gantt

![The gantt screen](images/gantt.svg)

`C` turns the rows of the current view into bars from the start date to the due date. With parent/child rows and WBS, the numbers and the progress (the fill of the bar) stay the same, and a parent without dates gets the span of its children. `+` and `-` switch between day, week and month; `t` goes to today, and `r` switches the period between this week, this month, the quarter and everything. The bar on the bottom edge of the window (`◀ ▶`, the units, Today and the periods) does the same with a click. To reschedule, select a row and press `H` or `L` to move its bar by one unit, or `<` and `>` to shorten or extend its end. The dates are held as pending changes until you save, like edits in the table, and `u` undoes them. The start and end columns come from the marker, or are inferred from date columns named like `start` and `due`. In a table with `children` in the marker, a child bar that runs past its parent's dates puts a `!` at the end of both rows, and selecting one shows by how many days. With `gantt = "extend"`, stretching the child stretches the parent's end too.

[Gantt in the list of views](views.md#gantt), [Key bindings](../../keys.md)

## Move tasks across a kanban board

![The kanban screen](images/kanban.svg)

`B` shows every status at once: one lane per status, the tasks as cards. Press `L` on a todo card and it moves to doing, with its status rewritten as an unsaved change; `u` takes it back, and `Ctrl+s` shows the diff before anything is written. The lanes follow the allowed values of the status column, so an empty status still has a lane to move into. The moved card stays selected, so pressing the key again sends it further. To work through one lane from the top, use `<` and `>` instead: the selection stays in the lane, on the next card.

Write `children = { key = "parent" }` in the marker's `[[table]]` and every view lists children indented under their parent, joined to it by lines like the `tree` command draws (`├─`, `└─`), with the number of children after the parent's name, like `(2)`. The number stays when you fold the parent, so you can see how many are left without opening it. Select a row and press `c` to open the new-note form with that row as the parent, so you can add children and grandchildren on the spot. On a person, `c` also makes a meeting with that person among the attendees (a quote from a book, a news item from a question work the same way), and brings you back to the row when you are done. When grouping by tags or status splits a parent and its children, the children's group shows a faint copy of the parent above them, so you can still see whose children they are. Move a parent's card to done (or set it in the table) and its unfinished children become done with it; one `u` takes it all back. You can also keep the parent open while children are left (`on_done = "refuse"`), or finish only the parent and be told how many are left (`"keep"`). Add `closed_by = "closed_by"` and the children closed together with their parent carry that mark, so setting the parent back can bring them back too (`on_reopen = "reopen"`) or ask you on the spot (`"ask"`). Children you finished yourself stay finished.

[Kanban in the list of views](views.md#kanban), [Key bindings](../../keys.md)

## Show values on kanban cards

![Values on kanban cards](images/kanban-cards.svg)

When a card shows only a name, you keep going back to the table to see who wrote that book or when that meeting is. Write `card = ["author", "rating"]` in the marker's `kanban` and each card lists the author and the rating under the title, one per line. Dates follow your date format, values with a name in the rules show that name, and links show the name of the note they point to, just as in the table cells. Columns outside the view and computed columns work too, and a column with no value on that row gets no line.

A long title wraps onto a second line in its lane and is cut with `…` if it still does not fit. With cards of different heights, `j` and `k` scroll the lane until the selected card is fully in sight, and `H`, `L` and clicks work the same way.

[Kanban in the configuration](../../config.md), [Kanban in the list of views](views.md#kanban)

## See the numbers in a chart

![The chart screen](images/chart.svg)

`P` turns the rows of the current view into a chart: how many tasks per status, how many due dates per month, how much estimate per owner. `Tab` switches between bar, stacked bar, line, scatter and heatmap, and `x`, `y` and `b` choose the columns. `Enter` on a bar takes you back to the table with only the rows of that value, so you can go from the numbers straight to fixing the rows.

[Chart in the list of views](views.md#chart), [Key bindings](../../keys.md)

## Open a .base file

![Open a .base file](images/base-tabs.svg)

Pass a `.base` file and its table views line up as tabs. Filters, sorting, grouping, summary rows and part of the formulas are read; the `.base` is never written. You can also export the current view to a `.base`, or import a `.base` view.

[Open a .base file](tasks.md#open-a-base-file), [Obsidian Bases support](../../obsidian-bases.md)

## Link tables

![Relation map](images/demo-relmap.svg)

A link such as `project: "[[mdgrid]]"` turns folders into linked tables: pick a target by name, open it, list the notes that point here. Tables that belong together form a workspace, and `R` draws the relation map. Settings choose whether links are written as `[[…]]` or as Markdown links, and whether the path is the name only, relative to the note or from the root; renaming a note brings the links to it along, including those from your other registered tables (or asks each time, or leaves them).

[Link tables with relations](tasks.md#link-tables-with-relations), [Group tables into workspaces](tasks.md#group-tables-into-workspaces)

## Read and gather values from linked notes

![Values gathered from linked notes](images/lookup.svg)

A reading note can show the author of the book it quotes, and a person can show the last day you met, taken from the meetings. A formula reads a value from the note a link points to (`source.asFile().properties.author`), and gathers values from the notes that link here, split by the column they link from: count them, or take the latest date or a total (`file.linkedFrom("attendees")` with `filter`, `map` and `max`). Nothing is written into the notes, so marking a meeting done updates the person's row too. Looked-up values look like the cells they come from: a note by its name, a date in your date format, a value with its name.

[Linked notes in Obsidian Bases support](../../obsidian-bases.md#linked-notes)

## Create a ledger from a starter

![Create a ledger from a starter](images/starter-pick.svg)

Pick "Create a ledger from a starter" from the palette (`:`), or run `--init-workspace --starter <name>`. It writes the marker, templates and samples into an empty folder, so you start with a table already shaped. Your own starters go in the same form. Add `--follow` and the ledger keeps following the starter: edit the starter later and the change shows up, while what you wrote in the ledger's marker stays.

[Create a ledger from a starter](tasks.md#create-a-ledger-from-a-starter)

## Use with other commands

![Pick rows for another command](images/pick.svg)

`--print` writes the table as CSV, TSV, JSON or Markdown; edit the CSV in a spreadsheet and bring it back with `--apply`; `--pick` hands the paths of the chosen notes to the next command; `--new-note` adds one note in the same shape as the form. In a ledger with several tables, add a table's name like `--table News` and every command works on that table; opening the table's folder directly gives that table too. A `.csv` or `.tsv` file opens directly as a ledger. For AI agents there is a skill that teaches these commands (without it, `mdgrid --agent-guide` prints the same guide); an agent writes directly only the columns you let it change and leaves the rest as a proposal, which you review and take with "Show AI proposals". Note bodies can be changed too, with `--edit-body` (`edit_body` over MCP), but only by replacing one exact place or adding lines at the end or under a heading. `--check --template` checks that each body has the headings of the body template in the template's order.

[Use with other commands](tasks.md#use-with-other-commands), [Let AI change values](tasks.md#let-ai-change-values), [Open a CSV or TSV as a ledger](tasks.md#open-a-csv-or-tsv-as-a-ledger)

## Open read-only

![Read-only mode](images/readonly-mode.svg)

With `--readonly`, editing, saving and creating notes are off and nothing is written. Notes that cannot be written safely are read-only even in normal use: their cells show a `#`, and selecting one tells you why.

[When you cannot edit](tasks.md#when-you-cannot-edit), [Write-back safety](../../safety.md)

## Come back after the terminal is restored

![Back on the same table and view](images/resume.svg)

In a Herdr pane, mdgrid reopens the same table and view when the Herdr server restarts, and the sidebar shows the table and view as the pane title. Elsewhere, such as in tmux, `mdgrid --continue` goes back to the last table and view opened in that folder.

[Come back to the same table when the terminal is restored](tasks.md#come-back-to-the-same-table-when-the-terminal-is-restored)

## Save what you see as a session

![Save a session](images/session-save.svg)

Give a name to the filters, sort and columns you built, and `mdgrid -s <name>` opens the table just like that. Only the setup is saved; cell values are read from the notes each time. `mdgrid --sessions` lists the names you saved.

[Save what you see as a session](tasks.md#save-what-you-see-as-a-session)

## Go back to a recent table

![Recent tables](images/recent.svg)

Go back to a table you never registered, in the view you were on. mdgrid remembers the last 20 tables you opened on the screen, newest first. **Recent tables** in the palette lists them with the view, when you last opened each and its folder. Plain `mdgrid` also shows the five newest under "Recent". In the shell, `mdgrid --recent` prints one per line, ready for fzf.

[Go back to a recent table](tasks.md#go-back-to-a-recent-table)

## Switch between favorite workspaces

![Switch workspace](images/switch.svg)

Put the workspaces you go back and forth between, say work and a hobby, in your favorites. From the table, the gantt, the kanban or any other screen, `W` opens the list and one digit takes you there, to the table and view you last had open in that workspace. If you started in a plain folder, **Where you started** at the top of the list takes you back. With the mouse, clicking the workspace name in the header breadcrumb opens the same list. The workspace you are in goes into your favorites from the last line of the list, or with `a`.

[Switch between favorite workspaces](tasks.md#switch-between-favorite-workspaces), [Key bindings](../../keys.md#switch)

## Use it in nine languages

![The screen in French](images/language-fr.svg)

The screen, `--help`, warnings and the `--print-config` descriptions come in English, Japanese, Chinese (Simplified and Traditional), Korean, Spanish, French, German and Brazilian Portuguese. The language follows `LANG` and similar variables, or the `language` setting. Note values, column names and file names are never translated.

[The language setting](../../config.md#language)

## Choose a look

![The sample configuration](images/showcase-table.svg)

Color themes, the shape of chips and checkboxes, row numbers and column lines, the date format: all set in the config, and overridable per workspace, table or view. Compare them in the look catalog and paste the settings.

[Make it look the way you like](appearance.md), [Themes](themes.md), [Look catalog](../../catalog/index.html)

## Pick a theme on screen and choose your own colors

![Custom colors](images/look-custom.svg)

Press `o`, then `8`, for the Look section: pick a theme from the list and Apply shows it at once. Keep it globally and every table uses it, even a ledger whose marker names another theme. Custom, at the end of the list, starts from the current theme and lets you change the accent, the selected row and the other colors one by one, from sample colors or as `#rrggbb`.

[How to choose a theme](themes.md#how-to-choose), [Choose your own colors](themes.md#choose-your-own-colors-custom)

## Keys and the palette

![The command palette](images/palette.svg)

Vim keys and arrow keys both work. `x` lists what you can do on the cell, `:` finds a command by name, `?` lists every key, with the ones you can press now first: select one and press `Enter` to run it without remembering the key. Every key can be rebound.

[Key bindings](../../keys.md)

## See the keys of a window

![Keys on the bottom edge of a window](images/window-keys.svg)

Open the window for tags or the filter window, and its bottom edge lists the keys that work there, like `Enter Check / uncheck` and `Tab OK`. Clicking one does the same thing. Press Enter on each tag you want; the window stays open, so you can check several in a row. When you are done, press Tab or pick `[ OK ]` at the bottom.

[Key bindings](../../keys.md#list_select)

## Keep the keys you know

![Changes to the default keys](images/key-changes.svg)

You don't have to remember keys: the bottom band shows the keys that matter in each mode (leave, confirm, the main action) and `?` for help, and keeps them even on a narrow terminal. Default keys can change between versions, and the first time you open a version where they changed, mdgrid tells you once what changed. Write `base = "0.9"` under `[keys]` in the config and you keep the default keys of 0.9 after updating; actions added later still get their key when it doesn't clash. `:key_changes` shows every change, by version, at any time.

[Key bindings](../../keys.md#key_changes), [`keys.base` in the config](../../config.md#keysbase)

## Edit with vim keys

![Edit with vim keys](images/vim-normal.svg)

Write `vim = true` under `[keys]` in the config, and every input box gets vim's two modes. You start typing as usual; Esc switches to normal mode, where `w` and `b` jump by word and `dw` or `cw` fix a whole word. In the table, `dd` moves a note to the trash, `p` puts the value you copied with `y`, and `.` puts the last value into the next row too.

[Edit with vim keys](tasks.md#edit-with-vim-keys), [Key bindings](../../keys.md#input_normal)

## Stack tables

![Stack tables](images/stack.svg)

Compare two tables, such as tasks and projects, on one screen without switching back and forth. **Stack a table below** in the palette lists the tables of the current workspace and puts the one you pick below the current table. `Ctrl+w` `j` and `k` move between them, and finding, filtering, views and edits act only on the table marked with `▶`. Edits from every table pile up in one set of changes, and `Ctrl+S` shows one diff with a heading per table before it writes. Give an arrangement you like a name and it becomes a page you can open from the drawer or with `mdgrid -w <workspace> --page <name>`.

[Stack tables](tasks.md#stack-tables), [Key bindings](../../keys.md#table)
