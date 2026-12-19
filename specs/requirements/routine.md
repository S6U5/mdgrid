# ルーチンの回を作る(routine) の要求

## 目的

ルーチン(毎週のレビュー・毎月の請求のような繰り返しの仕事)のノートに書いた決まりから、その回のノート(「週次レビュー 2026-11-23」)を、ルーチンの表とは別の表に1つずつ作る。回のノートは普通のノートなので、表・カンバン・ガント・関係マップでそのまま扱え、済んだかどうかも回ごとに残る。mdgrid を開いている間は画面が確かめて作るかを聞き、閉じているあいだは OS の定期実行から呼ぶ `mdgrid --runs` が確かめて作る。動き続ける見張りのプロセスは置かない(notify と同じ)。

要求を足す・変える・消すときは、PR で人がレビューして承認する(AI だけで要求を変えない)。要求の文の「しなければならない・するべき・してよい」の読み方は [README.md](README.md)。2026-11-24 に足した。

## 範囲外

- 採らない: 抜けた回を全部作ること。しばらく開かず定期実行も走らなかったときは、一番新しい回だけを作る(2026-11-24 に人が「一番新しい回だけ」と決めた。routine.latest-only)。
- 採らない: 常駐するプロセス。開いている間は画面が、閉じているあいだは OS の定期実行が確かめる(notify と同じ)。
- 次の段: OS の定期実行への登録を mdgrid がすること。今は説明書に OS ごとの例を載せ(routine.schedule-docs)、登録は人がする。
- 次の段: 回を済ませたときに、ルーチンのノートの最後にやった日(`last_done`)と次にやる日(`next_due`)を書き換えること(tbd~routine.next-due)。
- 条件に当たった行を知らせるのは notify。回のノートを作るのはこの能力だけで、notify はノートを書かない。

## 要求

### 項目を書く

#### 印の `[[table]]` に `runs = { folder = "<フォルダ>", rule = "<列>" }` を書いた表だけを、ルーチンの表として回を作り、書いていない表では回を作らず、作った回の記録も作らないべき
`req~routine.opt-in~1` P1
- Rationale: 要らない人のフォルダにノートを足さず、状態の置き場にも何も足さないため。どの表がルーチンで、回をどこに作るかは、人が印に書いて決める
- Acceptance:
  - Given: `runs` の無い印と、`recurrence: daily` のノートがある表
  - When: 画面で開く
  - Then: 回を作るという知らせは出ず、ノートのフォルダのファイルの数とバイトは変わらず、状態の置き場に回の記録のファイルが無い。
- Acceptance:
  - Given: 表「ルーチン」に `runs = { folder = "Runs", rule = "recurrence" }` を書いた印
  - When: `mdgrid <台帳> --runs`
  - Then: `Runs/` に、決まりの読めるルーチンの回のノートを作る。
- Acceptance:
  - Given: `runs` に `folder` か `rule` の無い印
  - When: 起動する
  - Then: cli.config-file-warning-form の形で警告し、その表では回を作らない。
- Needs: utest

#### `runs` の `where`(ビューの `where` と同じ形。列 → 値のどれか。列どうしは全部)に当たるルーチンだけ回を作り、当たらないルーチンは決まりの列の値が残っていても回を作らないべき
`req~routine.runs-where~1` P1
- Rationale: 回を止めるには決まりの列の値を消すしかなく、止めた定期の支払いの周期(`monthly 25` など)が消えて、あとで再開するときに書き直す手間があった(2026-11-27 のお金の台帳の実地の操作)。状態で止められれば、周期は残せる
- Acceptance:
  - Given: 表「定期の支払い」に `runs = { folder = "Expenses", rule = "recurrence", where = { status = ["active"] } }`、`recurrence: daily` で status が active の「家賃」と paused の「雑誌」
  - When: `mdgrid <台帳> --runs`
  - Then: 「家賃」の今日の回だけを作り、「雑誌」の回は作らない(「雑誌」の recurrence はそのまま)。
- Acceptance:
  - Given: `where = "status"`(表でない)
  - When: 起動する
  - Then: cli.config-file-warning-form の形で `runs.where` を言う警告1行を出し、`where` を書かなかったときと同じに回を作る。
- Needs: utest

#### 回の知らせと作る操作の言葉(下の帯の知らせ・作るかの確かめ・作った数・来ていないこと)は、回の元の表の名前で言い(表「定期の支払い」なら「定期の支払いの回が 2 件来ています」)、範囲に回を作る表が2つ以上あれば「繰り返しの回」と言い、パレットの作る操作の名前は「繰り返しの回を作る」にするべき
`req~routine.run-words~1` P1
- Rationale: 回を作る仕組みはどの表にも書けるのに、言葉が「ルーチン」に決まっていて、お金の台帳でも「ルーチンの回が 2 件来ています」と出た(2026-11-27 の実地の操作)。表の名前で言えば、タスクの台帳(表「ルーチン」)では今までどおり「ルーチンの回」と読める
- Acceptance:
  - Given: 範囲で回を作る表が「定期の支払い」だけで、作る回が2つ
  - When: 画面で開く
  - Then: 下の帯に「定期の支払いの回が 2 件来ています」。
- Acceptance:
  - Given: 範囲で回を作る表が「ルーチン」だけで、作る回が2つ
  - When: 画面で開く
  - Then: 下の帯に「ルーチンの回が 2 件来ています」(今までどおり)。
- Acceptance:
  - Given: 範囲で回を作る表が「ルーチン」と「定期の支払い」の2つ
  - When: 画面で開く
  - Then: 下の帯に「繰り返しの回が N 件来ています」。
- Acceptance:
  - Given:
  - When: パレットを開いて「回を作る」と打つ
  - Then: 「繰り返しの回を作る」が出る。
- Needs: utest

#### 決まりの列の値は、`daily`(毎日)・`weekly <曜日…>`(`weekly mon thu` のように並べてよい)・`monthly <日…>`(`monthly 1 15`。月の末日は `last`)・`every <N>d`(起点の列 `start` の日から N 日ごと)で読み、日本語の `毎日`・`毎週 月 木`・`毎月 1日 15日`・`毎月 末日`・`N日ごと` も同じに読むべき
`req~routine.rule~1` P1
- Rationale: 今のルーチンの「繰り返し」は自由な文で、機械では次の回が分からないため。英語の短い形と日本語の形のどちらで書いても同じ回にする(書き方は tbd~routine.rule-syntax)
- Acceptance:
  - Given: 今日が 2026-11-24(火)で、`recurrence: weekly mon` のルーチン
  - When: 回の日を決める
  - Then: 2026-11-23(月)。
- Acceptance:
  - Given: 今日が 2026-11-24 で、`recurrence: 毎月 末日` のルーチン
  - When: 回の日を決める
  - Then: 2026-10-31(11月の末日の 11-30 はまだ来ていない)。
- Acceptance:
  - Given: 今日が 2026-11-24 で、`recurrence: monthly 31` のルーチン
  - When: 回の日を決める
  - Then: 2026-10-31(31 日の無い月は、その月には回が無い)。
- Acceptance:
  - Given: 今日が 2026-11-24 で、`start: 2026-11-20`・`recurrence: 3日ごと` のルーチン
  - When: 回の日を決める
  - Then: 2026-11-23(11-20・11-23・11-26 の並び)。
- Acceptance:
  - Given: 今日が 2026-11-24 で、`recurrence: daily` のルーチン
  - When: 回の日を決める
  - Then: 2026-11-24。
- Needs: utest

#### 決まりの列の値の `every <N>w <曜日…>`(日本語は `N週ごと <曜日…>`)は、起点の列 `start` の日のある週(月曜から日曜)から N 週ごとの週の、並べた曜日を回の日とし、曜日を書かなければ起点の日の曜日とするべき
`req~routine.rule-every-weeks~1` P1
- Rationale: 隔週の会や2週ごとの支払いのように、曜日は決まっているが毎週ではない仕事を書けるようにするため。週を月曜から数えるのは、カレンダーの標準(RRULE の WKST の既定 MO)と同じにして、カレンダーへ写したときに回がずれないようにするため
- Acceptance:
  - Given: 今日が 2026-11-24(火)で、`start: 2026-11-06`・`recurrence: every 2w fri` のルーチン
  - When: 回の日を決める
  - Then: 2026-11-20(11-06・11-20・12-04 の並び)。
- Acceptance:
  - Given: 今日が 2026-11-24(火)で、`start: 2026-11-10`・`recurrence: 2週ごと` のルーチン
  - When: 回の日を決める
  - Then: 2026-11-24(起点の火曜から2週ごと)。
- Acceptance:
  - Given: 今日が 2026-11-24(火)で、`start: 2026-11-02`・`recurrence: every 2w mon thu` のルーチン
  - When: 回の日を決める
  - Then: 2026-11-19(11-02 の週の月・木、2週あとの 11-16 の週の月・木の並び。11-23 の週は回が無い)。
- Needs: utest

#### 決まりの列の値の `every <N>m [<日…>]`(日本語は `Nヶ月ごと [<日…>]`。`Nか月ごと`・`Nカ月ごと`・`Nヵ月ごと` も同じ)は、起点の列 `start` の月から N か月ごとの月の、並べた日(月の末日は `last`・`末日`)を回の日とし、日を書かなければ起点の日の日とし、その日の無い月には回を作らないべき
`req~routine.rule-every-months~1` P1
- Rationale: 3か月に1回の点検や半年ごとの更新のように、月をまたいで間をあける仕事を書けるようにするため。日の無い月(31日起点の11月など)に回を作らないのは、`monthly 31` と同じにし、カレンダーの標準(RRULE)と同じ回にするため(2026-12-19 に人が「飛ばす」と決めた。その月の末日に寄せる案は採らない)
- Acceptance:
  - Given: 今日が 2026-11-24 で、`start: 2026-08-15`・`recurrence: 3ヶ月ごと` のルーチン
  - When: 回の日を決める
  - Then: 2026-11-15(08-15・11-15・2027-02-15 の並び)。
- Acceptance:
  - Given: 今日が 2026-11-24 で、`start: 2026-07-01`・`recurrence: every 3m 15` のルーチン
  - When: 回の日を決める
  - Then: 2026-10-15(07-15・10-15・2027-01-15 の並び)。
- Acceptance:
  - Given: 今日が 2026-11-24 で、`start: 2026-05-31`・`recurrence: 3ヶ月ごと` のルーチン
  - When: 回の日を決める
  - Then: 2026-08-31(11 月には 31 日が無いので回が無く、次は 2027-05-31)。
- Needs: utest

#### 決まりの列の値の `monthly <何回目> <曜日>`(`monthly 2nd tue`・`monthly last fri`。日本語は `毎月 第2火曜`・`毎月 最終金曜`)は、その月の何回目のその曜日を回の日とし、その回目の無い月(第5火曜の無い月)には回を作らないべき
`req~routine.rule-nth-weekday~1` P1
- Rationale: 第2火曜の会議や最終金曜の締めのように、日付でなく「何回目の曜日」で決まる仕事を書けるようにするため。その回目の無い月を飛ばすのは RRULE と同じ
- Acceptance:
  - Given: 今日が 2026-11-24 で、`recurrence: 毎月 第2火曜` のルーチン
  - When: 回の日を決める
  - Then: 2026-11-10。
- Acceptance:
  - Given: 今日が 2026-11-24 で、`recurrence: monthly last fri` のルーチン
  - When: 回の日を決める
  - Then: 2026-10-30(11 月の最終金曜の 11-27 はまだ来ていない)。
- Acceptance:
  - Given: 今日が 2026-11-24 で、`recurrence: monthly 5th tue` のルーチン
  - When: 回の日を決める
  - Then: 2026-09-29(10 月と 11 月には第5火曜が無い)。
- Needs: utest

#### 決まりの列の値の `yearly <月…> [<日…> | <何回目> <曜日>]`(`yearly jun sep dec 15`・`yearly mar last fri`。日本語は `毎年 6月 9月 12月 15日`・`毎年 3月 最終金曜`)は、並べた月の、並べた日か何回目の曜日を回の日とし、日も曜日も書かなければその月の1日とし、その日の無い年(2月29日の無い年)には回を作らないべき
`req~routine.rule-yearly~1` P1
- Rationale: 6・9・12月の15日の支払いや年に1回の更新のように、決まった月だけに来る仕事を書けるようにするため。3か月ごとでも、月を名指しすれば起点が要らない。日を書かないときは1日にする(2026-12-19 に人が決めた。起点の日にする案は、起点が要るので採らない)
- Acceptance:
  - Given: 今日が 2026-11-24 で、`recurrence: 毎年 6月 9月 12月 15日` のルーチン
  - When: 回の日を決める
  - Then: 2026-09-15。
- Acceptance:
  - Given: 今日が 2026-11-24 で、`recurrence: yearly mar last fri` のルーチン
  - When: 回の日を決める
  - Then: 2026-03-27。
- Acceptance:
  - Given: 今日が 2026-11-24 で、`recurrence: yearly feb 29` のルーチン
  - When: 回の日を決める
  - Then: 2024-02-29(2025 年と 2026 年には 2 月 29 日が無い)。
- Acceptance:
  - Given: 今日が 2026-11-24 で、`recurrence: 毎年 9月 末日` のルーチン
  - When: 回の日を決める
  - Then: 2026-09-30。
- Acceptance:
  - Given: 今日が 2026-11-24 で、`recurrence: 毎年 6月 9月 12月` のルーチン
  - When: 回の日を決める
  - Then: 2026-09-01(日を書かないと1日)。
- Needs: utest

#### 決まりの列の値の `every <N>y`(日本語は `N年ごと`)は、起点の列 `start` の年から N 年ごとの、起点の日と同じ月日を回の日とし、その月日の無い年には回を作らないべき
`req~routine.rule-every-years~1` P1
- Rationale: 2年ごとの車検や3年ごとの更新のように、年をまたいで間をあける仕事を書けるようにするため(RRULE の `FREQ=YEARLY;INTERVAL=N`)
- Acceptance:
  - Given: 今日が 2026-11-24 で、`start: 2025-06-10`・`recurrence: 2年ごと` のルーチン
  - When: 回の日を決める
  - Then: 2025-06-10(次は 2027-06-10)。
- Needs: utest

#### 決まりの列の値の `monthly <何回目> weekday`(`monthly 1st weekday`・`monthly last weekday`。日本語は `毎月 第1平日`・`毎月 最終平日`)は、その月の月曜から金曜の日の何回目を回の日とするべき
`req~routine.rule-weekday-in-month~1` P1
- Rationale: 月末の平日の締めや月初めの平日の確認を書けるようにするため(RRULE の `BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1`)。祝日は数えない(祝日の暦は持たない。docs/recurrence-patterns.md)
- Acceptance:
  - Given: 今日が 2026-11-24 で、`recurrence: 毎月 最終平日` のルーチン
  - When: 回の日を決める
  - Then: 2026-10-30(11 月の最終平日の 11-30 はまだ来ていない)。
- Acceptance:
  - Given: 今日が 2026-11-24 で、`recurrence: monthly 1st weekday` のルーチン
  - When: 回の日を決める
  - Then: 2026-11-02。
- Needs: utest

#### 決まりの列の値の `weekdays`・`平日` は `weekly mon tue wed thu fri` と、`隔月` は `every 2m` と、`quarterly`・`四半期ごと` は `every 3m` と同じ回の日にするべき
`req~routine.rule-aliases~1` P1
- Rationale: よく使う言い方を短く打てるようにするため。同じ回の日になるので、カレンダーへの写しも同じ
- Acceptance:
  - Given: 今日が 2026-11-22(日)で、`recurrence: 平日` のルーチン
  - When: 回の日を決める
  - Then: 2026-11-20(金)。
- Acceptance:
  - Given: 今日が 2026-11-24 で、`start: 2026-07-10`・`recurrence: 隔月` のルーチン
  - When: 回の日を決める
  - Then: 2026-11-10。
- Needs: utest

#### ルーチンに終わりの日の列 `end` があれば、その日より後には回を作らず、式の `nextRun()` は2つめの引数に終わりの日を渡すと、その日より後の日を返さず空を返すべき
`req~routine.rule-end~1` P1
- Rationale: 来年の3月までの通院のように、終わりの決まった繰り返しを書けるようにするため。終わりは決まりの文字に詰めず、始まり(`start`)と同じく別の列に持つ(1つの列に1つの値。RRULE の `UNTIL`)
- Acceptance:
  - Given: 今日が 2026-11-24 で、`start: 2026-10-01`・`end: 2026-11-15`・`recurrence: weekly mon` のルーチン
  - When: 回の日を決め、式の列 `recurrence.nextRun(start, end)` を見る
  - Then: 回の日は 2026-11-09、`nextRun` は空。
- Needs: utest

#### 足した形(routine.rule-every-weeks・routine.rule-every-months・routine.rule-nth-weekday・routine.rule-yearly・routine.rule-every-years・routine.rule-weekday-in-month・routine.rule-aliases)でも、式の `nextRun()` は今日以後の一番近い回の日を返すべき
`req~routine.rule-more-forms-next-run~1` P1
- Rationale: ルーチンを一覧として置くだけの台帳では、回のノートを作らず、次の回の日を式で見る。回を作るときと見るときで日がずれないようにするため
- Acceptance:
  - Given: 今日が 2026-11-24 で、`start: 2026-05-31`・`recurrence: 3ヶ月ごと` のルーチン
  - When: 式の列 `recurrence.nextRun(start)` を見る
  - Then: 2027-05-31。
- Acceptance:
  - Given: 今日が 2026-11-24 で、`recurrence: monthly 5th tue` のルーチン
  - When: 式の列 `recurrence.nextRun()` を見る
  - Then: 2026-12-29。
- Acceptance:
  - Given: 今日が 2026-11-24 で、`recurrence: 毎年 6月 9月 12月 15日` のルーチン
  - When: 式の列 `recurrence.nextRun()` を見る
  - Then: 2026-12-15。
- Acceptance:
  - Given: 今日が 2026-11-24 で、`start: 2026-11-06`・`recurrence: every 2w fri` のルーチン
  - When: 式の列 `recurrence.nextRun(start)` を見る
  - Then: 2026-12-04。
- Needs: utest

#### 決まりの回の日は、時刻とタイムゾーンを持たない暦の日付だけで数え、夏時間の切り替わりのある地域の設定でも同じ日になるべき
`req~routine.rule-calendar-days~1` P1
- Rationale: `every 7d` や `every 2w` を時刻の差で数えると、夏時間の切り替わりで1日ずれることがあるため
- Acceptance:
  - Given: 環境のタイムゾーンが America/New_York(2026-03-08 に夏時間が始まる)、今日が 2026-03-10 で、`start: 2026-03-02`・`recurrence: every 7d` のルーチン
  - When: 回の日を決める
  - Then: 2026-03-09。
- Needs: utest

#### 足した形の読めない値(`every 0m`・`monthly 6th tue`・`yearly 13月`・`every 2w` で起点が無いなど)は、routine.rule-unreadable と同じに回を作らず理由を1行出し、式の `nextRun()` は空を返すべき
`req~routine.rule-more-forms-unreadable~1` P1
- Rationale: 足した形でも、1つの書き誤りでほかのルーチンを止めず、黙って飛ばさないため
- Acceptance:
  - Given: `recurrence: monthly 6th tue` の「会議」と、`recurrence: daily` の「日記」
  - When: `mdgrid <台帳> --runs`
  - Then: 「会議」の名前と値を添えた理由を1行出し、「日記」の回は作る。
- Acceptance:
  - Given: 起点の列 `start` の無い、`recurrence: 3ヶ月ごと` のルーチン
  - When: 式の列 `recurrence.nextRun(start)` を見る
  - Then: 空。
- Needs: utest

#### 足した形の英語の書き方と日本語の書き方(`every 3m` と `3ヶ月ごと`、`monthly 2nd tue` と `毎月 第2火曜` など)は、画面の言語によらず同じ回の日になり、mdgrid は打った値を別の言語の形に書き換えないべき
`req~routine.rule-both-languages~1` P1
- Rationale: 英語の画面の人も日本語の画面の人も同じ台帳を開けるようにし、打った人の書き方をそのまま残すため(書き換えると差分が増え、Obsidian で読む人も戸惑う。2026-12-19 に人が「打ったまま」と決めた。そろえたい人は routine.rule-rewrite で書き直す)
- Acceptance:
  - Given: 画面の言語が英語、今日が 2026-11-24 で、`start: 2026-08-15`・`recurrence: every 3m` の「点検A」と、`start: 2026-08-15`・`recurrence: 3ヶ月ごと` の「点検B」
  - When: `mdgrid <台帳> --runs`
  - Then: どちらも 2026-11-15 の回を作り、2つのルーチンのノートのバイトは変わらない。
- Acceptance:
  - Given: 画面の言語が日本語、今日が 2026-11-24 で、`recurrence: monthly 2nd tue` の「会議A」と、`recurrence: 毎月 第2火曜` の「会議B」
  - When: 回の日を決める
  - Then: どちらも 2026-11-10。
- Needs: utest

#### 印の `[types]` で列の型を `"recurrence"` にした列は、値を1つのセルの1行の文字のまま持ち、セルを直すあいだ欄の横に、読める値なら今日以後の3回の日を、読めない値なら「読めない」を出し、読めない値でも `Enter` で書くべき
`req~routine.rule-type~1` P1
- Rationale: 決まりを打ちながら正しく読めているかが分かるようにするため。ただし mdgrid のセルは自由に打てるのがよいところなので、列を増やしたりセルを分けたりせず、読めない値も止めずに書く(知らせは表の印と点検でする。routine.rule-type-table・routine.rule-type-check)
- Acceptance:
  - Given: 型が `recurrence` の列「繰り返し」、画面の言語が日本語、今日が 2026-11-24
  - When: セルを直して `毎月 第2火曜` と打つ
  - Then: 欄の横に 2026-12-08(火)・2027-01-12(火)・2027-02-09(火) が出る。
- Acceptance:
  - Given: 型が `recurrence` の列「繰り返し」
  - When: セルを直して `月の終わりごろ` と打ち、`Enter` を押す
  - Then: 欄の横に「読めない」が出たうえで、`月の終わりごろ` がためる変更になる。
- Acceptance:
  - Given: 型を書いていない列 `recurrence`
  - When: セルを直して `毎月 第2火曜` と打つ
  - Then: 欄の横に日も「読めない」も出ない(今までどおりのふつうの文字の列)。
- Needs: utest, stest

#### 型が `recurrence` の列の表のセルは、読める値なら値のあとに次の回の日を薄い字で添え、読めない値なら型の合わない印を付け、どちらもノートには書かず、列も増やさないべき
`req~routine.rule-type-table~1` P1
- Rationale: セルを開かなくても、決まりが読めているかと次がいつかが分かるようにするため。添えるのは見た目だけで、値は打ったまま
- Acceptance:
  - Given: 型が `recurrence` の列、今日が 2026-11-24、値が `毎月 第2月曜` のノート
  - When: 表を開く
  - Then: そのセルに `毎月 第2月曜` と、薄い字の 12/14(月) が出て、列の数は型を書かないときと同じで、ノートのバイトは変わらない。
- Acceptance:
  - Given: 型が `recurrence` の列に `月の終わりごろ` の値のノート
  - When: 表を開く
  - Then: そのセルに型の合わない印が付く。
- Needs: stest

#### `--check` は、型が `recurrence` の列の読めない値を、`<パス>:<行>: <列>: 読めない決まり: <値>` の形の1行で出すべき
`req~routine.rule-type-check~1` P1
- Rationale: 読めない値を止めずに書くので、あとからまとめて見つけられるようにするため(AI の MCP の `check` も同じ道で読む)
- Acceptance:
  - Given: 型が `recurrence` の列に `月の終わりごろ` の値の「家計」と、`毎月 末日` の値の「請求」
  - When: `mdgrid <台帳> --check`
  - Then: 「家計」のパスを持つ1行だけが出る。
- Needs: utest

#### 型が `recurrence` の列の編集の窓(cell-edit.type-editor)は、キーだけで、単位(日・週・月・年)・間隔・日の決め方(日付で・曜日で)・曜日・日・何回目・月を選んで決まりを組み立て、登録すると画面の言語の1行の形がためる変更になり、読める値のセルから開くとその値を選んだ状態で開くべき
`req~routine.rule-builder~1` P1
- Rationale: 決まりの書き方を覚えていなくても、選んで登録するだけで入れられるようにするため(日付の列でカレンダーが開くのと同じ)。登録した値もほかの直しと同じためる変更で、保存の確かめで差分を見て、`u` で取り消せる
- Acceptance:
  - Given: 画面の言語が日本語、型が `recurrence` の列の空のセル
  - When: セルを直し、組み立ての窓で単位に月、間隔に 3、日に 15 を選んで登録する
  - Then: `3ヶ月ごと 15日` がためる変更になる。
- Acceptance:
  - Given: 画面の言語が英語、型が `recurrence` の列の空のセル
  - When: セルを直し、組み立ての窓で単位に月、間隔に 3、日に 15 を選んで登録する
  - Then: `every 3m 15` がためる変更になる。
- Acceptance:
  - Given: 値が `毎年 6月 9月 12月 15日` のセル
  - When: セルを直す
  - Then: 単位は年、月は 6・9・12、日は 15 が選ばれている。
- Acceptance:
  - Given: 画面の言語が日本語、型が `recurrence` の列の空のセル
  - When: セルを直し、組み立ての窓で単位に月、日の決め方に曜日、何回目に第2、曜日に月を選んで登録する
  - Then: `毎月 第2月曜` がためる変更になる。
- Needs: stest

#### 型が `recurrence` の列で、パレットの操作「決まりを書き直す」は、選んだセルの読める値を、同じ回の日になる画面の言語の形に書き直してためる変更にし、読めない値のセルは変えないべき
`req~routine.rule-rewrite~1` P2
- Rationale: 打ったまま残すのを既定にし(routine.rule-both-languages)、書き方をそろえたい人だけが、差分を見て取り消せる形でそろえられるようにするため。名前を短くしたのは、ヘルプの2列の欄に収めるため(2026-12-19)
- Acceptance:
  - Given: 画面の言語が日本語、型が `recurrence` の列の `every 3m 15` と `月の終わりごろ` の2つのセルを選ぶ
  - When: 「決まりを書き直す」を選ぶ
  - Then: 1つめが `3ヶ月ごと 15日` のためる変更になり、2つめは変わらない。
- Needs: utest


#### 型が `recurrence` の列には、AI と道具の書き込み(`--apply`・`--new-note --set`・MCP の `create` と `update`)が読めない値を書かず、列と値と理由を1つの誤りで返し、読める値を書いたときは次の3回の日を返すべき
`req~routine.rule-type-writes~1` P1
- Rationale: AI が台帳のきまりを守って書けるようにし、人がきまりを覚えて見張らなくて済むようにするため。CLI と MCP のどちらで書いても同じに確かめる(どちらを使うかは使う人が選ぶ)。画面で人が打つ値は止めない(routine.rule-type)。MCP の `create` は ai.mcp-create(PR #161)で足すもので、その PR のあとに入れる
- Acceptance:
  - Given: 型が `recurrence` の列「繰り返し」のある表
  - When: MCP の `update` で「繰り返し」に `月の終わりごろ` を渡す
  - Then: ノートのバイトは変わらず、列の名前・値・読めない理由と、読める書き方の例を持つ誤りが返る。
- Acceptance:
  - Given: 型が `recurrence` の列「繰り返し」のある表、今日が 2026-11-24
  - When: `mdgrid <台帳> --new-note 会議 --set 繰り返し=毎月 第2火曜`
  - Then: ノートができ、標準エラーに 2026-12-08・2027-01-12・2027-02-09 の3つの日が出る。
- Acceptance:
  - Given: 型が `recurrence` の列「繰り返し」のある表
  - When: `--apply` で「繰り返し」に `毎週かも` を渡す
  - Then: 列と値を添えた理由を1行出し、どの行も書かない(cli.apply の決まりと同じに、理由が1つでもあれば書かない)。
- Needs: utest, stest

#### MCP の `describe` と、同梱のスキルの手引き(`--agent-guide`)は、型が `recurrence` の列について、読める書き方の一覧(英語と日本語の例)と、扱わない繰り返しを伝えるべき
`req~routine.rule-type-describe~1` P1
- Rationale: AI が書き方を推し量らずに、台帳が読める形で書けるようにするため。手引きは CLI と MCP の両方の使い方を同じ重さで書く。ai.mcp-describe-rules・ai.agent-guide(PR #161)の上に足す
- Acceptance:
  - Given: 型が `recurrence` の列のある表
  - When: MCP の `describe`
  - Then: その列に、`every 3m`・`3ヶ月ごと`・`monthly 2nd tue`・`毎月 第2火曜` を含む書き方の一覧と、扱わない繰り返し(振替・営業日・完了日から数える)が付く。
- Acceptance:
  - Given:
  - When: `mdgrid --agent-guide`
  - Then: 決まりの書き方の一覧と、CLI と MCP のそれぞれで決まりの列を書く例が出る。
- Needs: utest

#### 説明書(日本語と英語)は、決まりの書き方を英語と日本語の例と次の回の日の例で並べ、扱わない繰り返しとその代わりの書き方、列の型 `recurrence` と編集の窓の使い方を載せるべき
`req~routine.rule-docs~1` P1
- Rationale: 書き方を覚えていなくても、説明書を見れば書けて、書けないものはどう分ければよいかが分かるようにするため。一覧の元は docs/recurrence-patterns.md
- Acceptance:
  - Given: 説明書の日本語と英語の版
  - When:
  - Then: routine.rule の仲間の形がすべて例つきで載り、扱わない繰り返しごとに代わりの書き方か理由があり、型 `recurrence` の設定と組み立ての窓の操作が載っている(読んで判定)。

#### 決まりの読めないルーチン(知らない形・`every` で起点の無いもの・空の値)は回を作らず、ノートの名前と値を添えた理由を1行出し、ほかのルーチンの回は作るべき
`req~routine.rule-unreadable~1` P1
- Rationale: 1つの書き誤りで、ほかのルーチンの回まで止めないため。黙って飛ばすと、人は回が来ないことに気づけない
- Acceptance:
  - Given: `recurrence: 毎週かも` の「掃除」と、`recurrence: daily` の「日記」
  - When: `mdgrid <台帳> --runs`
  - Then: 標準エラーに「掃除」と `毎週かも` を含む1行が出て、「日記」の回は作る。
- Acceptance:
  - Given: 決まりの列が空のルーチン
  - When: `--runs`
  - Then: そのルーチンでは回を作らず、理由は出さない(決まりを書いていないルーチンは、回を作らないルーチンとみなす)。
- Needs: utest

### 回のノート

#### 回のノートは `runs` の `folder` に、名前 `name`(書かなければ `{routine} {date:YYYY-MM-DD}`)で作り、フロントマターに、ルーチンへのリンク `routine`(relations.link-forms の `[[…]]` の形)・回の日 `date`・`set` に書いた値・`copy` に並べた列のルーチンの値を書き、本文は `body` の雛形(書かなければ見出し1行)で始めるべき
`req~routine.run-note~1` P1
- Rationale: 回のノートが、どのルーチンのどの日の回かをノートだけで言え、表・関係マップでルーチンとつながるようにするため。名前と本文の雛形の変数は新しいノート(cell-edit.new-note-config-name)と同じにする
- Acceptance:
  - Given: `runs = { folder = "Runs", rule = "recurrence", set = { status = "todo" }, copy = ["actor"] }` と、`recurrence: weekly mon`・`actor: both` の「週次レビュー」、今日が 2026-11-24
  - When: 回を作る
  - Then: `Runs/週次レビュー 2026-11-23.md` ができ、フロントマターは `routine: "[[週次レビュー]]"`・`date: 2026-11-23`・`status: todo`・`actor: both`、本文は `# 週次レビュー 2026-11-23`。
- Acceptance:
  - Given: `name = "{date:YYYYMMDD}_{routine}"` の `runs`
  - When: 同じ回を作る
  - Then: 名前は `20261123_週次レビュー.md`。
- Acceptance:
  - Given: `folder` のフォルダがまだ無い
  - When: 回を作る
  - Then: フォルダを作ってから、その中に回のノートを作る。
- Needs: utest

#### 前に作った回のあとに来るはずだった回がいくつあっても、今日までの一番新しい回だけを作り、今日より後の回は作らないべき
`req~routine.latest-only~1` P1
- Rationale: しばらく開かず、定期実行も走らなかったあとに、済ませようのない古い回のノートが一度にたまらないようにするため(2026-11-24 に人が「一番新しい回だけ」と決めた)
- Acceptance:
  - Given: `recurrence: daily` のルーチンで、最後に作った回が 2026-11-20、今日が 2026-11-24
  - When: 回を作る
  - Then: 2026-11-24 の回だけができ、11-21・11-22・11-23 の回は無い。
- Acceptance:
  - Given: 回を作ったことの無いルーチン(`runs` を初めて書いた)と、`recurrence: weekly mon`、今日が 2026-11-24
  - When: 回を作る
  - Then: 2026-11-23 の回を1つ作る(tbd~routine.first-run)。
- Acceptance:
  - Given: `recurrence: weekly fri` のルーチンで、2026-11-20 の回は作ってある、今日が 2026-11-24
  - When: 回を作る
  - Then: 何も作らない(次の回の 11-27 はまだ来ていない)。
- Needs: utest

#### 同じルーチンの同じ日の回は1つだけ作り、同じ名前のノートが既にあれば作らずに上書きもせず、作った記録のある回は、そのノートが消えていても作り直さないべき
`req~routine.once~1` P1
- Rationale: 画面と定期実行の両方が確かめても、回のノートを二重に作らず、人のノートも上書きしないため。要らない回のノートを消したら、それで済んだことにする(tbd~routine.deleted-run)
- Acceptance:
  - Given: 2026-11-23 の「週次レビュー」の回を作ったあと
  - When: もう一度回を作る
  - Then: 何も作らず、`Runs/` のファイルの数とバイトは変わらない。
- Acceptance:
  - Given: 人が先に手で作った `Runs/週次レビュー 2026-11-23.md`
  - When: その回を作る
  - Then: そのノートのバイトは変わらず、作った回と記録して、次から作らない。
- Acceptance:
  - Given: 作った回のノートを人が消した
  - When: 同じ日のうちに、もう一度回を作る
  - Then: 作り直さない。
- Acceptance:
  - Given: 作る回のある台帳
  - When: `--runs` を2つ同時に走らせる
  - Then: 回のノートは1つだけできる。
- Needs: utest・stest

#### 作った回の記録は、見た目の状態の置き場(screen.state-store-key と同じ置き場)に持ってノート・`.base`・設定には書かず、開いている画面と `--runs` で同じ記録を使うべき
`req~routine.state~1` P1
- Rationale: 作ったかどうかをルーチンのノートに書くと、ノートの差分や同期が騒がしくなるため(notify.state と同じ考え)
- Acceptance:
  - Given: 開いている画面で 2026-11-23 の回を作った
  - When: 続けて `--runs`
  - Then: その回を作らない。
- Acceptance:
  - Given: 作る回の無い台帳
  - When: `--runs`
  - Then: ルーチンのノートのバイトは変わらない。
- Acceptance:
  - Given: 記録のファイルの中身が壊れている
  - When: `--runs`
  - Then: 記録を作り直した旨の1行を標準エラーに出し、同じ名前のノートがある回は作らず(routine.once)、ほかの回は作る。
- Needs: utest

### 開いている間

#### 開いたときと、開いている間に日付が変わったときに、作る回があるかを確かめ、あれば画面の下の帯に回の数と作る操作を出し、人が作る操作をするまではノートを書かないべき
`req~routine.screen-offer~1` P1
- Rationale: 開いただけでノートが増えると、書く前に差分で確かめる決まり(write-back)を破るため。開いている間に日付が変わったら、その日の回が来たことを知らせる(2026-11-24 に人が「開いたとき」と「OS の定期実行」の両方で作ると決めた)
- Acceptance:
  - Given: 作る回が2つある台帳
  - When: 画面で開く
  - Then: 下の帯に「ルーチンの回が 2 件来ています」と作る操作が出て、`Runs/` のファイルの数は変わらない。
- Acceptance:
  - Given: 2026-11-24 の 23:59 に開いた画面と、`recurrence: daily` のルーチン(11-24 の回は作ってある)
  - When: 日付が 11-25 に変わる
  - Then: 1分以内に、下の帯に「ルーチンの回が 1 件来ています」が出る。
- Acceptance:
  - Given: 作る回の無い台帳
  - When: 画面で開く
  - Then: 下の帯に回の知らせは出ない。
- Needs: utest

#### 作る操作では、その時に来ている回を数え直して、作るノートの名前を並べて見せ、確かめてから作り、やめたら何も作らず、その日のうちは同じ回の下の帯の知らせを出し直さない(人が自分で選んだパレットの作る操作では並べる)べき
`req~routine.screen-create~2` P1
- Rationale: 何ができるかを人が見てから書くため。やめた回を下の帯で何度も知らせて邪魔をしない。ただし、人が自分でパレットから選んだときまで「来ている回は無い」と返すと、確かめの欄で Enter だけを押してやめた人が、その日は画面から作れなくなる。開いたときに数えた結果を使い回すと、足したばかりのルーチンの回も出ない(2026-11-25 の実地の操作で見つかった)。作る操作はパレットからも選べる(キーは tbd~routine.offer-key)
- Acceptance:
  - Given: 下の帯に「ルーチンの回が 2 件来ています」が出ている
  - When: 作る操作をして、確かめる
  - Then: 並べた2つの名前のノートができ、表を読み直して、回の表にその2行が出る。
- Acceptance:
  - Given: 作るノートの名前の一覧が出ている
  - When: やめる
  - Then: `Runs/` のファイルの数は変わらず、その日のうちは下の帯の知らせが出ない。次の日に来た回は、また知らせる。
- Acceptance:
  - Given: その日にやめたあと
  - When: パレットの「ルーチンの回を作る」を選ぶ
  - Then: やめた回の名前が並び、確かめると作る。
- Acceptance:
  - Given: 開いたあとに、ルーチンの表で `recurrence: daily` の「散歩」を足して保存した
  - When: パレットの「ルーチンの回を作る」を選ぶ
  - Then: 「散歩」の今日の回の名前が並ぶ。
- Needs: utest

#### 読むだけの起動(cli.readonly)では、回の知らせを出さず、回を作らず、`--runs` は理由1行と終了コード 2 で何も書かないべき
`req~routine.readonly~1` P1
- Rationale: 読むだけの起動は何も書かない約束のため
- Acceptance:
  - Given: 作る回のある台帳
  - When: `--readonly` で開く
  - Then: 下の帯に回の知らせは出ず、パレットに作る操作が無い。
- Acceptance:
  - Given: 作る回のある台帳
  - When: `mdgrid <台帳> --runs --readonly`
  - Then: 理由1行と終了コード 2 で、ノートのフォルダのファイルの数は変わらない。
- Needs: utest・stest

#### 式で、決まりの文字の値に `nextRun()`(起点の日を渡してよい: `recurrence.nextRun(start)`)を付けると、今日以後の一番近い回の日(今日が回の日なら今日)を日付で返し、読めない決まり・空の値・`every` で起点が無いときは空を返すべき
`req~routine.next-run~1` P1
- Rationale: ルーチンの表で、次の回の日を、人が `next_due` を書き直さなくても見せるため(繰り返しの仕事を扱う道具は、次の予定日を出すのが当たり前)。計算の列なので、ノートには書かない(tbd~routine.next-due)
- Acceptance:
  - Given: 今日が 2026-11-24(火)で、`recurrence: weekly mon` のルーチン
  - When: 式の列 `recurrence.nextRun()` を見る
  - Then: 2026-11-30。
- Acceptance:
  - Given: 今日が 2026-11-24(火)で、`recurrence: 毎週 火` のルーチン
  - When: 同じ式の列を見る
  - Then: 2026-11-24(今日)。
- Acceptance:
  - Given: 今日が 2026-11-24 で、`start: 2026-11-20`・`recurrence: 3日ごと` のルーチン
  - When: 式の列 `recurrence.nextRun(start)` を見る
  - Then: 2026-11-26。
- Acceptance:
  - Given: `recurrence: 毎週かも` のルーチン
  - When: 式の列 `recurrence.nextRun()` を見る
  - Then: セルは空で、`--print` の値も空。
- Needs: utest

### 閉じているあいだ

#### `mdgrid [<フォルダ> | -w <名前>] --runs` は、画面を出さずに、作る回を全部確かめずに作り、作ったノートのパスを標準出力に1行ずつ出して、終了コード 0 で終わるべき
`req~routine.cli~1` P1
- Rationale: mdgrid を閉じているあいだも、OS の定期実行(systemd のタイマー・launchd・タスク スケジューラ・cron)から呼んで回を作るため。定期実行に登録したことを、書いてよいという人の同意とみなす(2026-11-24 に決めた)
- Acceptance:
  - Given: 作る回が1つある台帳
  - When: `mdgrid <台帳> --runs`
  - Then: 回のノートができ、標準出力はそのパスの1行で、終了コード 0。
- Acceptance:
  - Given: 作る回の無い台帳か、`runs` の無い印
  - When: `--runs`
  - Then: 何も書かず、標準出力は空で、終了コード 0。
- Acceptance:
  - Given: `-w` に、無いワークスペースの名前
  - When: `--runs`
  - Then: cli.fail-fast と同じく、理由1行と終了コード 2。
- Needs: stest

#### 作れなかった回(フォルダに書けない・名前に使えない字が入るなど)は、`--runs` は理由を標準エラーに1行ずつ出して終了コード 1 で終わり、開いている間は下の帯に理由を出し、どちらも作れなかった回は記録せずに次の確かめでまた作ろうとし、ほかの回は作るべき
`req~routine.fail~1` P1
- Rationale: 黙って落とすと回を逃すため。1つの回が作れなくても、ほかの回は止めない
- Acceptance:
  - Given: 書けない `Runs/` のフォルダと、作る回が1つ
  - When: `--runs`
  - Then: 標準エラーにフォルダを含む1行が出て、終了コード 1。書けるようにしてから `--runs` すると、その回を作る。
- Acceptance:
  - Given: 2つのルーチンの表のうち1つの `folder` だけが書けない
  - When: `--runs`
  - Then: 書ける方の回は作り、終了コード 1。
- Needs: utest・stest

### 説明書

#### 説明書に、`--runs` を OS の定期実行から呼ぶ例を、notify.schedule-docs と同じ4つの OS ごとに載せ、`--notify` と1つの登録で続けて呼ぶ例と、決まりの書き方の一覧を載せるべき
`req~routine.schedule-docs~1` P1
- Rationale: 閉じているあいだの回は、人が OS の定期実行に登録して初めてできるため(登録を mdgrid がするのは次の段)
- Acceptance:
  - Given: 説明書の日本語と英語の版
  - When:
  - Then: 4つの OS の登録の例が写して動く形であり、`--runs` と `--notify` を続けて呼ぶ例と、routine.rule の書き方の表がある(読んで判定)。

## 未確定事項

### 設定の `runs` と旗 `--runs` の名前
`tbd~routine.names`
- Decider: 人
- Provisional: `runs` と `--runs`、式の `nextRun()`(回を英語で run と呼ぶ)

### 決まりの書き方(英語の短い形と日本語の形の範囲)
`tbd~routine.rule-syntax`
- Decider: 人
- Provisional: routine.rule の形に、N 週ごと(routine.rule-every-weeks)・N か月ごと(routine.rule-every-months)・何回目の曜日(routine.rule-nth-weekday)・毎年の月(routine.rule-yearly)を足した(2026-12-19)。どれも RRULE の FREQ・INTERVAL・BYDAY・BYMONTHDAY・BYMONTH の組に1対1で写せる形にしている。1つの値に2つの決まり(「毎月1日と第3金曜」)を並べることは次の段

### 入力ボックスと組み立ての窓のあいだの動き方と、窓の並び
`tbd~routine.rule-builder-keys`
- Decider: 人
- Provisional: 打つ文字は入力ボックスに入る。入力ボックスから ↓ で窓に入り、↑↓ で項目を移り、一番上の項目で ↑ を押すと入力ボックスに戻る。←→ は1つを選ぶ項目(単位・間隔・決め方・何回目・何回目の曜日)では値を変え、いくつも選べる項目(週の曜日・日・月)では印を動かし、Space で選ぶ・外す。窓の中で Space 以外の字を打つと入力ボックスに戻ってその字を入れる。登録は Enter(入力ボックスの文字を確定する)。キーの案内は窓の下の縁に出す(keyboard.md の、キーだけで終えられる・画面の案内で操作できる)。マウスでは選ばない(次の段)

### 回を作ったことの無いルーチンで、今の回を作るか
`tbd~routine.first-run`
- Decider: 人
- Provisional: 作る(notify.first-silent と違い、回はまだ済ませていない仕事なので、黙って覚えるだけにしない)

### 人が消した回を作り直すか
`tbd~routine.deleted-run`
- Decider: 人
- Provisional: 作り直さない(消したことを、要らない回だと人が決めたとみなす)

### 画面で回を作る操作のキー
`tbd~routine.offer-key`
- Decider: 人
- Provisional: 表の画面の `r`、下の帯の知らせのクリック、パレットの「ルーチンの回を作る」。2026-12-02 に人が `r` を足すと選んだ(keyboard.mouse-has-key: クリックと同じ結果になる既定のキーが要るため)

### 回が済んだら、ルーチンの `last_done` と `next_due` を書き換えるか
`tbd~routine.next-due`
- Decider: 人
- Provisional: 書き換えない(次の段)。次の回の日は、式の `nextRun()`(routine.next-run)の計算の列で見せる
