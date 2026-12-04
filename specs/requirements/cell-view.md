# セルと文字の見せ方(cell-view) の要求

## 目的

表のセルの値をどう見せるか。表の TUI への不満の中心の1つは「日本語や端末の違いで崩れる」なので、幅と色の決まりをここに集める。値の種類(空・null・型と合わない値・改行)を見分けられることは、書き戻しの前に利用者が値を確かめるための芯になる。画面の構成は [screen](screen.md)、編集は [cell-edit](cell-edit.md) にある。

要求を足す・変える・消すときは、PR で人がレビューして承認する(AI だけで要求を変えない)。要求の文の「しなければならない・するべき・してよい」の読み方は [README.md](README.md)。2026-11-17 に decidespec の仕様 [specs/_history/decidespec/cell-view/spec.md](../_history/decidespec/cell-view/spec.md) から移した。旧い ID との対応は [renames.md](renames.md)。

## 範囲外

- テーマ(色の組み合わせ)は screen の screen.themes・screen.theme-names。端末のダーク / ライトの自動判定は screen の範囲外を参照。
- 採らない: 表の中での画像の表示。
- 旧い CV-7(新しい名前なし)は 2026-10-11 に削除([記録](../_history/decidespec/_decisions/2026-10-11-emoji-vs16-revert.md))

## 前提(旧い仕様で AI が置いた仮定)

- 空・null・キーなしの見せ方は harlequin(`∅ null`)、型と合わない値の扱いは Obsidian(不正と表示して隠さない)と bases.nvim(型が混ざる列の並べ替え)から採った(2026-09-30 の調査)。
- 列の幅の決め方は csvlens(見えている行で測り、1列の上限は画面の幅の3割)から採った。

## 要求

### 値の見せ方

#### null は薄い `∅`、空の文字列は `""`、キーが無いときは空欄にして、null・空の文字列・キーが無い、の3つを見分けられる表示にするべき
`req~cell-view.null-empty-missing~1` P1
- Acceptance:
  - Given: 3つのノートの表
  - When:
  - Then: 3通りの見え方(ゴールデン)。

#### 列の型と合わない値(date の列の `someday` など)は、値をそのまま見せて `!` の印を付け、並べ替えでは型の合う値の後ろに置き、編集では列の型の入力を出すべきで、合わない値のまま新しく書かせるべきでない
`req~cell-view.type-mismatch~1` P1
- Acceptance:
  - Given: date の列の someday
  - When:
  - Then: `!` つきで表示、昇順でも降順でも末尾。

#### 改行を含む値は、1行目の後ろに `…⏎` を付けて表に出し(行を伸ばす設定(cell-view.row-lines)で伸ばせる行があるときは、改行で行を分けて見せ、入らない分だけ最後の行の後ろに `…` を付ける)、全文は詳細の表示で見せるべき
`req~cell-view.multiline~1` P1
- Acceptance:
  - Given: 2行の説明
  - When:
  - Then: 1行目と `…⏎`(ゴールデン)。

#### 日時の列の値は、日付を日付の見せ方(cell-edit.date-format-display)で、時刻をノートに書いたとおりに、間を空白1つにして見せ、ノートには `2026-11-25T16:00` の形のまま書くべき
`req~cell-view.datetime-display~1` P1
- Rationale: `T` はノートの書き方(Obsidian の日時)で、読む人には要らない(2026-11-27 の台帳の実地の操作で、会議の日時が `2026-11-25T16:00` と出て読みにくかった)。日付の見せ方を選んだ人には、日時の日付も同じ形で見せる
- Acceptance:
  - Given: `[types] at = "datetime"` と `at: 2026-11-25T16:00` のノート
  - When: 表とカンバンの札と詳細の表示を描く
  - Then: どれも `2026-11-25 16:00`。
- Acceptance:
  - Given: 同じノートと、設定 `dates.format = "YYYY/MM/DD"`
  - When: 表を描く
  - Then: `2026/11/25 16:00`。
- Acceptance:
  - Given: 同じ列の `at: 2026-11-25`(日付だけ)
  - When: 表を描く
  - Then: `2026-11-25`。
- Acceptance:
  - Given: 表の `2026-11-25 16:00` のセル
  - When: Enter で直し始める
  - Then: 欄にはノートの値 `2026-11-25T16:00`。直さずに確定すれば、ノートは1バイトも変わらない。
- Needs: utest

#### 数の列は右寄せ、チェックボックスの列は中央寄せで見せるべき
`req~cell-view.align~1` P1
- Acceptance:
  - Given:
  - When:
  - Then: 数の列のゴールデンで右寄せ。

### 幅と色

#### 文字の幅は書記素のまとまりで数え、どの行も画面の幅を超えるべきでない
`req~cell-view.grapheme-width-fit~1` P1
- Acceptance:
  - Given: 全角・絵文字・結合文字・エスケープ文字を含む値の表
  - When:
  - Then: 全行が画面の幅ちょうど以下(不変条件のテスト)。

#### 値の中の制御文字は、そのまま端末に出すべきでない
`req~cell-view.grapheme-width-control-chars~1` P1
- Acceptance:
  - Given: 値に ESC を含むセルの表
  - When:
  - Then: 端末への出力に、その値の ESC がそのまま出ない。

#### `NO_COLOR` があるときは、色を出すべきでない
`req~cell-view.no-color-env~1` P1
- Acceptance:
  - Given:
  - When: `NO_COLOR=1` で起動
  - Then: エスケープの色指定が無い。

#### `TERM=dumb` では、色と絵文字を出すべきでない
`req~cell-view.no-color-term-dumb~1` P1
- Acceptance:
  - Given:
  - When: `TERM=dumb` で起動
  - Then: エスケープの色指定が無く、値の中の絵文字も出ない。

#### 標準の入出力が端末でないとき(パイプ)は、画面を出さずに理由を1行出して終わるべき
`req~cell-view.no-color-not-tty~1` P1
- Acceptance:
  - Given:
  - When: 標準出力をパイプにして起動
  - Then: 画面を出さず理由1行で終わる。

#### 画面を出さない起動(`--print`、cli.print)と、画面は端末(`/dev/tty`)に出して結果だけを標準出力に出す起動(`--pick`、output.pick)は、標準出力がパイプでも動くべき
`req~cell-view.no-color-pipe-print-pick~2` P1
- Acceptance:
  - Given:
  - When: 標準出力をパイプにして `--print` で起動
  - Then: 理由で止まらずに表を出す。
- Acceptance:
  - Given:
  - When: 標準出力をパイプにして `--pick path` で起動
  - Then: 画面を `/dev/tty` に出して開く。

#### トゥルーカラーに対応しない端末では 256 色に落とすべきで、ためる変更・読むだけ・選択は、色のほかに印か文字でも示し、色だけで意味を伝えるべきでない
`req~cell-view.not-color-only~1` P1
- Acceptance:
  - Given: `COLORTERM` の無い端末
  - When:
  - Then: 256 色で描き、ためる変更のセルに `*` の印。

#### 列の幅の既定は、見えている行の値の幅から決め、1列の上限を画面の幅の3割にするべき
`req~cell-view.column-width~1` P1
- Acceptance:
  - Given: 長い値の列
  - When:
  - Then: 幅は画面の3割で `…` で切れる。

#### 列の幅の既定は、設定 `display.column_width`(列の名前 → 桁の数の表)で列ごとに決めてよい
`req~cell-view.column-width-config~1` P1
- Rationale: 説明のような長い値の列は、折り返さずに1行で読むなら、画面の幅の3割(cell-view.column-width)より少し長く取りたい。手で広げた幅(screen.h-scroll-drag-width)は見た目の状態に覚えるだけなので、スターターや印からは決められなかった(2026-12-04 に人が「スターターの説明は折り返さなくていい。ただもう少しだけ長さを取ってほしい」と言った)
- Acceptance:
  - Given: 幅 120 の端末で、`[display] column_width = { description = 50 }`、description に 80 字の値のある表
  - When: 表を描く
  - Then: description の列の幅は 50 桁(画面の幅の3割の 36 桁では切らない)で、値は 50 桁に入る分のあとを `…` で切る。
- Acceptance:
  - Given: 同じ設定で、description の値がどれも 10 字の表
  - When: 表を描く
  - Then: description の列の幅は 50 桁のまま(値の幅に縮めない)。
- Acceptance:
  - Given: 同じ設定の表
  - When: description の列の見出しの右の境界を左へ 10 桁ドラッグし、表を開き直す
  - Then: description の列の幅は 40 桁(手で決めた幅が設定より先に効く)。
- Acceptance:
  - Given: 幅 40 の端末で同じ設定の表
  - When: 表を描く
  - Then: description の列の幅は、値の列に使える幅までに収まる。
- Acceptance:
  - Given: `[display] column_width = { "file.name" = 24 }`、ノートの欄に名前を出している表
  - When: 表を描く
  - Then: ノートの欄の幅が 24 桁。
- Acceptance:
  - Given: `[display] column_width = { description = 0 }` か `{ description = "wide" }`
  - When: 表を開く
  - Then: `display.column_width.description` を言う警告を出し、その列は設定の無いときの幅で描く。
- Acceptance:
  - Given: `column_width` に書いた列が表に無い
  - When: 表を描く
  - Then: 何も変わらず、警告も出ない(同じ設定を、列の違う表で使えるように)。
- Needs: utest・stest

#### East Asian Ambiguous の文字(○● など)の幅は既定で1とし、設定で2にできるべき
`req~cell-view.ambiguous-width~1` P1
- Acceptance:
  - Given:
  - When:
  - Then: 設定で2にすると ○ の列がずれない。

#### 表の行は、設定 `display.row_extra_lines`(0〜9 の整数。既定 0)で、長い値と改行のある値を折り返し、データの1行を最大で「1 + その数」の行の高さまで伸ばせるべき
`req~cell-view.row-lines-extend~1` P1
- Rationale: 列の幅を広げなくても、長い説明を詳細の表示を開かずに表で読めるようにするため
- Acceptance:
  - Given: `row_extra_lines = 2`、列の幅 20 に 50 字の説明
  - When:
  - Then: その行は3行の高さで、説明が全部見える。

#### 伸ばす行の高さは、その行のビューの全部の列のセル(横に送って画面の外にある列も含む)のうち一番多くの行が要るものに合わせ、行ごとに変わってよい(短い値だけの行は1行のまま)
`req~cell-view.row-lines-height~3` P1
- Rationale: 見えている列だけで高さを決めると、横に送って長い値の列が画面の外に出たとたんに行が1行に縮み、行の位置が動いて見失うため(2026-11-24 の報告)
- Acceptance:
  - Given: `row_extra_lines = 2`、列の幅 20 に 50 字の説明と短い status のある行
  - When:
  - Then: 説明に合わせて3行の高さ。
- Acceptance:
  - Given: `row_extra_lines = 2`、幅 20 の列 desc に 50 字の値がある行と、その右に幅 40 の列が4つある幅 100 の表
  - When: 右へ送って desc の列が画面の外に出る
  - Then: その行は3行の高さのまま(次の行は3行下)。
- Acceptance:
  - Given: 短い値だけの行
  - When:
  - Then: 1行。

#### 伸ばす行の折り返しは、列の幅で、字の幅(cell-view.ambiguous-width)に従って切るべき
`req~cell-view.row-lines-wrap-width~1` P1
- Acceptance:
  - Given: `row_extra_lines = 2`、列の幅 20 に全角 15 字の説明
  - When:
  - Then: 各行の字の幅が 20 以下で折り返し、2行の高さ。

#### 行を伸ばすとき、改行のある値は改行で行を分けるべき
`req~cell-view.row-lines-wrap-newline~1` P1
- Acceptance:
  - Given: `row_extra_lines = 2` で2行の説明(改行あり)
  - When:
  - Then: 2行の高さで1行目と2行目。

#### 伸ばした行に入りきらない値は、最後の行の後ろに `…` を付けるべき
`req~cell-view.row-lines-ellipsis~1` P1
- Acceptance:
  - Given: `row_extra_lines = 2`、列の幅 20 に 61 字の説明
  - When:
  - Then: 3行目の終わりが `…`。

#### 行を伸ばしても、リストの値の札・まとまりの見出しの行・まとまりの間の空き行は1行のままにしてよい
`req~cell-view.row-lines-single-parts~1` P1
- Acceptance:
  - Given: `row_extra_lines = 2` で、列の幅より長いリストの値の札だけがある行と、まとまりの見出しの行
  - When:
  - Then: 1行のままでも適合。

#### 行を伸ばすとき、ノートの欄の名前も欄の幅で折り返し、入りきらない分だけ最後の行の後ろに `…` を付けるべき(名前の前の印と字下げは1行目だけに出し、2行目より下は名前の頭をそろえる)
`req~cell-view.row-lines-note-name~1` P1
- Rationale: 長い名前のノートが欄の幅で `…` に切られ、頭の同じ名前を見分けられないため(2026-12-03 の報告。値の列は折り返すのに、名前だけ1行のままだった)
- Acceptance:
  - Given: `row_extra_lines = 2`、ノートの欄の幅より長く、欄の幅の3行に入る名前のノート
  - When: 表を開く
  - Then: その行は名前の行の数の高さで、名前が全部見える。
- Acceptance:
  - Given: `row_extra_lines = 2`、欄の幅の3行に入りきらない名前のノート
  - When: 表を開く
  - Then: 3行の高さで、3行目の名前の終わりが `…`。
- Acceptance:
  - Given: `row_extra_lines = 0`、ノートの欄の幅より長い名前のノート
  - When: 表を開く
  - Then: 1行のままで、名前の終わりが `…`。

#### 行を伸ばすとき、設定 `display.row_wrap`(列の名前の並び。ノートの欄は `file.name`。既定は空 = 全部の列)に並べた列だけを折り返し、ほかの列は1行のままにして、行の高さは折り返す列だけで決めるべき
`req~cell-view.row-lines-columns~1` P1
- Rationale: 名前だけを全部読みたいのに、説明や URL のような長い値の列まで折り返すと、どの行も高くなって一覧で見渡せないため(2026-12-03 の報告)。URL の列が画面の外にあっても行が伸び、空きの行ができていた
- Acceptance:
  - Given: `row_extra_lines = 2`・`row_wrap = ["file.name"]`、ノートの欄の幅より長い名前で、列の幅 20 に 50 字の説明のあるノート
  - When: 表を開く
  - Then: 名前は折り返して全部見え、説明は1行のまま `…` で終わる。
- Acceptance:
  - Given: `row_extra_lines = 2`・`row_wrap = ["file.name"]`、短い名前で、列の幅 20 に 50 字の説明のあるノート
  - When: 表を開く
  - Then: その行は1行の高さ。
- Acceptance:
  - Given: `row_extra_lines = 2`・`row_wrap = ["desc"]`、ノートの欄の幅より長い名前で、列の幅 20 に 50 字の desc のあるノート
  - When: 表を開く
  - Then: desc は3行に折り返し、名前は1行のまま `…` で終わる。
- Acceptance:
  - Given: `row_extra_lines = 2` で `row_wrap` を書かない(または `row_wrap = []`)
  - When: 表を開く
  - Then: 今までどおり、名前も値の列も折り返す。
- Acceptance:
  - Given: `[display] row_wrap = "desc"`(文字列の並びでない値)
  - When: 設定を読む
  - Then: `display.row_wrap` の警告が1つ出て、全部の列が折り返す設定のまま。

#### 伸ばした行の2行目より下の行には、行の印(`>` など)と行番号を出さないべき
`req~cell-view.row-lines-continuation~1` P1
- Acceptance:
  - Given:
  - When: `row_extra_lines = 2`、行番号を出す設定で、選んでいる3行の高さの行
  - Then: 2行目と3行目に `>` と行番号が無い。

#### 伸ばした行では、列の区切りと、一行おきの色・選んでいる行の色を、行の高さ全部に付けるべき
`req~cell-view.row-lines-full-height~1` P1
- Acceptance:
  - Given: `row_extra_lines = 2` で3行の高さの行
  - When:
  - Then: 列の区切り線と一行おきの色が3行全部に付き、その行を選ぶと選んでいる行の色も3行全部に付く。

#### 行を伸ばしているとき、縦のスクロール・ページ送り・マウスのクリックは、伸ばした行の高さで数えるべき
`req~cell-view.row-lines-count-height~1` P1
- Acceptance:
  - Given:
  - When: 伸ばした行の2行目をクリック
  - Then: その行を選ぶ。

#### 行を伸ばしているとき、選んでいる行は高さ全部が見えるように表を流すべき(画面より高い行は上から入る分だけ見せる)
`req~cell-view.row-lines-keep-visible~1` P1
- Acceptance:
  - Given:
  - When: 一番下の行を選ぶ
  - Then: その行の高さ全部が見えるまで表が流れる。

#### 伸ばした行の値の編集の欄と候補の窓は、その行の1行目に出すべき
`req~cell-view.row-lines-edit-first-line~1` P1
- Acceptance:
  - Given:
  - When: `row_extra_lines = 2` で3行の高さの行のセルを編集する
  - Then: 入力の欄と候補の窓がその行の1行目に出る。

#### `row_extra_lines` が 0 では、今の1行の見え方と1字も変わらないべき
`req~cell-view.row-lines-zero~1` P1
- Acceptance:
  - Given: `row_extra_lines = 0`
  - When:
  - Then: 今と同じ(ゴールデン `test_CV_3` が変わらない)。

#### ビューの設定の「表示」の区画(navigation.settings-layout)で、`row_extra_lines` を 0・1・2・3 と順に切り替えられるべき
`req~cell-view.row-lines-settings-toggle~1` P1
- Acceptance:
  - Given:
  - When: ビューの設定の「表示」の区画で行を伸ばす項を 0 から切り替える
  - Then: 1・2・3 の順に変わる。

#### `row_extra_lines` は、ビューごとに上書きできるべき(screen.display-options と同じ)
`req~cell-view.row-lines-view-override~1` P1
- Acceptance:
  - Given: 設定の `row_extra_lines` が 0 で、あるビューの上書きが 2
  - When:
  - Then: そのビューの行は伸びる。

#### `row_extra_lines` の範囲の外の値は、警告して既定にするべき
`req~cell-view.row-lines-out-of-range~1` P1
- Acceptance:
  - Given: `row_extra_lines = 12`
  - When:
  - Then: 警告して 0。

#### 決まり(cell-edit.rules)に合わないセルにも、型と合わない値(cell-view.type-mismatch)と同じ `!` の印を付けるべき(必須のキーが無いノートの空のセルにも付ける。印は色だけに頼らない。cell-view.not-color-only)
`req~cell-view.problems-mark~1` P1
- Acceptance:
  - Given: `[rules.status] values = ["todo", "done"]`
  - When:
  - Then: `wip` のセルに `!`。`required = true` で status の無いノートの空欄に `!`。date の列の someday は今までどおり `!`。

#### 型と合わない値と決まりに合わない値を、画面と CLI でまとめて「問題」と呼び、理由を「型が合わない(日付ではない など)」「必須のキーが無い」「選べる値ではない」の3つで言い分けるべき
`req~cell-view.problems-reasons~2` P1
- Acceptance:
  - Given: date の列の someday
  - When:
  - Then: 問題の理由は「型が合わない(日付ではない)」。
- Acceptance:
  - Given: `required = true` で status の無いノート
  - When:
  - Then: 「必須のキーが無い」。
- Acceptance:
  - Given:
  - When: `[rules.status] values = ["todo", "done"]` の `wip`
  - Then: 「選べる値ではない」。

#### 値の全体が `http://` か `https://` の URL(tree.open-url-scheme で開いてよい形)の値を、表のセル・木の画面の右の欄・詳細の表示で、切って見せるときも折り返して見せるときも、見えている文字には、切る前の URL の全体を、端末が開く行き先(OSC 8 のハイパーリンク)として付けるべき
`req~cell-view.url-full-target~1` P1
- Rationale: 端末は画面の文字から URL を見つけて開くので、`…` で切った文字や折り返した1行だけだと、途中までの URL が開くため(2026-11-24 の報告)。OSC 8 は、文字と別に行き先を端末へ伝える決まりで、知らない端末は読み飛ばす
- Acceptance:
  - Given: url が `https://example.com/docs/guide/chapter-12/section-3` のノートと、url の列の幅が 24 桁の表
  - When: 表を描く
  - Then: url のセルの見える文字は `…` で終わり、端末へ書いた列に、その文字を包む行き先 `https://example.com/docs/guide/chapter-12/section-3` がある。
- Acceptance:
  - Given: 同じノートと、`row_extra_lines = 2` で url の列の幅が 24 桁の表
  - When: 表を描く
  - Then: 折り返した url の行のどれにも、同じ全体の URL が行き先として付く。
- Acceptance:
  - Given: 同じノートを右の欄に出した木の画面(値の欄は 24 桁まで)
  - When: 木の画面を描く
  - Then: 右の欄の `…` で終わる url の文字に、全体の URL が行き先として付く。
- Acceptance:
  - Given: 同じノートの詳細の表示で、url の値が2行に折り返る幅
  - When: 詳細の表示を描く
  - Then: 折り返した2行のどちらにも、全体の URL が行き先として付く。
- Acceptance:
  - Given: url が `https://example.com/files/report.pdf.exe`(tree.open-url-disguised で開かない URL)と `notes about https://example.com`(値の全体が URL でない)の行
  - When: 表を描く
  - Then: どちらのセルにも行き先を付けない。
- Acceptance:
  - Given: url のセルの上に操作の一覧の窓が重なっている表
  - When: 表を描く
  - Then: 窓の文字には行き先を付けない。
- Acceptance:
  - Given: `TERM=dumb`
  - When: 表を描く
  - Then: 行き先の列(OSC 8)を端末へ書かない。
- Needs: utest

#### 式の列(`formula.*`)の値が空のセルには、式の値の印(`#` など)も出さず、空のセルとして見せるべき
`req~cell-view.formula-empty-mark~1` P1
- Rationale: 期限の無い行の「残り」のセルに `#` だけが残り、何かの値があるように見えたため(2026-11-25 の実地の操作で見つかった)
- Acceptance:
  - Given: `left = 'due.relative()'` の式の列と、due の無い行
  - When: 表を描く
  - Then: その行の「残り」のセルは空白だけ。
- Acceptance:
  - Given: due が今日の行
  - When: 表を描く
  - Then: 「残り」のセルは今までどおり値(「今日」)を見せる。
- Needs: utest

#### 式の列(`formula.*`)のセルの読むだけの印 `#` は、色を使わない表示(`--no-color`・`NO_COLOR`・`terminal.color = false`・`TERM=dumb`)のときだけ付け、色のある表示では、薄い表示と列の見出しの `ƒ`(screen.formula-mark-prefix)で見分けられるようにするべき
`req~cell-view.formula-mark-no-color~1` P1
- Rationale: 式の列は列ごと読むだけなので、どのセルの頭にも `#` が付くと値の頭の字が増えて読みにくかったため(2026-11-25 の台帳の実地の操作)。色のある表示では、見出しの ƒ と薄い表示で足りる。色を使わない表示では薄い表示が出ないので、`#` を残す(cell-view.not-color-only)
- Acceptance:
  - Given: `double = 'rating * 2'` の式の列と、rating が 3 の行(色のある表示)
  - When: 表を描く
  - Then: 見出しは「ƒ double」で、その行のセルは `6`(`#` が無い)の薄い表示。
- Acceptance:
  - Given: 同じ表を色を使わない表示(`--no-color`)で
  - When: 表を描く
  - Then: その行のセルは `#6`。
- Acceptance:
  - Given: 色のある表示で、書けないノート(読むだけの理由のあるノート)の status のセル
  - When: 表を描く
  - Then: 今までどおり `#` が付く(式の列でない読むだけのセルは変えない)。
- Needs: utest

#### 部品の形(札・点・形・文字の色・淡い札・透けない札など。screen.style-parts)で描くセルにも、文字で描くセルと同じに、値の前のセルの印(決まりと型に合わない `!` など)を出すべき
`req~cell-view.marks-on-parts~1` P1
- Rationale: 値の候補に無い `kindle` の値が、丸い札で `kindle` とだけ出て、`!` が消えていたため(2026-11-25 の台帳の実地の操作)。札は値の並びから描き直すので、値の前の印を落としていた
- Acceptance:
  - Given: `[rules.copy] values = ["bought", "library"]` と `[look.columns] copy = "chip"` の色のある表示で、copy が kindle の行
  - When: `[look.style] status` を dot・shape・text・pill・tint・solid・soft・chip のそれぞれにして表を描く
  - Then: どの形でも、copy のセルは `!` のあとに kindle の部品。
- Acceptance:
  - Given: `[rules.tags] values = ["a"]` の色のある表示で、tags が `[a, z]` の行
  - When: `[look.style] tags` を dots・hash・brackets・pill・tint・solid・soft・chip のそれぞれにして表を描く
  - Then: どの形でも、tags のセルは `!` で始まる。
- Acceptance:
  - Given: 同じ copy の設定で、copy が bought の行
  - When: 表を描く
  - Then: bought のセルには `!` が無い。
- Needs: utest

### 数の見せ方

#### 列ごとの `[format.<列>]` で、数の値を桁の区切り(`thousands`)・小数の桁(`decimals`)・頭の字(`prefix`)・末尾の字(`suffix`)を付けて見せるべき(表のセル・詳細・ためた値・式の列)
`req~cell-view.number-format~1` P1
- Rationale: お金の台帳で、金額が「98000」と出て、桁の区切りも通貨の記号も付けられなかった(2026-11-25 の台帳の実地の操作)。`decimals` は足りない桁を 0 で埋め、超える桁は四捨五入する。負の数は `-` を頭の字の前に置く(`-¥1,200`)
- Acceptance:
  - Given: `[format.amount]` が `thousands = true`・`prefix = "¥"` で、amount が 98000 の行
  - When: 表を描く
  - Then: amount のセルは `¥98,000`。
- Acceptance:
  - Given: `[format.distance]` が `thousands = true`・`decimals = 1`・`suffix = " km"` で、distance が 1234.56 と 3 の行
  - When: 表を描く
  - Then: セルは `1,234.6 km` と `3.0 km`。
- Acceptance:
  - Given: `[format."formula.rate"]` が `suffix = "%"` で、式の列 rate の値が 45
  - When: 表を描く
  - Then: セルは `45%`。
- Acceptance:
  - Given: `[types] amount = "number"`、`[format.amount]` が `prefix = "¥"`・`thousands = true` で、amount が -1200 の行と、文字の `abc` の行
  - When: 表を描く
  - Then: セルは `-¥1,200` と `!abc`(数でない値は見せ方を当てない)。
- Acceptance:
  - Given: 同じ `[format.amount]` で、amount を 5000 に直してためた行
  - When: 表を描く
  - Then: セルは `*¥5,000`。
- Needs: utest, stest

#### 数の見せ方は画面の見せ方だけにし、ノートの値・並べ替え・絞り込み・式・編集の欄・`--print` などの書き出しは元の数のままにするべき
`req~cell-view.number-format-display-only~1` P1
- Rationale: 見せ方の字(`¥`・`,`)が値に混ざると、書き戻しと書き出しの先で数として読めなくなるため
- Acceptance:
  - Given: `[format.amount]` が `thousands = true`・`prefix = "¥"` で、amount が 98000 の行
  - When: amount のセルで Enter を押す
  - Then: 編集の欄は `98000`。
- Acceptance:
  - Given: 同じ設定
  - When: `--print`
  - Then: amount の値は `98000`。
- Acceptance:
  - Given: 同じ設定で amount が 98000・500・12000 の行
  - When: amount で昇順に並べる
  - Then: 500・12000・98000 の順(数の順)。
- Needs: utest, stest

#### 数の見せ方は、集計の行・まとまりの見出しの小計・グラフの値の字にも当てるべきで、件数を数える集計(Checked・Unchecked・Empty・Filled・Unique)と件数のグラフには当てないべき
`req~cell-view.number-format-totals~1` P1
- Rationale: 金額の列の合計と小計が `¥` と桁の区切りで出ないと、セルと見比べにくいため。件数は金額でないので `¥` を付けない
- Acceptance:
  - Given: `[format.amount]` が `thousands = true`・`prefix = "¥"` で、`summaries` が `amount: Sum` のビュー、amount が 98000 と 3500 の行
  - When: 表を描く
  - Then: 集計の行に「合計 ¥101,500」。
- Acceptance:
  - Given: 同じ設定で、category でまとめたビュー(food が 98000 の1行、daily が 3500 の1行)
  - When: 表を描く
  - Then: food の見出しの行に「合計 ¥98,000」。
- Acceptance:
  - Given: 同じ設定で、`summaries` が `amount: Filled`
  - When: 表を描く
  - Then: 集計の行に「空でない 2」(`¥` が無い)。
- Acceptance:
  - Given: 同じ設定で、グラフ `{ x = "category", y = "amount" }`(合計)
  - When: グラフの画面を開く
  - Then: food の棒の値の字は `¥98,000`。
- Needs: utest

#### 桁の区切りと小数点は、画面の言語の習慣に合わせるべき
`req~cell-view.number-format-locale~1` P1
- Rationale: ドイツ語やフランス語の画面で `1,234.5` と出ると、小数点と桁の区切りを読み違えるため
- Acceptance:
  - Given: `[format.distance]` が `thousands = true`・`decimals = 1` で、distance が 1234.5
  - When: 英語・日本語の画面で表を描く
  - Then: セルは `1,234.5`。
- Acceptance:
  - Given: 同じ設定
  - When: ドイツ語の画面で表を描く
  - Then: セルは `1.234,5`。
- Acceptance:
  - Given: 同じ設定
  - When: フランス語の画面で表を描く
  - Then: セルは `1 234,5`(区切りは狭い空き U+202F)。
- Needs: utest

#### `[format.<列>]` の知らない項目・型の違う値・範囲(`decimals` は 0〜10)の外の値と、制御の文字か文字の向きを変える書式の文字(U+061C・U+200E・U+200F・U+202A〜U+202E・U+2066〜U+2069・U+2028・U+2029・U+FEFF)を含む `prefix`・`suffix` は、警告してその項目だけを使わないべきで、画面に描くときも、頭と末尾の字の制御の文字と向きの書式の文字を見える字に置き換えるべき
`req~cell-view.number-format-invalid~1` P1
- Rationale: 書き誤りに気づけるようにしつつ、ほかの項目は効かせるため(設定のほかの項目と同じ。cli の設定の警告)。印は人から受け取った台帳のフォルダにも入っているので、頭と末尾の字に ESC や向きの書式の文字があると、端末の画面を乱せる(2026-11-25 の自動のセキュリティの見直し)。読むときに外し、描くときにも置き換えて二重に守る
- Acceptance:
  - Given: `[format.amount]` が `prefix = "¥"`・`decimals = 20`・`comma = true`
  - When: 起動する
  - Then: `format.amount.decimals` と `format.amount.comma` を言う警告が出て、amount が 98000 のセルは `¥98000`。
- Acceptance:
  - Given: `[format.amount]` が `prefix = "\u001b[31m"`・`suffix = "\u202e"`・`thousands = true`
  - When: 起動する
  - Then: `format.amount.prefix` と `format.amount.suffix` を言う警告が出て、amount が 98000 のセルは `98,000`。画面の字に ESC も U+202E も無い。
- Acceptance:
  - Given: 読み込みを通らずに、頭の字が `"\u001b[31m"` の見せ方が amount に当たった表(集計 `amount: Sum` とグラフ `y = "amount"` のあるビュー)
  - When: 表とグラフを描く
  - Then: セル・集計の行・グラフの値の字に ESC が無く、置き換えた見える字(`␛`)で出る。

#### 式の列の値のうち、ノートの値はノートの欄と同じ名前で、日付は日付の見せ方(cell-edit.date-format-display)で、ほかのノートのキーから引いた値はそのキーの値の名前(navigation.value-labels-cells)で見せるべき
`req~cell-view.lookup-shown~1` P1
- Rationale: 引いた値(base-view.lookup-properties)が、元の表のセルと同じに読めるようにするため(出典が `Library/霧の灯台守` でなく「霧の灯台守」、本の種類が `book` でなく「本」)。値の名前は今の表の決まりから取る(tbd~lookup-labels-from)。読むだけのセルなのは、ほかの式の列と同じ
- Acceptance:
  - Given: 抜き書きの表の式 `book = 'source.asFile()'` の列と、source が `"[[霧の灯台守]]"` の行(本は `Library/霧の灯台守.md`)
  - When: 表を描く
  - Then: その行の book のセルは `霧の灯台守`。
- Acceptance:
  - Given: `[display] note_name = '^\d{8}_'` と、人の表の式 `ms = 'file.linkedFrom("attendees")'` の列で、`Meetings/20261124_週次定例.md` だけが attendees で指す人の行
  - When: 表を描く
  - Then: その行の ms のセルは `[週次定例]`。
- Acceptance:
  - Given: `[rules.kind] values = ["book", "article"]`・`labels = { book = "本" }` と、抜き書きの表の式 `kind = 'source.asFile().properties.kind'` の列で、出典の kind が `book` の行
  - When: 表を描く
  - Then: その行の kind のセルは `本`。
- Acceptance:
  - Given: `[dates] format = "YYYY/MM/DD"` と、人の表の式 `met = 'file.linkedFrom("attendees").map(value.properties.when).max().date()'` の列で、一番遅い会議が 2026-11-24T10:00 の行
  - When: 表を描く
  - Then: その行の met のセルは `2026/11/24`。
- Needs: utest

## 未確定事項

### `display.column_width` の名前と置き場
`tbd~cell-view.column-width-config-name`
- Decider: 人
- Provisional: `[display]` の `column_width = { <列> = <桁> }`。`[display]` は全体・ワークスペース・表・ビューのどこにも書けるので、ビューごとの幅も同じ書き方で決められる。ほかの案: Obsidian Bases の `columnSize`(ビューのキー。単位が画面の点なので、桁の数とは合わない)、`[rules.<列>]` の `width`(列の決まりの隣。ビューごとには変えられない)。
- Basis: 2026-12-04 の話。まだ作っていない(要求だけ先に書いた)。作るときは `[display]` の項目が 17 になるので screen.display-config-keys の版を上げる。

### 設定の画面(`o`)から `display.column_width` を変えられるようにするか
`tbd~cell-view.column-width-config-screen`
- Decider: 人
- Provisional: 入れない(印か設定のファイルに書く。画面では `<` `>` とドラッグで変えられ、その幅は見た目の状態に覚える)。
