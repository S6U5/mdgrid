# mdgrid

[![CI](https://github.com/S6U5/mdgrid/actions/workflows/ci.yml/badge.svg)](https://github.com/S6U5/mdgrid/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/mdgrid.svg)](https://crates.io/crates/mdgrid)
[![GitHub release](https://img.shields.io/github/v/release/S6U5/mdgrid)](https://github.com/S6U5/mdgrid/releases)
[![License: MIT OR Apache-2.0](https://img.shields.io/crates/l/mdgrid.svg)](LICENSE-MIT)

Markdown のノートのフォルダを、コマンド1つで表として開けます。

タスクのノートが 40 枚あって、終わったものの `status` を `done` にしたい。読書の記録に `rating` を付け忘れたノートが何枚かある。1枚ずつエディタで開くには多すぎて、表計算に写すには惜しい。そんなとき mdgrid にフォルダを渡すと、ノートが行、フロントマターのキーが列の表になり、その場で値を直せます。ノートはただの Markdown のままです。フォルダに短い alias を付ければ、`tasks`・`books`・`meetings` がそのまま自分のコマンドになり、前に使ったときの表がそのまま開きます。

開いたまま、Obsidian やエディタと並べて使えます。ほかのアプリがノートを書き換えれば、1秒ほどで表に映ります。こちらで直している途中のノートが外で変わったときは、そのノートだけ保存を止めて、どうするかを聞きます。黙って上書きすることはありません([書き戻しの安全](docs/safety.ja.md))。

[English](README.md) · [説明書](https://s6u5.github.io/mdgrid/manual/ja/) · [見せ方の一覧](https://s6u5.github.io/mdgrid/manual/ja/views.html) · [見た目のカタログ](https://s6u5.github.io/mdgrid/catalog/?lang=ja) · [画面の一覧](https://s6u5.github.io/mdgrid/ja/gallery.html)

![同じ表を、既定の暗い見た目(墨)と明るい SaaS の見た目で](docs/assets/ja/hero.png)

![mdgrid: 一覧から状態を選ぶ、カレンダーで日付を選ぶ(日時の列は時刻の欄も)、差分を見て保存する、まとめたビューに切り替える、操作の一覧を開く](docs/assets/ja/demo.gif)

## できること

フォルダごとに1つのコマンド。用意は `alias tasks='mdgrid ~/notes/Tasks'` の1行だけです。mdgrid はフォルダごとに、列の並びと幅、絞り込み・並べ替え・まとまり、保存したビューを覚えているので、`tasks` と打てば毎回同じ表が開きます。よく使う表を名前と分類を付けて登録しておけば、引数なしの `mdgrid` で一覧から選んで切り替えられます。データベースも取り込みも要りません。

表のほかに、まとまり(グループ)、フォルダの木、表どうしのつながりの図、列の値の分布、ノート1枚の詳細。木・関係マップ・値の分布・詳細はキー1つで、まとまりはビューの設定から切り替わり、`Esc` で表に戻ります。画面を1枚ずつ、[見せ方の一覧](https://s6u5.github.io/mdgrid/manual/ja/views.html)に並べました。

ノートどうしをリンクでつなげば(`project: "[[mdgrid]]"`)、フォルダをつながった表として扱えます。リンクは名前で出て、Enter で行き先を名前から選び、行き先へ移ることも、ここを指すノートを並べることもできます。`R` を押せば表とつながりの図(関係マップ)。仕事ごとの表をワークスペースにまとめれば(`.obsidian/` のあるルートフォルダや git のリポを自動で見つけることも)、リンクはその中だけで探します。

直し方は表計算に近い形です。セルはチェックボックス、タグや状態の色の付いた札、列ごとの型の印で見せます。ほかのノートが使っている値から選ぶ、カレンダーで日付を選ぶ、タグとチェックボックスを切り替える、たくさんの行に同じ値を一度に入れる、新しいキーの列を足す、キーの名前を全部のノートで変える、ができます。

ファイルのほかの部分には触りません。ほかのキー、キーの順、コメント、改行コード、本文は1バイトも変えず、書く前にファイルごとの差分を必ず見せます。`.csv`・`.tsv` のファイルを渡せば台帳として同じように直せ、保存では直した値だけを書き換えます。

ほかのコマンドとも組めます。表を CSV・TSV・JSON・Markdown で出す(画面の表もパレットからファイルに書き出せる)、出した CSV を表計算で直して戻す、画面で選んだノートのパスを次のコマンドに渡す、ができます。

キーは Vim のものも矢印も使えます。どのセルでも `x` を押せばそこでできることが、`?` で全部のキーが出ます。色のテーマは 12、画面は英語と日本語、Rust 製の単体の実行ファイルです。`.base` も開けます([下を参照](#obsidian-を使っている人へ))。

## 入れる

Homebrew で(macOS と Linux)。 ビルド済みの実行ファイルが、man ページと bash・zsh・fish の補完と一緒に入ります。

```sh
brew install s6u5/tap/mdgrid
```

ビルド済みのバイナリ。 [GitHub の Releases](https://github.com/S6U5/mdgrid/releases) の各リリースに、Linux(x86_64・aarch64)、macOS(Intel・Apple シリコン)、Windows(x86_64)のアーカイブがあります。名前に `-musl` の付いた Linux 版は静的リンクのビルドで、置く先に libc が要らないので、Alpine・古い Linux・小さなコンテナでも動きます。展開して `mdgrid` を `PATH` の通った場所に置きます。シェルの補完(`completions/`)と man ページ(`mdgrid.1`)も入っています。落としたアーカイブがリリースのものと同じかは、`gh release verify-asset <タグ> <アーカイブ> --repo S6U5/mdgrid` で確かめられます。v0.8.0 より後のリリースには、作ったワークフローの署名も付いていて、`gh attestation verify <アーカイブ> --repo S6U5/mdgrid` で確かめられます。

crates.io から。 Rust 1.90 以上で:

```sh
cargo install mdgrid --locked
```

これはソースからビルドするので数分かかります。[cargo-binstall](https://github.com/cargo-bins/cargo-binstall) があれば、`cargo binstall mdgrid` でリリースのビルド済みのバイナリが入ります。

Nix で。 入れずにその場で動かすか、プロファイルに入れます。

```sh
nix run github:S6U5/mdgrid/v0.11.0 -- ~/notes/Tasks
nix profile install github:S6U5/mdgrid/v0.11.0
```

タグを付けると、リリースした版が入ります。付けない `github:S6U5/mdgrid` は、main ブランチの開発中の版です。

ソースから。

```sh
git clone https://github.com/S6U5/mdgrid.git
cd mdgrid
cargo install --path . --locked
```

## はじめる

### 1. 見本で試す

見本([examples/studio](examples/studio))は、架空の小さな制作会社 Northwind Studio のタスク・案件・顧客・人・会議です。5つのフォルダのノートが、互いにリンクでつながっています(ノートは英語)。保存するとファイルが書き換わるので、先に一時フォルダに写します:

```sh
cp -R examples/studio /tmp/studio
mdgrid /tmp/studio/Tasks
```

矢印のキーで動き、`Enter` で値を直し、`Ctrl+S` で差分を見て保存し、`q` で終わります。`project` や `owner` のセルで `x` を押すと、リンクの行き先のノートを開くなど、できることが並びます。`R` で5つの表のつながりが見えます。

README の画面はこの見本で撮っています。見本の期日は 2026年10月の初めなので、画面の写しと同じに見るには今日とみなす日を渡します: `MDGRID_TODAY=2026-10-06 mdgrid /tmp/studio/Tasks.base`。

リポを clone すれば、見本を全部1つのコマンドで開けます。`demos/try.sh` は mdgrid をビルドし、見本を一時フォルダに写し、その中の設定で開き、終わると写しを消します。自分のノートと設定には触りません:

```sh
git clone https://github.com/S6U5/mdgrid && cd mdgrid
sh demos/try.sh studio      # 上の見本。[[リンク]] でつないだ5つの表。R で関係マップ
sh demos/try.sh workspace   # 同じ表のいくつかをワークスペースにまとめたもの(-w Work)
sh demos/try.sh configs     # 多くの機能を入れた設定で studio を開く
sh demos/try.sh quirks      # 扱いにくいノート(空・食い違う値・読むだけのノートなど)
sh demos/try.sh ai-human    # 人の仕事と AI の仕事に分ける .base
sh demos/try.sh places      # 登録した表
```

`--` のあとは mdgrid に渡ります。たとえば `sh demos/try.sh studio -- --readonly`。

### 2. 自分のノートを開く

フォルダを渡します。はじめは `--readonly` を付ければ、書き込む心配なく見て回れます:

```sh
mdgrid ~/notes/Tasks --readonly
```

`.md` のファイルを1つ渡すと、そのフォルダを開いてそのノートの行を選びます。

白紙から始めるなら、組み込みのスターターが台帳のひとそろい(印・ノートの雛形と、`--with-samples` で見本のノート)を書きます:

```sh
mdgrid --starters                                                       # tasks・bookmarks・reading・people
mdgrid ~/notes/books --init-workspace --starter reading --with-samples
mdgrid ~/notes/books
```

自分のスターターは設定のフォルダの `starters/<名前>/` に置きます([設定](docs/config.ja.md))。

### 3. 自分のコマンドにする

よく開くフォルダごとに、`~/.zshrc` か `~/.bashrc` に alias を書きます:

```sh
alias tasks='mdgrid ~/notes/Tasks'
alias books='mdgrid ~/notes/Books'
alias meetings='mdgrid ~/notes/Meetings --readonly'   # 見るだけ
```

これで `tasks` と打てばタスクの表が開きます。要らない列を隠し、`o` で絞り込みと並べ替えを決め、いくつかのビューをタブとして保存しておけば、次の `tasks` はその全部が当たった状態で開きます。(列の見出しや **並べ替え** のボタンでの並べ替えも覚えます。終わるまでだけなのは `\` の検索です。並べ替えの隣の **絞り込み** のボタンで足した条件は、並べ替えと同じく覚えます。)

出す側も、シェルの関数で同じように自分のコマンドにできます:

```sh
todo() { mdgrid ~/notes/Tasks --print --format md --filter 'status != "done"' --sort due; }
```

fish では `alias --save tasks 'mdgrid ~/notes/Tasks'` です。

## まず覚えるキー

| したいこと | キー |
|---|---|
| 動く | 矢印のキー、か `h` `j` `k` `l` |
| 選んだ値を直す | `Enter` |
| このセルでできることを見る | `x`(か右クリック) |
| 変えたところを見て保存する | `Ctrl+S` |
| 終わる | `q` |
| 検索する・打ちながら行を絞る | `/`・`\` |
| 列の値ごとの件数を見て、1つの値だけ残す | `%` |
| 列・絞り込み・並べ替え・まとまりを決める | `o` |
| ビュー(タブ)を切り替える | `[`・`]` |
| 新しいキーの列を足す | `A` |
| コマンドを名前で呼ぶ | `:`(たとえば `:rename_key`・`:delete_key`) |
| 全部のキーと、セルの印の意味を見る | `?` |

キーはどれも設定で変えられます。[キー](docs/keys.ja.md)を見てください。画面の言葉は設定の `language`(`auto`・`en`・`ja`)で選びます。既定の `auto` は、`LC_ALL`・`LC_MESSAGES`・`LANG` が `ja` で始まれば日本語です。

## もう少し詳しく

ほかのノートが使っている値から選ぶか、新しい値を打ちます。打つと候補が絞られます:

![一覧から状態の値を選ぶ](docs/assets/ja/demo-edit-list.svg)

日付の列はカレンダーが開きます(日時の列は時刻の欄も):

![カレンダーで日付を選ぶ](docs/assets/ja/demo-calendar.svg)

保存するまで何も書かず、何が変わるかをそのまま見せます:

![1行の差分を見せる保存の確認](docs/assets/ja/demo-save.svg)

列で `%` を押すと値ごとの件数が出て、値を選ぶとその行だけが残ります:

![status の列の値ごとの件数](docs/assets/ja/demo-freq.svg)

`x` で、選んだセルでできることが出ます:

![セルの操作の一覧](docs/assets/ja/demo-menu.svg)

表は、自分の仕事のやり方に合わせて組み替えられます。[見本 ai-human](examples/ai-human/README.md) は、`.base` の式1つと数行の設定で、タスクを人の手が要るもの(払う・署名する・提出する・送る)と AI エージェントに任せられるものに分け、人のまとまりを上に並べます:

![人と AI に分けたタスク](docs/assets/ja/demo-ai-human.svg)

`R` で関係マップ: ワークスペースの表を箱にし、リンクの列から行き先の表へ矢印を引きます(`N:1`、リンクのリストなら `N:N`)。表やつながりはクリックか矢印のキーで選べます:

![タスク・案件・顧客・人・会議の関係マップ](docs/assets/ja/demo-relmap.svg)

色のテーマは設定の `theme` で選びます: `"nord"`(下の画面)・`"solarized-light"`・`"dracula"`・`"gruvbox"`・`"pink-monster"`・`"dozy-pink"`。既定は端末の色のままで、`NO_COLOR` に従います。

![Nord のテーマの表](docs/assets/ja/demo-theme.svg)

テーマごとの設定の見本は [examples/themes/](examples/themes) にあります: `mdgrid --config examples/themes/nord.toml examples/studio/Tasks.base`。

## ほかのコマンドと使う

表を出す。 `--print` は表を標準出力に出し、ノートは書き換えません。`--with-path` を付けると、先頭の列に各行のノートのパスが入ります。

```sh
mdgrid ~/notes/Tasks --print                       # 見出しの行つきの CSV
mdgrid ~/notes/Tasks --print --format json | jq .
mdgrid ~/notes/Tasks --print --format md > tasks.md
mdgrid ~/notes/Tasks --print --filter 'status != "done"' --sort due
```

表計算で直して戻す。 `--with-path` を付けて出し、ファイルを直して `--apply` で戻します。`--yes` が無ければ差分を見せるだけです。

```sh
mdgrid ~/notes/Tasks --print --with-path > tasks.csv
mdgrid ~/notes/Tasks --apply tasks.csv          # 差分を見る(何も書かない)
mdgrid ~/notes/Tasks --apply tasks.csv --yes    # 変わったセルだけを書く
```

mdgrid は書く前に全部の行を確かめ、パスや値に1つでも問題があれば何も書きません。直していないセルは書き直しません。

ノートを選んで渡す。 `--pick` は表を読むだけで開きます。行に印を付けて `Enter` を押すと、そのパスが1行ずつ出ます:

```sh
mdgrid ~/notes/Tasks --pick path | tr '\n' '\0' | xargs -0 -o vi
```

## AI エージェントと使う

AI に「期限の過ぎたタスクを来週に回して」と頼むと、何も無ければ、ノートを1枚ずつ開いて書き直します。mdgrid があれば、絞り込みつきで1回読み、行を直し、mdgrid が直した行だけを書きます。

- コマンド1つで表の全部を読めます: `mdgrid Tasks --print --format json --with-path --filter 'due < today() && status != "done"'`
- 新しいノートは表の決まりどおりにできます。`--new-note` が、表の置き場に、名前の頭・最初の値・本文の雛形を入れて作ります。
- 表の決まりは AI にも効きます。型に合わない日付は書かずに止まり、候補の外の値は `--check` が並べ、`status` を done にすれば、画面と同じに完了日が入ります。
- AI が読んだあとに人が直したノートは、上書きせずに止まります。
- どこまで任せるかは決められます。`[ai] write` に列を書くと、ほかの列の直しは案として残り、mdgrid の画面で差分を見て入れます。

ファイルを直に書き換える AI の隣に置くのにも向いています。端末を2つに割り、片方で AI が作業し、もう片方で表を開いたままにします。mdgrid はディスクで変わったノートを読み直すので、AI が直した行は1秒ほどで表に出ます。その場で見て、違っていれば直せます。

同梱のスキルが、Claude Code と Codex にこのコマンドの使い方を教えます。同じプラグインが MCP の口(`mdgrid --mcp`。表の一覧・表の決まり・読む・数える・点検・直す・作る)もつなぐので、シェルを持たないチャットの道具からも使えます。

```text
/plugin marketplace add S6U5/mdgrid
/plugin install mdgrid@mdgrid
```

Codex では、このリポをプラグインのマーケットプレイスに足して `mdgrid` を入れます。スキルの本体は [plugins/mdgrid/skills/mdgrid/SKILL.md](plugins/mdgrid/skills/mdgrid/SKILL.md) です。mdgrid 本体は別に入れてください。

プラグインを入れなくても、`mdgrid --agent-guide` が同じ手引きを出します。シェルを使える AI に「`mdgrid --agent-guide` を読んで使って」と頼むか、その1行を AGENTS.md に書いておきます。

## Obsidian を使っている人へ

mdgrid はどんな Markdown のフォルダでも使えますが、Obsidian の [Bases](https://help.obsidian.md/bases) も読めます。`.base` を開くと table ビューがタブに並び、絞り込み・並べ替え・まとまり・集計の行(`合計`・`平均`・`最早` など)と式の一部が使えます。Obsidian を入れていなくても動き、`.base` を書き換えることはありません。

```sh
mdgrid /tmp/studio/Tasks.base     # ビュー: Open・This week・By status・By project など7つ
alias standup='mdgrid ~/notes/タスク.base --view 担当ごと'
```

まとめたビューは見出しが付き、`Enter` で畳めます:

![状態でまとめた .base のビュー](docs/assets/ja/demo-group.svg)

コマンドのパレットの `:export_base` は今のビューを新しい `.base` に書き出し、`:import_base` は `.base` のビューを mdgrid のビューとして取り込みます。`.obsidian/types.json` のプロパティの型も読みます。どこを読み、評価し、無視するかは [Obsidian Bases への対応](docs/obsidian-bases.ja.md)にあります。

## 文書

- [説明書](https://s6u5.github.io/mdgrid/manual/ja/)([元の文](docs/manual/ja/index.md))— はじめかた、やりたいことごとの手順、テーマ、全部の画面の写し。初めてなら、まず[見せ方の一覧](docs/manual/ja/views.md)と[できることの一覧](docs/manual/ja/features.md)、それから[はじめかた](docs/manual/ja/getting-started.md)を。見た目は [見た目を整える](docs/manual/ja/appearance.md)、よくある疑問は [困ったとき](docs/manual/ja/faq.md) に。
- [設定](docs/config.ja.md) — 全部の項目と既定値。`mdgrid --print-config` は説明のコメント付きの設定を出すので、出発点にできます。
- [機能紹介の録画](demos/README.md) — 型ごとの入力・新しいノートのフォーム・書き出し・登録した表・リレーション・関係マップ・ワークスペース・テーマの短い GIF(画面は英語)。リリースのたびに撮り直します。`sh demos/try.sh <見本>` で、見本を使い捨ての写しで開けます。
- [キー](docs/keys.ja.md) — モードごとの既定のキーと、変え方。
- [書き戻しの安全](docs/safety.ja.md) — 何を書き、何に触らないか。読むだけになるノートとその理由。
- [Obsidian Bases への対応](docs/obsidian-bases.ja.md) — `.base` のどこを読み、評価し、無視するか。
- [見本](examples/README.md) — どれも同じ架空の制作会社のもの。リンクでつないだ5つの表と `.base` のビュー(`studio`)、null・空・型の合わない値、読むだけのノート、同期の競合ファイルなどの端の形(`quirks`)、ほとんどの機能を有効にした設定(`configs`)、登録した表(`places`)。
- [人と AI のタスクを分ける見本](examples/ai-human/README.md) — AI エージェントに任せきれるタスクと、人の手が要るタスク(払う・署名する・提出する・送る)をまとまりに分け、人のまとまりを上に並べる `.base` と設定。
- シェルの補完は `mdgrid --completions <bash|zsh|fish|elvish|powershell>`、man ページは `mdgrid --man`。

## 参加する

バグを見つけた、こうなってほしい、という案があれば [Issue を開いて](https://github.com/S6U5/mdgrid/issues/new/choose)ください(日本語で大丈夫です)。mdgrid は作者と AI のコーディングのエージェントで直しているので、何をして、何を期待し、何が起きたかが分かる Issue があれば、たいていそれだけで直したり機能を足したりできます。Pull request は共同作業者だけにしています。詳しくは [CONTRIBUTING.md](CONTRIBUTING.md) を見てください。セキュリティの問題は [SECURITY.md](SECURITY.md) のとおり非公開で知らせてください。

## 作り方

要求の正本は [specs/requirements/](specs/requirements/README.md) にあり、1行に1つの要求を書いています。テストはどれも、確かめる要求をコメントで名指しし、小さな検査器が、大事な要求に本物のテストがあるか、テストを弱めた変更が人の目に回るかを確かめます。

## ライセンス

[Apache License, Version 2.0](LICENSE-APACHE) と [MIT license](LICENSE-MIT) のどちらかを選んで使えます。

mdgrid は独立のプロジェクトで、Obsidian とは関係がなく、Obsidian の承認を受けたものでもありません。
