# キーボード(キーだけで操作しきる・覚えなくても使える・慣れたキーを固める) の要求

## 目的

mdgrid は端末の中の道具なので、どの操作もキーボードだけで終えられ、キーを覚えていない人も画面の案内を見ればキーだけで操作できることが芯になる(value.keyboard・value.keys-on-screen)。ここには、それを機能を足すたびに試験で確かめる決まりと、既定のキーが版で変わっても、設定に書けば慣れたキーのまま使い続けられる決まり(value.keys-pinnable)を置く。キーの割り当てと割り当て直しの書き方そのもの(`[keys.<モード>]`・`"none"`・前置きのキー)は [screen](screen.md) にある。

要求を足す・変える・消すときは、PR で人がレビューして承認する(AI だけで要求を変えない)。要求の文の「しなければならない・するべき・してよい」の読み方は [README.md](README.md)。2026-12-01 に、人の発言(「TUI に求められるのはキーボード操作で完結できること」「キーを覚えたくない人も、画面を見て意識しなくてもキーボードだけで操作できるのが理想」「設定ファイルに書いておけば馴染みのキーを固定できるようにする」)と、ほかの端末の道具の調べ(lazygit の起動時の知らせ・zellij のプリセット・WCAG 2.1.1・2.1.2)から足した。

## 範囲外

- 今効いているキーの表を丸ごと設定に書き出して既定を消す形(zellij の `clear-defaults`・tmux の `unbind -a`)。新しい操作にキーが付かず、直した既定も届かないため(gitui と zellij がやめた形)。固めたいときは keyboard.base-version を使う。
- 1打ずつの時間の制限(続けて打つキーの時間切れ)。今も設けていない。

## 用語

- モード: 設定の `[keys.<モード>]` に書けるモードの名前(`table`・`kanban` など。一覧は docs/keys.md)。
- 抜けるキー: そのモードを閉じて、前のモード(たどれば表の画面)へ戻るキー。
- 大事な操作: モードごとに、キーを知らない人がまず要る操作として、キーの表で印を付けた動作(抜ける・決める・そのモードの主な操作)。

## 要求

### キーだけで全部に届く

どの画面にもキーだけで行けて、キーだけで戻れること。マウスはキーの近道で、マウスでしかできないことを作らない。

#### 表の画面から、キーだけで、全部のモードに行けるべき
`req~keyboard.reach-every-mode~1` P1
- Rationale: value.keyboard。マウスでしか開けない画面があると、キーボードで完結しない(WCAG 2.1.1)。画面を足すたびに人の目で確かめるのでは漏れるので、試験で毎回確かめる
- Acceptance:
  - Given: 全部の画面の型・リレーション・通知・ルーチンの設定を持つ試験の台帳と、`[keys] vim = true`
  - When: 試験が、表の画面から、モードごとに決めたキーの並びだけを送る
  - Then: 全部のモードに着く。
- Acceptance:
  - Given: 新しいモードを足し、そこへ行くキーの並びを試験に足さない
  - When: 試験を回す
  - Then: そのモードの名前を出して落ちる。
- Needs: utest

#### どのモードからも、キーだけで表の画面に戻れるべき
`req~keyboard.leave-every-mode~1` P1
- Rationale: value.keyboard。入れても出られない画面は、キーボードの人を閉じ込める(WCAG 2.1.2)
- Acceptance:
  - Given: keyboard.reach-every-mode で着いた各モード
  - When: そのモードの抜けるキーを押していく
  - Then: 表の画面に戻る。
- Acceptance:
  - Given: 設定で、あるモードの抜けるキーを全部 `"none"` にした
  - When: 起動して、そのモードを開く
  - Then: 既定の抜けるキーが残り、警告を1行出す。
- Needs: utest

#### マウスでできる操作は、同じ画面のキーでもできるべき
`req~keyboard.mouse-has-key~1` P1
- Rationale: value.keyboard。クリック・右クリック・ホイール・ドラッグでしかできない操作を作らない。マウスで押せる所は増え続けるので、押せる所ごとに同じ結果になるキーを決めておき、試験で確かめる
- Acceptance:
  - Given: マウスで押せる所(ヘッダーのボタン・パンくず・一覧の行・窓の下の縁のキー・セル・見出しの境界など)ごとに、同じ結果になる動作を書いた一覧
  - When: 試験が一覧の全部の行を見る
  - Then: どの行の動作にも、その画面のモードに既定のキーがある。
- Acceptance:
  - Given: マウスで押せる所を新しく足し、一覧に行を足さない
  - When: 試験を回す
  - Then: 落ちる。
- Needs: utest

### 覚えなくても画面に出ている

キーを知らない人が、画面に出ている案内だけでキーボードで操作しきれること。

#### 80 桁・24 行の端末で、各モードの大事な操作のキーが、下の帯か開いている窓の下の縁に出ているべき
`req~keyboard.essential-keys-shown~1` P1
- Rationale: value.keys-on-screen。たとえばカンバンで札を動かす `H` `L` が画面のどこにも出ていなければ、知らない人は札を動かせない。80 桁・24 行は端末の既定の大きさで、これより広い端末では同じか多く出る
- Acceptance:
  - Given: 80 桁・24 行の端末で、カンバンの画面で札を選んでいる
  - When:
  - Then: 下の帯に、札を動かすキー(`H` `L`)と、抜けるキーと、ヘルプのキーが表示名と一緒に出ている。
- Acceptance:
  - Given: 80 桁・24 行の端末
  - When: 試験が keyboard.reach-every-mode のキーの並びで各モードを開く
  - Then: そのモードの大事な操作の全部のキーが、下の帯か開いている窓の下の縁に出ている。出ていないモードがあれば、モードと動作の名前を出して落ちる。
- Acceptance:
  - Given: 設定でカンバンの `L` を `"none"` にし、`"n"` に札を右へ動かす動作を割り当てた
  - When: 80 桁・24 行で、カンバンの画面で札を選ぶ
  - Then: 下の帯に `n` が出て、`L` は出ない。
- Needs: utest

#### 文字を打つモードのほかの全部のモードで、ヘルプを開くキーが画面に出ているべき
`req~keyboard.help-key-shown~1` P1
- Rationale: value.keys-on-screen。下の帯に入りきらない操作も、ヘルプ(`?`)の「今押せるキー」から選べる(screen.help-run)。ヘルプへの入口が見えていれば、覚えていない操作にもたどり着ける
- Acceptance:
  - Given: 80 桁・24 行の端末
  - When: 試験が、文字を打つモード(`edit`・`palette`・`search`・`filter`・`settings_input`・`list_select`・`filter_input`)のほかの各モードを開く
  - Then: 下の帯か開いている窓の下の縁に、ヘルプを開くキー(既定 `?`)と表示名が出ている。
- Acceptance:
  - Given: 80 桁・24 行の端末
  - When: 文字を打つモードを開く
  - Then: 決めるキーと、やめるキーが出ている。
- Needs: utest

### 慣れたキーを固める

既定のキーを版で変えても、設定に書いた人は慣れたキーのまま使える。設定に書いたことは、版が上がっても同じ意味で効く。

#### 設定に書いた動作の名前とモードの名前は、版が上がっても、同じ動作とモードを指すべき
`req~keyboard.names-stay~1` P1
- Rationale: value.keys-pinnable。動作の名前を直した版で、前の名前を書いた設定が効かなくなると、設定に書いても固められない
- Acceptance:
  - Given: 前の版で出した動作の名前とモードの名前の一覧
  - When: 試験が、一覧の全部の名前を今の版の設定に書いて読む
  - Then: 全部が、同じ動作とモードに割り当たり、警告を出さない。
- Acceptance:
  - Given: 動作の名前を `new_note` から別の名前に直し、前の名前を読む口を残さない
  - When: 試験を回す
  - Then: 落ちる。
- Needs: utest

#### 設定の `[keys]` に `base = "<版>"` を書いたら、その版の既定のキーで動くべき
`req~keyboard.base-version~1` P1
- Rationale: value.keys-pinnable。既定を変えた版でも、1行書けば前の版の既定のまま使える。キーを1つずつ書き写さずに済む
- Acceptance:
  - Given: 0.9 では表の画面の `x` が操作の一覧を開き、0.10 で `x` の既定を別の動作に変えた(例)
  - When: 0.10 で、`[keys] base = "0.9"` の設定で起動して、表の画面で `x`
  - Then: 操作の一覧が開く。
- Acceptance:
  - Given: 同じ変更
  - When: `base` を書かずに起動して `x`
  - Then: 0.10 の既定の動作をする。
- Acceptance:
  - Given:
  - When: `base = "9.9"`(今の版より新しい版)か `base = 9`(文字列でない)の設定で起動する
  - Then: 警告を1行出し、`base` を無視して今の版の既定で動く。
- Needs: utest

#### `base` の版より後に足した動作には、その既定のキーが `base` の版の割り当てとぶつからないときだけキーを付けるべき
`req~keyboard.base-new-actions~1` P1
- Rationale: value.keys-pinnable。固めた人にも新しい操作は届けたいが、慣れたキーを奪ってはいけない
- Acceptance:
  - Given: 0.10 で、表の画面に既定のキー `X` の新しい動作を足し、0.9 の表の画面に `X` は無い(例)
  - When: `base = "0.9"` で起動して `X`
  - Then: 新しい動作をする。
- Acceptance:
  - Given: 0.10 で足した新しい動作の既定のキーが、0.9 の表の画面で別の動作に使われている(例)
  - When: `base = "0.9"` で起動して、そのキーを押す
  - Then: 0.9 の動作をし、新しい動作はパレットと操作の一覧とヘルプから使える。
- Needs: utest

#### 設定の `[keys.<モード>]` に書いたキーは、`base` の版の既定と今の版の既定より先に効くべき
`req~keyboard.config-wins~1` P1
- Rationale: value.keys-pinnable。自分で書いたキーは、既定がどう変わっても、書いたとおりに効く
- Acceptance:
  - Given: `[keys] base = "0.9"` と `[keys.table]` の `"x" = "new_note"`
  - When: 起動して、表の画面で `x`
  - Then: 新しいノートを作り始める。
- Acceptance:
  - Given: `[keys.table]` の `"x" = "new_note"` と、`x` の既定を別の動作に変えた版
  - When: その版で起動して `x`
  - Then: 新しいノートを作り始める。
- Needs: utest

#### 既定のキーを変えたら、版・モード・キー・前の動作・後の動作を台帳に1行ずつ書き、書き忘れたら試験で落ちるべき
`req~keyboard.changes-ledger~1` P1
- Rationale: value.keys-pinnable。keyboard.base-version と keyboard.changes-notice は台帳から前の版の既定を組み立てるので、台帳の漏れは固めたキーの狂いになる
- Acceptance:
  - Given: 台帳と、台帳の最初の版の既定のキーの写し
  - When: キーの表の既定を1つ変え、台帳に行を足さない
  - Then: 試験が、変わったモードとキーを出して落ちる。
- Acceptance:
  - Given: 同じ写し
  - When: 既定を1つ変え、その行を台帳に足す
  - Then: 試験が通る。
- Needs: utest

#### 既定のキーが変わった版を初めて起動したとき、一度だけ、変わったキーと、前の版のキーに戻す書き方を知らせるべき
`req~keyboard.changes-notice~1` P1
- Rationale: value.keys-pinnable。知らないうちにキーが変わると、慣れた手が別の操作をする。lazygit は前に使った版より新しい版の変更を起動時に出す。戻し方(`[keys] base = "<前の版>"`)まで出せば、1行で前のキーに戻せる
- Acceptance:
  - Given: 前に 0.9 で起動した記録があり、0.10 で表の画面の `x` の既定を変えた(例)
  - When: 0.10 で起動する
  - Then: 表の画面の `x` が何から何に変わったかと、`[keys] base = "0.9"` の書き方を知らせる。
- Acceptance:
  - Given: 同じ記録で、0.10 で一度起動して知らせを閉じた
  - When: もう一度起動する
  - Then: 知らせを出さない。
- Acceptance:
  - Given: 前に起動した記録が無い(初めての起動)か、`[keys] base = "0.9"` を書いている
  - When: 0.10 で起動する
  - Then: 知らせを出さない。
- Acceptance:
  - Given: 前に 0.9 で起動した記録があり、変わったキーを全部 `[keys.table]` に書いている
  - When: 0.10 で起動する
  - Then: 知らせを出さない(効いているキーは変わらないため)。
- Needs: utest・stest

## 未確定事項

### 大事な操作の印を、モードごとにどれに付けるか
`tbd~keyboard.essential-marks`
- Decider: 人
- Provisional: 抜ける・決める(あれば)と、そのモードの主な操作(カンバンなら札を動かす、ガントなら棒を動かす)。実装の PR で、モードごとの印の一覧を本文に並べて人が見る

### `base` に書く版の形
`tbd~keyboard.base-version-form`
- Decider: 人
- Provisional: `"0.9"` と `"0.9.3"` の両方を受け、どちらも 0.9 の既定にする。既定のキーはパッチの版(0.9.1 など)では変えず、台帳の版は `X.Y` で書く

### 台帳の最初の版
`tbd~keyboard.base-oldest`
- Decider: 人
- Provisional: 0.8(今出ている一番新しい版)。0.8.0 の既定から次の版までの変更を台帳の最初の行にする。0.8 より前の版を書いたら警告を1行出し、0.8 の既定で動く

### 変わったキーの知らせを出す所
`tbd~keyboard.changes-notice-place`
- Decider: 人
- Provisional: 起動した画面の上に窓で出し、Esc か Enter で閉じる。前に起動した版は、見た目の状態と同じ置き場(状態のフォルダ)に残す
