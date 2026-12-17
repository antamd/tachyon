#!/bin/sh
# After the import: lets Typesense's raft log be truncated, so its data folder settles. Starts the server, takes
# two snapshots (each truncates the log before the previous one; the copy a snapshot writes goes to a temporary
# folder that is removed), prints the sizes, stops the server.
#   bench/engines/typesense_settle.sh
set -eu
T=${ENGINES:-${LOAD_ROOT:-./bench-data}/engines}/typesense
KEY=bench-typesense
PORT=8908
taskset -c 16-27 "$T/bin/typesense-server" --data-dir="$T/data" --api-key=$KEY --api-address=127.0.0.1 --api-port=$PORT \
    --peering-address=127.0.0.1 --peering-port=$((PORT + 1)) >> "$T/server-build.log" 2>&1 &
S=$!
T0=$(date +%s)
until curl -s "127.0.0.1:$PORT/health" | grep -q '"ok":true'; do sleep 1; done
echo "ready after $(( $(date +%s) - T0 )) s, rss $(grep VmRSS /proc/$S/status | tr -s ' ')"
du -sh "$T/data/db" "$T/data/state/log" "$T/data/state/snapshot"
for i in 1 2; do
    rm -rf "$T/snap-tmp"
    curl -s -X POST -H "X-TYPESENSE-API-KEY: $KEY" "127.0.0.1:$PORT/operations/snapshot?snapshot_path=$T/snap-tmp"; echo
    sleep 5
done
rm -rf "$T/snap-tmp"
curl -s -H "X-TYPESENSE-API-KEY: $KEY" "127.0.0.1:$PORT/collections/de" | head -c 300; echo
du -sh "$T/data/db" "$T/data/state/log" "$T/data/state/snapshot" "$T/data"
kill $S 2>/dev/null || true; wait $S 2>/dev/null || true
