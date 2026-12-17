#!/bin/sh
# Builds Typesense's data for Germany: starts the server (pinned to CPUs 16-27, a snapshot every 5 minutes so the
# raft log stays short), loads docs.jsonl.zst (typesense_docs.py), compacts the store, stops the server. Then
# typesense_settle.sh truncates the raft log (3.7 GB after the import, 6 MB after it).
#   bench/engines/typesense_build.sh            (folder: $ENGINES/typesense; stops if less than MIN_FREE_GB free)
set -eu
HERE=$(dirname "$(readlink -f "$0")")
T=${ENGINES:-${LOAD_ROOT:-./bench-data}/engines}/typesense
KEY=bench-typesense
PORT=8908
MIN=${MIN_FREE_GB:-43}
mkdir -p "$T/data"
taskset -c 16-27 "$T/bin/typesense-server" --data-dir="$T/data" --api-key=$KEY --api-address=127.0.0.1 --api-port=$PORT \
    --peering-address=127.0.0.1 --peering-port=$((PORT + 1)) --snapshot-interval-seconds=300 >> "$T/server-build.log" 2>&1 &
S=$!
until curl -s "127.0.0.1:$PORT/health" | grep -q '"ok":true'; do sleep 0.5; done
T0=$(date +%s)
taskset -c 16-27 python3 -I "$HERE/typesense_import.py" --url "http://127.0.0.1:$PORT" --key $KEY --collection de --docs "$T/docs.jsonl.zst" --pid $S &
I=$!
while kill -0 $I 2>/dev/null; do
    free=$(df -BG --output=avail "$T" | tail -1 | tr -dc 0-9)
    echo "$(date +%T) free ${free}G data $(du -s -BM "$T/data" | cut -f1) rss $(grep VmRSS "/proc/$S/status" 2>/dev/null | tr -s ' ' || true)" >> "$T/disk.log"
    if [ "$free" -lt "$MIN" ]; then echo "less than ${MIN}G free: stopping" | tee -a "$T/disk.log"; kill $I 2>/dev/null || true; fi
    sleep 30
done
wait $I
echo "import took $(( $(date +%s) - T0 )) s"
curl -s -X POST -H "X-TYPESENSE-API-KEY: $KEY" "127.0.0.1:$PORT/operations/db/compact"; echo
echo "after import: $(grep -E 'VmRSS|RssAnon' /proc/$S/status | tr -s ' \n' ' ')"
du -sh "$T/data"/*
kill $S 2>/dev/null || true; wait $S 2>/dev/null || true
du -sh "$T/data"
