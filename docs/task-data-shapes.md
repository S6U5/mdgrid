# タスクの道具のデータの形の比べ(調べた記録)

新しい台帳やスターターの列と型を決めるときに、AI と人が参照するための表。世の中のタスク・課題の道具が、1件のタスクにどんな項目を、どんな値で持つかを並べ、mdgrid の列と型にどう写すとよいかを書いた。仕様の正本ではない(仕様と食い違ったら仕様が正しい)。繰り返しの決まりは [recurrence-patterns.md](recurrence-patterns.md) にある。

## 使い方

- 台帳の列を決めるとき、まず下の「mdgrid への写し方」の列を見る。どの道具にもある項目(題・状態・期限・優先度・タグ・親)は、組み込みのスターター `tasks`・`tasks-ai` と同じ名前と値にする。
- 1つの列に1つの値にする(YAML のフロントマターの考え方)。日付の範囲は `start` と `due`(か `end`)の2つの列に分ける。Notion の date の `start`/`end` のように1つに詰めない。
- 値の候補は英語の短い値で持ち(`todo`・`p1`)、画面の名前は `[rules.<列>] labels` で付ける。ノートに書く値は言語で変えない。
- ほかの道具と行き来する ID(Todoist の id、Google の id)は、写す道具が書く列にし、人も AI も直さない。

## 項目ごとの比べ

| 概念 | Todoist | TickTick | Things | Google Tasks | Microsoft To Do | Notion(データベース) | Linear | iCalendar(VTODO) | mdgrid への写し方 |
|---|---|---|---|---|---|---|---|---|---|
| 題 | `content` | `title` | `title` | `title` | `title` | `title` の列 | `title` | SUMMARY | ノートの名前 |
| 本文 | `description` | `content`・`desc` | `notes` | `notes` | `body` | ページの本文 | `description`(Markdown) | DESCRIPTION | ノートの本文。一言の説明は列 `description` |
| 状態 | 済んだかどうかだけ(`is_completed`) | `status`: 0 = 未・2 = 済 | 済・取り消し(`completed`・`canceled`) | `needsAction`・`completed` | `notStarted`・`inProgress`・`waitingOnOthers`・`deferred`・`completed` | `status`(未着手・進行中・完了の3つの組に、自分の値を入れる) | 状態の型 backlog・unstarted・started・completed・canceled に、チームの値を入れる | NEEDS-ACTION・IN-PROCESS・COMPLETED・CANCELLED | 列 `status` に `todo`・`doing`・`waiting`・`done`・`dropped`(To Do の待ちと、iCalendar・Things・Linear の取り消しを落とさない) |
| 優先度 | `priority` 1〜4(4 が一番高い。画面の p1 は API の 4) | `priority` 0・1・3・5(5 が高い) | 無い | 無い | `importance`: low・normal・high | `select` で自分で作る | 無し・緊急・高・中・低 | PRIORITY 0〜9(1 が高い) | 列 `priority` に `p1`〜`p5`(`p1` が一番高い)。道具ごとに向きが逆なので、写すときに変える |
| 期限 | `due`(日付か日時・繰り返しの文)と別の `deadline` | `dueDate`(日時)・`isAllDay` | `deadline`(日付) | `due`(日付だけ) | `dueDateTime` | `date` | due date(日付) | DUE | 列 `due`(日付か日時)。「やる日」と「締め切り」が別なら、やる日は列 `start` |
| やる日・始まり | (`due` がやる日を兼ねる) | `startDate` | `when`(今日・今夜・いつでも・いつか・日付) | 無い | `startDateTime` | `date` の `start` | 無い | DTSTART | 列 `start`。Things の「いつか」は状態か別の列で持ち、日付に詰めない |
| 思い出す | 別のもの(リマインダー) | `reminders`(時刻のずれ) | `when` の日時 | 無い | `reminderDateTime` | 無い | 無い | VALARM | 列 `remind`(日時) |
| 見積もり | `duration`(分か日) | 無い | 無い | 無い | 無い | `number` | `estimate`(点) | DURATION | 列 `estimate`(数) |
| タグ | `labels` | `tags` | `tags` | 無い | `categories` | `multi_select` | `labels` | CATEGORIES | 列 `tags`(型 `list`) |
| 親子 | `parent_id` | `items`(チェックリスト) | チェックリスト(子のタスクではない) | `parent` | `checklistItems`(題と済だけ) | `relation` | 親と子の課題 | RELATED-TO | 列 `parent` にリンク `"[[親]]"`。題と済だけの小さな項目は本文の `- [ ]` にし、子のノートにしない |
| 入れ物 | プロジェクト・セクション | リスト | エリア・プロジェクト・見出し | タスクリスト | リスト | データベース | チーム・プロジェクト・サイクル | (VCALENDAR) | フォルダか列 `project`(どちらかに決める) |
| 担当 | `assignee_id` | 無い | 無い | 無い | 無い(Planner は別) | `people` | assignee | ATTENDEE | 列 `owner`。人か AI かは列 `actor`(`human`・`ai`・`both`) |
| 繰り返し | `due` の文(`every 3 months`) | `repeatFlag`(RRULE) | 繰り返しのタスク | 画面だけ(API に出ない) | `recurrence` | 無い(自動化で作る) | 繰り返しの課題 | RRULE | ルーチンの列 `recurrence`(型 `recurrence`)。回を作るのは `make_runs` を付けたものだけ |
| 済んだ日 | 済んだ日 | `completedTime` | `completion-date` | `completed` | `completedDateTime` | 自分で列を作る | completedAt | COMPLETED | 列 `done_at`(日付) |
| 作った日 | `created_at` | 無い | `creation-date` | 無い | `createdDateTime` | `created_time` | createdAt | CREATED | 列 `created`(日付) |
| 外の参照 | `url` | 無い | 無い | `webViewLink` | `linkedResources` | `url` | 添付のリンク | URL | 列 `url` |
| 計算した値 | 無い | 無い | 無い | 無い | 無い | `formula`・`rollup` | 無い | 無い | `.base` の `formulas`(ノートに書かない) |
| 自動の番号 | `id` | `id` | `id` | `id` | `id` | `unique_id`(頭の字つき) | `ENG-123` のような番号 | UID | ノートのパスが ID。番号が要れば列を作り、写す道具が書く |

## 見えたこと

- 状態は、済んだかどうかだけの道具(Todoist・Google Tasks)と、段階を持つ道具(To Do・Notion・Linear)に分かれる。mdgrid の `todo`・`doing`・`waiting`・`done`・`dropped` は、To Do の待ちと、取り消しを持つ道具の両方を受けられる。
- 優先度は道具ごとに段の数も向きも違う(Todoist は4が高く、iCalendar は1が高い)。台帳の値は `p1` が高いに決め、写すときに変える。
- 「やる日」と「締め切り」を分ける道具(Todoist の `due` と `deadline`、Things の `when` と `deadline`、To Do の始まりと期限)が多い。mdgrid は `start` と `due` の2つの列で持つ。
- チェックリストは、子のタスクとは別のもの(題と済だけ)として持つ道具が多い。本文の `- [ ]` にするとノートが増えない。
- 繰り返しは、RRULE をそのまま持つ道具(TickTick)と、文で持つ道具(Todoist)がある。mdgrid は読める1行の文で持ち、RRULE に1対1で写せる形にする。

## 出典(2026-12-19 に読んだ)

- Todoist の Task(Rust の SDK の型): https://docs.rs/crate/todoist-api-rs/0.1.4/source/src/models/task.rs
- TickTick Open API(写し): https://glama.ai/mcp/servers/x6aytcdmvc/blob/main/ticktick-openapi.md
- Things の URL スキーム: https://culturedcode.com/things/help/url-scheme
- Notion のプロパティ: https://developers.notion.com/reference/property-object
- Linear の課題: https://linear.app/docs/creating-issues.md
- Microsoft To Do の todoTask: https://learn.microsoft.com/en-us/graph/api/resources/todotask?view=graph-rest-1.0
- Google Tasks: https://developers.google.com/workspace/tasks/reference/rest/v1/tasks
- iCalendar: https://www.rfc-editor.org/rfc/rfc5545
