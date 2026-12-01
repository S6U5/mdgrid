# キーだけで操作しきる(keyboard.*・kanban.move-stay): カンバンの下の帯に札を動かすキーと ? が出る。< で札を動かしても
# 元のレーンに残って次の札を選び、:key_changes で版ごとに変わった既定のキーと、前の版のキーのまま使う書き方を見る。
# 撮る: vhs demos/keyboard.tape → demos/out/demo-keyboard.gif

Output demos/out/demo-keyboard.gif
Set Shell bash
Set FontFamily "BIZ UDGothic"
Set FontSize 15
Set LineHeight 1.2
Set Width 1500
Set Height 860
Set TypingSpeed 60ms
Env LANG "en_US.UTF-8"
Env COLORTERM "truecolor"

Source demos/setup.tape

Hide
Type `cd "$DEMO/examples/tasks" && clear`
Enter
Sleep 300ms
Show

Type "mdgrid ." Sleep 400ms Enter
Sleep 2s

# B でカンバン。下の帯に H/L(札を動かす)・Esc・? が出ている。> で札を右へ動かしても、選ぶ所は元のレーンの次の札。
Type "B" Sleep 2s
Type ">" Sleep 1.5s
Type ">" Sleep 1.5s
Type "u" Sleep 800ms
Type "u" Sleep 1.5s
Escape Sleep 800ms

# :key_changes で既定のキーの変更の一覧。先頭が前の版のキーのまま使う書き方。
Type ":" Sleep 600ms
Type "key_changes" Sleep 600ms
Enter Sleep 2.5s
Type "j" Sleep 600ms
Type "j" Sleep 600ms
Enter Sleep 1s
Type "q" Sleep 800ms
