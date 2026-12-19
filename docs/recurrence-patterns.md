# 繰り返しの決まりのパターンの一覧(調べた記録)

ルーチンの決まり(`specs/requirements/routine.md` の routine.rule の仲間)で、どの繰り返しを扱い、どれを扱わないかを決めるための材料。世の中のカレンダー・タスクの道具が持つ繰り返しを集め、1つずつ「扱う・扱わない」と理由、英語と日本語の書き方、確かめ方を並べた。仕様の正本ではない(仕様と食い違ったら仕様が正しい)。説明書の決まりの書き方の表は、実装のときにこの一覧の「扱う」から作る。

## 調べ方

調べる → 一覧に足す → 足りない所を探してもう一度調べる、を新しいパターンが出なくなるまで繰り返した(2026-12-19、4回)。

1. 1回め: iCalendar の RRULE(RFC 5545)・Microsoft Graph の繰り返し・Todoist の書き方
2. 2回め: Google カレンダー・Apple のカレンダーとリマインダー・TickTick・cron(Quartz)
3. 3回め: 日本の仕事の決まり(給料日・支払日の土日祝の振替、前営業日、四半期、年度)、ClickUp の休日を飛ばす設定
4. 4回め: 上で拾えなかった型を探した(N営業日ごと、四半期末の営業日、年の何週め)。新しい型は出ず、どれも下の表のどれかに入ったので止めた

## 決めの軸

- **1つの値は1つの列**: 決まりは1つのセルの1行の文字にする。始まり(`start`)と終わり(`end`)は別の列にし、決まりの文字に詰めない。
- **カレンダーへ写せる**: RRULE に1対1で写せるものを先に扱う。写せないもの(振替・完了日から数える)は、カレンダーへ写したときに回がずれるので後にする。
- **暦の日付だけ**: 時刻・タイムゾーンは持たない。
- **休日の暦を持たない**: 祝日の表は国と年で変わり、mdgrid が持つと古くなるので、今は扱わない。「平日」は月〜金のこと。

## 一覧

「書き方」の左が英語、右が日本語。「確かめ」は受け入れ基準(routine.md)の要求の名前。

### 扱う(今あるもの)

| パターン | 例 | 書き方 | RRULE | 確かめ |
| --- | --- | --- | --- | --- |
| 毎日 | | `daily` / `毎日` | `FREQ=DAILY` | routine.rule |
| 毎週の曜日 | 月・木 | `weekly mon thu` / `毎週 月 木` | `FREQ=WEEKLY;BYDAY=MO,TH` | routine.rule |
| 毎月の日 | 1日・15日 | `monthly 1 15` / `毎月 1日 15日` | `FREQ=MONTHLY;BYMONTHDAY=1,15` | routine.rule |
| 月に3回 | 1・11・21日 | `monthly 1 11 21` / `毎月 1日 11日 21日` | `FREQ=MONTHLY;BYMONTHDAY=1,11,21` | routine.rule |
| 月末 | | `monthly last` / `毎月 末日` | `FREQ=MONTHLY;BYMONTHDAY=-1` | routine.rule |
| 31日(無い月は無し) | | `monthly 31` / `毎月 31日` | `FREQ=MONTHLY;BYMONTHDAY=31` | routine.rule |
| N日ごと | 3日ごと | `every 3d` / `3日ごと` | `FREQ=DAILY;INTERVAL=3` | routine.rule |

### 扱う(足すもの)

| パターン | 例 | 書き方 | RRULE | 確かめ |
| --- | --- | --- | --- | --- |
| 隔週・N週ごと | 隔週金曜 | `every 2w fri` / `2週ごと 金` | `FREQ=WEEKLY;INTERVAL=2;BYDAY=FR` | routine.rule-every-weeks |
| 隔週の2つの曜日 | 月・木 | `every 2w mon thu` / `2週ごと 月 木` | `…;BYDAY=MO,TH` | routine.rule-every-weeks |
| 平日毎日 | 月〜金 | `weekdays` / `平日` | `FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR` | routine.rule-aliases |
| Nか月ごと | 3か月ごと | `every 3m` / `3ヶ月ごと` | `FREQ=MONTHLY;INTERVAL=3` | routine.rule-every-months |
| 隔月・四半期 | | `every 2m` / `隔月`、`quarterly` / `四半期ごと` | `INTERVAL=2`・`3` | routine.rule-aliases |
| Nか月ごとの日 | 3か月ごとの15日 | `every 3m 15` / `3ヶ月ごと 15日` | `…;BYMONTHDAY=15` | routine.rule-every-months |
| 31日起点のNか月ごと | | `3ヶ月ごと`(起点 5/31) | 無い月は飛ばす | routine.rule-every-months |
| 第N曜日 | 第2火曜 | `monthly 2nd tue` / `毎月 第2火曜` | `FREQ=MONTHLY;BYDAY=2TU` | routine.rule-nth-weekday |
| 最終曜日 | 最終金曜 | `monthly last fri` / `毎月 最終金曜` | `BYDAY=-1FR` | routine.rule-nth-weekday |
| 第5曜日(無い月は無し) | | `monthly 5th tue` / `毎月 第5火曜` | `BYDAY=5TU` | routine.rule-nth-weekday |
| 月の最初・最後の平日 | 月末の平日 | `monthly last weekday` / `毎月 最終平日` | `BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1` | routine.rule-weekday-in-month |
| 決まった月の日 | 6・9・12月の15日 | `yearly jun sep dec 15` / `毎年 6月 9月 12月 15日` | `FREQ=YEARLY;BYMONTH=6,9,12;BYMONTHDAY=15` | routine.rule-yearly |
| 四半期末 | 3・6・9・12月の末日 | `yearly mar jun sep dec last` / `毎年 3月 6月 9月 12月 末日` | `…;BYMONTHDAY=-1` | routine.rule-yearly |
| 毎年の第N曜日 | 3月の最終金曜 | `yearly mar last fri` / `毎年 3月 最終金曜` | `FREQ=YEARLY;BYMONTH=3;BYDAY=-1FR` | routine.rule-yearly |
| 決まった月の最初・最後の平日 | 3・9月の最終平日 | `yearly mar sep last weekday` / `毎年 3月 9月 最終平日` | `FREQ=MONTHLY;BYMONTH=3,9;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1`(`YEARLY` の `BYSETPOS` は年の中で数えるので、月ごとに数える `MONTHLY` にする) | routine.rule-yearly |
| うるう日 | 2月29日 | `yearly feb 29` / `毎年 2月 29日` | 無い年は飛ばす | routine.rule-yearly |
| N年ごと | 2年ごと(車検) | `every 2y` / `2年ごと` | `FREQ=YEARLY;INTERVAL=2` | routine.rule-every-years |
| 終わりの日 | 来年3月まで | 列 `end`(決まりの文字には書かない) | `UNTIL` | routine.rule-end |
| 夏時間 | | 暦の日付だけで数える | | routine.rule-calendar-days |

### 扱わない(今は)

| パターン | 出どころ | 理由 |
| --- | --- | --- |
| 土日祝なら前営業日・翌営業日(振替) | 給料日・支払日 | RRULE に写せない(カレンダーの回とずれる)。祝日の暦が要る。次の段の候補で一番の要望になりそう |
| 第N営業日・N営業日ごと | Todoist・ClickUp・Asana の要望 | 祝日の暦が要る。土日だけを除く「平日」は月の最初・最後だけ扱う |
| 終えた日から数える(`every!`・完了日から) | Todoist・TickTick | ルーチンは暦で決める。回のノートの済んだ日から次を決めるのは別の能力 |
| 回数で終わる(N回で終わり) | Google・Outlook・RRULE の COUNT | 何回来たかの記録が要る。終わりの日(`end`)で代わりにする |
| 1つの値に2つの決まり(毎月1日と第3金曜) | Todoist は不可、RRULE も1つ | ルーチンを2つに分ければ書ける |
| 月ごとに違う日(1月14日・4月14日・6月15日) | Todoist | 1つの RRULE にならない。月ごとにルーチンを分ける |
| 最後から2番目の曜日・月末の3日前 | RRULE `-2MO`・cron `L-3` | 使う人が少ない。足すなら第N・最終の形に「最後からN番目」を足す |
| 第2木曜か金曜の早い方 | Outlook の relativeMonthly の複数曜日 | 読み方が割れる |
| 13日の金曜日・年の何日め・何週め | RRULE の例・BYYEARDAY・BYWEEKNO | 使う人が少ない |
| 毎時・時刻つき | Todoist・cron | 決まりは日付だけ。時刻は別の列(`remind` など)に持つ |
| 旧暦・ほかの暦 | RFC 7529(RSCALE) | 暦の計算が別物 |
| 祝日の名前(元日・ハロウィン) | Todoist | 決まった日なら `毎年 1月 1日` で書ける。動く祝日は暦が要る |

## 決めたこと(2026-12-19、人)

- 31日起点のNか月ごとで、31日の無い月は回を作らない(RRULE と同じ)。
- 月だけを書いた毎年の決まりは1日。
- 決まりの値は打ったまま残す。そろえるのは操作で(routine.rule-rewrite)。

## 出典(2026-12-19 に読んだ)

- RFC 5545 3.3.10: https://icalendar.org/iCalendar-RFC-5545/3-3-10-recurrence-rule.html
- Microsoft Graph recurrencePattern: https://learn.microsoft.com/en-us/graph/api/resources/recurrencepattern
- Todoist: https://www.todoist.com/help/articles/introduction-to-recurring-dates
- Quartz CronTrigger: https://www.quartz-scheduler.org/documentation/quartz-2.5.x/tutorials/tutorial-lesson-06.html
- Google カレンダーのカスタムの繰り返し(解説): https://nocal.app/help/google-calendar/custom-recurring-events
- Apple のカレンダー: https://support.apple.com/guide/calendar/icl1018/mac
- TickTick の繰り返しの種類: https://blog.ticktick.com/2020/12/08/20-lesser-known-ticktick-features/
- ClickUp の休日を飛ばす: https://help.clickup.com/hc/en-us/articles/31562830514967-Skip-non-working-days
- 給料日の土日祝の扱い: https://sogyotecho.jp/kyuryoubi-donichi/
