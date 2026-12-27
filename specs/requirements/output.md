# コピーと書き出し(output) の要求

## 目的

表の値を外へ持ち出す操作。版1はクリップボードへのコピーと、画面で選んだ行を標準出力に出す `--pick`(output.pick)で、ファイルへの書き出しと貼り付けは次の段(画面を出さない表の出力は cli の cli.print)。クリップボードは、ssh 越しや Wayland でも届くように、端末の仕組み(OSC 52)と OS のクリップボードの両方に送る(xleak・harlequin の教訓)。

要求を足す・変える・消すときは、PR で人がレビューして承認する(AI だけで要求を変えない)。要求の文の「しなければならない・するべき・してよい」の読み方は [README.md](README.md)。2026-11-17 に decidespec の仕様 [specs/_history/decidespec/output/spec.md](../_history/decidespec/output/spec.md) から移した。旧い ID との対応は [renames.md](renames.md)。

## 範囲外

- 採らない: 表計算の形式(xlsx など)への書き出し。

## 前提(旧い仕様で AI が置いた仮定)

- コピーの既定のキー(Ctrl+C と `y`)は Bases と vim の両方の流儀に合わせた(screen の screen.keys-vim-and-arrows)。

## 要求

### コピー

#### Ctrl+C と `y` は、選んだセルの値だけを、行の選択(navigation.select-rows)があれば今の列の選んだ行の値を1行に1つずつ、クリップボードにコピーし、`Y` は行(選択があれば選んだ行)を見出しつきのタブ区切りでコピーするべき
`req~output.copy-tsv~2` P1
- Rationale: コピーしたセルを、ほかのセルやほかの道具にそのまま貼れるようにするため(2026-11-24 に人が「セルの列を普通にコピペしたい」と決めた。前は、セル1つでも `列の名前<TAB>値` の形で、行を選んだ `y` も行の全部だった)。列の名前や行の全部が要るときは `Y`
- Acceptance:
  - Given: status が「進行中」のセルを選んでいる(行の選択なし)
  - When: `y`
  - Then: クリップボードに `進行中` だけが出る(列の名前は付かない)。Ctrl+C でも同じ。
- Acceptance:
  - Given: title が「会議のメモ」と「買い物」の2行を選び、title の列にいる
  - When: `y`
  - Then: クリップボードに `会議のメモ` と `買い物` の2行(見出しの行もノートの名前も付かない)。
- Acceptance:
  - Given: 同じ2行を選んでいる
  - When: `Y`
  - Then: 見出しの行と2行の、タブ区切りの3行が出る。
- Needs: utest

#### 表の画面で端末の貼り付け(Ctrl+V など。端末が送る貼り付けの文字)を受けたら、改行で行、タブで列に分けた値を、選んだセルを左上にして下の行と右の列へ、ためる変更(write-back.pending)として1手で貼るべき
`req~output.paste~2` P1
- Rationale: コピーしたセルの列(output.copy-tsv)や、表計算の道具から写した値を、1つずつ打ち直さずに入れるため(2026-11-24 に人が決めた)。ためる変更なので、保存の前に差分で確かめられ、1回で取り消せる
- Acceptance:
  - Given: 3行の表で、1行目の status のセルを選んでいる
  - When: `done`・`doing`・`todo` の3行を貼る
  - Then: 上から3行の status が done・doing・todo のためる変更になり、取り消し1回で3つとも戻る。
- Acceptance:
  - Given: 列が title・status の順の表で、1行目の title のセルを選んでいる
  - When: `A<TAB>x` と `B<TAB>y` の2行を貼る
  - Then: 1行目は title = A・status = x、2行目は title = B・status = y。
- Acceptance:
  - Given: 2行の表で、2行目の status のセルを選んでいる
  - When: 3行の値を貼る
  - Then: 2行目だけに1行目の値が入り、表に入らなかった値が2つあると知らせる。
- Acceptance:
  - Given: priority が数の列の表で、1行目の priority のセルを選んでいる
  - When: `5` と `abc` の2行を貼る
  - Then: 1行目は 5 になり、2行目は変わらず、数として読めない理由が出る。
- Acceptance:
  - Given: まとまりの見出しの行をはさんで行が並ぶ、グループ分けした表
  - When: 見出しの上の行から2行の値を貼る
  - Then: 見出しの行は飛ばし、見出しの下の最初の行に2行目の値が入る。
- Acceptance:
  - Given: `--readonly` で開いた表
  - When: 値を貼る
  - Then: 何もためず、読むだけの理由が出る。
- Acceptance:
  - Given: セルの入力の欄を開いている
  - When: `abc` と `def` の2行を貼る
  - Then: 入力の欄に `abc` が入り(1行目だけ)、ほかのセルは変わらない。
- Needs: utest・stest

#### クリップボードへのコピーは、OSC 52 と OS のクリップボードの両方に送るべき
`req~output.copy-both-targets~1` P1
- Acceptance:
  - Given:
  - When: セルを1つ選んで `y`
  - Then: 同じ文字が OSC 52 と OS のクリップボードの両方に送られる。

#### クリップボードへのコピーは、OSC 52 と OS のクリップボードの片方が失敗しても、止まらずに知らせるべき
`req~output.copy-one-side-fails~1` P1
- Acceptance:
  - Given:
  - When: OS のクリップボードへの送りが失敗する環境で `y`
  - Then: 止まらずに OSC 52 は出し、失敗を知らせる。

#### パレット(`:` と Ctrl+P)の「ファイルの中身をコピー」(`copy_file`)は、選んだ行のノートのファイルの中身(フロントマターも本文も、ディスクにあるまま)をクリップボードにコピーするべき
`req~output.copy-file~1` P2
- Rationale: ノートをまるごと、ほかの道具(エディタ・チャット・AI)に貼るため。セルの `y` と行の `Y` は表の値だけで、本文を持ち出せない。エディタで開いて全部を選ぶ手間をなくす。送り先と失敗の扱いはセルのコピーと同じ(output.copy-both-targets・output.copy-one-side-fails)。既定のキーは付けない(パレットから)
- Acceptance:
  - Given: 中身が `---`・`title: 会議`・`---`・`本文の1行` のノート `a.md` の行を選んでいる
  - When: パレットを開いて `copy_file` と打ち Enter
  - Then: クリップボードに、ファイルの中身がそのまま(フロントマターの区切りも本文も改行も変えずに)出て、メッセージ行にノートの名前とコピーしたことが出る。
- Acceptance:
  - Given: `--readonly` で開いた表
  - When: 同じ操作
  - Then: 同じくコピーされる(ノートを書かないので、読むだけでも使える)。
- Acceptance:
  - Given: 行を選んだあとに、外でファイルが消された
  - When: 同じ操作
  - Then: クリップボードには何も送らず、読めない理由をメッセージ行に出す。
- Acceptance:
  - Given: 行がノートでない表(CSV)
  - When: パレットを開く
  - Then: このコマンドは候補に出ない(screen の「ノートだけの動作」と同じ)。
- Needs: utest・stest

#### 表のモードで、今画面に出している表(ビューの設定・検索・一時的な並べ替え・隠した列・列の並びを当てたあとの行と列)を、ファイルに書き出せるべき
`req~output.export-shown~1` P1
- Acceptance:
  - Given:
  - When: status で絞った3行の表で、パレットの「表を書き出す」から `out.csv`
  - Then: 見出しの行と3行の CSV。隠した列は出ない。

#### 画面の表の書き出しの形は、ファイル名の拡張子(`.csv`・`.tsv`・`.json`・`.md`)で選ぶべき
`req~output.export-format~2` P1
- Acceptance:
  - Given:
  - When: `out.tsv`
  - Then: タブ区切り。
- Acceptance:
  - Given:
  - When: `out.txt`
  - Then: 書かずに理由。

#### 画面の表の書き出しの値の書き方は、`--print` の同じ形(cli.print)と同じにするべき
`req~output.export-print-values~1` P1
- Acceptance:
  - Given:
  - When: 既定の表を `out.json` に書き出す
  - Then: 各列の値の書き方が `--print --format json` の出力と同じ。

#### 画面の表の書き出しでは、ノートを書き換えないべき
`req~output.export-no-note-write~1` P1
- Acceptance:
  - Given:
  - When: パレットの「表を書き出す」から `out.csv`
  - Then: 表のノートのファイルは変わらない。

#### 画面の表の書き出し(output.export)は、先頭の列に各行のノートのパス(`path`。`--print --with-path` と同じ)を入れるべき
`req~output.export-path-column~1` P1
- Acceptance:
  - Given:
  - When:
  - Then: 書き出した CSV の1列目が `path`。

#### 画面の表の書き出し(output.export)で書いたファイルは、`--apply` で戻せるようにするべき
`req~output.export-path-apply~1` P1
- Acceptance:
  - Given:
  - When:
  - Then: 書き出した CSV を `--apply` に渡すと差分なし。

#### 画面の表の書き出しのファイル名は、起動したフォルダからの相対か絶対のパスとし、先頭の `~` はホームのフォルダにするべき
`req~output.export-path-name~2` P1
- Acceptance:
  - Given: `~/out.csv`
  - When:
  - Then: ホームの下に書く。
- Acceptance:
  - Given:
  - When: `out.csv`
  - Then: 起動したフォルダの下に書く。

#### 画面の表の書き出しで、同じ名前のファイルが既にあれば、`y` で確かめてから上書きするべき
`req~output.export-path-overwrite~2` P0
- Rationale: 既にあるファイル(人や自分が作ったもの)を、書き出しで黙って置き換えて壊さないため
- Disposition: 踏襲(なぜを足しただけ。題と受け入れ基準と振る舞いは前の版のまま)
- Acceptance:
  - Given: 既にある `out.csv`
  - When:
  - Then: 確かめの問い、`n` で書かない。

#### 画面の表を書き出したら、書いた行の数とパスを知らせるべき
`req~output.export-path-report~1` P1
- Acceptance:
  - Given:
  - When: 3行の表を `out.csv` に書き出す
  - Then: 3行と `out.csv` のパスを知らせる。

#### 読むだけの起動でも、画面の表を書き出せてよい(ノートは書かない)
`req~output.export-path-readonly~1` P1
- Acceptance:
  - Given:
  - When: `--readonly` の起動で、パレットの「表を書き出す」から `out.csv`
  - Then: 書き出せれば適合で、ノートのファイルは変わらない。

### 写しのファイル

台帳の表を、人に渡す CSV などのファイル(写し)として置き続ける(2026-12-13 に人が出した案。既定はオフ)。正本はノートで、写しは mdgrid が書くだけの一方向。まだ作っていない(P2)。

#### 写しの設定が無いときは、ノートを保存しても、表のファイルを作らず、書き換えないべき
`req~output.mirror-off-default~1` P2
- Rationale: CSV や Excel で共有したい人だけが使う機能にし、ほかの人の台帳にファイルを増やさないため(2026-12-13 に人が決めた)
- Acceptance:
  - Given: 写しの設定の無い台帳
  - When: セルを直して保存する
  - Then: ノートのほかに、作られたファイルも書き換わったファイルも無い。

#### 写しの設定(ビューと書く先のファイル)があるときは、mdgrid がノートを保存するたびに、そのビューの表を書く先に書き直すべき
`req~output.mirror-on-save~1` P2
- Rationale: 共有する人が、書き出しを毎回手で頼まなくても、新しい表を渡せるようにするため
- Acceptance:
  - Given: ビュー「未完了」を `share/tasks.csv` に写す設定の台帳で、未完了の行が3つ
  - When: 1つの行の status を done に直して保存する
  - Then: `share/tasks.csv` は、見出しの行と、未完了の2行。
- Acceptance:
  - Given: 同じ台帳で、`share/tasks.csv` がまだ無い
  - When: セルを直して保存する
  - Then: `share/tasks.csv` が作られる。

#### 写しの形は書く先の拡張子で選び(output.export-format)、行・列・値の書き方は、同じビューの `--print` の同じ形(cli.print)と同じにするべき
`req~output.mirror-same-as-print~1` P2
- Rationale: 書き出しの形を1つに保ち、写しだけ値の書き方が違うことが無いようにするため
- Acceptance:
  - Given: ビュー「未完了」を `share/tasks.csv` に写す設定の台帳
  - When: 保存したあとに `--print --view 未完了` を走らせる
  - Then: 標準出力と `share/tasks.csv` の中身が同じ。

#### 写しは、画面を出さないコマンドでも書き直せるべき
`req~output.mirror-command~1` P2
- Rationale: エディタや Obsidian でノートを直したあとと、OS の定期実行から、写しを新しくできるようにするため
- Acceptance:
  - Given: 写しの設定のある台帳で、ノートを mdgrid の外で直した
  - When: 写しを書き直すコマンドを走らせる
  - Then: 画面は出ず、写しのファイルが今のノートの値になり、書いたパスが1行ずつ出て、終了コード 0。
- Acceptance:
  - Given: 写しの設定の無い台帳
  - When: 同じコマンドを走らせる
  - Then: 何も書かず、写しの設定が無いという理由の1行。

#### 写しのファイルが書けなくても、ノートの保存は済ませ、書けなかった写しのパスと理由を知らせるべき
`req~output.mirror-fail-keeps-save~1` P2
- Rationale: 写しはノートから作り直せるが、ノートの直しは作り直せないため
- Acceptance:
  - Given: 写しの書く先のフォルダに書けない台帳
  - When: セルを直して保存する
  - Then: ノートは直した値になり、画面に写しのパスと書けなかった理由が出る。

#### 写しを書き直すとき、ノートを書き換えないべき
`req~output.mirror-no-note-write~1` P2
- Acceptance:
  - Given: 写しの設定のある台帳
  - When: 写しを書き直すコマンドを走らせる
  - Then: どのノートのバイトも変わらない。

### 標準出力

#### `mdgrid [<.base | フォルダ> …] --pick path|<列の名前>` は、画面を端末(`/dev/tty`)に出し、読むだけ(cli.readonly と同じ)で開くべき
`req~output.pick-open~1` P1
- Acceptance:
  - Given:
  - When: `mdgrid notes --pick path` で開き、セルを空にして Ctrl+S
  - Then: ノートは書かれない。

#### `--pick path` は、Enter で、印を付けた行(印が無ければ選んでいる行)ごとにノートのパスを1行ずつ標準出力に出し、終了コード 0 で終わるべき(パスは起動の引数のフォルダにノートの相対のパスをつないだもの)
`req~output.pick-path~2` P1
- Acceptance:
  - Given:
  - When: `mdgrid notes --pick path` で2行に印を付けて Enter
  - Then: `notes/a.md` と `notes/b.md` の2行が出て終わる。
- Acceptance:
  - Given:
  - When: 印なしで Enter
  - Then: 選んでいる行の1行。

#### `--pick <列の名前>` は、Enter で、印を付けた行(印が無ければ選んでいる行)ごとにその列の値の素の文字を1行ずつ標準出力に出し、終了コード 0 で終わるべき(画面の印を付けず、null と空は空、リストは `, ` でつなぎ、日付は `YYYY-MM-DD`、改行は空白。cli.print の csv と同じ決まり)
`req~output.pick-column~1` P1
- Acceptance:
  - Given: `--pick status`
  - When:
  - Then: 値が1行ずつ。

#### `--pick` は、`q` と、解くもの(印・範囲・絞り込み・検索)が無いときの Esc で取りやめたら、何も出さずに終了コード 1 で終わるべき
`req~output.pick-cancel~1` P1
- Acceptance:
  - Given:
  - When: `q`
  - Then: 何も出ず終了コード 1。

#### `--pick` は、標準出力がパイプでも動くべき(cell-view.no-color)
`req~output.pick-pipe~1` P1
- Acceptance:
  - Given:
  - When: `mdgrid notes --pick path | cat` で2行に印を付けて Enter
  - Then: 標準出力がファイルのときと同じ2行が出る。

#### `--pick` に表に無い列の名前を渡したら、cli.fail-fast と同じく理由1行と終了コード 2 にするべき
`req~output.pick-unknown-column~1` P1
- Acceptance:
  - Given: `--pick 無い列`
  - When:
  - Then: 理由1行と終了コード 2。

## 未確定事項

### ファイルの中身のコピー(output.copy-file)は、ためた変更を入れるか
`tbd~copy-file-pending`
- Decider: 人
- Provisional: 入れない。ディスクにあるファイルのまま(「ファイルの中身」という名前のとおり。保存すれば入る)
- Basis: 入れるには、書き込みと同じ組み立てを保存の前に通すことになる。ためた変更のあるノートで知らせを足すかも、あわせて決める

### 行をいくつか選んでいるとき、ファイルの中身のコピーはどうするか
`tbd~copy-file-selection`
- Decider: 人
- Provisional: 今の行の1つだけ
- Basis: つなげるなら区切り(ファイルの名前の見出し・空行)の形を決める必要がある

### ファイルの中身のコピーを、本文だけ(フロントマターなし)でもできるようにするか
`tbd~copy-file-body-only`
- Decider: 人
- Provisional: 足さない。まるごとの1つだけ

### ファイルの中身のコピーに既定のキーを付けるか、操作の一覧(Enter のメニュー)に載せるか
`tbd~copy-file-key-and-menu`
- Decider: 人
- Provisional: どちらもしない。パレットだけ(操作の一覧の中身は screen の要求で決まっていて、足すとその要求を変える)

### 写しの書く先に、mdgrid が前に書いた中身と違うファイルがあるとき(人が写しを直した・別のファイルが同じ名前で置いてある)、上書きするか
`tbd~mirror-overwrite`
- Decider: 人
- Provisional: 上書きしない。前に書いた中身の印(ハッシュ)を見た目の状態の置き場に覚え、違っていたら書かずにパスと理由を知らせる。人が確かめて上書きを頼んだら書く
- Basis: 既にあるファイルを黙って置き換えるのは、データの消失(P0)に当たる(output.export-path-overwrite は `y` で確かめる)。作ると決まったら P0 の要求にする

### 写しの設定の置き場と書き方
`tbd~mirror-setting-place`
- Decider: 人
- Provisional: 台帳の印に、ビューの名前と書く先の組をいくつでも書ける。書く先は台帳のフォルダからの相対のパス。全体の設定ファイルには置かない(台帳ごとに頼むもの)

### mdgrid の外(エディタ・Obsidian・同期)でノートが変わったとき、写しを追って書き直すか
`tbd~mirror-outside-edits`
- Decider: 人
- Provisional: 追わない。書き直すのは mdgrid が保存したときと、コマンド(output.mirror-command)を走らせたときだけ。画面を開いたときにも書き直さない(開いて見るだけでは書かない)
- Basis: 追うにはファイルを見張る常駐が要る。追わないと、外で直したあとコマンドを走らせるまで、写しは古いまま

### Excel でそのまま開ける CSV(先頭に BOM・改行は CRLF)を、写しと書き出しで選べるようにするか
`tbd~mirror-excel-csv`
- Decider: 人
- Provisional: 写しの設定ごとに選べる(既定は今の形: BOM なし・LF)
- Basis: Excel は BOM の無い UTF-8 の CSV を開くと日本語が化ける

### 写しと書き出しの形に xlsx を足すか
`tbd~mirror-xlsx`
- Decider: 人
- Provisional: 足さない(範囲外の「表計算の形式への書き出しは採らない」のまま。Excel で共有する人には tbd~mirror-excel-csv の CSV)
- Basis: 足すなら xlsx を書く依存が1つ増える。CSV で足りないのは、列の幅・型(日付や数)・複数のシートを Excel の側に伝えたいとき

### 写しに、ノートのパスの列(`path`)と、戻すときに使う列(`_rev`)を入れるか
`tbd~mirror-path-column`
- Decider: 人
- Provisional: 入れない(人に見せる表。直して戻す用には、今の書き出し output.export-shown と `--print --with-path` を使う)
