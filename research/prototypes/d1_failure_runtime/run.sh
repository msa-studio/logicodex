#!/usr/bin/env bash
# Research-only D1 follow-up regression: hosted Linux x86_64 index failure must
# exit 70 even when stderr is closed or is a pipe whose reader has gone away
# (no SIGPIPE termination). Usage: run.sh [path/to/logicodex]
set -u
[ "$(uname -s)-$(uname -m)" = "Linux-x86_64" ] || { echo "SKIP: needs Linux x86_64"; exit 0; }
here=$(cd "$(dirname "$0")" && pwd)
B=${1:-$here/../../../target/debug/logicodex}
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
"$B" compile "$here/fixtures/hosted_out_of_range.ldx" -o "$T/oob" || { echo "FAIL: compile"; exit 1; }
fail=0
check() { # name expected actual
  if [ "$3" = "$2" ]; then echo "PASS $1 exit=$3"; else echo "FAIL $1 exit=$3 want=$2"; fail=1; fi
}
"$T/oob" 2>"$T/err"; check stderr-file 70 $?
[ "$(cat "$T/err")" = "logicodex-rt:1001" ] || { echo "FAIL stderr record"; fail=1; }
"$T/oob" 2>&-; check stderr-closed 70 $?
# Pipe with no reader: open the read end, close it, then run with the write end as stderr.
mkfifo "$T/p"
( exec 3<"$T/p"; exec 3<&- ) &
exec 4>"$T/p"; wait
"$T/oob" 2>&4; rc=$?; exec 4>&-
check stderr-broken-fifo 70 $rc
# Broken anonymous pipe: the reader exits at once; the writer starts after it is gone.
rc=$(bash -c 'bash -c '"'"'sleep 0.3; "$0" 2>&1 >/dev/null; echo $? >&3'"'"' "$0" | true' "$T/oob" 3>&1)
check stderr-broken-pipe 70 "$rc"
# D8 owned text: capacity overflow exits 70 with record 1002 under the same stderr conditions.
"$B" compile "$here/fixtures/hosted_text_capacity_exceeded.ldx" -o "$T/txt" || { echo "FAIL: compile text"; exit 1; }
"$T/txt" 2>"$T/err"; check text-stderr-file 70 $?
[ "$(cat "$T/err")" = "logicodex-rt:1002" ] || { echo "FAIL text stderr record"; fail=1; }
"$T/txt" 2>&-; check text-stderr-closed 70 $?
( exec 3<"$T/p"; exec 3<&- ) &
exec 4>"$T/p"; wait
"$T/txt" 2>&4; rc=$?; exec 4>&-
check text-stderr-broken-fifo 70 $rc
rc=$(bash -c 'bash -c '"'"'sleep 0.3; "$0" 2>&1 >/dev/null; echo $? >&3'"'"' "$0" | true' "$T/txt" 3>&1)
check text-stderr-broken-pipe 70 "$rc"
# Stage B PR-07 text failures: runtime ids 1003..1005 under the same stderr conditions.
for pair in text_range:1003 text_scalar_boundary:1004 text_invalid_byte:1005; do
  name=${pair%%:*}; id=${pair##*:}
  "$B" compile "$here/fixtures/hosted_$name.ldx" -o "$T/$name" || { echo "FAIL: compile $name"; exit 1; }
  "$T/$name" 2>"$T/err"; check $name-stderr-file 70 $?
  [ "$(cat "$T/err")" = "logicodex-rt:$id" ] || { echo "FAIL $name stderr record"; fail=1; }
  "$T/$name" 2>&-; check $name-stderr-closed 70 $?
  ( exec 3<"$T/p"; exec 3<&- ) &
  exec 4>"$T/p"; wait
  "$T/$name" 2>&4; rc=$?; exec 4>&-
  check $name-stderr-broken-fifo 70 $rc
  rc=$(bash -c 'bash -c '"'"'sleep 0.3; "$0" 2>&1 >/dev/null; echo $? >&3'"'"' "$0" | true' "$T/$name" 3>&1)
  check $name-stderr-broken-pipe 70 "$rc"
done
exit $fail
