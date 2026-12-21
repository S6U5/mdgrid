# AI との接続(ai) の要求

## 目的

人のほかに、AI(端末で動くエージェントや、手元につないだチャットの道具)も台帳の値を直す。AI の直しは、ふだんはそのまま書く。台帳で AI に任せる列を絞ったときは、その列だけを直に書き、ほかは「案」として台帳に置き、人が画面で差分を見て受ける。共有のフォルダ(クラウドの同期・git)で何人かと AI が同じ台帳を書いても、だれかの直しを黙って消さないこと(write-back.merge-other-keys・cli.apply-stale-row)と、AI に許していない値を人の目を通さずに変えないことを芯にする。

要求を足す・変える・消すときは、PR で人がレビューして承認する(AI だけで要求を変えない)。要求の文の「しなければならない・するべき・してよい」の読み方は [README.md](README.md)。2026-11-28 に人が選んだ4つ(書き戻しの3者比較・案を画面で受ける・MCP の口・mdgrid から AI を呼ぶ)と、AI の書き込みの既定(許した列だけ直に書く)から始めた。2026-12-18 に人が既定を変えた: 設定しなければ AI はどの列も直に書け、絞りたい人が設定で絞る(ai.write-columns の版 2)。mdgrid から AI を呼ぶときも、mdgrid は API のキーを持たず、ネットにもつながず、設定に書いた手元のコマンドに渡す。

## 範囲外

- 採らない: 何人かが同時に同じ画面を開いて直す共同編集と、行の錠のサーバー(ファイルで持つ道具の範囲を超える)。
- 採らない: AI の直しをだれが出したかの名前(ログイン名)を案に書くこと(共有の台帳に個人の名前を残さないため。理由は案の `note` に書く)。

## 要求

### 案

#### `mdgrid [<表>] --apply <ファイル> --propose <理由>` は、`--apply` と同じ入力を読んで同じ検査(cli.apply-reject-all・cli.apply-stale-row)を通し、今と違うセルのうち AI が直に書いてよい列(ai.write-columns)のセルを画面の保存と同じ道で書き、ほかのセルは書かずに案(ai.proposal-file)として台帳に置くべき
`req~ai.propose-command~2` P1
- Rationale: AI が `--apply --yes` を使うと、許していない列まで人の目を通さずに書く。`--yes` を禁じるだけだと、AI は差分を人に見せて待つしかなく、人がいないと進まない。許した列は進め、残りは人があとで画面で受けられるようにする
- Acceptance:
  - Given: 印に `[ai] write = ["status"]` を書いた台帳の、`status: todo`・`due: 2026-12-01` のノート
  - When: `--print --with-path` の CSV の status を done、due を 2026-12-20 に直して `--apply <その CSV> --propose "締め切りを見直す"`
  - Then: ノートの status は done になり、due は 2026-12-01 のまま。台帳の `.mdgrid/proposals/` に、due を 2026-12-20 にする案のファイルが1つ。終了コード 0 で、標準出力に書いたセルの数・案にしたセルの数・案のファイルの名前。
- Acceptance:
  - Given: 印に `[ai] write = []` を書いた台帳
  - When: 同じく status と due を直して `--propose`
  - Then: ノートは変わらず、status と due の両方が1つの案になる。
- Acceptance:
  - Given: `[ai]` の無い台帳
  - When: 同じく status と due を直して `--propose`
  - Then: ノートの status は done、due は 2026-12-20 になり、案は置かない(ai.write-columns の既定)。
- Acceptance:
  - Given: 書き出したあとに外で due を直したノート
  - When: 書き出した CSV の status を直して `--propose`
  - Then: 何も書かず、案も置かず、終了コード 2(cli.apply-stale-row)。
- Acceptance:
  - Given: 書き出したまま直していない CSV
  - When: `--propose`
  - Then: 何も書かず、案も置かず、終了コード 0。
- Acceptance:
  - Given: `--propose` に `--yes` を添える、または `--apply` の無い `--propose`
  - When: 起動する
  - Then: 理由1行と終了コード 2(cli.fail-fast)。
- Needs: stest

#### `--apply`(`--propose` を付けた AI の書き込みと MCP の `update` も、付けない差分と `--yes` も)は、列を `[rules.<列>.then]` のある値に直したとき、画面で直したとき(cell-edit.then-set・cell-edit.then-if-empty)と同じに、同じ行の一緒に入れる値もためるべき(入力で直に直したセルが勝つ)
`req~ai.then-on-write~1` P1
- Rationale: 台帳の持ち主が「status を done にしたら完了日を入れる」と決めていても、AI が直すと status だけが変わり、完了日は空のままだった(AI がファイルを直に書くときと同じ抜け)。人が画面で決めた決まりを AI も同じに通ることが、mdgrid を通して直す理由になる(2026-12-18 に人が進めると決めた)。もとの直しを案にしたのに、一緒に入れる値だけを書くと、ノートがちぐはぐになるので、そのときは一緒に入れる値も同じ案にする。初めは `--propose` を付けない `--apply` では入れなかったが、何も知らない AI に試させたら、1つが `--apply --yes` で直して完了日が抜けた(2026-12-19)。どの道で直しても同じ結果になるよう、`--apply` の全部で入れる(2026-12-19 に人が決めた)。入れる値は、書く前の差分にも出る
- Acceptance:
  - Given: 今日が 2026-12-19、印に `[rules.status.then] done = { done_at = "{date}" }`・`[types] done_at = "date"` のある台帳の、`status: todo` のノート
  - When: 書き出した CSV の status を done に直して `--apply <その CSV> --propose "完了にする"`
  - Then: ノートの status は done、done_at は 2026-12-19。標準出力の書いたセルの数は 2。
- Acceptance:
  - Given: 同じ台帳
  - When: MCP の `update` で、そのノートの status を done にする
  - Then: ノートの status は done、done_at は 2026-12-19。
- Acceptance:
  - Given: 印に `[rules.status.then] doing = { start = { value = "{date}", if_empty = true } }` のある台帳の、`status: todo`・`start: 2026-12-01` のノート
  - When: status を doing に直して `--propose`
  - Then: status は doing、start は 2026-12-01 のまま。
- Acceptance:
  - Given: 1つ目と同じ台帳の、`status: todo`・`done_at: 2026-11-01` のノート
  - When: status を done に、done_at を 2026-12-01 に直した入力で `--propose`
  - Then: done_at は 2026-12-01(入力の値)。
- Acceptance:
  - Given: 1つ目と同じ台帳に `[ai] write = ["done_at"]`(status は任せていない)
  - When: status を done に直して `--propose`
  - Then: ノートは変わらず、status と done_at の両方が1つの案になる。
- Acceptance:
  - Given: 1つ目と同じ台帳
  - When: status を done に直して `--apply <その CSV>`、続けて `--apply <その CSV> --yes`
  - Then: 初めの差分に status と done_at の両方の行が出て、ノートは変わらない。`--yes` のあと、status は done、done_at は 2026-12-19。
- Needs: stest

#### 案は、台帳の根(印 `.mdgrid/workspace.toml` のあるフォルダ。無ければ開いたフォルダ)の `.mdgrid/proposals/` に、1つの案を1つの JSON のファイルにして置き、ほかの案のファイルを置き換えてはならない
`req~ai.proposal-file~2` P1
- Rationale: 同期の道具は同じファイルへの同時の書き込みを競合にする。案ごとに別のファイルにすれば、何台の機械から置いても重ならない
- Acceptance:
  - Given: AI にどの列も任せていない台帳(`[ai] write = []`)
  - When: 別の直しで `--propose` を2回
  - Then: `.mdgrid/proposals/` に2つの `.json`。どちらも、`note`(理由)・`created`(作った日時 `YYYY-MM-DDTHH:MM`)・`changes`(`path`(台帳の根からのパス)・`set`(列 → 値)・`was`(案を作ったときの、その列の値))を持つ。
- Acceptance:
  - Given: 印に書いた表(`[table.base]`)を `open` で開く台帳で、AI にどの列も任せていない(`[ai] write = []`)
  - When: 台帳のフォルダを渡して `--propose`
  - Then: 案の `changes` の `path` は、台帳の根からのパス(`t/a.md`)。
- Needs: stest

#### 設定 `ai.write`(列の名前の並び。既定は全部の列を表す `["*"]`)に書いた列だけを、AI の書き込み(ai.propose-command と MCP の口)で直に書くべき(`"*"` があれば全部の列を書き、空の並び `[]` はどの列も書かない)
`req~ai.write-columns~2` P1
- Rationale: 状態や進み具合のように、AI に任せてよい列は台帳ごとに違う。版 1 の既定は空(何も直に書かない)だったが、設定しない台帳では AI の直しが全部案になり、AI に頼んでも何も進まないように見えた。シェルを持つ AI はもともとファイルを直に書けるので、既定で止めても守れるのは MCP だけの口に限られる。版 2(2026-12-18 に人が決めた)で、既定は全部の列を直に書き、絞りたい人が設定で絞る(`[]` で全部を案にできる)。書き出したあとに変わった行を書かないこと(cli.apply-stale-row)は既定でも変わらない
- Acceptance:
  - Given: 全体の設定に `[ai] write = ["status"]`、台帳の印の表に `[table.ai] write = ["status", "tags"]`
  - When: その表で `--print-config --resolved`
  - Then: `ai.write` が `["status", "tags"]` で、出どころが表の範囲。
- Acceptance:
  - Given: `[ai]` をどこにも書いていない台帳
  - When: `--print-config --resolved`
  - Then: `ai.write` が `["*"]` で、出どころが既定。
- Acceptance:
  - Given: `[ai] write = ["status"]`
  - When: ビューに無い列(`priority`)を直した CSV で `--propose`
  - Then: priority は案になる(書かない)。
- Needs: stest

#### 画面は、開いた表の行を指す案があれば、下の帯に案の数を出し、押すかコマンドのパレットの「AI の案を見る」で案を並べるべき
`req~ai.proposal-notice~1` P1
- Acceptance:
  - Given: 開いた表の2つのノートを指す1つの案と、ほかの表のノートだけを指す案
  - When: 表を開く
  - Then: 下の帯に「AI の案 1件」。「AI の案を見る」で、その案の理由・作った日時・セルの数が1行に並ぶ。
- Acceptance:
  - Given: 表を開いているあいだに、同期で案のファイルが届いた
  - When: 次の見回り(`poll_ms`)
  - Then: 下の帯の案の数が増える。
- Needs: utest

#### 並べた案を選んで「入れる」と、案の値をためる変更にし(保存の確認で差分を見て書く)、案のファイルを消すべき。案を作ったときの値(`was`)と今の値が違うセルと、もう表に無い行のセルは入れず、その数を知らせるべき
`req~ai.proposal-take~1` P1
- Rationale: AI の案も人の直しと同じ流れ(ためる → 差分 → 保存)を通し、取り消しもできるようにする。案を作ったあとにほかの人が直したセルを案で戻さない
- Acceptance:
  - Given: due を 2026-12-20 にする案(`was` は 2026-12-01)
  - When: 案を選んで「入れる」
  - Then: due に 2026-12-20 のためる変更(未保存 1)。ノートのファイルはまだ変わらず、案のファイルは消える。
- Acceptance:
  - Given: 案を作ったあとに、外で due を 2026-12-05 に直した
  - When: 「入れる」
  - Then: due はためず、知らせに入れなかったセルの数 1。案のファイルは消える。
- Needs: utest

#### 並べた案を選んで「捨てる」と、案のファイルを消し、表とノートは変えないべき
`req~ai.proposal-discard~1` P1
- Acceptance:
  - Given: 1つの案
  - When: 選んで「捨てる」
  - Then: 案のファイルが消え、未保存は 0 のまま、下の帯の案の数が消える。
- Needs: utest

### MCP の口

#### `mdgrid <台帳> --mcp` は、標準入力と標準出力で MCP(JSON-RPC 2.0、1行に1つのメッセージ)を話し、`initialize`・`tools/list`・`tools/call`・`ping` に答え、標準入力が閉じたら終わるべき
`req~ai.mcp-server~1` P1
- Rationale: シェルを持たないチャットの道具(手元の MCP のつなぎ先)からも、同じ検査と書き戻しの道で台帳を読んで直せるようにする。手元だけで動き、ネットにはつながない
- Acceptance:
  - Given: 台帳のフォルダ
  - When: `--mcp` で起動し、`initialize` を送る
  - Then: 同じ `id` の答えに、`serverInfo.name` が `mdgrid` で、`capabilities.tools` がある。
- Acceptance:
  - Given: 起動した `--mcp`
  - When: 知らないメソッドを送る
  - Then: JSON-RPC の誤り(`-32601`)を返し、続けて次のメッセージに答える。
- Acceptance:
  - Given: 起動した `--mcp`
  - When: 標準入力を閉じる
  - Then: 終了コード 0 で終わる。
- Needs: stest

#### MCP の道具は、表の一覧(`tables`)・表の設定(`describe`)・行を読む(`query`)・数える(`count`)・点検(`check`)・直す(`update`)・作る(`create`)・本文を直す(`edit_body`)の8つにし、どれも起動で渡した台帳の中だけを、mdgrid の `--print`・`--count`・`--check`・`--apply … --propose`・`--new-note … --set`・`--edit-body … --propose` と同じ道で読み書きし、シェルを通したコマンドやエディタ・git を走らせてはならない
`req~ai.mcp-tools~3` P1
- Rationale: AI に渡す口を、台帳を読むことと、許した形で直すこと・足すことに限る。版 2(2026-12-18)で、行を足す `create`(ai.mcp-create)を加えて6つから7つにした。版 3(2026-12-21)で、本文を直す `edit_body`(ai.mcp-edit-body)を加えて8つにした
- Acceptance:
  - Given: 起動した `--mcp`
  - When: `tools/list`
  - Then: 名前が tables・describe・query・count・check・update・create・edit_body の8つの道具が、それぞれ入力の JSON Schema つきで並ぶ。
- Acceptance:
  - Given: `status: todo` のノートの台帳
  - When: `query` を `{"filter": "status == \"todo\""}` で呼ぶ
  - Then: 答えの文に、そのノートの `path`・`status`・`_rev` を持つ JSON の行がある。
- Acceptance:
  - Given: 台帳
  - When: `query` の `table` に台帳に無い表の名前
  - Then: `isError` が真で、ある表の名前を並べた理由。
- Needs: stest

#### MCP の `create` は、`name`(ノートの名前)と `values`(列と値)を受けて、`--new-note <名前> --set <列>=<値>`(cli.new-note-create・cli.new-note-set)と同じに、表の新しいノートの決まり(置き場・名前の頭・前もって入れる値・本文の雛形・必須の列)で新しいノートを1つ作り、作ったパスを答えるべき
`req~ai.mcp-create~1` P1
- Rationale: MCP でつないだ AI は、今ある行の値を直せても、行を足せなかった(「タスクを作って」に応えられない。2026-12-18 に人が言った)。作る道を画面と `--new-note` と同じにすれば、AI が作ったノートも人が作ったノートと同じ形になる。今あるノートは上書きしない。作ることは `ai.write` の列の決まりに掛けず、そのまま作る(2026-12-18 に人が「普通に作れればいい」と決めた)
- Acceptance:
  - Given: 今日が 2026-12-18、表に `[table.new_note] name = "{date:YYYYMMDD}_"`・`name_head = "hide"`・`[table.new_note.set] status = "todo"`、`[table.types] due = "date"`・`tags = "list"` のある台帳
  - When: `create` を `{"name": "牛乳を買う", "values": {"due": "2026-12-20", "tags": ["家", "買い物"]}}` で呼ぶ
  - Then: `isError` が偽で、答えの文の1行目が作ったノートのパス(名前が `20261218_牛乳を買う.md`)。そのノートに `status: todo`・`due: 2026-12-20` と、tags の2つの項目がある。
- Acceptance:
  - Given: 同じ台帳
  - When: `create` を `{"name": "x", "values": {"due": "そのうち"}}` で呼ぶ
  - Then: `isError` が真で、due が列の型に合わないという理由。ノートは作らない。
- Acceptance:
  - Given: 同じ台帳で、いま作ったノートと同じ名前
  - When: もう一度 `create`
  - Then: `isError` が真で、前のノートは変わらない。
- Acceptance:
  - Given: 同じ台帳
  - When: `create` を `name` なしで呼ぶ
  - Then: `isError` が真で、`name` が要るという理由。
- Acceptance:
  - Given: 表に `[table.rules.status] values = ["todo", "done"]` のある台帳
  - When: `create` を `{"name": "y", "values": {"status": "いつか"}}` で呼ぶ
  - Then: `isError` が偽でノートができ、答えの文に、そのノートの status が候補に無いことを知らせる行(`--check` の行と同じ)がある。
- Acceptance:
  - Given: 登録した表の口(ai.mcp-places)で、登録「タスク」のフォルダ A
  - When: `create` を `{"table": "タスク", "name": "z"}` で呼ぶ
  - Then: フォルダ A の台帳にノートができる。
- Needs: stest

#### MCP の `create` は、フォルダの表では、新しいノートをその表のフォルダ(表の行になる場所)に作るべき
`req~ai.mcp-create-in-table~1` P1
- Rationale: 2026-12-19 の見直しで、`[new_note] folder` の無いフォルダの表に `create` すると、ノートが印の根にできて表に出てこないと分かった(答えは成功)。AI は「足した」と人に言い、人の表には無い。画面と、表のフォルダを渡した `--new-note`(cli.new-note-table-folder)は表のフォルダに作るので、`create` も同じ場所に作る。`--new-note --table`(cli.table-new-note)の置き場は変えない
- Acceptance:
  - Given: 印に `[[table]] name = "T"`・`path = "t"`・`[table.new_note.set] status = "todo"`(`folder` は無い)の台帳 `notes/`
  - When: `notes` で起動した `--mcp` に、`create` を `{"table": "T", "name": "x"}` で呼ぶ
  - Then: `notes/t/x.md` ができ(`notes/x.md` はできない)、フロントマターに `status: todo`。続けて `query` を `{"table": "T"}` で呼ぶと、その行がある。
- Needs: stest

#### MCP の `create` は、`values` の数・真偽・並びを、JSON の型のままノートに書くべき
`req~ai.mcp-create-typed~1` P1
- Rationale: 2026-12-19 の見直しで、型の決まっていない列(まだどのノートにも無い列)に数 3 を渡すと文字 `"3"` で書かれ、あとの `count > 2` の絞り込みに当たらないと分かった。並びの要素の中の `,` は2つに割れ、名前に `=` のある列は別の列になった。AI は JSON の型で意図を渡しているので、そのまま書く。列の型が決まっていて JSON の型が合わないとき(日付の列に数など)は、作らずに止める(ai.mcp-create の「型に合わない値は作らない」と同じ)。文字の値は今までどおり列の型で読む(`--set` と同じ)。渡し方は、内向きの旗 `--new-note … --set-json <JSON>`(`--help` には出さない)
- Acceptance:
  - Given: 型を決めていない表
  - When: `create` を `{"name": "x", "values": {"count": 3, "ok": true, "tags": ["home", "a,b"], "code": "3"}}` で呼ぶ
  - Then: できたノートの count は数の 3、ok は真偽の true、tags は home と `a,b` の2つの要素、code は文字の 3。続けて `query` を filter `count > 2` で呼ぶと、その行が返る。
- Acceptance:
  - Given: `[table.types] due = "date"` の表
  - When: `create` を `{"name": "bad", "values": {"due": 20261220}}` で呼ぶ
  - Then: `isError` が真で、ノートはできない。
- Needs: stest

#### MCP の `create` は、見出しの名前(`query` が返す名前)で渡した列をノートのキーに直して書き、表が置いた列のどれでもない名前は、新しいキーとして書いたことを答えで知らせるべき
`req~ai.mcp-create-columns~1` P1
- Rationale: `query` は列を見出しの名前(`Due`)で返すので、AI はその名前のまま `create` に渡しやすい。そのまま書くと別のキー `Due:` ができ、表の期限は空のままで、答えは成功になる(2026-12-19 の試しで起きた)。`update` は見出しの名前を受けるので、`create` も揃える。綴りの違う名前(`deadline`)は、作るのを止めずに知らせる(新しいキーを足したいこともあるため)。表の `.base` が無い表(素のフォルダの表)は、置いた列が分からないので今までどおり
- Acceptance:
  - Given: `properties` に `"note.due" = { displayName = "Due" }` を持つ `.base` の表
  - When: `create` を `{"name": "x", "values": {"Due": "2026-12-30"}}` で呼ぶ
  - Then: できたノートのフロントマターに `due: 2026-12-30` があり、キー `Due` は無い。
- Acceptance:
  - Given: 同じ表
  - When: `create` を `{"name": "y", "values": {"deadline": "2026-12-30"}}` で呼ぶ
  - Then: `isError` が偽でノートができ、答えの文に、`deadline` が表の列に無いことと、表の列の名前(due)を知らせる行がある。
- Needs: stest

#### MCP の `update` は、書いたノートに型と決まりに合わない値があれば、`create` と同じに、その問題の行を答えに添えるべき
`req~ai.mcp-update-warns~1` P1
- Rationale: 候補の値の外(`finished`・`Done`)を `update` で書くと、答えは「書いた」だけで、AI も人も気づかない(その行は `then` も動かず、どのビューの「済み」にも入らない)。`create` は作ってから知らせる(tbd~ai.mcp-create-rules)ので、`update` も書いてから知らせる。止めるかどうかは同じ未確定事項で決める
- Acceptance:
  - Given: `[table.rules.status] values = ["todo", "done"]` の表の、`status: todo` のノート
  - When: `update` でそのノートの status を `finished` にする
  - Then: `isError` が偽でノートの status は finished。答えの文に、そのノートの status が候補に無いことを知らせる行(`--check` の行と同じ)がある。
- Acceptance:
  - Given: 同じ表
  - When: `update` でそのノートの status を `done` にする
  - Then: 答えの文は、書いたノートのパスと書いた数だけ(問題の行は無い)。
- Needs: stest

#### MCP は、ビューが行を絞ることを AI に知らせるべき: `tables` は表のビューの名前と選ばないときのビューを、`describe` のまとめはビューごとの絞り込みと列のキーと見出しの名前を持ち、ビューを選ばない `query` は、先頭のビューに絞り込みがあれば、その絞り込みとほかのビューの名前を答えに添える
`req~ai.mcp-views-shown~1` P1
- Rationale: ビューを選ばない `query`・`count` は先頭のビューの行だけを読む。先頭が「済みを除く」ビューだと、「済みのタスクは?」に `[]` が返り、AI は「無い」と答える(2026-12-19 の試しで起きた。ビューの名前は、誤ったビューを渡したときの誤りにしか出なかった)。`count` の答えは数だけのままにする(数として読まれるため)。列は、`query` が見出しの名前で返し、絞り込みと並べ替えはキーで書くので、対応をまとめに書く
- Acceptance:
  - Given: ビュー `Open`(絞り込み `status != "done"`)と `Done` を、この順に持つ `.base` の表
  - When: `tables`
  - Then: その表の `views` が Open・Done、`view` が Open。
- Acceptance:
  - Given: 同じ表で、`properties` に `"note.due" = { displayName = "Due" }`
  - When: `describe`
  - Then: 答えの頭の `#` の行の中に、ビューの名前 Open とその絞り込み `status != "done"`、ビューの名前 Done、列のキー due と見出しの名前 Due がある。答えの全体は TOML として読める。
- Acceptance:
  - Given: 同じ表
  - When: `query` をビューなしで呼ぶ
  - Then: 答えの文の JSON の行のあとに、ビューの名前 Open・その絞り込み・ほかのビューの名前 Done を持つ行がある。
- Acceptance:
  - Given: 同じ表
  - When: `query` を `{"view": "Done"}` で呼ぶ
  - Then: 答えの文は JSON の行だけ(ビューを知らせる行は無い)。
- Needs: stest

#### MCP の `describe` の答えは、作る・直す前に AI が表の決まりを読めるよう、列の型(`[types]`)・値の決まり(`[rules]`)・新しいノートの決まり(`[new_note]`)を持ち、その頭に、作る・直すときに要る決まり(前もって入る値・必須の列・列の型・候補の値・直に書ける列)のまとめを添えるべき
`req~ai.mcp-describe-rules~1` P1
- Rationale: AI が `create`・`update` に渡す値(日付の形・候補の値・必須の列)を、当てずっぽうでなく表の設定から取れるようにする(2026-12-18 に人が「表のルールを取得するなら取得できるように」と言った)。道具の説明も、表を知らないときは先に `describe` を読むよう案内する。設定の全部は長く(見た目の設定が大半)、AI が要る所を見落とすので、頭にまとめを置く。まとめは TOML のコメントの行にして、答えを TOML のまま読めるようにする
- Acceptance:
  - Given: 表に `[table.types] due = "date"`・`[table.rules.status] values = ["todo", "done"]`・`[table.new_note] required = ["due"]` のある台帳
  - When: `describe`
  - Then: 答えの TOML の `types.due` が `date`、`rules.status.values` が todo・done、`new_note.required` が due。
- Acceptance:
  - Given: 表に `[table.types] due = "date"`・`[table.rules.status] values = ["todo", "done"]`・`[table.new_note] required = ["due"]`・`[table.new_note.set] status = "todo"`・`[table.ai] write = ["status"]` のある台帳
  - When: `describe`
  - Then: 答えの頭に `#` で始まる行が続き、その行の中に、前もって入る値(`status = todo`)、必須の列(due)、列の型(`due (date)`)、候補の値(`status (todo | done)`)、直に書ける列(status)がある。答えの全体は TOML として読める。
- Acceptance:
  - Given: 起動した `--mcp`
  - When: `tools/list`
  - Then: `create` の説明に `describe` の名前がある。
- Needs: stest

#### MCP の `update` は、`--apply … --propose`(ai.propose-command)と同じに、設定 `ai.write` の列は書き、ほかは案として台帳に置き、書き出したあとに変わった行(`_rev` が違う行)は書かないべき
`req~ai.mcp-update~1` P1
- Acceptance:
  - Given: `[table.ai] write = ["status"]` の表の、`status: todo`・`due: 2026-12-01` のノート
  - When: `update` を `{"reason": "見直す", "changes": [{"path": <query の path>, "_rev": <query の _rev>, "status": "done", "due": "2026-12-20"}]}` で呼ぶ
  - Then: ノートの status は done、due は元のまま。案のファイルが1つ(due)。答えに書いた数と案にした数。
- Acceptance:
  - Given: query のあとに外で due を直したノート
  - When: 同じく `update`
  - Then: `isError` が真で、何も書かず案も置かない。
- Needs: stest

#### パスを渡さない `mdgrid --mcp` は、登録した表(cli.places-store)があるとき、登録した表を名前で選んで読み書きする口になり、`tables` は登録の名前・分類・パス・ビューを並べ、ほかの道具は `table` に渡した登録の名前の表を、その登録のパス(とビュー)で開くべき
`req~ai.mcp-places~1` P1
- Rationale: AI のつなぎ先を、フォルダ1つでなく、その人の mdgrid(よく使う表の登録)にするため。つなぐ側の設定に台帳のパスを書かなくて済み、人が画面で開く表と同じ名前で AI も表を選べる
- Acceptance:
  - Given: places.toml に、名前「タスク」・分類「仕事」・フォルダ A と、名前「読書」・フォルダ B の2つの登録
  - When: パスを渡さずに `--mcp` で起動し、`tables` を呼ぶ
  - Then: 答えの JSON の並びに、`name` が「タスク」で `group` が「仕事」の行と、`name` が「読書」の行がある。
- Acceptance:
  - Given: 同じ登録で、フォルダ B に `title: Dune` のノート
  - When: `query` を `{"table": "読書"}` で呼ぶ
  - Then: 答えの行に `title` が Dune のノートがあり、フォルダ A のノートは無い。
- Acceptance:
  - Given: 同じ登録
  - When: `query` の `table` に、登録に無い名前
  - Then: `isError` が真で、登録してある名前を並べた理由。
- Acceptance:
  - Given: 同じ登録
  - When: `query` を `table` なしで呼ぶ
  - Then: `isError` が真で、`table` に登録の名前が要ることと、登録してある名前を並べた理由。
- Acceptance:
  - Given: 登録の「タスク」のフォルダ A の印に `[table.ai] write = ["status"]`、`status: todo`・`due: 2026-12-01` のノート
  - When: `update` を `{"table": "タスク", "reason": "見直す", "changes": [{"path": <query の path>, "_rev": <query の _rev>, "status": "done", "due": "2026-12-20"}]}` で呼ぶ
  - Then: ノートの status は done、due は元のまま。フォルダ A の台帳に案のファイルが1つ。
- Acceptance:
  - Given: places.toml に登録が無い
  - When: ノートのフォルダで、パスを渡さずに `--mcp` で起動し、`tables` を呼ぶ
  - Then: 今までどおり、今のフォルダの表が並ぶ。
- Needs: stest

### 本文の直し

#### `mdgrid <台帳> --edit-body <ファイル>` は、JSON の直しの並び(1つの直しは `path`・`_rev`(あれば)と、`replace` と `with`(本文の中のその文字を1か所だけ置き換える)か、`append` と `under`(あれば。本文の最後か、その見出しの節の終わりに足す)のどちらか)を読み、全部を確かめてから、`--yes` なら書き、無ければ差分だけを出すべき
`req~ai.body-edit-command~1` P1
- Rationale: AI がノートの本文(作業の記録やメモ)を直したいとき、今は `.md` を直に書くしかなく、そこでは書き出したあとの変化の確かめ(cli.apply-stale-row)も、人が決めた AI の決まり(ai.write-columns)も効かない(2026-12-21 に人が「いれよう」と決めた)。本文の全部の上書きは、人が書いた部分を消しやすいので置かず、場所の決まる置き換えと、足すことだけにする。`--apply` と同じに、1つでも直せないものがあれば何も書かない
- Acceptance:
  - Given: `status: todo` のフロントマターと本文 `## やること\n- 牛乳\n\n## メモ\n古いメモ\n` のノート
  - When: `[{"path": <そのノート>, "replace": "古いメモ", "with": "新しいメモ"}]` を `--edit-body <その JSON> --yes`
  - Then: 本文の「古いメモ」が「新しいメモ」になり、ほかのバイトは変わらない。終了コード 0 で、標準出力に書いたノートのパス。
- Acceptance:
  - Given: 同じノート
  - When: `{"append": "- 卵", "under": "## やること"}` の直しで `--yes`
  - Then: 「- 牛乳」の次の行に「- 卵」が入り、そのあとの空の行と「## メモ」の節はそのまま。
- Acceptance:
  - Given: 同じノート
  - When: `under` の無い `{"append": "追記"}` の直しで `--yes`
  - Then: 本文の最後の行のあとに「追記」の行が入る。
- Acceptance:
  - Given: 同じノート
  - When: `replace` が本文に無い文字・本文に2か所ある文字・空の文字のどれか、または `under` が本文に無い見出しの直しで `--yes`
  - Then: 何も書かず、理由と終了コード 2。
- Acceptance:
  - Given: 2つのノートへの直しで、2つ目の `replace` が本文に無い
  - When: `--edit-body <その JSON> --yes`
  - Then: どちらのノートも変わらず、終了コード 2。
- Acceptance:
  - Given: `--print --with-path --format json` で書き出したあとに、外でフロントマターの値を直したノート
  - When: 書き出したときの `_rev` を添えた直しで `--yes`
  - Then: 何も書かず、終了コード 2(cli.apply-stale-row と同じ)。
- Acceptance:
  - Given: 同じノート
  - When: `--yes` も `--propose` も無しで `--edit-body`
  - Then: ノートは変わらず、標準出力に、そのノートの本文の差分(`-` と `+` の行)。
- Needs: utest, stest

#### 本文の直し(ai.body-edit-command と MCP の `edit_body`)は、フロントマターのバイトを変えてはならず、フロントマターの無いノートにフロントマターを作ってもならず、`.csv`・`.tsv` の台帳の行(本文の無い行)は直さずに理由を返すべき
`req~ai.body-edit-frontmatter~1` P0
- Rationale: 列の値は `update` と `--apply` だけが決まり(型・`then`・`ai.write`)を通して書く。本文の道からフロントマターに届くと、その決まりを全部すり抜ける
- Acceptance:
  - Given: フロントマターに `status: todo` があり、本文に `todo` の無いノート
  - When: `{"replace": "status: todo", "with": "status: done"}` の直しで `--yes`
  - Then: 何も書かず(本文にその文字が無い)、終了コード 2。
- Acceptance:
  - Given: フロントマターの無い、本文 `メモ\n` だけのノート
  - When: `{"replace": "メモ", "with": "---\nstatus: done\n---\nメモ"}` の直しで `--yes`
  - Then: 何も書かず、フロントマターを作ることになるという理由と、終了コード 2。
- Acceptance:
  - Given: `.csv` の台帳
  - When: その行への直しで `--yes`
  - Then: 何も書かず、本文の無い行だという理由と、終了コード 2。
- Needs: utest, stest

#### `--edit-body <ファイル> --propose <理由>` は AI の書き込みで、設定 `ai.write` に `"*"` か `"_body"` があれば本文の直しを書き、無ければ何も書かずに理由1行と終了コード 2 で終わるべき
`req~ai.body-write~1` P1
- Rationale: 台帳の持ち主が AI に任せる所を絞れるよう、本文も `ai.write` の1つの名前(`_body`)として扱う(2026-12-21 に人が承けた案)。既定の `["*"]` は本文も含む(ai.write-columns の版 2 と同じ考え)。任せていない台帳で本文の直しをどうするかは tbd~ai.body-proposal
- Acceptance:
  - Given: `[ai]` の無い台帳のノート
  - When: 本文の置き換えを `--edit-body <その JSON> --propose "メモを直す"`
  - Then: 本文が直る。終了コード 0。
- Acceptance:
  - Given: 印に `[ai] write = ["status", "_body"]` の台帳
  - When: 同じく `--propose`
  - Then: 本文が直る。
- Acceptance:
  - Given: 印に `[ai] write = ["status"]` の台帳
  - When: 同じく `--propose`
  - Then: ノートは変わらず、案も置かず、`_body` の名前を含む理由と終了コード 2。
- Acceptance:
  - Given: `--edit-body` に `--yes` と `--propose` を両方添える
  - When: 起動する
  - Then: 理由1行と終了コード 2(cli.fail-fast)。
- Needs: stest

#### MCP の `edit_body` は、`reason` と `edits`(ai.body-edit-command と同じ直しの並び。`path` と `_rev` は `query` の答えのもの)を受けて、`--edit-body - --propose <理由>` と同じ道で本文を直し、直したノートのパスを答え、そのノートが表の本文の雛形の見出し(cli.check-template)に沿っていなければ、その問題の行を答えに添えるべき
`req~ai.mcp-edit-body~1` P1
- Rationale: MCP でつないだ AI は、列の値を `update` で直せても、本文(作業の記録・メモ)を直す道が無かった(2026-12-21 に人が「いれよう」と決めた)。直したあとに雛形の見出しを崩していれば、`update` が決まりに合わない値を知らせる(ai.mcp-update-warns)のと同じに、すぐ分かるようにする
- Acceptance:
  - Given: 本文 `## やること\n- 牛乳\n` のノートの台帳
  - When: `query` の `path`・`_rev` で、`edit_body` を `{"reason": "足す", "edits": [{"path": …, "_rev": …, "append": "- 卵", "under": "## やること"}]}` で呼ぶ
  - Then: `isError` が偽で、答えの文にそのノートのパス。ノートの本文は `## やること\n- 牛乳\n- 卵\n` で、フロントマターは変わらない。
- Acceptance:
  - Given: `query` のあとに外でフロントマターを直したノート
  - When: 同じく `edit_body`
  - Then: `isError` が真で、ノートは変わらない。
- Acceptance:
  - Given: `[table.ai] write = ["status"]` の表
  - When: `edit_body`
  - Then: `isError` が真で、理由に `_body`。ノートは変わらない。
- Acceptance:
  - Given: 本文の雛形 `## やること\n## メモ\n` の表のノート
  - When: `edit_body` で「## メモ」の見出しの行を消す置き換え
  - Then: `isError` が偽でノートは直り、答えの文に「## メモ」が無いことを知らせる行がある。
- Needs: stest

#### MCP の `check` は、`template` が真のとき、`--check --template`(cli.check-template)と同じに、ノートの本文が表の本文の雛形の見出しに沿っているかを確かめた問題の行を答えるべき
`req~ai.mcp-check-template~1` P1
- Rationale: 雛形どおりのノートを AI に作らせ・直させるとき、どのノートが雛形から外れたかを AI が自分で見つけて直せるようにする(2026-12-21 に人が「テンプレートに基づいているかなども判定できるといい」と言った)
- Acceptance:
  - Given: 本文の雛形 `## やること\n## メモ\n` の表に、本文 `## やること\n` のノート
  - When: `check` を `{"template": true}` で呼ぶ
  - Then: 答えの文に、そのノートのパスと「## メモ」を持つ行がある。
- Acceptance:
  - Given: 同じ表
  - When: `check` を `template` なしで呼ぶ
  - Then: 答えの文に「## メモ」の行は無い(今までの点検のまま)。
- Needs: stest

### AI に頼む

#### 設定 `ask.command`(コマンドと引数の並び。既定は空)は全体の設定(config.toml)にだけ書け、ワークスペースの印に書いたものは警告して使わないべき
`req~ai.ask-command~1` P1
- Rationale: 「AI に頼む」は、選んだ行の値を手元のコマンドに渡し、コマンドはそれをクラウドの AI に送ることもある。共有の台帳の印から、だれかのコマンドを走らせたり、ノートの値を外へ送らせたりしない(`[git]` と同じ)。API のキーは mdgrid が持たず、コマンドの側(手元の AI の道具)に任せる
- Acceptance:
  - Given: 台帳の印に `[ask] command = ["sh"]`
  - When: 印を読む
  - Then: 全体にだけ書けるという警告が出る。
- Acceptance:
  - Given: `ask.command` の無い設定と、ある設定
  - When: 表を開いてパレットを見る
  - Then: 無いときは「AI に頼む」が無く、あるときは並ぶ。
- Needs: utest

#### パレットの「AI に頼む」で頼みの文を打つと、選んだ行(無ければ今のビューの行。200 行まで)の台帳の根からのパスとフロントマターの値、列の名前と型と値の候補、頼みの文を `ask.command` の標準入力に渡し(シェルを通さない)、答えを待つあいだも画面を止めないべき
`req~ai.ask-run~1` P1
- Rationale: 要約や分類、空の欄を埋めるような直しを、表から頼めるようにする。ノートの本文は渡さない
- Acceptance:
  - Given: 標準入力をファイルに写して `[]` を答えるコマンドを `ask.command` にし、3行のうち2行を選んでいる
  - When: 「AI に頼む」で「期限を見直す」と打つ
  - Then: 写したファイルに、頼みの文と、選んだ2行のパスと値があり、選んでいない行のパスと本文は無い。答えを待つあいだ下の帯に「AI に頼んでいる」。
- Needs: utest

#### コマンドの答えの JSON の直し(`[{"path": …, "set": {列: 値}}]`)は、渡した行と列だけに絞って1つの案(ai.proposal-file。理由は頼みの文)にし、案を並べるべき(ai.proposal-notice)。直しが無い・答えに JSON が無い・コマンドが失敗したときは、案を作らずに理由を知らせるべき
`req~ai.ask-proposal~1` P1
- Rationale: AI の答えも人の目を通す(ai.proposal-take)。答えに書かれた渡していない行や列は、AI の思い違いとして捨てる
- Acceptance:
  - Given: 1行目の status を done にする直しと、渡していない行を指す直しを答えるコマンド
  - When: 「AI に頼む」
  - Then: 案のファイルが1つでき(理由は頼みの文、1行目の status だけ、`was` は今の値)、案の一覧が開く。ノートは変わらない。
- Acceptance:
  - Given: 0 でない終了コードで、標準エラーに理由を書いて終わるコマンド
  - When: 「AI に頼む」
  - Then: 案を作らず、知らせに標準エラーの最初の行。
- Acceptance:
  - Given: JSON の無い文を答えるコマンド
  - When: 「AI に頼む」
  - Then: 案を作らず、答えに直しが無いと知らせる。
- Needs: utest

### スキル

#### mdgrid の CLI の手引きのスキルは、ノートを足すときは `--new-note <名前> --set <列>=<値>` を使うことと、表の決まり(列の型・候補の値・新しいノートの決まり)を `--print-config --resolved` で読めることを書き、スキルの説明(description)は、読む・足す・直すのどれにも使うことと、日本語の頼み方の例を持つべき
`req~ai.skill-create~1` P1
- Rationale: スキルは書き出しと書き戻ししか教えず、AI は「タスクを足して」と頼まれると Markdown のファイルを自分で書いた(名前の頭・前もって入れる値・雛形が台帳の決まりとずれる)。説明も英語の書き出しの例だけで、日本語で頼んだときや、足す・直すの頼みで AI がスキルを自分の出番と見なかった(2026-12-18 に人が言った)
- Acceptance:
  - Given: SKILL.md
  - When: 読む
  - Then: 本文に `--new-note` と `--set` を使ってノートを作る手順と、`--print-config --resolved` で表の決まりを読むことがある。フロントマターの description に、`mdgrid` の名前、足す・直すの頼み(`add`・`update`)、日本語の例(「タスクを追加して」)がある。
- Needs: stest

#### mdgrid の CLI の手引きのスキルは、AI が値を直すときは `--apply <ファイル> --propose <理由>` を使い、直に書けなかったセルは人が画面で受けることを書き、`--yes` は人が頼んだときだけにする
`req~ai.skill-propose~1` P1
- Rationale: AI が `--yes` を自分で足さずに、許した列は進め、残りを人に渡せるようにするため
- Acceptance:
  - Given: SKILL.md
  - When: 読む
  - Then: `--propose` を使う手順と、案は人が画面の「AI の案を見る」で受けること、`--yes` は人が頼んだときだけであることがある。
- Needs: stest

### CLI から AI に使い方を伝える

#### `mdgrid --agent-guide` は、画面を出さずに、AI エージェント向けの手引き(プラグインのスキル mdgrid の SKILL.md の本文)と、プラグインがあることの案内を標準出力に出して、終了コード 0 で終わるべき
`req~ai.agent-guide~1` P1
- Rationale: スキルはプラグインを入れた AI にしか届かない。mdgrid が入っているだけの環境で AI に「mdgrid を使って」と頼んでも、AI は旗と式の書き方を知らず、使わずに Markdown を自分で読みに行く。実行ファイルが自分の手引きを出せば、「`mdgrid --agent-guide` を読んで使って」の一言(か AGENTS.md の1行)で済み、手引きは入っている版の旗といつも合う。プラグインがあることも添えると、AI が人に知らせられ、次からは頼まなくてもスキルが届く(入れるかは人が決める)
- Acceptance:
  - Given: 端末でない標準出力
  - When: `mdgrid --agent-guide`
  - Then: 終了コード 0 で、標準出力は、リポの `plugins/mdgrid/skills/mdgrid/SKILL.md` から頭のフロントマター(スキルの名前と説明)を除いた本文で始まり、そのあとにプラグインの案内が続く。案内には、リポの名前 `S6U5/mdgrid`、Claude Code での入れ方の2行(`/plugin marketplace add S6U5/mdgrid`・`/plugin install mdgrid@mdgrid`)、人に聞かずに入れないことがある。標準エラーは空。
- Needs: stest

#### 画面を出す起動で標準の入出力が端末でないときの理由の行は、画面を出さない使い方の入口(`mdgrid --help` と `mdgrid --agent-guide`)を、どの言語でも添えるべき
`req~ai.no-terminal-hint~1` P1
- Rationale: 何も知らない AI は、まず引数なしか、フォルダだけを渡して `mdgrid` を走らせる。そこで「画面を出せない」とだけ言われると、AI は mdgrid を使えないものと見て諦める。理由の行に入口があれば、1回の失敗で手引きにたどり着く
- Acceptance:
  - Given: ノートのあるフォルダと、端末でない標準の入出力
  - When: `LANG=ja_JP.UTF-8` と `LANG=en_US.UTF-8` の `mdgrid <そのフォルダ>`
  - Then: どちらも終了コード 2 で、標準エラーは1行で、その行に `mdgrid --help` と `mdgrid --agent-guide` がある。標準出力は空。
- Needs: stest

#### `--help` は、`--mcp`・`--propose`・`--agent-guide` を、どの言語でも出し、旗の説明の一覧より前に、AI エージェントに `mdgrid --agent-guide` を先に読むよう勧める行を置くべき
`req~ai.help-lists-ai~1` P1
- Rationale: `--mcp` と `--propose` は旗としては動くのに `--help` に無く、`--help` から使い方を組み立てる AI と人が、AI 向けの口を見つけられなかった(2026-12-18 に見つかった)。`--help` は 100 行を超え、旗の説明は終わりの近くに並ぶので、手引きの旗は頭の近くでも勧める(2026-12-19 に人が「エージェントがヘルプから見つけられるか」と言った)
- Acceptance:
  - Given: 文言の台帳のある言語(9つ)のそれぞれ
  - When: その言語の `mdgrid --help`
  - Then: どの言語でも、`--mcp`・`--propose`・`--agent-guide` で始まる説明の行がある。
- Acceptance:
  - Given: 同じ
  - When: その言語の `mdgrid --help`
  - Then: どの言語でも、旗の説明の最初の行(`--view`)より前に、`mdgrid --agent-guide` を勧める文の行(使い方の書式の行でも、旗の説明の行でもない行)がある。
- Needs: stest

### コネクタ(入れる形)

#### リポの Claude Code のプラグインは、入れると mdgrid の MCP の口が AI のつなぎ先に足されるよう、パスを渡さない `mdgrid --mcp`(ai.mcp-places)を起動する MCP の設定を持つべき
`req~ai.connector-plugin~1` P1
- Rationale: MCP のつなぎ先を設定のファイルに手で書かずに、スキルと同じプラグインを入れるだけでつなげるようにするため。入れない人の mdgrid は変わらない。設定の置き場と形(プラグインの根の `.mcp.json` の `mcpServers`)は Claude Code のプラグインの決まり
- Acceptance:
  - Given: リポの Claude Code のプラグイン
  - When: プラグインの根の `.mcp.json` を読む
  - Then: `mcpServers` に名前 `mdgrid` のつなぎ先が1つあり、`command` が `mdgrid`、`args` が `["--mcp"]`。
- Needs: stest

#### リポは、Claude のデスクトップアプリに入れる拡張(MCP Bundle)のマニフェストを持ち、マニフェストは同梱した実行ファイルをパスを渡さない `--mcp` で起動し、版は crate の版と同じにするべき
`req~ai.connector-bundle~1` P1
- Rationale: 端末を使わない人も、拡張を1つ入れるだけで自分の mdgrid の表を AI につなげるようにするため。マニフェストの名前(`manifest.json`)と項目は MCP Bundle の決まり
- Acceptance:
  - Given: リポの拡張のマニフェスト
  - When: 読む
  - Then: `name` が `mdgrid`、`version` が crate の版と同じ、`server.type` が `binary`、`server.mcp_config.args` が `["--mcp"]` で、`server.mcp_config.command` が拡張の中の実行ファイルを指す。
- Needs: stest

## 未確定事項

### コネクタで AI に見せる表は、登録した表の全部か、印を付けた表だけか
`tbd~connector-places-scope`
- Decider: 人
- Provisional: 登録した表の全部。コネクタは入れた人だけが使い(2026-11-30 の話「入れたい人だけ入れれば良い」)、直に書けるのは台帳ごとの `ai.write` の列で、既定は全部の列(ai.write-columns の版 2)
- Basis: 印を付けた表だけにすると、places.toml に項目が1つ増え、登録のたびに決めることが増える

### 登録の名前が2つの分類で重なるとき、AI はどう選ぶか
`tbd~connector-places-duplicate`
- Decider: 人
- Provisional: `table` に「分類/名前」を渡せば選べる。名前だけを渡して重なっていれば、`isError` で「分類/名前」の候補を並べる

### 拡張(MCP Bundle)に実行ファイルを同梱するか、入っている mdgrid を使うか
`tbd~connector-bundle-binary`
- Decider: 人
- Provisional: 同梱する。デスクトップアプリから起動するとき、シェルの PATH が通っているとは限らない(MCP Bundle の文書に PATH の扱いが無い)。同梱すると、リリースで OS ごとに拡張を組む仕事が増え、パッケージマネージャーで入れた mdgrid と版がずれることがある

### 拡張(MCP Bundle)をどの OS に出し、どこで配るか
`tbd~connector-bundle-release`
- Decider: 人
- Provisional: macOS(Intel・Apple シリコン)と Windows(x86_64)の3つを、GitHub Releases に `.mcpb` として添える。リリースの組み立て(release.yml)は、この問いが決まってから足す。それまではマニフェストだけを置く

### AI 向けの手引きを出す旗の名前
`tbd~ai.agent-guide-name`
- Decider: 人
- Provisional: `--agent-guide`。2026-12-18 に人が「入れて」と頼んだときの仮の名前。ほかの案は `--skill`(中身がスキルと同じと分かるが、スキルを知らない AI には何の旗か伝わらない)と `--help-ai`

### `--agent-guide` が出す手引きの範囲
`tbd~ai.agent-guide-scope`
- Decider: 人
- Provisional: CLI の手引きのスキル(mdgrid)の本文だけ。表の見せ方を印に書くスキル(mdgrid-views)は出さない
- Basis: 両方を出すと長くなり、表を読む・直すだけの AI にも印の書き方を読ませることになる。mdgrid-views も要るなら、旗に名前を渡す形(`--agent-guide views`)が考えられる

### MCP の `create` に、候補に無い値(`[rules]` の `values` の外)を渡したとき
`tbd~ai.mcp-create-rules`
- Decider: 人
- Provisional: 作ってから、答えの文で知らせる(AI は `update` で直す)。`--new-note --set` が候補に無い値でも作るので、同じ道を通す MCP も作る。型に合わない値は、`--new-note` と同じに作らない
- Basis: 作らずに断るほうが台帳はきれいに保てるが、`--new-note` と画面(候補の外の値も書けて `!` が付く)とで扱いが割れる。断るなら `--new-note` の側も合わせて決める

### 本文を AI に任せていない台帳で、AI の本文の直しをどうするか
`tbd~ai.body-proposal`
- Decider: 人
- Provisional: 書かずに断る(理由に `_body` の名前を出し、案は置かない)。2026-12-21 に人が承けた案は「許可がなければ案にする」だが、画面の「入れる」(ai.proposal-take)はセルの値をためる変更にする道だけで、本文の直しの差分を保存の確認に見せられない。差分を見せずに本文を書くと、書く前に差分を必ず見せる約束(docs/safety.md)を破るので、画面が本文の差分を見せられるまで案にしない
- Basis: 案にするなら、案の JSON に本文の直し(`body`: 置き換えか足す、案を作ったときの本文の印)を足し、画面の保存の確認に本文の差分を出す仕事が要る
