#!/usr/bin/env python3
"""ルーチンの決まり(src/recurrence.rs)の答えの表を、python-dateutil の rrule(RFC 5545)で作る。

CI では動かさない。決まりの形を足したり直したりしたときに手で動かして、表を作り直す:

    python3 tools/recurrence_golden.py > tests/golden/recurrence.tsv

src/test_recurrence_unit.rs が表を読み、mdgrid の答え(今日までの一番新しい回・今日以後の一番近い回)と
1行ずつ突き合わせる。表の1行は「決まり<TAB>起点<TAB>今日<TAB>一番新しい回<TAB>一番近い回」で、無いものは `-`。
今日は 2026-01-01 から 2035-12-31 までを 31 日おきに見て、起点の前後の日も足す。
"""

import datetime as dt
import sys

from dateutil.rrule import (
    DAILY,
    FR,
    MO,
    MONTHLY,
    SA,
    SU,
    TH,
    TU,
    WE,
    WEEKLY,
    YEARLY,
    rrule,
)

D = dt.datetime
FAR = D(1990, 1, 1)
WEEKDAYS = (MO, TU, WE, TH, FR)

# (決まりの文, 起点(要らなければ None), rrule を作る関数(dtstart を受け取る))
CASES = [
    ("daily", None, lambda s: rrule(DAILY, dtstart=s)),
    ("weekly mon thu", None, lambda s: rrule(WEEKLY, byweekday=(MO, TH), dtstart=s)),
    ("毎週 日", None, lambda s: rrule(WEEKLY, byweekday=SU, dtstart=s)),
    ("weekdays", None, lambda s: rrule(WEEKLY, byweekday=WEEKDAYS, dtstart=s)),
    ("平日", None, lambda s: rrule(WEEKLY, byweekday=WEEKDAYS, dtstart=s)),
    ("monthly 1 15", None, lambda s: rrule(MONTHLY, bymonthday=(1, 15), dtstart=s)),
    ("monthly 31", None, lambda s: rrule(MONTHLY, bymonthday=31, dtstart=s)),
    ("毎月 末日", None, lambda s: rrule(MONTHLY, bymonthday=-1, dtstart=s)),
    ("monthly 30 last", None, lambda s: rrule(MONTHLY, bymonthday=(30, -1), dtstart=s)),
    ("every 3d", "2026-11-20", lambda s: rrule(DAILY, interval=3, dtstart=s)),
    ("10日ごと", "2025-12-31", lambda s: rrule(DAILY, interval=10, dtstart=s)),
    (
        "every 2w fri",
        "2026-11-06",
        lambda s: rrule(WEEKLY, interval=2, byweekday=FR, wkst=MO, dtstart=s),
    ),
    ("2週ごと", "2026-11-10", lambda s: rrule(WEEKLY, interval=2, wkst=MO, dtstart=s)),
    (
        "every 2w mon thu",
        "2026-11-02",
        lambda s: rrule(WEEKLY, interval=2, byweekday=(MO, TH), wkst=MO, dtstart=s),
    ),
    # 起点が週の途中(水曜)。起点の週の月曜は起点より前なので回にならない。
    (
        "every 2w mon thu",
        "2026-11-04",
        lambda s: rrule(WEEKLY, interval=2, byweekday=(MO, TH), wkst=MO, dtstart=s),
    ),
    # 日曜は週の終わり(週は月曜から)。
    (
        "3週ごと 日 月",
        "2026-01-04",
        lambda s: rrule(WEEKLY, interval=3, byweekday=(SU, MO), wkst=MO, dtstart=s),
    ),
    ("3ヶ月ごと", "2026-08-15", lambda s: rrule(MONTHLY, interval=3, dtstart=s)),
    ("3ヶ月ごと", "2026-05-31", lambda s: rrule(MONTHLY, interval=3, dtstart=s)),
    (
        "every 3m 15",
        "2026-07-01",
        lambda s: rrule(MONTHLY, interval=3, bymonthday=15, dtstart=s),
    ),
    (
        "every 6m last",
        "2026-01-10",
        lambda s: rrule(MONTHLY, interval=6, bymonthday=-1, dtstart=s),
    ),
    (
        "2か月ごと 1日 末日",
        "2026-02-20",
        lambda s: rrule(MONTHLY, interval=2, bymonthday=(1, -1), dtstart=s),
    ),
    ("隔月", "2026-07-10", lambda s: rrule(MONTHLY, interval=2, dtstart=s)),
    ("quarterly", "2026-01-31", lambda s: rrule(MONTHLY, interval=3, dtstart=s)),
    ("四半期ごと", "2026-02-28", lambda s: rrule(MONTHLY, interval=3, dtstart=s)),
    ("every 2y", "2025-06-10", lambda s: rrule(YEARLY, interval=2, dtstart=s)),
    ("1年ごと", "2024-02-29", lambda s: rrule(YEARLY, interval=1, dtstart=s)),
    ("monthly 2nd tue", None, lambda s: rrule(MONTHLY, byweekday=TU(2), dtstart=s)),
    ("毎月 第2火曜", None, lambda s: rrule(MONTHLY, byweekday=TU(2), dtstart=s)),
    ("monthly last fri", None, lambda s: rrule(MONTHLY, byweekday=FR(-1), dtstart=s)),
    ("monthly 5th tue", None, lambda s: rrule(MONTHLY, byweekday=TU(5), dtstart=s)),
    ("毎月 第1 土曜日", None, lambda s: rrule(MONTHLY, byweekday=SA(1), dtstart=s)),
    (
        "monthly 1st weekday",
        None,
        lambda s: rrule(MONTHLY, byweekday=WEEKDAYS, bysetpos=1, dtstart=s),
    ),
    (
        "毎月 最終平日",
        None,
        lambda s: rrule(MONTHLY, byweekday=WEEKDAYS, bysetpos=-1, dtstart=s),
    ),
    (
        "毎月 第3平日",
        None,
        lambda s: rrule(MONTHLY, byweekday=WEEKDAYS, bysetpos=3, dtstart=s),
    ),
    (
        "yearly jun sep dec 15",
        None,
        lambda s: rrule(YEARLY, bymonth=(6, 9, 12), bymonthday=15, dtstart=s),
    ),
    (
        "毎年 6月 9月 12月 15日",
        None,
        lambda s: rrule(YEARLY, bymonth=(6, 9, 12), bymonthday=15, dtstart=s),
    ),
    (
        "毎年 6月 9月 12月",
        None,
        lambda s: rrule(YEARLY, bymonth=(6, 9, 12), bymonthday=1, dtstart=s),
    ),
    (
        "yearly feb 29",
        None,
        lambda s: rrule(YEARLY, bymonth=2, bymonthday=29, dtstart=s),
    ),
    (
        "毎年 9月 末日",
        None,
        lambda s: rrule(YEARLY, bymonth=9, bymonthday=-1, dtstart=s),
    ),
    (
        "yearly mar last fri",
        None,
        lambda s: rrule(YEARLY, bymonth=3, byweekday=FR(-1), dtstart=s),
    ),
    (
        "yearly november 4th thu",
        None,
        lambda s: rrule(YEARLY, bymonth=11, byweekday=TH(4), dtstart=s),
    ),
    # 月ごとに数える(YEARLY の BYSETPOS は年の中で数えるので、月を並べるときは MONTHLY に BYMONTH を足す)。
    (
        "毎年 3月 9月 最終平日",
        None,
        lambda s: rrule(
            MONTHLY, bymonth=(3, 9), byweekday=WEEKDAYS, bysetpos=-1, dtstart=s
        ),
    ),
    (
        "yearly jan jul 2nd mon",
        None,
        lambda s: rrule(MONTHLY, bymonth=(1, 7), byweekday=MO(2), dtstart=s),
    ),
]


def day(s):
    return D.strptime(s, "%Y-%m-%d")


def fmt(d):
    return d.strftime("%Y-%m-%d") if d else "-"


def todays(start):
    d, end, step = D(2026, 1, 1), D(2035, 12, 31), dt.timedelta(days=31)
    out = []
    while d <= end:
        out.append(d)
        d += step
    if start:
        out += [start + dt.timedelta(days=k) for k in (-1, 0, 1, 6, 7, 13, 14, 15)]
    return sorted(set(out))


def main():
    w = sys.stdout.write
    w(
        "# tools/recurrence_golden.py で作った表(python-dateutil の rrule)。手で直さない。\n"
    )
    w("# 決まり\t起点\t今日\t一番新しい回\t一番近い回\n")
    for rule, start, make in CASES:
        s = day(start) if start else None
        r = make(s or FAR)
        for t in todays(s):
            w(
                f"{rule}\t{start or '-'}\t{fmt(t)}\t{fmt(r.before(t, inc=True))}\t{fmt(r.after(t, inc=True))}\n"
            )


if __name__ == "__main__":
    main()
