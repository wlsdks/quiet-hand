#!/bin/zsh
# fresh.sh <netnewswire|superproductivity|kanri|sqlitebrowser>
# Ends the test copy, restores its start state in run/<app>, starts it behind the other windows,
# waits until its window has been there for a while, and prints only its pid.
N=${0:A:h}; APP=$1; H=$N/run/$APP; X=()
case $APP in
  netnewswire)       A=$N/apps/netnewswire/NetNewsWire.app;;
  superproductivity) A="$N/apps/superproductivity/Super Productivity.app"; X=(--disable-backgrounding-occluded-windows --disable-renderer-backgrounding);;
  kanri)             A=$N/apps/kanri/kanri.app;;
  sqlitebrowser)     A="$N/apps/sqlitebrowser/DB Browser for SQLite.app"; X=($H/Documents/bike-workshop.db);;
  *) print -u2 "usage: fresh.sh netnewswire|superproductivity|kanri|sqlitebrowser"; exit 2;;
esac
pkill -9 -f "^$A/Contents/"
for i in {1..50}; do pgrep -f "^$A/Contents/" >/dev/null || break; sleep .1; done
rm -rf $H; mkdir -p $N/run; cp -Rp $N/seed/$APP $H || exit 1
PERSON=$($N/bin/w person $N/apps/)          # who is in front, now that the old copy is gone; never a test copy
open -g -n --env KEEP_DRAWING=1 --env DYLD_INSERT_LIBRARIES=$N/bin/shim.dylib --env HOME=$H --env CFFIXED_USER_HOME=$H \
     "$A" --args "${X[@]}" >&2 || exit 1
for i in {1..80}; do P=$(pgrep -f "^$A/Contents/MacOS/" | head -1); [[ -n $P ]] && break; sleep .1; done
[[ -n $P ]] || { print -u2 "fresh.sh: $APP did not start"; exit 1; }
$N/bin/w keep ${PERSON:-0} $N/apps/ $P 2.5 20 >&2 || { print -u2 "fresh.sh: no window of $APP"; exit 1; }
print $P
