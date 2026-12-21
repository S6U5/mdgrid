# ワークスペース(workspace) の要求

## 目的

ワークスペースは、名前の付いた表(フォルダか `.base`)の集まりで、リンクの行き先・つながった行・表どうしのつながり・関係マップ([relations](relations.md))の範囲になる。設定のフォルダの `workspaces.toml` に持ち、画面のパレットとコマンドの引数で管理する。フォルダに `.mdgrid/workspace.toml` の印があれば、そちらを先に使う(workspace.marker)。書いたワークスペースが無いときは、全体の設定で選んだ検知(.obsidian/ のあるルートフォルダ・git のリポ)で範囲を決め、それも無ければ登録した表([cli](cli.md) の cli.places。よく開く場所のブックマーク)を使う。

要求を足す・変える・消すときは、PR で人がレビューして承認する(AI だけで要求を変えない)。要求の文の「しなければならない・するべき・してよい」の読み方は [README.md](README.md)。2026-11-17 に decidespec の仕様 [specs/_history/decidespec/workspace/spec.md](../_history/decidespec/workspace/spec.md) から移した。旧い ID との対応は [renames.md](renames.md)。

## 範囲外

- 採らない: 根の `mdgrid.toml` の形の印。印は `.mdgrid/workspace.toml` だけ(workspace.marker)。
- 採らない: 登録した表(cli.places)の分類をワークスペースにする形。登録はブックマークとして別に残す。

## 前提(旧い仕様で AI が置いた仮定)

- 表がいくつのワークスペースに入っていてもよい。`-w` が無ければ、`workspaces.toml` の順で最初のものを使う。

## 要求

### ワークスペース

#### ワークスペース(名前の付いた表の集まり)を、設定のフォルダの `workspaces.toml`(`[[workspace]]` の並び。`name` と、表の並び `table`(`name`・`path`(フォルダか `.base`)・`view`)と、ワークスペースと表それぞれの表のプロファイル(screen.profile-scopes。`[workspace.look]`・`[workspace.table.look]` など))に持つべき
`req~workspace.app-side-file~2` P1
- Acceptance:
  - Given:
  - When: `[[workspace]]` に name = "Product"、表を2つ
  - Then: 2つの表のワークスペース。
- Acceptance:
  - Given: `[workspace.look] theme = "nord"`
  - When:
  - Then: そのワークスペースの表が nord。

#### ワークスペースの設定は、ノートのフォルダには何も書かない
`req~workspace.app-side-no-note-write~1` P1
- Acceptance:
  - Given:
  - When: `mdgrid ~/notes/tasks --add-to Product`
  - Then: workspaces.toml だけが変わり、~/notes/tasks の中のファイルとフォルダは前後で同じ。

#### `workspaces.toml` の表の `path` の先頭の `~` は、ホームのフォルダを指す
`req~workspace.app-side-home~1` P1
- Acceptance:
  - Given: `path = "~/notes/tasks"` の表
  - When:
  - Then: ホームのフォルダの下の notes/tasks を表として開く。

#### `workspaces.toml` の読めない行は警告にして飛ばし、起動を止めてはならない
`req~workspace.app-side-bad-entry~1` P1
- Acceptance:
  - Given: path の無い表
  - When:
  - Then: 警告して飛ばし、起動は止まらない。

#### 画面のパレットから、ワークスペースを作る・今の表をワークスペースに足す(今のワークスペースから選ぶか新しく作る)・今の表をワークスペースから外す・ワークスペースを開く(一覧から選び、その表を開く)ができるべき
`req~workspace.palette~2` P1
- Acceptance:
  - Given:
  - When: 「この表をワークスペースに足す」 → 名前を選ぶ
  - Then: workspaces.toml にその表が入る。
- Acceptance:
  - Given:
  - When: 「ワークスペースを外す」
  - Then: 消える。

#### コマンドの引数 `mdgrid --workspaces` で、ワークスペースの一覧を出せるべき
`req~workspace.cli-list~1` P1
- Acceptance:
  - Given: Product に tasks と projects
  - When:
  - Then: `mdgrid --workspaces` に Product とその表 tasks・projects が出る。

#### コマンドの引数 `mdgrid <パス> --add-to <名前> [--as <表の名前>]` で、表をワークスペースに足せるべき(ワークスペースが無ければ作る)
`req~workspace.cli-add~1` P1
- Acceptance:
  - Given:
  - When: Product が無いときに `mdgrid ~/notes/tasks --add-to Product`
  - Then: Product ができ、`mdgrid --workspaces` に出る。

#### コマンドの引数 `mdgrid <パス> --remove-from <名前>` で、表をワークスペースから外せるべき
`req~workspace.cli-remove~1` P1
- Acceptance:
  - Given: Product に tasks がある
  - When: `mdgrid ~/notes/tasks --remove-from Product`
  - Then: `mdgrid --workspaces` の Product に tasks が出ない。

#### コマンドの引数 `mdgrid --remove-workspace <名前>` で、ワークスペースごと消せるべき
`req~workspace.cli-remove-workspace~1` P1
- Acceptance:
  - Given:
  - When: `mdgrid --remove-workspace Product`
  - Then: `mdgrid --workspaces` に Product が出ない。

#### コマンドの引数 `mdgrid -w <名前> [<パス>]` で、ワークスペースで表を開けるべき(パスが無ければ最初の表)
`req~workspace.cli-open~2` P1
- Acceptance:
  - Given:
  - When: `mdgrid -w Product`
  - Then: 最初の表で開く。
- Acceptance:
  - Given: 無い名前
  - When:
  - Then: 理由1行と 0 以外の終了コード。

#### ワークスペースの操作は、開くパス(位置の引数)と重ならない旗で書くべき
`req~workspace.cli-flags~1` P1
- Rationale: 同じ名前のフォルダを開けなくしないため
- Acceptance:
  - Given:
  - When:
  - Then: `workspace` という名前のフォルダは `mdgrid workspace` で開ける。

#### ワークスペースの操作のうち画面を出さないものは、標準出力がパイプでも動くべき
`req~workspace.cli-pipe~1` P1
- Acceptance:
  - Given:
  - When: `mdgrid --workspaces | cat`
  - Then: 一覧が出て、終了コードは 0。

#### 開いた表が属するワークスペース(`-w` で選んだもの、無ければ開いた表を含む最初のワークスペース)があれば、リンクの行き先を探す範囲・つながった行・表どうしのつながり・関係マップ・上の端のタブは、そのワークスペースの表(と今の表)だけを使うべき
`req~workspace.scope-use~1` P1
- Acceptance:
  - Given: ワークスペース Work に tasks と projects、Hobby に books
  - When:
  - Then: tasks で関係マップを開くと tasks と projects だけ。books を指すリンクは行き先の表に数えない。

#### 全体の設定 `[workspace]` の `detect` で、書いたワークスペースが無い表を開いたときに、開いたフォルダから上へたどって最初に見つかったルートフォルダ(`.obsidian/` のあるフォルダ)か git のリポの根(`.git` のあるフォルダ)を、名前の無いワークスペースとみなすべき(`detect` は `".obsidian"`・`".git"` の並びで、既定は `[".obsidian"]`。旧い値 `"vault"`・`"git"` も同じ意味で読み、移ったと警告する)
`req~workspace.detect-roots-find~2` P1
- Acceptance:
  - Given:
  - When: `.obsidian/` のあるルートフォルダの tasks を開く
  - Then: ルートフォルダの直下の projects も関係マップに出る。
- Acceptance:
  - Given: `[workspace] detect = []`
  - When:
  - Then: 検知しない。

#### 検知した名前の無いワークスペースの表は、根の直下の、ノートのあるフォルダにするべき(`.base` は入れない。要れば書いて足す)
`req~workspace.detect-roots-tables~1` P1
- Rationale: `.base` の表はルートフォルダを指すので、自動で入れるとほかの表と重なるため
- Acceptance:
  - Given: ルートフォルダの直下に tasks・projects(ノートあり)・empty(ノートなし)・`tasks.base`
  - When:
  - Then: 表は tasks と projects だけで、empty と `tasks.base` は入らない。

#### 範囲の決め方は、`-w` で選んだワークスペース → 開いたフォルダから上へたどって最初に見つかった `.mdgrid/workspace.toml`(workspace.marker)→ 開いた表を含む `workspaces.toml` のワークスペース → 検知(workspace.detect-roots)→ 登録した表(cli.places)の順にするべき
`req~workspace.scope-order-rank~2` P1
- Acceptance:
  - Given:
  - When: 書いたワークスペースとルートフォルダの両方に入る表
  - Then: 書いたほう。
- Acceptance:
  - Given: どれにも入らない
  - When:
  - Then: 登録した表(今までどおり)。

#### 今どの範囲かを、ヘッダーのパンくず(screen.breadcrumb)に範囲の名前で示すべき(検知した範囲は、関係マップの画面でだけ示してよい)
`req~workspace.scope-order-crumb~1` P1
- Acceptance:
  - Given:
  - When: ワークスペース Work の tasks を開く
  - Then: ヘッダーにワークスペースの名前 Work。

#### フォルダの `.mdgrid/workspace.toml` を、そのフォルダを根とするワークスペースの印として受けるべき
`req~workspace.marker-root~1` P1
- Acceptance:
  - Given: notes/.mdgrid/workspace.toml がある
  - When:
  - Then: notes/tasks を開くと、notes を根とするワークスペースが範囲になる。

#### 印の形は、アプリの側の1つのワークスペースと同じにする(`name`(無ければフォルダの名前)と表の並び `table`。`path` は根からの相対。ワークスペースの表のプロファイルは最上位に、表のものは `[table.look]` などに書く。screen.profile-scopes)
`req~workspace.marker-form~2` P1
- Acceptance:
  - Given:
  - When: table を1つ書く
  - Then: その表だけ。
- Acceptance:
  - Given: 印に `[look] theme = "nord"`
  - When:
  - Then: その下の表が nord。

#### 印に表を書かなければ、根の直下の、ノートのあるフォルダを表にする(`.base` は workspace.detect-roots と同じ理由で入れない)
`req~workspace.marker-auto-tables~1` P1
- Acceptance:
  - Given:
  - When:
  - Then: notes/.mdgrid/workspace.toml(表なし)→ notes の直下の tasks・projects がワークスペースの表。notes/tasks.base は入らない。

#### 印の最上位の `open` に印の表の名前(書いた表なら `name`、自動の表ならフォルダの名前)を書けば、根のフォルダを開いたときにその表を開くべき(cli.launch)
`req~workspace.marker-open~1` P1
- Acceptance:
  - Given: 表なしの印に `open = "projects"`
  - When:
  - Then: `mdgrid notes` が projects の表。

#### 印の `open` で開く表に `view` があれば、そのビューで開くべき
`req~workspace.marker-open-view~1` P1
- Acceptance:
  - Given: `open = "tasks"` と `[[table]] name = "tasks"`・`path = "tasks.base"`・`view = "人だけ"`
  - When:
  - Then: `mdgrid notes` が tasks.base の「人だけ」のビュー。

#### 印の `open` が印の表のどれも指さないときは、cli.config-file の形で警告して、`open` が無いときと同じに開くべき
`req~workspace.marker-open-unknown~1` P1
- Acceptance:
  - Given: `open = "無い"`
  - When:
  - Then: `.mdgrid/workspace.toml: open:` で始まる警告と、notes の既定の表。

#### `mdgrid [<フォルダ>] --init-workspace` で、そのフォルダ(無ければ今のフォルダ)に表を書かない印を作り、既にあれば書かずに理由を出すべき
`req~workspace.marker-init~2` P1
- Acceptance:
  - Given:
  - When: `mdgrid notes --init-workspace`
  - Then: notes/.mdgrid/workspace.toml ができる。
- Acceptance:
  - Given:
  - When: もう一度
  - Then: 書かずに理由を出す。

#### 今の範囲(workspace.scope-order)の表の一覧を、画面の左から表の上に重ねて出す引き出しで見せるべき
`req~workspace.drawer-overlay~1` P1
- Acceptance:
  - Given: ワークスペース「仕事」に tasks・projects
  - When: tasks で開き `w`
  - Then: 左に重ねて tasks・projects が出る。

#### 引き出しで選んだ表へ移れるべき
`req~workspace.drawer-switch~3` P1
- Acceptance:
  - Given:
  - When: projects を Enter
  - Then: projects の表になる。
- Acceptance:
  - Given:
  - When: projects をクリック
  - Then: projects の表で、範囲は「仕事」のまま。

#### 引き出しは、普段は出さないべき
`req~workspace.drawer-hidden~1` P1
- Rationale: 出しっぱなしにすると、左に自分の一覧を持つ端末の道具の中で動かしたとき左に帯が2本並び、表の幅も減るため
- Acceptance:
  - Given:
  - When:
  - Then: 普段の画面に引き出しの帯が無い。

#### 引き出しは、表の画面と関係マップのどちらでも、ヘッダーのパンくずの表の名前の所(screen.breadcrumb-drawer)・表の画面のキー `w`(割り当て直せる。screen.keys-vim-and-arrows)・パレットで開くべき
`req~workspace.drawer-open~3` P1
- Rationale: パンくずの範囲の名前の所は、ワークスペースどうしの切り替えの一覧を開く(screen.breadcrumb-switch)ので、引き出しはワークスペースの中の切り替えとして表の名前の所から開く(2026-11-25 に人が「ワークスペースを押した時はワークスペースの切り替えを、ビューを押した時はビューの切り替えを」と決めた)
- Acceptance:
  - Given:
  - When: tasks で開き `w`
  - Then: 引き出しが開く。
- Acceptance:
  - Given:
  - When: パンくずの表の名前「tasks ▾」をクリック
  - Then: 引き出しが開く。

#### 引き出しは、表を選ぶ(クリックか Enter)・Esc・引き出しの外のクリック・開いたのと同じボタンかキーで閉じるべき
`req~workspace.drawer-close~2` P1
- Acceptance:
  - Given:
  - When: projects を Enter
  - Then: 引き出しは閉じる。
- Acceptance:
  - Given:
  - When: 開いて Esc
  - Then: 何も変わらずに閉じる。

#### 引き出しに並べた今の範囲の表のうち、今の表に印を付けるべき
`req~workspace.drawer-current-mark~1` P1
- Acceptance:
  - Given:
  - When: tasks で開き `w`
  - Then: tasks(印付き)・projects。

#### 引き出しには今の範囲のページと表だけを並べ、ほかのワークスペース・「最初に開いた所」・お気に入りのワークスペースは並べないべき
`req~workspace.drawer-scope-only~1` P1
- Rationale: 引き出しはワークスペースの中の表の切り替えにし、ワークスペースどうしの行き来とお気に入りは切り替えの一覧(workspace.switch-open)にまとめる方が、分け方としてきれいなため(2026-11-25 に人が決め直した。前は引き出しに、ほかのワークスペースの畳んだ見出しと、最初に開いた所・お気に入りも並べていた)
- Acceptance:
  - Given: ワークスペース「仕事」に tasks・projects、「趣味」に books があり、「趣味」をお気に入りに入れている
  - When: tasks で開き `w`
  - Then: 引き出しには tasks・projects だけが並び、「趣味」も books も無い。
- Acceptance:
  - Given: 印のワークスペース mytestgrid で起動し、切り替えの一覧でお気に入りの tasks へ移った
  - When: 引き出しを開く
  - Then: tasks の表だけが並び、「最初に開いた所」の行も、お気に入りの行も無い。
- Needs: utest・stest

#### 範囲がワークスペースでない(検知(workspace.detect-roots)か登録した表(cli.places))ときは、引き出しにその範囲の表を並べるべき
`req~workspace.drawer-non-ws~1` P1
- Acceptance:
  - Given: ワークスペースが無く登録した表だけ
  - When:
  - Then: 登録した表が並ぶ。

#### ためた変更があるときに引き出しで別の表へ移るなら、登録した表へ移るとき(cli.places-list)と同じく保存か取りやめを確かめるべき
`req~workspace.drawer-unsaved~1` P1
- Acceptance:
  - Given:
  - When: 未保存の変更があるときに projects を選ぶ
  - Then: 保存の確かめ。

#### 関係マップで引き出しを開いたら、表の画面に戻ってから開くべき
`req~workspace.drawer-from-map~2` P1
- Acceptance:
  - Given:
  - When: 関係マップでヘッダーのパンくずの表の名前を押す
  - Then: 表の画面に戻り、引き出しが開く。

#### 印の `[[table]]` には、`path` の `.base` のファイルの代わりに、`.base` と同じ中身(`filters`・`formulas`・`properties`・`summaries`・`views`。キーの名前と式は `.base` と同じ)を TOML の表 `base` に書いてよく、そのときその表は、印の根に置いた同じ中身の `.base` を開いたのと同じに振る舞うべき(ビューのタブ・絞り込み・計算の列・表示名・グループ分け・並べ替え・`--print`・`--check`・`--view`)
`req~workspace.marker-base-inline~2` P1
- Acceptance:
  - Given: 根に `tasks.base` を置かず、印に `open = "台帳"`、`[[table]] name = "台帳"` と `[table.base]` に `filters = { or = ['file.inFolder("todo")'] }`・`[table.base.formulas] 担当 = 'if(actor == "ai", "AI", "人")'`・`[table.base.properties."note.title"] displayName = "題名"`・`[[table.base.views]]` を2つ(`name = "未完了"` で `status != "done"`、`name = "終わった"` で `status == "done"`、どちらも `groupBy = { property = "formula.担当", direction = "ASC" }`)
  - When:
  - Then: 根で `mdgrid --print` が未完了のビューの行で、見出しに「題名」。
- Acceptance:
  - Given: `--view 終わった`
  - When:
  - Then: done の行だけ。画面でタブに「未完了」「終わった」があり、担当でまとまりに分かれる。AGENTS.md の行は無い。

#### 印の表の `base` でノートを探す範囲は、印の根からにするべき(base-view.root-folder)
`req~workspace.marker-base-root~1` P1
- Acceptance:
  - Given: notes の親に `.obsidian/` があり、notes の隣の other にもノートがある
  - When:
  - Then: notes で `mdgrid --print` の行は notes の下のノートだけ。

#### 印に書いた `base` の中身は、mdgrid が書き換えないべき(base-view.base-untouched と同じ理由)
`req~workspace.marker-base-untouched~1` P1
- Acceptance:
  - Given:
  - When: 根で `--print`・`--view 終わった`・`--check` と画面で開く
  - Then: 開く前後で印のバイトが同じ。

#### `base` を書いた印の表には、`path` は要らない
`req~workspace.marker-base-no-path~1` P1
- Acceptance:
  - Given: `[[table]] name = "台帳"` と `[table.base]` だけで `path` を書かない
  - When:
  - Then: 警告せずに台帳の表を開く。

#### 印の表に `base` と `path` の両方を書いたときは、`base` を使って警告するべき(cli.config-file の形)
`req~workspace.marker-base-both~1` P1
- Acceptance:
  - Given:
  - When: `base` と `path = "x.base"` を両方書く
  - Then: `.mdgrid/workspace.toml: table[1].path:` で始まる警告で `base` を使う。

#### 印の表の `base` の中身が `.base` として読めないとき(base-view.source の読めない `.base`)は、`.base` のときと同じく理由を出して開かないべき
`req~workspace.marker-base-invalid~1` P1
- Acceptance:
  - Given: `[table.base] views = "x"` のような読めない中身
  - When:
  - Then: 理由1行と 0 以外の終了コード。

#### 印の表の `base`(workspace.marker-base)では、最上位とビューに `where`(列の名前を鍵に、値の配列(要素は文字列・数・真偽)を値にした表)を書いてよく、その列の値が配列のどれかと同じ行だけを残すべき(リストの列は、要素のどれかが当たれば残す)
`req~workspace.marker-where-match~2` P1
- Acceptance:
  - Given: `[[table.base.views]]` に `name = "未完了"`・`where = { status = ["todo", "doing"] }`
  - When:
  - Then: todo と doing の行だけ。
- Acceptance:
  - Given: 最上位の `where = { kind = ["todo"] }`
  - When:
  - Then: どのビューも kind が todo の行だけ。
- Acceptance:
  - Given: tags が `[a, b]` のノートに `where = { tags = ["b"] }`
  - When:
  - Then: 残る。

#### 印の表の `base` の `where` に鍵を2つ以上書いたときは、全部を満たす行だけにするべき
`req~workspace.marker-where-keys-and~1` P1
- Acceptance:
  - Given: `where = { status = ["done"], repo = ["tasks"] }`
  - When:
  - Then: done で repo が tasks の行だけ。

#### 印の表の `base` の同じ所に `filters` と `where` の両方を書いたときは、両方を満たす行だけにするべき
`req~workspace.marker-where-filters-and~1` P1
- Acceptance:
  - Given: ビューに `filters = 'repo == "tasks"'` と `where = { status = ["todo"] }`
  - When:
  - Then: todo で repo が tasks の行だけ。

#### 印の表の `base` の `where` の値が空の配列か配列でない値のときは、その鍵を cli.config-file の形で警告して使わないべき
`req~workspace.marker-where-invalid~1` P1
- Acceptance:
  - Given: `where = { status = [] }`
  - When:
  - Then: `.mdgrid/workspace.toml: table[1].base.views[1].where.status:` で始まる警告と、絞らない表。

### お気に入りのワークスペースと切り替え

#### ワークスペース(`workspaces.toml` のものと、印 workspace.marker の根)を、お気に入りに入れたり外したりできるべきで、入れる・外すのは切り替えの一覧(workspace.switch-open)とパレットの「今のワークスペースをお気に入りにする」から行うべき
`req~workspace.favorite-mark~3` P1
- Rationale: よく行き来するワークスペースを、切り替えの一覧の先頭に置くため(2026-11-20 に人が挙げた)。入れる所を引き出しの見出しから切り替えの一覧へ移したのは、引き出しをワークスペースの中の表の切り替えだけにし(workspace.drawer-scope-only)、ワークスペースどうしの行き来とお気に入りを切り替えの一覧にまとめるため(2026-11-25 に人が決め直した)
- Acceptance:
  - Given: 「趣味」の books にいて、お気に入りが work だけ
  - When: 切り替えの一覧で、今いる所をお気に入りに入れるキー
  - Then: 一覧に「2 趣味」が今いる所の印つきで入り、`workspaces.toml` の `favorites` は `["work", "趣味"]`。
- Acceptance:
  - Given: お気に入りが work・趣味 の切り替えの一覧で「1 work」を選んでいる
  - When: 選んだお気に入りを外すキー
  - Then: 一覧から work が消えて「1 趣味」になり、`favorites` は `["趣味"]`。
- Acceptance:
  - Given: 印のワークスペース lab を開いている
  - When: パレットの「今のワークスペースをお気に入りにする」
  - Then: 切り替えの一覧に lab。
- Acceptance:
  - Given: ワークスペースでない表 scratch にいる
  - When: 切り替えの一覧で、今いる所をお気に入りに入れるキー
  - Then: `favorites` は変わらず、今の表がワークスペースに入っていないという理由が出る。
- Needs: utest・stest

#### お気に入りは、設定のフォルダの `workspaces.toml` の最上位の `favorites`(`workspaces.toml` のワークスペースは名前、印のワークスペースは根のパス)に入れた順で持ち、ノートのフォルダと印には書かないべき
`req~workspace.favorite-store~2` P1
- Rationale: お気に入りは人ごとの好みで、ノートのフォルダを共にする人やほかのマシンの印を変えないため(workspace.app-side-no-note-write と同じ考え)
- Acceptance:
  - Given:
  - When: 「趣味」と印の lab をお気に入りにする
  - Then: `workspaces.toml` に `favorites = ["趣味", "~/lab"]`、lab の印のバイトは同じ。
- Acceptance:
  - Given: お気に入りの印の根が無くなった
  - When:
  - Then: 一覧から外して警告(cli.config-file-warning-form)。

#### 表・ガント・カンバン・グラフ・木・関係マップのどの画面からでも、キーとパレットの「ワークスペースを切り替える」で、お気に入りのワークスペースを入れた順に番号つきで並べた一覧を開けるべき
`req~workspace.switch-open~2` P1
- Rationale: 今は引き出しが表の画面と関係マップでしか開けず、ガントやカンバンから別のワークスペースへ移れないため(2026-11-20 に人が「どこからでも切り替え」と挙げた)
- Acceptance:
  - Given: お気に入りが work・趣味
  - When: カンバンの画面で切り替えのキー
  - Then: 「1 work」「2 趣味」の一覧。
- Acceptance:
  - Given: お気に入りが無い
  - When:
  - Then: 一覧に、お気に入りの入れ方の案内の1行。
- Needs: stest

#### 切り替えの一覧は、起動したときに開いた所(ワークスペースでないフォルダ・`.base`・検知した根・ワークスペースのどれでも)から今は離れているなら、その所を「最初に開いた所」として一覧の先頭に置くべき
`req~workspace.switch-origin~2` P1
- Rationale: ワークスペースでない所から開いて別のワークスペースへ移ったあとでも、同じ切り替えの操作で最初の所へ戻れるようにするため(2026-11-20 に人が条件として挙げた)
- Acceptance:
  - Given:
  - When: ワークスペースでないフォルダ ~/scratch を開き、切り替えで work へ移る → もう一度切り替えを開くと先頭に「最初に開いた所: scratch」 → 選ぶ
  - Then: ~/scratch の表に戻る。
- Acceptance:
  - Given: ~/scratch にいるあいだ
  - When:
  - Then: 一覧に「最初に開いた所」は無い。
- Needs: stest

#### 切り替えの一覧で選んだワークスペースは、この起動のあいだにそのワークスペースで最後に見ていた表とビューで開き、まだ見ていなければ、印の `open`(workspace.marker-open)か最初の表で開くべき
`req~workspace.switch-target~2` P1
- Rationale: 行き来するたびに、さっき見ていた表を探し直さなくてよくするため
- Acceptance:
  - Given:
  - When: work の projects(進行中)を見てから趣味へ移り、また work を選ぶ
  - Then: projects の進行中。
- Acceptance:
  - Given:
  - When: この起動でまだ開いていない趣味を選ぶ
  - Then: 趣味の最初の表。
- Acceptance:
  - Given:
  - When: 「最初に開いた所」を選ぶ
  - Then: 起動したときの表で、そこで最後に見ていたビュー。

#### 切り替えの一覧では、数字のキーでその番号のワークスペースを選び、Esc で何もせずに閉じるべき
`req~workspace.switch-keys~2` P1
- Rationale: 一覧を開いて1打で移れるようにするため
- Acceptance:
  - Given:
  - When: 一覧で `2`
  - Then: 趣味へ移る。
- Acceptance:
  - Given:
  - When: Esc
  - Then: 元の画面のまま。

#### 切り替えの一覧の「最初に開いた所」の行には番号 `0` を添えて「0 最初に開いた所: <名前>」と見せ、一覧で `0` を押したらそこへ移るべき(その行が無いときの `0` は何もしない)
`req~workspace.switch-origin-key~1` P1
- Rationale: お気に入りの行にだけ番号があり、戻る行には番号が無かったので、番号で選ぼうとして `1` を押すと今いる所を選んで何も起きず、元の画面に戻れないと感じたため(2026-11-25 に人が「tasks にはいけたけど元の画面に戻れなくなる」と報告した)
- Acceptance:
  - Given: 印のワークスペース mytestgrid を開き、切り替えでお気に入りの tasks へ移った
  - When: 切り替えの一覧を開く
  - Then: 先頭の行は「0 最初に開いた所: mytestgrid」、次の行は「1 tasks」(今いる所の印つき)。
- Acceptance:
  - Given: 同じ一覧
  - When: `0`
  - Then: mytestgrid の表に戻る。
- Acceptance:
  - Given: mytestgrid にいるあいだ(「最初に開いた所」の行が無い)
  - When: 一覧で `0`
  - Then: 一覧は開いたままで、何も起きない。
- Needs: utest・stest

#### ヘッダーの右の端のボタンの並びに、切り替えの一覧を開くボタン(頭に切り替えのキー、続けて ⇄。例「W ⇄」)を、お気に入りが1つ以上あるときと「最初に開いた所」から離れているときに出し(パンくずに範囲の名前のボタン(screen.breadcrumb-switch)が出ているときは、同じ働きなので出さない)、押したら一覧を開き(キーと同じ)、端末の幅が足りなければ設定のボタンより先に省くべき
`req~workspace.switch-button~2` P1
- Rationale: 切り替えの一覧はキーとパレットでしか開けず、マウスで使う人には切り替えがあることも分からないため(2026-11-25 に人が「クリックで W も操作できるようにした方が良くない?」と言った)。お気に入りが無く、移ってもいないときは、押しても案内しか出ないので出さない。ワークスペースにいるときは、左上の範囲の名前を押せば切り替えの一覧が開く(2026-11-25 に人が「左上でワークスペースを押した時はワークスペースの切り替え」と決めた)ので、同じ働きのボタンを2つ並べない
- Acceptance:
  - Given: お気に入りが tasks、印の無いフォルダを開いた幅 100 の端末
  - When: 表の画面を描く
  - Then: ヘッダーの右の端のボタンに「W ⇄」がある。
- Acceptance:
  - Given: 同じ画面
  - When: 「W ⇄」をクリック
  - Then: 切り替えの一覧が開く。
- Acceptance:
  - Given: お気に入りが無く、起動したときの所にいる
  - When: 表の画面を描く
  - Then: 「W ⇄」のボタンは無い。
- Acceptance:
  - Given: お気に入りが tasks で、設定のボタンを出せる下限の幅(screen.breadcrumb-narrow)ちょうどの端末
  - When: 表の画面を描く
  - Then: 設定のボタンはあり、「W ⇄」は無い。
- Acceptance:
  - Given: 印のワークスペース lab の表を開き、お気に入りが tasks、幅 100 の端末
  - When: 表の画面を描く
  - Then: パンくずに範囲の名前のボタン「W lab」があり、右の端の「W ⇄」は無い。
- Needs: utest

#### ためた変更があるときに切り替えでほかのワークスペースへ移るなら、引き出しで移るとき(workspace.drawer-unsaved)と同じく保存か取りやめを確かめるべき
`req~workspace.switch-unsaved~2` P1
- Rationale: 移るついでに変更を黙って捨てないため
- Acceptance:
  - Given:
  - When: 未保存の変更があるときに一覧で趣味を選ぶ
  - Then: 保存の確かめ。
- Acceptance:
  - Given:
  - When: 取りやめ
  - Then: 元の画面のまま。

#### 切り替えの一覧を開いているあいだ、下の帯に、数字のキー(`0`〜`9`)で番号の所へ移れることを出し、今いる所の番号を押したら、何もせずに閉じる代わりに、今いる所だと知らせるべき
`req~workspace.switch-hint~1` P1
- Rationale: 下の帯が「Enter 選んだ所へ移る Esc 閉じる」だけで数字のキーを言わず、今いる所の番号を押すと何も言わずに閉じて、操作が効かなかったように見えたため(2026-11-25 の実地の操作で見つかった)
- Acceptance:
  - Given: 切り替えの一覧を開いている
  - When: 下の帯を見る
  - Then: 数字のキーで番号の所へ移れることが出ている。
- Acceptance:
  - Given: tasks にいて、一覧の「1 tasks」が今いる所
  - When: `1`
  - Then: 一覧は閉じ、下の帯に「今いるワークスペース」である旨の1行が出る。
- Needs: utest

#### 切り替えの一覧は、今いるワークスペースがお気に入りでなければ、一覧の末尾に「+ <名前> をお気に入りに入れる」の行を置き、その行を選んだら(Enter かクリック)一覧を開いたままお気に入りに入れるべき
`req~workspace.switch-add-here~1` P1
- Rationale: 入れるキーを知らないマウスで使う人にも、今いる所をお気に入りに入れる道を一覧の中に見せるため(2026-11-25 に人が「行かキー」で入れると決めた)
- Acceptance:
  - Given: 「趣味」の books にいて、お気に入りが work だけ
  - When: 切り替えの一覧を開く
  - Then: 「1 work」の下に「+ 趣味 をお気に入りに入れる」の行がある。
- Acceptance:
  - Given: 同じ一覧
  - When: 「+ 趣味 をお気に入りに入れる」の行をクリック
  - Then: 一覧は開いたままで、その行が「2 趣味」(今いる所の印つき)に替わる。
- Acceptance:
  - Given: work の tasks にいて、お気に入りが work
  - When: 切り替えの一覧を開く
  - Then: 「をお気に入りに入れる」の行は無い。
- Acceptance:
  - Given: ワークスペースでない表 scratch にいる
  - When: 切り替えの一覧を開く
  - Then: 「をお気に入りに入れる」の行は無い。
- Needs: utest・stest

#### 切り替えの一覧の下の縁と下の帯に、今いる所をお気に入りに入れるキーと、選んだお気に入りを外すキーを「キー 動作」で出し、下の縁のものはクリックでその動作をするべき(screen.window-key-hints)
`req~workspace.switch-favorite-hints~1` P1
- Rationale: お気に入りの入れ方と外し方を、一覧を開いたその場で分かるようにするため(2026-11-25 に人が、キーを窓の下の縁と下の帯に出すと決めた)
- Acceptance:
  - Given: お気に入りが work・趣味、幅 120 の端末
  - When: 切り替えの一覧を開く
  - Then: 下の縁と下の帯の両方に、今いる所を入れるキーと外すキーがある。
- Acceptance:
  - Given: 同じ一覧で「2 趣味」を選んでいる
  - When: 下の縁の外すキーをクリック
  - Then: 趣味がお気に入りから外れ、一覧は「1 work」だけになる。
- Needs: utest

#### 切り替えの一覧で、選んだお気に入りを1つ上か下へ動かせ、番号と `favorites` の並びがその順になるべき
`req~workspace.favorite-reorder~1` P1
- Rationale: 一覧は数字のキーで選ぶので、よく使う所を小さな番号に置けるようにするため。外して入れ直すと末尾に回るだけで、並べ替える道が無いと順を直せない(2026-11-25 に人が「並べ替えは要るかを考え、安ければ入れる」と任せた)
- Acceptance:
  - Given: お気に入りが work・趣味 の一覧で「2 趣味」を選んでいる
  - When: 上へ動かすキー
  - Then: 一覧は「1 趣味」「2 work」になり、選びは趣味のまま、`favorites` は `["趣味", "work"]`。
- Acceptance:
  - Given: 同じ一覧で「1 趣味」を選んでいる
  - When: 上へ動かすキー
  - Then: 一覧も `favorites` も変わらない。
- Acceptance:
  - Given: 起動したときの所から離れた一覧で「0 最初に開いた所」を選んでいる
  - When: 下へ動かすキー
  - Then: 一覧も `favorites` も変わらない。
- Needs: utest

#### パレットの「ワークスペースを開く」には、`workspaces.toml` のワークスペースに加えて、「最初に開いた所」(そこから離れているとき)とお気に入りの印のワークスペースを並べ、選んだら切り替えの一覧(workspace.switch-open)と同じ道で移るべき
`req~workspace.open-favorites~1` P1
- Rationale: 印のワークスペースだけを使う人に「ワークスペースはまだ無い」と言わず、パレットからも最初の所へ戻れるようにするため(2026-11-25。前は引き出しの要求 workspace.drawer-favorites の受け入れの例の1つで、引き出しから外したのでこちらに分けた)
- Acceptance:
  - Given: 印のワークスペース mytestgrid で起動し、切り替えの一覧でお気に入りの tasks へ移った
  - When: パレットの「ワークスペースを開く」を選ぶ
  - Then: 「ワークスペースはまだ無い」と言わずに、お気に入りの tasks と「最初に開いた所: mytestgrid」を並べる。
- Acceptance:
  - Given: 同じ一覧
  - When: 「最初に開いた所: mytestgrid」を選ぶ
  - Then: mytestgrid の表に戻る。
- Needs: utest

#### この起動のあいだに開いた表へ、切り替えか引き出しで戻るとき、表を開き直さずに離れる前の表(選んでいた行・ビュー・絞り込み)をそのまま見せ、離れているあいだに外で変わったノートだけを読み直すべき。ためた変更を捨てて離れた表・並べた表・設定のファイルか表の印が離れたあとに変わった表は、開き直す
`req~workspace.switch-keep~1` P1
- Rationale: 一度開いたワークスペースへ戻るたびに、ノートを全部読み直して表を組み直していたので、2回目以降の切り替えも1回目と同じだけ待たされたため(2026-12-19 に人が「1回目はしょうがないとしても2回目も遅い」「終了してないとしても遅い」と言った)。設定と印が変わった表を開き直すのは、古い設定のままの表を見せないため
- Acceptance:
  - Given: お気に入りが work・趣味。work の tasks で b の行を選んでから、切り替えで趣味へ移った
  - When: 切り替えで work へ戻る
  - Then: tasks の b の行が選ばれている。
- Acceptance:
  - Given: 趣味にいるあいだに、外で tasks/a.md の状態を todo から doing に書き換えた
  - When: 切り替えで work へ戻る
  - Then: a の状態は doing。
- Acceptance:
  - Given: 趣味にいるあいだに、設定のフォルダの config.toml を書き換えた
  - When: 切り替えで work へ戻る
  - Then: tasks を開き直した表(選んでいる行は最初の行)。
- Needs: utest・stest

#### 切り替えか引き出しで別の表へ移るあいだ、端末の代替画面を出ずに、移った先の表を同じ画面に描き直すべき
`req~workspace.switch-screen~1` P1
- Rationale: 移るたびに代替画面を出て入り直していたので、移るあいだシェルの画面が一瞬見え、移るのが遅く見えたため(2026-12-19 の性能の見直しで見つかった)
- Acceptance:
  - Given: お気に入りが work・趣味。work の tasks を開いている
  - When: 切り替えで趣味へ移り、また work へ戻る
  - Then: 端末には、起動してから一度も代替画面を出る合図が送られていない。
- Needs: stest

## 未確定事項

### 2回目以降の切り替えの目標の時間
`tbd~switch-time-target`
- Decider: 人
- Provisional: 目標の時間は決めず、workspace.switch-keep の「変わっていないノートは読み直さない」を守る。手元の計測(Linux・release・ノート 2000 件のワークスペース2つ・`cargo test --release --test all perf_ -- --ignored --nocapture`)では、2回目以降の切り替えは開き直していたとき約 83 ミリ秒、覚えておいた表では約 10 ミリ秒(1回目は変わらず約 82 ミリ秒)。
- Basis: 2026-12-19 の依頼「各種性能問題、非機能みたいなところに取り組んでいきたい」。時間は端末・OS・ノートの置き場(iCloud など)で大きく変わるので、試験の合否には入れていない。
