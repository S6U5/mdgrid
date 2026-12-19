# 台帳のスターター(starter) の要求

## 目的

タスク・ブックマーク・読書の記録・人と会議のように、よくある台帳の「見せ方」(ワークスペースの印 `.mdgrid/workspace.toml`・新しいノートの本文の雛形・見本のノート)をひとまとまりにして持ち、そこから新しい台帳を作る仕組み。組み込みのスターターは実行ファイルの中にあり、自分のスターターは設定の置き場の `starters/` に同じ形で置く。CLI(`--init-workspace --starter <名前>`)と画面のコマンドのパレットの両方から作れる。スターターは見せ方だけを持ち、ノートの形の決まり(スキーマ・lint)は別の道具の役目で、ここでは扱わない。版1 はスターターから作るだけで、今の表からスターターを書き出すのは次の段。

要求を足す・変える・消すときは、PR で人がレビューして承認する(AI だけで要求を変えない)。要求の文の「しなければならない・するべき・してよい」の読み方は [README.md](README.md)。2026-11-17 に decidespec の仕様 [specs/_history/decidespec/starter/spec.md](../_history/decidespec/starter/spec.md) から移した。旧い ID との対応は [renames.md](renames.md)。

## 範囲外

- 次の段: 今の表(印・ビュー)からスターターを書き出すこと(逆の向き)。版1 はスターターから作るだけ。
- 採らない: スキーマ・lint・ノートの形の検査(ノートの形を検査する道具の役目。starter.shape)。
- 採らない: ネットからスターターを取ってくること(置き場は組み込みと設定のフォルダだけ。starter.user)。

## 前提(旧い仕様で AI が置いた仮定)

- 組み込みのスターターの印には `name` を書かない(作った先のフォルダの名前がワークスペースの名前になる。workspace.marker)。
- 言語の変種(`ledger.ja/` など)は丸ごとの差し替えで、`ledger/` に重ねない(見本のノートの名前が英語と日本語で混ざらないため)。英語(接尾なし)が正本。
- 呼び名: 「型」は列の型・画面の型に、「テンプレート」は cli.config-file の `[templates]` と cell-edit.template-vars の雛形に使っているので、この機能は「スターター」(`starter`)と呼ぶ。

## 要求

### スターターの形と組み込み

#### スターターは、印と新しいノートの本文の雛形を `ledger/` に、見本のノートを `samples/` に、台帳の根からの相対パスのまま置いた、台帳の見せ方のひとまとまりとするべき
`req~starter.shape-layout~1` P1
- Acceptance:
  - Given: `starters/tasks/` に `starter.toml`・`ledger/.mdgrid/workspace.toml`(印。workspace.marker・workspace.marker-base・workspace.marker-where・tree.config の中身)・`ledger/.mdgrid/templates/task.md`(本文の雛形。cell-edit.template-vars の `body` のファイル)・`samples/tasks/Write the plan.md`
  - When:
  - Then: スターターとして読める。

#### スターターは見せ方だけを持ち、ノートの形の決まり(スキーマ・lint)は持たないべき
`req~starter.shape-no-schema~1` P1
- Rationale: ノートの形を検査する道具の役目で、mdgrid が台帳ごとの知識を持たないため
- Acceptance:
  - Given:
  - When:
  - Then: スターターの形(`starter.toml`・`ledger/`・`samples/`)に、スキーマ・lint の項目が無い(読んで判定)。

#### スターターの名前と1行の説明は、言語ごとに `starter.toml` に持ち、無ければフォルダの名前と空の説明にするべき
`req~starter.shape-name~2` P1
- Acceptance:
  - Given: `starters/tasks/` の `starter.toml`(`[name]`・`[description]` に、文言の台帳と同じ言語の符号の鍵)
  - When:
  - Then: 名前は ja で「タスク」、en で「Tasks」。
- Acceptance:
  - Given: `starter.toml` の無いユーザーのスターター
  - When:
  - Then: 名前はフォルダの名前、説明は空。

#### スターターに `ledger.<言語>/`・`samples.<言語>/` があれば、その言語のときは `ledger/`・`samples/` に重ねずに、それを丸ごと代わりに使うべき
`req~starter.shape-lang-variant~1` P1
- Acceptance:
  - Given: `ledger.ja/` があり言語が ja
  - When:
  - Then: `ledger/` は使わず `ledger.ja/` の中身だけ。

#### mdgrid は組み込みのスターター `tasks`・`tasks-ai`・`bookmarks`・`reading`・`people` を実行ファイルの中に持つべき
`req~starter.builtin-list~2` P1
- Acceptance:
  - Given: 設定の置き場が無い
  - When:
  - Then: 組み込みのスターターは `tasks`(タスク)・`tasks-ai`(人と AI で分けるタスクとルーチン)・`bookmarks`(ブックマーク)・`reading`(読書・視聴の記録)・`people`(人・連絡先・会議メモ)の5つで、どれからも `--init-workspace --starter` で作れる。

#### 組み込みのスターターは、ユーザーのスターター(starter.user)と同じ形・同じ読み方の見本とし、組み込みだけに効く特例を作らないべき
`req~starter.builtin-same-shape~1` P1
- Acceptance:
  - Given:
  - When: 組み込みの `reading` と同じ中身を設定の置き場の `starters/reading2/` に置く
  - Then: `--init-workspace --starter reading2` で、`--starter reading` と同じパスと中身の印と雛形ができる。

#### 組み込みのスターターは、どの言語の変種でも、印が警告なしに読めるべき(印の読み込み・木の設定・`open` の警告が空)
`req~starter.builtin-no-warning~2` P1
- Acceptance:
  - Given:
  - When: 5つの組み込みのどれからでも見本つきで作る
  - Then: `--print-config --resolved` の標準エラーに `mdgrid:` の行が無い。`LANG=en_US.UTF-8` でも同じ。

#### 組み込みのスターターから見本なしで作った台帳は、どの言語の変種でも、行が無いことの知らせ・警告を出さずに開けるべき(Obsidian を使わないフォルダで `.obsidian/` の話をしない)
`req~starter.builtin-empty-quiet~1` P1
- Rationale: 印のある台帳の根は印のフォルダで、`.obsidian/` から推した根ではないため
- Acceptance:
  - Given:
  - When:
  - Then: 5つの組み込みのどれからでも見本なしで作る(上のどこにも `.obsidian/` が無い)→ `--print` の標準エラーが空で、終了コード 0。`LANG=en_US.UTF-8` でも同じ。印の無い場所の `.base` が 0 行のときは、今までどおり探した根を標準エラーに出す(base-view.root-folder-nearest)。

#### 組み込みのスターターは、どの言語の変種でも、印の `open` が印の表を指すべき
`req~starter.builtin-open~2` P1
- Acceptance:
  - Given:
  - When: 5つの組み込みのどれからでも見本つきで作る
  - Then: `--print` が見本の行を出す。`LANG=en_US.UTF-8` でも同じ。

#### 組み込みのスターターの見本のノートは、どの言語の変種でも `--check` で問題 0 になるべき
`req~starter.builtin-samples-check~2` P1
- Acceptance:
  - Given:
  - When: 5つの組み込みのどれからでも見本つきで作る
  - Then: `--check` の問題が 0。`LANG=en_US.UTF-8` でも同じ。

#### 組み込みのスターター `tasks` から作った台帳は、新しいノートの名前を今日の日付8桁と `_` で始め、ノートの欄にはその頭の部分を出さないべき
`req~starter.tasks-name-prefix~3` P1
- Rationale: 同じ題のタスクを別の日にも作れ、ファイルが作った順に並び、表では題だけを読めるようにするため。頭の日付は、名前を打つ欄にも出さずに付ける(台帳の `name_head = "hide"`。cell-edit.new-note-name-head。2026-11-24 に人が「初めから日付が見えるのは嫌で、勝手に付いてほしい」と言い、`"show"` に書き換えれば欄に出せる)
- Acceptance:
  - Given: 今日が 2026-10-06 で、`tasks` から作った台帳の表
  - When: 新しいノートを作り始める
  - Then: 名前の欄に `20261006_` が出ない。
- Acceptance:
  - Given: 今日が 2026-10-06 で、`tasks` から作った台帳の表
  - When: 新しいノートの名前の欄に `memo2` と打って作る
  - Then: `Tasks/20261006_memo2.md` が作られる。
- Acceptance:
  - Given:
  - When: その台帳の `Tasks/20261006_請求書を送る.md`
  - Then: ノートの欄は `請求書を送る`。
- Acceptance:
  - Given: 頭に8桁と `_` の無い `Tasks/メモ.md`
  - When:
  - Then: ノートの欄は `メモ`。`LANG=en_US.UTF-8` で作った台帳でも同じ。

#### 組み込みのスターター `tasks` から作った台帳は、状態を `done` に直したら、完了日 `done_at` に今日を入れるべき
`req~starter.tasks-done-at~1` P1
- Rationale: 完了のタブは完了日の新しい順に並ぶので、完了日を手で入れ忘れると並びが崩れるため
- Acceptance:
  - Given:
  - When: 今日が 2026-10-06 で、`tasks` から作った台帳の `status: todo`・`done_at:` のノートの状態を `done` にして保存する
  - Then: ノートは `status: done`・`done_at: 2026-10-06`。

#### 組み込みのスターター `tasks` から作った台帳の最初のタブ(未完了)は、状態が `done` でないノートを、状態の無いノートも含めて出すべき
`req~starter.tasks-open-no-status~1` P1
- Rationale: エディタやほかの道具で作った、状態をまだ書いていないノートが、どのタブにも出ずに埋もれないようにするため
- Acceptance:
  - Given:
  - When: `tasks` から作った台帳の `Tasks/` に、`priority: p2` だけのノート・フロントマターの無いノート・`status: todo` のノート・`status: done` のノートを1件ずつ置く
  - Then: 最初のタブの行は、done を除いた3件。`LANG=en_US.UTF-8` で作った台帳でも同じ。

#### 組み込みのスターター `tasks` から作った台帳は、期限が今日より前で状態が `done` でないノートだけを出すタブ「期限切れ」(英語は Overdue)を持つべき
`req~starter.tasks-overdue-tab~1` P1
- Rationale: 過ぎた期限を、表を目で追わずに見つけられるようにするため
- Acceptance:
  - Given:
  - When: 今日が 2026-10-10 で、`tasks` から作った台帳の `Tasks/` に、`status: todo`・`due: 2026-10-09` のノート、`status: todo`・`due: 2026-10-10` のノート、`status: done`・`due: 2026-10-01` のノート、`status: todo` で due の無いノートを置く
  - Then: 「期限切れ」のタブの行は、due が 2026-10-09 の1件だけ。`LANG=en_US.UTF-8` で作った台帳の Overdue のタブでも同じ。

#### 組み込みのスターター `tasks` から作った台帳の最初のタブは、期限の隣に、今日から期限までの隔たりの列「残り」(英語は Time left)を出すべき
`req~starter.tasks-left-column~1` P1
- Rationale: 期限の近さを、日付を今日と見比べずに読めるようにするため
- Acceptance:
  - Given:
  - When: 今日が 2026-10-06 で、`tasks` から作った台帳の `Tasks/` に `due: 2026-10-09`・`due: 2026-10-01`・due の無いノートを置く
  - Then: 最初のタブの「残り」の列は、順に `あと3日`・`5日前`・空。`LANG=en_US.UTF-8` で作った台帳では Time left の列に `in 3 days`・`5 days ago`・空。

#### 組み込みのスターター `tasks`・`tasks-ai` から作った台帳は、新しいタスクの窓で期限のすぐ前に開始日 `start` を聞き、期限を出すタブには期限のすぐ前に開始日の列を出すべき
`req~starter.tasks-start-column~1` P1
- Rationale: ガントは開始日から期限までの棒を描くのに、タスクを登録するときに開始日を入れる欄が無く、表のどのタブにも開始日が出なかったため(2026-11-26 に人が不便と言った)
- Acceptance:
  - Given: `tasks` から作った台帳の表
  - When: 新しいノートの窓を開く
  - Then: 窓の欄は、名前の下に開始日・期限・優先度・URL の順で並ぶ。
- Acceptance:
  - Given: `tasks-ai` から作った台帳のタスクの表
  - When: 新しいノートの窓を開く
  - Then: 窓の欄は、名前の下に担当・開始日・期限・優先度の順で並ぶ。
- Acceptance:
  - Given: `tasks` と `tasks-ai` から作った台帳の、`start: 2026-10-01`・`due: 2026-10-09` のノート
  - When: 期限の列を持つタブを1つずつ出す
  - Then: どのタブも、開始日の列(英語は Start、日本語は 開始)が期限の列のすぐ前にあり、そのノートの行に `2026-10-01` と `2026-10-09` が並ぶ。`LANG=en_US.UTF-8` で作った台帳でも同じ。

#### 組み込みのスターター `tasks`・`tasks-ai` から作った台帳は、状態を `doing` に直したら、開始日 `start` が空のときだけ今日を入れるべき
`req~starter.tasks-start-on-doing~1` P1
- Rationale: 開始日を決めずに始めたタスクも、始めた日からガントの棒を描けるようにする。前もって決めた開始日は、始めるのが早くても遅くても上書きしない
- Acceptance:
  - Given: 今日が 2026-10-06 で、`tasks` から作った台帳の `status: todo` で開始日の無いノート
  - When: 状態を `doing` にして保存する
  - Then: ノートは `status: doing`・`start: 2026-10-06`。`tasks-ai` から作った台帳でも同じ。
- Acceptance:
  - Given: 今日が 2026-10-06 で、`tasks` から作った台帳の `status: todo`・`start: 2026-10-01` のノート
  - When: 状態を `doing` にして保存する
  - Then: ノートは `status: doing`・`start: 2026-10-01` のまま。

#### 組み込みのスターター `tasks-ai` から作った台帳は、状態を `done` に直したら、完了日 `done_at` に今日を入れるべき
`req~starter.tasks-ai-done-at~1` P1
- Rationale: 完了のタブは完了日の新しい順に並ぶのに、`tasks-ai` だけ完了日を入れる決まりが無く、手で入れ忘れると並びが崩れたため(starter.tasks-done-at と同じ理由)
- Acceptance:
  - Given: 今日が 2026-10-06 で、`tasks-ai` から作った台帳の `status: todo` で完了日の無いノート
  - When: 状態を `done` にして保存する
  - Then: ノートの `done_at` は `2026-10-06`。

#### 組み込みのスターター `tasks-ai` のルーチンは、ふだん一覧として置くだけで次の回の日を式で見せ、「回を作る」(`make_runs`)を付けたルーチンだけ、来た回を表「ルーチンの回」(英語は Routine runs)の `Runs/` に作るべき
`req~starter.tasks-ai-routine-list~1` P1
- Rationale: ルーチンのたびに回のタスクを作って済にするのは手間なので、要るルーチンだけ回を作り、ほかは一覧で次の日を見るだけにする(2026-12-19 に人が「毎回作られるのだるい」「フラグで作るか作らないか指定する形式がいい」と決めた)。次にやる日・最後にやった日を手で直す列はやめ、決まり(routine.rule)と起点から計算する
- Acceptance:
  - Given: 今日が 2026-11-24 で、`tasks-ai` から見本つきで作った台帳(`make_runs: true` は「毎月の請求」だけ)
  - When: `mdgrid <台帳> --runs`
  - Then: 「毎月の請求」の回のノートが `Runs/` に1つだけでき、ほかのルーチンの回はできない。
- Acceptance:
  - Given: 今日が 2026-11-24 で、`tasks-ai` から見本つきで作った台帳
  - When: ルーチンの表の最初のタブを `--print` する
  - Then: どのルーチンの行にも次の回の日(「毎月の請求」は 2026-11-25)が出て、ルーチンのノートに次の日の列は無い。`LANG=en_US.UTF-8` で作った台帳でも同じ。
- Needs: stest

#### 組み込みのスターター `tasks-ai` の新しいタスクは、名前を今日の日付(`20261124_`)で始め、その日付は名前の欄に出さないべき
`req~starter.tasks-ai-dated-names~1` P1
- Rationale: ファイルの並びが作った順になり、同じ名前のタスクを別の日に作れるようにしつつ、表では題だけを読めるようにするため(dotfiles の自分のスターターで使っていた形を組み込みに入れた)
- Acceptance:
  - Given: 今日が 2026-11-24 で、`tasks-ai` から作った台帳
  - When: `mdgrid <台帳> --table タスク --new-note 牛乳を買う`
  - Then: `Tasks/20261124_牛乳を買う.md` ができる。
- Needs: stest

#### 組み込みのスターター `tasks-ai` のタスクは、`parent` で親のタスクを指せ、親の候補はまだ済んでいないタスクにし、親を済にすると済んでいない子孫も済にするべき
`req~starter.tasks-ai-children~1` P1
- Rationale: 大きなタスクを人の分と AI の分に分けて持てるようにするため
- Acceptance:
  - Given: `tasks-ai` から作った台帳の印
  - When: タスクの表の設定を読む
  - Then: 親子の列が `parent`、親を済にしたときに子孫も済にし、`parent` の候補は状態が todo・doing・waiting のタスク。
- Needs: utest

#### 組み込みのスターター `tasks-ai` は、タスクの表に「今週」(期限が7日以内で済んでいない)と「期限切れ」のタブを持ち、ページ「今日」(英語は Today)に今週のタスクと済んでいないルーチンの回を並べるべき
`req~starter.tasks-ai-today~1` P1
- Rationale: 毎朝ひらいて、今週の分と期限の過ぎた分、今日来たルーチンの回を1か所で見られるようにするため
- Acceptance:
  - Given: 今日が 2026-11-24 で、`tasks-ai` から見本つきで作った台帳
  - When: タスクの表の「今週」のタブを `--print` する
  - Then: 期限が 2026-12-01 までで、状態が done・dropped でない行だけが出る。
- Acceptance:
  - Given: `tasks-ai` から作った台帳の印
  - When: ページの設定を読む
  - Then: ページ「今日」が、タスクの「今週」とルーチンの回の「未完了」を並べる。英語の版では Today が This week と Open を並べる。
- Needs: utest, stest

#### 組み込みのスターターの言語の変種(`ledger.<言語>/`)は、英語の `ledger/` と、表の数・列のキー・値の候補・決まり・型が同じで、違うのは表・ビュー・ページの名前、列の見出し、値の名前(`labels`)、計算の列の名前、コメントだけにするべき
`req~starter.lang-same-shape~1` P1
- Rationale: ノートに書く値(`todo`・`p1`・`human` など)を言語で変えず、どの言語で作った台帳のノートも同じに読めるようにするため。変種を丸ごと持つので、片方だけを直してずれるのを試験で止める
- Acceptance:
  - Given: 組み込みの `tasks-ai` の `ledger/` と `ledger.ja/`
  - When: 2つの印を読み比べる
  - Then: 名前・見出し・`labels`・コメントを除くと同じ。
- Needs: utest

#### 組み込みのスターター `tasks`・`tasks-ai` から作った台帳は、新しいタスクの窓で、タブに出しているタグと URL も聞き、`tasks-ai` の新しいルーチンの窓でタグも聞くべき
`req~starter.tasks-ask-tags~2` P1
- Rationale: タブにはタグの列があるのに、新しいタスクの窓ではタグを選べず、作ったあとで直すしかなかった(2026-11-27 に人が「タグとかも選べない」と言った)。`tasks-ai` は URL も聞いていなかった。ルーチンのタグは回にも写す。2026-12-19 に、タスクに親タスク(starter.tasks-ai-children)、ルーチンに回を作る(starter.tasks-ai-routine-list)を足し、次にやる日を外した
- Acceptance:
  - Given: `tasks` から作った台帳の表
  - When: 新しいノートの窓を開く
  - Then: 窓の欄は、名前の下に開始日・期限・優先度・URL・タグの順で並ぶ。
- Acceptance:
  - Given: `tasks-ai` から作った台帳のタスクの表
  - When: 新しいノートの窓を開く
  - Then: 窓の欄は、名前の下に担当・開始日・期限・優先度・親タスク・タグ・URL の順で並ぶ。
- Acceptance:
  - Given: `tasks-ai` から作った台帳のルーチンの表
  - When: 新しいノートの窓を開く
  - Then: 窓の欄は、名前の下に繰り返し・担当・タグ・回を作るの順で並ぶ。`LANG=en_US.UTF-8` で作った台帳では Recurrence・Actor・Tags・Make runs。
- Needs: stest

#### ユーザーのスターターは、設定の置き場(cli.config-file)の `starters/<名前>/` に、組み込みと同じ形で置けるべき
`req~starter.user-place~1` P1
- Acceptance:
  - Given:
  - When: 設定の置き場の `starters/kanban/` に組み込みと同じ形のスターターを置く
  - Then: `--starters` に kanban が出る。

#### スターターの一覧は、ユーザーのスターターを名前の順に先に、組み込みをその後に並べるべき
`req~starter.user-order~1` P1
- Acceptance:
  - Given:
  - When: `starters/kanban/` を置く
  - Then: `--starters` の先頭に kanban、その後に組み込み。

#### ユーザーのスターターと組み込みに同じ名前があれば、一覧はユーザーのものを使い、組み込みを出さないべき
`req~starter.user-shadow~1` P1
- Acceptance:
  - Given:
  - When: `starters/tasks/` を置く
  - Then: tasks は1つで、ユーザーのもの。

#### `mdgrid --starters` は、スターターの名前と今の言語の1行の説明を1行ずつ標準出力に出して終了コード 0 で終わり、設定の置き場が無くても組み込みを出すべき
`req~starter.user-list~2` P1
- Acceptance:
  - Given: 置き場なし
  - When:
  - Then: `--starters` が組み込みの5つを、名前と説明の1行ずつ標準出力に出し、終了コード 0。

#### 読めないスターター(壊れた `starter.toml`・`ledger/.mdgrid/workspace.toml` の無いもの)は、cli.config-file の形で警告して飛ばすべき
`req~starter.user-skip-broken~1` P1
- Acceptance:
  - Given: 壊れた `starter.toml`
  - When:
  - Then: `starters/kanban/starter.toml:` で始まる警告1行で、ほかは出る。

#### `mdgrid --starters` は画面を開かず、ファイルを書かないべき
`req~starter.user-no-side-effect~1` P1
- Acceptance:
  - Given:
  - When: `mdgrid --starters`
  - Then: 画面を出さずに終わり、今のフォルダと設定の置き場のファイルは前と同じ。

### 作る(CLI と画面)

#### `mdgrid [<フォルダ>] --init-workspace --starter <名前>` は、そのフォルダにスターターの `ledger/` の中身を同じ相対のパスで書くべき
`req~starter.init-ledger~1` P1
- Acceptance:
  - Given:
  - When: `mdgrid books --init-workspace --starter reading`
  - Then: `books/.mdgrid/workspace.toml` と `books/.mdgrid/templates/` の雛形ができる(フォルダを渡さなければ今のフォルダ。フォルダが無ければ作る)。

#### `--init-workspace --starter` に `--with-samples` を添えたときは、スターターの見本のノートも書くべき
`req~starter.init-samples~1` P1
- Acceptance:
  - Given:
  - When: `mdgrid books --init-workspace --starter reading --with-samples`
  - Then: 見本のノートも書かれる。`--with-samples` なしでは見本は無い。

#### スターターから作るとき、見本のノートの中の `{date}`・`{date+N}`・`{now}` などは、cell-edit.template-vars と同じ変数として書くときに埋めるべき
`req~starter.init-sample-vars~1` P1
- Acceptance:
  - Given: `--with-samples` と `MDGRID_TODAY=2026-10-06`
  - When:
  - Then: 見本の `{date-10}` が `2026-09-26` で書かれる。

#### スターターから作るとき、`ledger/` の中身(印と本文の雛形)はそのまま写すべき
`req~starter.init-ledger-verbatim~1` P1
- Rationale: 雛形の変数は新しいノートを作るときに埋まるため
- Acceptance:
  - Given: `--with-samples` と `MDGRID_TODAY=2026-10-06`
  - When:
  - Then: 雛形の `{date}` は文字のまま。

#### `--init-workspace --starter` は、書く先に同じパスのファイルが1つでもあれば、どれも書かずに理由を出して終了コード 2 にするべき(workspace.marker と同じく上書きしない)
`req~starter.init-no-overwrite~2` P0
- Rationale: 既にあるファイル(人や自分が作ったもの)を壊さないため(安全のため)
- Disposition: 踏襲(なぜを足しただけ。題と受け入れ基準と振る舞いは前の版のまま)
- Acceptance:
  - Given:
  - When: `mdgrid books --init-workspace --starter reading` をもう一度
  - Then: 理由1行と終了コード 2 で何も変わらない。

#### `--starter` に無い名前・2つ以上のフォルダ・`--init-workspace` の無い `--starter`・`--starter` の無い `--with-samples` は、cli.fail-fast と同じく理由1行と終了コード 2 にするべき
`req~starter.init-bad-args~2` P1
- Acceptance:
  - Given: `--starter nope`
  - When:
  - Then: 理由1行(`--starters` で一覧を見られることを添える)と終了コード 2。
- Acceptance:
  - Given: `--init-workspace` の無い `--starter reading`
  - When:
  - Then: 理由1行と終了コード 2。

#### `--init-workspace --starter` は、作ったファイルを1行ずつ標準出力に出し、画面は出さないべき
`req~starter.init-report~1` P1
- Acceptance:
  - Given:
  - When: `mdgrid books --init-workspace --starter reading`
  - Then: 標準出力に、作ったファイル(印と雛形)が1行に1つずつ出て、画面は出ない。

#### コマンドのパレット(screen.palette)の「スターターから台帳を作る」で、スターター・作る場所・見本の有無を答えると、starter.init と同じに作り、その台帳の印の `open` の表(無ければ根)を開くべき
`req~starter.palette-create~2` P1
- Acceptance:
  - Given:
  - When: `:` → 「スターター」→ 一覧(名前と説明。打った字で絞る)に組み込みの5つ → reading を Enter → 「作る場所」の欄に `reading`(既定は開いたフォルダの下のスターターの名前)が入っているのを `~/notes/books`(開いたフォルダからの相対・`~`・絶対のパスを打てる)に直して Enter → 「見本のノートも入れる?(y/n)」→ `y`
  - Then: books の Reading の表が開き、パンくずに books。

#### パレットの「スターターから台帳を作る」は、ためた変更があれば、cli.places-list と同じく保存か取りやめを確かめるべき
`req~starter.palette-unsaved~1` P1
- Acceptance:
  - Given:
  - When:
  - Then: 表で未保存の変更があるときに「スターターから台帳を作る」→ 保存の確かめ。

#### パレットの「スターターから台帳を作る」の Esc は、どの段でも取りやめにし、何も作らないべき
`req~starter.palette-esc~1` P1
- Acceptance:
  - Given:
  - When: 一覧・作る場所・見本の問いのどの段でも、途中の Esc
  - Then: 「やめた」で何も作らない。

#### 読むだけの起動(cli.readonly)では、パレットに「スターターから台帳を作る」を出さないべき
`req~starter.palette-readonly~1` P1
- Acceptance:
  - Given:
  - When: `--readonly` で起動
  - Then: パレットに「スターターから台帳を作る」が無い。

#### スターターから作った台帳は、ふだんの印のあるフォルダと同じに扱い、開いて見るだけでは印・雛形・見本のバイトを変えないべき
`req~starter.same-as-manual-bytes~1` P1
- Rationale: スターターから作った台帳と手で書いた台帳の間に差を作らないため
- Acceptance:
  - Given:
  - When:
  - Then: 作った直後と、開いて閉じたあとの印のバイトが同じ(雛形と見本のバイトも同じ)。

#### スターターの中身は、文書にある印の項目(cli.config-docs)と雛形の変数(cell-edit.template-vars)の範囲に収め、スターターだけに効く項目を作らないべき
`req~starter.same-as-manual-keys~1` P1
- Rationale: スターターから作った台帳と手で書いた台帳の間に差を作らないため
- Acceptance:
  - Given:
  - When:
  - Then: 組み込みの印に知らない項目が無い(starter.builtin の警告なしで確かめる)。

### スターターを元に重ねる

台帳の印に「元にするスターターとオプション」だけを書き、実行ファイルの中のスターター(と設定の置き場の自分のスターター)をその下に毎回重ねる(2026-11-18 に人が決めた向き)。印に自分で書いた項目が常に勝つ。読む側(重ねて開く)は作った(P1)。作る側は、コマンドに `--follow` か `--option` を添えたときだけ重ねる形の印を書き(starter.follow-init。2026-12-01)、添えなければ今も丸ごと写す(starter.init-ledger。どちらを既定にするかは tbd~starter.follow-default)。画面から作る口・選ぶ画面・書き出し・知らせは次の段(P2)で、そのときに、写す形を前提にした starter.init-ledger・starter.init-ledger-verbatim・starter.same-as-manual-keys・starter.builtin-same-shape の版を上げて書き直す。

#### 台帳の印に `starter = "<名前>"` と `options = ["<名前>", …]` を書くと、そのスターターとオプションの中身(印の項目・表・ビュー)を元にして開くべき
`req~starter.layer-marker~2` P1
- Rationale: スターターが新しくなったときに、台帳を書き換えずに取り込めるようにするため
- Acceptance:
  - Given: 印が `starter = "tasks"` と `options = ["ai"]` の2行だけの台帳
  - When:
  - Then: tasks にオプション ai を付けたときの表・ビュー・値の候補で開く。
- Acceptance:
  - Given: `starter` の無い印
  - When:
  - Then: 今までどおり印に書いた中身だけ。

#### スターターから来た項目と印に自分で書いた項目が同じとき、印の項目が勝つべき
`req~starter.layer-own-wins~1` P1
- Rationale: 自分の直しが、スターターの更新で消えないようにするため
- Acceptance:
  - Given: スターター tasks の `[rules.priority] values = ["p1", "p2", "p3"]`、印に `[rules.priority] values = ["high", "medium", "low"]`
  - When:
  - Then: 優先度の候補は high・medium・low。印に書いていない `[rules.status]` はスターターの値のまま。

#### スターターの表とビューは名前で印の表とビューに突き合わせ、同じ名前は項目ごとに印が勝ち、印にだけある表とビューは後ろに足すべき
`req~starter.layer-tables~2` P1
- Acceptance:
  - Given: 印に `[[table]] name = "タスク"` と `kanban = { column = "phase" }` だけ
  - When:
  - Then: 表「タスク」のカンバンの列は phase、ビューはスターターのもの。
- Acceptance:
  - Given: 印に新しい名前のビュー「今週」
  - When:
  - Then: スターターのビューの後ろに「今週」のタブ。

#### mdgrid を新しい版にすると、印を1バイトも書き換えずに、新しいスターターの中身が効くべき
`req~starter.layer-update~1` P1
- Acceptance:
  - Given:
  - When: 印が `starter = "tasks"` と自分の上書きだけの台帳を、スターター tasks にビューが1つ増えた版で開く
  - Then: 増えたビューのタブが出て、印のバイトは前と同じ。

#### 元にしたスターターの中身が前に開いたときから変わっていたら、開いたときに1回だけ、変わったことを1行で知らせるべき
`req~starter.layer-notice~2` P2
- Rationale: 版を上げたときに、黙って見え方が変わらないようにするため
- Acceptance:
  - Given:
  - When: スターターにビューが1つ増えた版で初めて開く
  - Then: 「スターター tasks が新しくなった」の1行。
- Acceptance:
  - Given:
  - When: 閉じてもう一度開く
  - Then: 知らせは出ない(読んで判定)。

#### `--print-config --resolved` は、スターターから来た項目の出どころに、スターターとオプションの名前を出すべき
`req~starter.layer-origin~1` P2
- Acceptance:
  - Given: 印が `starter = "tasks"`・`options = ["ai"]` の台帳
  - When:
  - Then: オプション ai から来た `[rules.actor]` の出どころのコメントに `tasks` と `ai`、印に書いた項目の出どころは印(読んで判定)。

#### スターターは、付け外しできる部品(オプション)を `options/<名前>.toml`(印に重ねる断片)に持て、`options/<名前>.<言語>.toml` があればその言語ではそれを使うべき
`req~starter.option-shape~1` P1
- Acceptance:
  - Given:
  - When:
  - Then: `starters/kb/options/who.toml`(`[rules.actor]` と、表 Board のビュー All に actor の列を足し、ビュー AI を足す断片)→ 印に `options = ["who"]` と書いた台帳で、All に actor の列が出て、ビュー AI が使える。`options` に書かなければ、どちらも無い。

#### 印の `starter_lang = "<言語>"` で、元にするスターターの言語の変種を決められ、無ければ今の言語の変種を使うべき
`req~starter.layer-lang~2` P1
- Rationale: 表とビューの名前が言語で変わると、印の `open` や自分の上書きの名前が当たらなくなるため
- Acceptance:
  - Given: `ledger.ja/` のあるスターターで、`LANG` が ja・`starter_lang` なし
  - When:
  - Then: ja の変種。
- Acceptance:
  - Given: `starter_lang = "en"`
  - When:
  - Then: `LANG` が ja でも接尾の無い `ledger/`。

#### 新しいノートの本文の雛形は、台帳に同じパスのファイルがあればそれを、無ければ元にするスターターの `ledger/` の同じパスのファイルを使うべき
`req~starter.layer-files~2` P1
- Acceptance:
  - Given: スターターの `[new_note] body = ".mdgrid/templates/card.md"`(中身 `# {name}`)、台帳にそのファイルが無い
  - When:
  - Then: 新しいノート x の本文は `# x`。
- Acceptance:
  - Given:
  - When: 台帳に同じパスで `mine {name}` を置く
  - Then: 新しいノート y の本文は `mine y`。

#### 印の `options` に、そのスターターに無い名前があるときは、cli.config-file の形で警告して、そのオプションだけを飛ばすべき
`req~starter.option-unknown~1` P1
- Acceptance:
  - Given: `starter = "tasks"`・`options = ["ai", "nope"]`
  - When:
  - Then: `options` の nope を言う警告1行で、ai は効く。

#### パレットの「スターターから台帳を作る」は、スターターを選んだあとに、そのスターターのオプションを名前と説明の一覧から印を付けて選べ、印はチェックの窓と同じ操作(screen.checklist-keys)で付け外しするべき
`req~starter.pick-options~2` P2
- Acceptance:
  - Given:
  - When: tasks を選ぶ → オプションの一覧(ai・routines など。名前と1行の説明)→ ai で Enter(印が付く)→ Tab か「[ 決める ]」→ 作る場所
  - Then: 作った印に `starter = "tasks"` と `options = ["ai"]`。オプションの無いスターターでは、この段を出さない。どの段の Esc も取りやめで何も作らない(読んで判定)。

#### `--init-workspace --starter <名前>` に `--option <名前>`(何度でも)を添えて、オプションを選べ、`--follow` が無くてもスターターを元にする形(starter.follow-init)で作るべき
`req~starter.pick-options-cli~3` P1
- Rationale: オプションは印の `options` の行でしか効かないので、写す形の台帳には付けられないため
- Acceptance:
  - Given: オプション who と ext を持つ自分のスターター kb
  - When: `mdgrid L --init-workspace --starter kb --option who --option ext`
  - Then: `L/.mdgrid/workspace.toml` に `starter = "kb"` と `options = ["who", "ext"]` の行があり、作った台帳はその2つのオプションを付けた表で開く。
- Acceptance:
  - Given: オプション who を持つ自分のスターター kb
  - When: `mdgrid L --init-workspace --starter kb --option who --option nope`
  - Then: nope を言う理由1行と終了コード 2 で、フォルダ `L` もファイルも作られない。
- Needs: stest

#### パレットの「この台帳のオプションを変える」で、元にしたスターターのオプションをあとから付け外しでき、印の `options` の行だけを、差分を見せてから書き換えるべき
`req~starter.pick-change~1` P2
- Acceptance:
  - Given:
  - When: `options = ["ai"]` の台帳で routines に印を付ける
  - Then: 差分(`options` の1行)を見せ、確かめてから印に `options = ["ai", "routines"]`。印のほかの行のバイトは同じ。読むだけの起動(cli.readonly)ではパレットに出さない(読んで判定)。

#### パレットとコマンド(`--flatten-starter`)の「スターターの中身を印に書き出す」で、今効いている中身を全部印に書いて `starter` と `options` の行を外し、手で書いた台帳にできるべき
`req~starter.flatten~1` P2
- Rationale: スターターから離れて自分で持ちたい人と、スターターが無くなるときのため
- Acceptance:
  - Given:
  - When: `starter = "tasks"`・`options = ["ai"]` と自分の上書きのある台帳で書き出す
  - Then: 差分を見せ、確かめてから書く。書いたあとの `--print` の出力と `--print-config --resolved` の値は書く前と同じで、印に `starter` と `options` の行は無い(読んで判定)。

#### 印の `starter` が指すスターターが無いときは、警告して、印に自分で書いた中身だけで開くべき
`req~starter.retire-missing~1` P1
- Acceptance:
  - Given: `starter = "nope"` の台帳
  - When:
  - Then: `starter` の nope を言う警告1行で、印に書いた表とビューだけで開く。ノートと印のバイトは変わらない。

#### スターターの印にも名前の条件・通知の欄・知らせ(condition.marker・notice.marker・notify.marker)を書けて、スターターから作った台帳と、印の `starter` でそのスターターを元にした台帳で、印に書いたのと同じに効くべき
`req~starter.marker-conditions~1` P1
- Rationale: よくある台帳の数字のキーと知らせを、スターターと一緒に配るため(2026-11-25 に人が決めた)。スターターの印の `[[notices]]`・`[[notify]]` は、台帳の印に同じ鍵を書くと丸ごと置き換わる(tbd~starter.marker-arrays)
- Acceptance:
  - Given: ユーザーのスターター kb の印に `[conditions.open]`(`status != "done"`)
  - When: `--init-workspace --starter kb` で作った台帳で `--print --filter 'cond("open")'`
  - Then: 終了コード 0 で、status が done でない行が出る。
- Acceptance:
  - Given: 印が `starter = "kb"` の1行だけの台帳
  - When: 同じ `--print`
  - Then: 同じ行が出る。
- Needs: stest

#### `--init-workspace --starter <名前>` に `--follow` を添えると、スターターを写す代わりに、印に元にするスターターの名前だけを書き、本文の雛形は写さないべき
`req~starter.follow-init~1` P1
- Rationale: 自分のスターター(dotfiles で持つものなど)を直したときに、作ってある台帳でスターターの所だけが新しくなり、台帳の印に自分で書いた設定は残るようにするため(2026-12-01 に人が頼んだ)。写して作った台帳は、スターターを直しても変わらない
- Acceptance:
  - Given: 印と本文の雛形 `.mdgrid/templates/card.md` を持つ自分のスターター kb
  - When: `mdgrid L --init-workspace --starter kb --follow`
  - Then: 作られるファイルは `L/.mdgrid/workspace.toml` の1つだけで、標準出力はそのファイルの1行。印は `starter = "kb"` の行を持ち、スターターの表・ビュー・値の候補の行は持たない。`L/.mdgrid/templates/card.md` は無い。
- Acceptance:
  - Given: `--follow` で kb から作った台帳 `L` の印の末尾に、自分の上書き(`[rules.priority]` の `values = ["high", "low"]`)を書き足してある
  - When: スターター kb の印にビュー Later を足す
  - Then: `L` を開くとビュー Later が使え、優先度の候補は high・low のままで、`L` の印のバイトは書き足したときと同じ。
- Acceptance:
  - Given: 見本のノートを持つ自分のスターター kb
  - When: `mdgrid L --init-workspace --starter kb --follow --with-samples`
  - Then: 印と見本のノートが作られ、本文の雛形は作られない。
- Acceptance:
  - Given: `L/.mdgrid/workspace.toml` が既にある
  - When: `mdgrid L --init-workspace --starter kb --follow`
  - Then: 理由1行と終了コード 2 で、既にある印のバイトは変わらない(starter.init-no-overwrite と同じ)。
- Needs: stest

#### `--follow` か `--option` で作る印には、スターターが言語の変種を持つときだけ、作ったときの言語を `starter_lang` に書くべき
`req~starter.follow-lang~1` P1
- Rationale: 表とビューの名前は言語の変種で変わるので、別の言語の端末で開いたときに、印の自分の上書きや `open` の名前が当たらなくなるのを防ぐため(starter.layer-lang)。変種の無いスターターでは要らない行を書かない
- Acceptance:
  - Given: 言語が ja
  - When: `mdgrid T --init-workspace --starter tasks --follow`
  - Then: 印に `starter_lang = "ja"` の行があり、`LANG=en_US.UTF-8` で開いても表の名前は ja の変種のもの。
- Acceptance:
  - Given: `ledger/` だけで言語の変種を持たない自分のスターター kb
  - When: `mdgrid L --init-workspace --starter kb --follow`
  - Then: 印に `starter_lang` の行は無い。
- Needs: stest

## 未確定事項

### `--init-workspace --starter` の既定を、写す形とスターターを元にする形のどちらにするか(と、旗の名前 `--follow`)
`tbd~starter.follow-default`
- Decider: 人
- Provisional: 既定は今までどおり丸ごと写し、`--follow`(か `--option`)を添えたときだけ元にする形で作る。旗の名前は `--follow`
- Basis: 写した台帳は、そのスターターを持たない人や旧い版の mdgrid でもそのまま開ける(人に配る台帳・リポに入れる見本)。元にする形は、スターターが無い所では印に書いた中身だけになる(starter.retire-missing)。既定を変えると starter.init-ledger・starter.builtin-same-shape と、それを確かめる今のテストの期待が変わる

### パレットの「スターターから台帳を作る」で、スターターを元にする形を選べるようにするか
`tbd~starter.follow-palette`
- Decider: 人
- Provisional: 選べない(画面からは今までどおり丸ごと写す)。元にする形はコマンドで作る
- Basis: 問いを1段足すと starter.palette-create の流れが変わる。オプションを選ぶ段(starter.pick-options)を作るときに一緒に決める

### 写して作ってある台帳を、あとからスターターを元にする形に直す口を作るか
`tbd~starter.follow-convert`
- Decider: 人
- Provisional: 作らない(印の先頭に `starter = "<名前>"` を書き、スターターと同じ中身の行を手で消す)
- Basis: 印からスターターと同じ項目を機械で外すには印を書き直すことになり、コメントと並びが変わる。スターターにあって印で消した表やビューは、今の重ね方では表せない(tbd~starter.layer-hide)

### 組み込みのスターターをやめるとき、その台帳をどうやって手で書いた台帳に落とすか(中身は実行ファイルにしか無いので、無くなった版では書き出せない)
`tbd~starter.retire-builtin`
- Decider: 人
- Provisional: やめるスターターは、一覧(`--starters`・パレット)から外したあとも1つ先の版まで実行ファイルに残し、その台帳を開いたときに「印に書き出す」(starter.flatten)を勧める1行を出す

### 組み込みの tasks が持つオプションの並び(今の tasks-ai を「tasks + オプション」に畳むか、別のスターターのまま残すか)
`tbd~starter.option-builtin-list`
- Decider: 人
- Provisional: tasks に ai(担当で分ける)・routines(ルーチンの表とリンクの列)・screens(ガント・カンバン・グラフ)・priority-words(優先度を high・medium・low に。選ばなければ p1〜p3 のまま: 2026-11-18 に人が決めた)。tasks-ai は「tasks に ai と routines を付けたもの」の別名として残す

### スターターのビューや表を、印の側から出さないようにする書き方(上書きは足すことと置き換えることしかできない)
`tbd~starter.layer-hide`
- Decider: 人
- Provisional: 印の表・ビューに `hidden = true` を書くと、同じ名前のスターターの表・ビューを出さない

### `starter` の行を知らない旧い版の mdgrid で、重ねる形の台帳を開いたときの振る舞い
`tbd~starter.layer-old-version`
- Decider: 人
- Provisional: 旧い版は知らない項目として警告し、印に書いた中身だけで開く(旧い版と行き来する人は starter.flatten で書き出しておく)

### 組み込みの `tasks` の見本のノートの名前にも、日付8桁と `_` の頭を付けるか
`tbd~starter-sample-name-prefix`
- Decider: 人
- Provisional: 付けない(見本のノートは題だけの名前のままにし、ノートの欄にはそのまま出る)
- Basis: 見本の `created` は作る日からの相対(`{date-2}`)で書くとき埋まるが、ファイルの名前は埋めない。名前に決まった日付を書くと `created` とずれ、名前も書くとき埋めるには `{date-2:YYYYMMDD}` のような形が要るが、`:` は Windows のファイルの名前に書けない。

### スターターの印の `[[notices]]`・`[[notify]]` と台帳の印の重ね方
`tbd~starter.marker-arrays`
- Decider: 人
- Provisional: 台帳の印に `[[notices]]`(か `[[notify]]`)を書けば、スターターの並びを丸ごと置き換える(starter.layer-tables の表とビューのようには名前で突き合わせない。ほかの並びと同じ)。条件(`[conditions.<名前>]`)は名前で突き合わせ、項目ごとに台帳の印が勝つ
