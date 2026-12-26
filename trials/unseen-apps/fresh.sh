#!/bin/zsh
# fresh.sh <seed-set folder> <fsn|yaak|actual> : ends the test app, puts back the start state, starts it behind other windows, prints its pid
T=/path/to/trial; S=$1; a=$2; H=$T/home/$a
case $a in fsn) A=FSNotes; X=FSNotes; D=co.fluder.FSNotes;; yaak) A=Yaak; X=yaak-app-client; D=app.yaak.desktop;; actual) A=Actual; X=Actual; D=com.actualbudget.actual;; *) exit 2;; esac
L=$H; [ $a = fsn ] && H=$HOME/Library/Caches/quiet-hand-trial/fsn-under-test  # below /private/tmp FSNotes loses every note it has just changed
pkill -9 -f "$T/apps/$a/"; pkill -9 -f "$H/" ; for i in {1..40}; do pgrep -f "$T/apps/$a/" >/dev/null || break; sleep .05; done
defaults delete $D >/dev/null 2>&1; rm -rf "$H" "$L"; mkdir -p $H/Documents "$H/Library/Preferences" "$H/Library/Application Support"
[ $L = $H ] || ln -s $H $L
[ -d $S/seed/$a ] && cp -Rp $S/seed/$a/. $H/
[ -f $S/seed/$a.plist ] && defaults import $D $S/seed/$a.plist
x=(-AppleLanguages '(en)' -ApplePersistenceIgnoreState YES); [ $a = actual ] && x=(--user-data-dir=$H/ud ${=ACTUAL_ARGS})
open -g -n --env HOME=$H --env CFFIXED_USER_HOME=$H --env ACTUAL_DOCUMENT_DIR=$H/Documents --stderr $T/run/$a.err --stdout $T/run/$a.out $T/apps/$a/$A.app --args $x
for i in {1..100}; do p=$(pgrep -f "$T/apps/$a/.*MacOS/$X( |\$)" | head -1); [ -n "$p" ] && [ -n "$($T/win $p | awk '$NF==1')" ] && break; sleep .1; done
sleep 3; echo $p
