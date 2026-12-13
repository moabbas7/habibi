#!/bin/sh
# Research job queue: runs one heavy job at a time. If the safety guard stops a
# job (exit 75), waits for memory/disk to recover and retries it once; a second
# trip on the same job stops the queue so a person can decide.
cd "$(dirname "$0")"
LOG=results/queue.log
mkdir -p results
say() { echo "$(date '+%H:%M:%S') $*" | tee -a "$LOG"; }

wait_ok() {  # until guard reports no problem (max 30 min)
  i=0
  until uv run python -c "import guard,sys; sys.exit(1 if guard.problem() else 0)"; do
    i=$((i+1)); [ $i -gt 180 ] && return 1; sleep 10
  done
}

job() {  # name, command...
  name=$1; shift
  for attempt in 1 2; do
    say "START $name (attempt $attempt)"
    "$@" >> "$LOG" 2>&1
    rc=$?
    if [ $rc -eq 0 ]; then say "DONE $name"; return 0; fi
    if [ $rc -ne 75 ]; then say "STOP: $name failed (exit $rc)"; exit $rc; fi
    say "GUARD TRIPPED $name"
    [ $attempt -eq 2 ] && { say "STOP: guard tripped twice on $name"; exit 75; }
    wait_ok || { say "STOP: limits did not recover"; exit 75; }
  done
}

for j in "$@"; do
  case $j in
    matrix) job matrix uv run python run_matrix.py ;;
    itflex) job itflex sh -c 'uv run python run_matrix.py itflex-native itflex-mixed itflex-romanized' ;;
    lid) job lid uv run python lid_bench.py whisper-base-lid whisper-turbo-lid ;;
    notes-*) m=${j#notes-}; job "$j" uv run python notes_bench.py "$m" ;;
    *) job "$j" sh -c "$j" ;;
  esac
done
say "QUEUE FINISHED: $*"
