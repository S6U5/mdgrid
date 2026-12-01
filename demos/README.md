# Feature tours / 機能紹介の録画

Scripts for [VHS](https://github.com/charmbracelet/vhs) that record mdgrid's features as GIFs. Each `.tape` runs mdgrid on a copy of `examples/` in a temporary folder, with its own home, config and state, so nothing outside that folder is touched. The recordings go to `demos/out/`, which is not committed. Each release records them in CI (`.github/workflows/demos.yml`) and attaches them to the release: see the [latest release](https://github.com/S6U5/mdgrid/releases/latest).

[VHS](https://github.com/charmbracelet/vhs) の台本で、mdgrid の機能を GIF に録る。どの台本も、一時フォルダに写した `examples/` と、その中のホーム・設定・状態で mdgrid を動かすので、そのフォルダの外には触らない。録画は `demos/out/` に出て、コミットしない。リリースのたびに CI で撮り(`.github/workflows/demos.yml`)、リリースに添付する(最新のリリースのページで見られる)。

Try it by hand (a copy of `examples/` with its own config, removed when you quit) / 手で試す(写した見本と専用の設定で開き、終わると消す):

```sh
sh demos/try.sh               # the studio sample: linked tables (x on a link, R for the map) / 主役の見本(リンクのセルで x、R で関係マップ)
sh demos/try.sh workspace     # workspaces sample (-w Work) / ワークスペースの見本
sh demos/try.sh configs       # most features on / 多くの機能を入れた設定
sh demos/try.sh quirks        # awkward notes: empty, mismatched, read-only / 扱いにくいノートの見本
sh demos/try.sh ai-human      # human and AI tasks (.base) / 人と AI のタスク
sh demos/try.sh places        # registered tables / 登録した表の見本
sh demos/try.sh starter       # a reading log made from the built-in starter / 組み込みのスターターから作った読書の記録
```

```sh
brew install vhs              # VHS(ttyd と ffmpeg も入る)
sh demos/record.sh            # 全部を撮る
sh demos/record.sh places     # 1本だけ
```

| Tape / 台本 → GIF | Shows / 見せること |
|---|---|
| `values.tape` → [demo-values.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-values.gif) | 型ごとの入力(リスト・日付・数・チェック・タグ)と保存の確認 |
| `date-words.tape` → [demo-date-words.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-date-words.gif) | 日付を言葉で入れる: 期限のセルに `next fri`・`eom`・`+2w` と打つと、欄の横に読んだ日が出てカレンダーがその日へ動く |
| `new-note.tape` → [demo-new-note.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-new-note.gif) | 新しいノートのフォーム(雛形の値・必須の欄・隠して入れる作成日) |
| `export.tape` → [demo-export.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-export.gif) | 絞った表を CSV に書き出す・画面なしの `--print` |
| `places.tape` → [demo-places.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-places.gif) | 登録した表を一覧から切り替えて開く・この表を登録する |
| `relations.tape` → [demo-relations.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-relations.gif) | リレーション: リンクを名前で見せる・行き先のノートから選ぶ・行き先を開く・つながった行 |
| `relmap.tape` → [demo-relmap.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-relmap.gif) | 関係マップ(ER 図): 表の箱とつながりの矢印、タブとキーで切り替え |
| `workspace.tape` → [demo-workspace.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-workspace.gif) | ワークスペース: 表をまとめ(`--add-to`)、一覧(`--workspaces`)、`-w` で開き、リンクと関係マップはその表で |
| `view-tabs.tape` → [demo-view-tabs.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-view-tabs.gif) | 設定の画面の「ビュー」の区画でタブを整える(隠す・順・既定・切り替えの案内) |
| `stack.tape` → [demo-stack.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-stack.gif) | 表を縦に並べる: パレットの「下に表を並べる」で Projects を下に並べ、`Ctrl+w` `j`・`k` で移り、下の表だけを検索で絞り、`Ctrl+w` `+` で高くして `Ctrl+w` `c` で閉じる。印のページ Morning を `--page` で開く |
| `vim.tape` → [demo-vim.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-vim.gif) | vim モード(`[keys]` の `vim = true`): 探す欄で Esc・`b`・`cw` と直す、`y` と `p` で値を写して `.` で繰り返す、`dd` でノートをごみ箱へ動かして `u` で戻す、パレットの `q!` で捨てて終わる |
| `switch.tape` → [demo-switch.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-switch.gif) | お気に入りのワークスペースを `W` と数字で行き来し(カンバンからでも)、一覧の先頭の「最初に開いた所」で戻る。パレットの `open_recent` で最近開いた表へ、`mdgrid --recent` で同じ並びをシェルに出す |
| `continue.tape` → [demo-continue.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-continue.gif) | ビューを移って終え、`mdgrid --continue` で同じ表とビューに戻る(tmux などの復元で使う) |
| `sessions.tape` → [demo-sessions.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-sessions.gif) | セッション: `\` で絞った表示をパレットの `save_session` で名前を付けて保存し、`mdgrid --sessions` で一覧、`mdgrid -s bakery` で同じ表示のまま開く |
| `routine.tape` → [demo-routine.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-routine.gif) | ルーチンの回: `examples/routines` を開くと下の帯に来ている回の数が出て、パレットの `routine_runs` で作るノートの名前を見てから `y` で `Runs/` に作る。続けて `mdgrid --runs` は、もう作る回が無いので何も出さない |
| `look.tape` → [demo-look.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-look.gif) | 設定の画面の「見た目」の区画でテーマと組を選び、テンプレートとして保存する |
| `tree.tape` → [demo-tree.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-tree.gif) | 親子のノートを字下げして並べ、`Z` で畳む |
| `gantt.tape` → [demo-gantt.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-gantt.gif) | ガント: タスクの台帳を `C` で時間軸の横棒にし、`-` `+` で単位、`t` で今日へ |
| `kanban.tape` → [demo-kanban.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-kanban.gif) | カンバン: タスクの台帳を `B` で状態ごとのレーンにし(札の名前の下に期限と優先度)、`L` で札を動かして状態を書き換え、`u` で取り消す |
| `keyboard.tape` → [demo-keyboard.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-keyboard.gif) | キーだけで操作しきる: カンバンの下の帯に札を動かすキーと `?` が出る。`>` で札を動かしても選ぶ所は元のレーンの次の札に残り、`:key_changes` で版ごとに変わった既定のキーと前の版のキーのまま使う書き方を見る |
| `group-values.tape` → [demo-group-values.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-group-values.gif) | まとまりの順と見せ方: 状態でまとめた表が値の候補の順(todo・doing・waiting)に並び、設定の `icons`・`labels` で見出しとカンバンのレーンの題が「[ ] To do」と出る |
| `chart.tape` → [demo-chart.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-chart.gif) | グラフ: タスクの台帳を `P` で状態ごとの棒にし、`Tab` で種類を、`]` で印の次のグラフ(月ごとの期限の折れ線)を見て、棒の `Enter` で表を絞る |
| `ws-drawer.tape` → [demo-ws-drawer.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-ws-drawer.gif) | 表の一覧の引き出し: `w` で左から重ねて出し、同じワークスペースの表・ほかのワークスペースの表へ移る |
| `filter.tape` → [demo-filter.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-filter.gif) | 絞り込みの窓: 検索の欄の右の「絞り込み」(`|`)で値を隠す・数で比べる・外す。上の欄の検索は別 |
| `layout.tape`・`layout-narrow.tape` | 画面の配置の見本: 普段の表・絞り込みの窓・絞った後・表の一覧の引き出しを、広い画面と 80×24 くらいの画面で場面ごとに撮る(PNG は `demos/out/layout/`)。配置を変える前と後を並べて見るため |
| `wbs.tape` → [demo-wbs.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-wbs.gif) | WBS: 番号と進み具合、値の対応表を設定の画面で作る |
| `csv.tape` → [demo-csv.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-csv.gif) | CSV を台帳として開いて直す(直した値だけを書き換える・保存の前の差分・末尾に行を足す) |
| `starter.tape` → [demo-starter.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-starter.gif) | スターター: `--starters` の一覧、`--init-workspace --starter reading --with-samples` で台帳を作って開く、パレットの「スターターから台帳を作る」 |
| `themes.tape` → [demo-themes.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-themes.gif) | 色のテーマ(examples/themes/ の6つ) |
| `row-lines.tape` → [demo-row-lines.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-row-lines.gif) | 行を伸ばす設定(`[display] row_extra_lines = 2`): 長い値と改行のある値を折り返し、行を要るだけ伸ばす |
| `column-types.tape` → [demo-column-types.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-column-types.gif) | 列の型を選び直す: パレットの `column_type`(か見出しの型の印のクリック)で型の窓を開き、型を選ぶと表に効く。「自動」で推定に戻る |
| `problems.tape` → [demo-problems.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-problems.gif) | 型と決まりの問題: `[rules.<列>]` の必須と選べる値に合わない値に `!`、下の帯に数。`!` で次の問題へ跳び、`problems_only` で問題のある行だけ、`mdgrid --check` で CI から確かめる |
| `settings-sections.tape` → [demo-settings-sections.gif](https://github.com/S6U5/mdgrid/releases/latest/download/demo-settings-sections.gif) | 設定の画面の区画をキーで選ぶ: 番号のキー(`3`)で1打で移り、`h` で左の一覧に入って `k` で区画を選び、`l` で項目へ戻る(キーが効く側に `>` の印) |

To add a tour, copy a tape, keep `Source demos/setup.tape` after the settings, and start mdgrid with a folder of the sample (`mdgrid Tasks`). The screens are in English on the studio sample (`examples/studio`, with today fixed at 2026-10-06). The font is BIZ UDGothic, a monospace font that also has Japanese glyphs.

足すときは台本を写し、設定の後に `Source demos/setup.tape` を置き、mdgrid は見本のフォルダを渡して起動する(`mdgrid Tasks`)。画面は英語で、見本は `examples/studio`(今日は 2026-10-06 に固定)。字の形は日本語も含む等幅の BIZ UDGothic。
