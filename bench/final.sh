#!/bin/sh
# The full measurement after the fixes of 2026-12-08 (docs/benchmark.md, "The full measurement"): every engine,
# one heavy part at a time, resumable (a part whose result exists is skipped). Results in bench/results/final2/ and
# bench/results/load/ (tag final2), logs in $L. Run under taskset -c 0-27 (four cores stay free).
#
#   sh bench/final.sh
#
# Needs: the binaries in $W/bin (ortolan-final2 and its P7 variants), the shards in $D (built by part 1), Photon's
# databases, and for the other engines what bench/engines/ sets up (their parts are skipped when they are not up).
set -eu
G=${LOAD_ROOT:-./bench-data}
R=$(cd "$(dirname "$0")/.." && pwd)
D=$G/idx-dev2
W=$G/load
L=$G/logs/final2
F=$R/bench/results/final2
LO=$R/bench/results/load
J=${JAVA:-java}
JAR=${PHOTON_JAR:-./photon-1.3.0.jar}
NEW=$W/bin/ortolan-final2
PREV=$W/bin/ortolan-final
SEED=20261208
S=$R/bench/queries/sealed
REC=$W/rec-sealed
REC2=$D/rec-final2
mkdir -p $L $F $REC2
cd $R
step() { echo "== $(date -Is) $*" >> $L/steps.log; }
done_() { [ -s "$1" ]; }
wait_up() { for i in $(seq 1 600); do curl -s -m 2 "http://127.0.0.1:$1/api?q=wien&limit=1" > /dev/null && return 0; sleep 0.5; done; echo "port $1 did not come up" >> $L/steps.log; return 1; }
pid_on() { ss -ltnpH "sport = :$1" 2>/dev/null | grep -o 'pid=[0-9]*' | head -1 | cut -d= -f2 || true; }
stop_on() { p=$(pid_on "$1"); [ -n "$p" ] || return 0; kill "$p" 2>/dev/null || true; for i in $(seq 1 120); do [ -d "/proc/$p" ] || return 0; sleep 0.5; done; kill -9 "$p" 2>/dev/null || true; sleep 1; }

# ---- 1. shards built with the final code: each benchmark country from its own export, and the planet
build_cc() {
  cc=$1; dump=$2; shift 2
  if done_ "$D/final/$cc.idx"; then return 0; fi
  mkdir -p $D/final
  zstd -dc $dump | $NEW build --dump - --out $D/final --threads 8 --stamp 2026-12-08 "$@" >> $L/build.log 2>&1
}
step "shards"
build_cc at ${AT_DUMP:-./photon-dump-austria-1.0-latest.jsonl.zst} --register-at ${BEV_CSV:-./bev/csv}
build_cc de $G/dl/dump-de/photon-dump-germany-1.0-latest.jsonl.zst
build_cc gr $G/dl/dump-gr/photon-dump-greece-1.0-latest.jsonl.zst
build_cc jp $G/dl/dump-jp/photon-dump-japan-1.0-latest.jsonl.zst
if ! done_ $D/world4/world.idx; then
  step "planet build"
  mkdir -p $D/world4
  zstd -dc $G/dl/dump-planet/photon-dump-planet-1.0-latest.jsonl.zst | $NEW build --dump - --register-at ${BEV_CSV:-./bev/csv} --out $D/world4 --world --threads 8 --stamp 2026-12-08 > $L/build-world4.log 2>&1
  du -sb $D/world4 >> $L/build-world4.log
fi
mkdir -p $D/neigh4
for c in at de ch li it si hu sk cz world; do ln -sf $D/world4/$c.idx $D/neigh4/$c.idx; done
if [ "${ONLY:-}" = shards ]; then exit 0; fi

# ---- 2. sealed sets of 2026-12-08 (counts only, never opened): Ortolan alone and on the planet, the last
# measurement's Ortolan and Photon as recorded then, Photon with its synonym file asked again
for cc in at gr jp de; do
  if done_ "$F/sealed-$cc.json"; then continue; fi
  step "quality $cc"
  case $cc in gr) PD=$G/photon/gr;; *) PD=$G/photon/$cc-own;; esac
  $NEW serve --data $D/final/$cc.idx --listen 127.0.0.1:8901 --no-warm --answer-cache-mb 0 2>> $L/serve.log &
  $NEW serve --data $D/world4 --listen 127.0.0.1:8902 --answer-cache-mb 0 2>> $L/serve.log &
  wait_up 8901 && wait_up 8902 || { stop_on 8901; stop_on 8902; continue; }
  # the previous measurement's answers under their names: ortolan (alone, 2e16179), photon (as shipped)
  E="--engine ortolan=http://127.0.0.1:8901 --engine ortolan-planet=http://127.0.0.1:8902 --engine previous=replay:$REC2/prev --engine photon=replay:$REC"
  mkdir -p $REC2/prev
  ln -sf $REC/ortolan-$cc-drawn-$SEED-view.jsonl $REC2/prev/previous-$cc-drawn-$SEED-view.jsonl
  python3 -I bench/run.py --sealed --set $S/$cc-view-$SEED.json $E --passes 0 --record $REC2 --json $F/sealed-$cc.json > $L/sealed-$cc.txt 2>&1
  $J -jar $JAR serve -data-dir $PD -listen-port 2401 -synonym-file $R/bench/kinds/photon-synonyms.json > $L/photon-$cc-syn.log 2>&1 &
  wait_up 2401 && python3 -I bench/run.py --sealed --set $S/$cc-view-$SEED.json --engine ortolan=replay:$REC2 --engine photon-synonyms=http://127.0.0.1:2401 \
    --passes 0 --json $F/sealed-$cc-synonyms.json > $L/sealed-$cc-syn.txt 2>&1
  # speed, memory and typing on the dev set of seed 8, both engines alone on the machine (Photon as shipped)
  stop_on 2401; stop_on 8902
  $J -jar $JAR serve -data-dir $PD -listen-port 2401 > $L/photon-$cc.log 2>&1 &
  if wait_up 2401; then
    python3 -I bench/run.py --set bench/queries/$cc-view-8.json --engine ortolan=http://127.0.0.1:8901 --engine photon=http://127.0.0.1:2401 \
      --pid ortolan=$(pid_on 8901) --pid photon=$(pid_on 2401) --passes 1 --keys --keys-share 0.25 --json $F/dev8-$cc.json > $L/dev8-$cc.txt 2>&1
    if [ -f "bench/queries/$cc-reverse-8.json" ]; then
      python3 -I bench/run.py --reverse --set "bench/queries/$cc-reverse-8.json" \
        --engine ortolan=http://127.0.0.1:8901 --engine photon=http://127.0.0.1:2401 --passes 0 --json "$F/reverse-$cc.json" > "$L/reverse-$cc.txt" 2>&1
    fi
    if [ "$cc" = at ]; then
      python3 -I bench/conformance.py --photon http://127.0.0.1:2401 --ortolan http://127.0.0.1:8901 --json "$F/conformance.json" > "$L/conformance.txt" 2>&1
    fi
  fi
  for p in 2401 8901 8902; do stop_on $p; done
done
if ! done_ $F/sealed-neighbours.json; then
  step "quality neighbours"
  $NEW serve --data $D/neigh4 --listen 127.0.0.1:8905 --answer-cache-mb 0 2>> $L/serve.log &
  $J -jar $JAR serve -data-dir $G/photon/neigh9 -listen-port 2402 > $L/photon-neigh9.log 2>&1 &
  if wait_up 8905 && wait_up 2402; then
    python3 -I bench/run.py --sealed --set $S/at-view-$SEED.json --set $S/de-view-$SEED.json --engine ortolan-neighbours=http://127.0.0.1:8905 \
      --engine photon-neighbours=http://127.0.0.1:2402 --passes 0 --json $F/sealed-neighbours.json > $L/sealed-neighbours.txt 2>&1
  fi
  for p in 2402 8905; do stop_on $p; done
fi

# ---- 3. load, the server alone on the machine (no import, no other server). Ortolan on the planet: the ladder,
# the bursts, a cold start and the update of one shard under the 8 GB cap, the P7 and P9 checks
RATES=500,1000,1500,2000,2500,3000,3500,4000
LB="python3 -I bench/load.py --cap 8G"
NC="--serve-args=--answer-cache-mb=0"
export LOAD_GENERATOR=$NEW
pkill -f 'photon-1.3.0.jar' 2>/dev/null || true; sleep 5
export ORTOLAN_DATA=$D/world4
step "load ortolan"
done_ $LO/ortolan-8G-steps-final2.json || $LB --engine ortolan --ortolan $NEW --session $NC --phase warm,steps --rates $RATES --tag final2 > $L/load-steps.txt 2>&1
CAP=$(python3 -I -c "
import json
print(json.load(open('$LO/ortolan-8G-steps-final2.json')).get('capacity_last_good') or 2500)")
echo "capacity (p99 <= 50 ms, nothing failed or refused): $CAP" >> $L/steps.log
done_ $LO/ortolan-8G-burst-final2.json || $LB --engine ortolan --ortolan $NEW --session $NC --phase warm,burst --burst-rate $((CAP * 2)) --tag final2 > $L/load-burst.txt 2>&1
done_ $LO/ortolan-8G-burst-final2-2000.json || $LB --engine ortolan --ortolan $NEW --session $NC --phase warm,burst --tag final2-2000 > $L/load-burst-2000.txt 2>&1
done_ $LO/ortolan-8G-cold-final2.json || $LB --engine ortolan --ortolan $NEW --session $NC --phase cold --tag final2 > $L/load-cold.txt 2>&1
# the ladder with the cap binding: started on an evicted cache, so the index is charged to the server's scope
done_ $LO/ortolan-8G-steps-final2-capped.json || $LB --engine ortolan --ortolan $NEW --session $NC --phase cold,steps --rates 1000,2000,2500,3000 --tag final2-capped > $L/load-capped.txt 2>&1
done_ $LO/ortolan-8G-update-one-final2.json || (cp $D/world4/de.idx $D/de-world4-copy.idx && UPDATE_COPY=$D/de-world4-copy.idx $LB --engine ortolan --ortolan $NEW --session $NC --phase update-one --tag final2 > $L/load-update-one.txt 2>&1)
step "load P7 and P9 checks"
for v in final2-thin final2-mi final2-pgo; do
  [ -x $W/bin/ortolan-$v ] || continue
  done_ $LO/ortolan-8G-steps-p7-$v.json || $LB --engine ortolan --ortolan $W/bin/ortolan-$v --session $NC --phase warm,steps --rates 1000 --tag p7-$v > $L/load-p7-$v.txt 2>&1
done
done_ $LO/ortolan-8G-steps-p7-final2-fat.json || $LB --engine ortolan --ortolan $NEW --session $NC --phase warm,steps --rates 1000 --tag p7-final2-fat > $L/load-p7-fat.txt 2>&1
done_ $LO/ortolan-8G-steps-p9-cache.json || $LB --engine ortolan --ortolan $NEW --session --popular 1.0 --jitter --phase warm,steps --rates 1000 --tag p9-cache > $L/load-p9-cache.txt 2>&1
done_ $LO/ortolan-8G-steps-p9-nocache.json || $LB --engine ortolan --ortolan $NEW --session --popular 1.0 --jitter $NC --phase warm,steps --rates 1000 --tag p9-nocache > $L/load-p9-nocache.txt 2>&1

# ---- 4. Photon on its planet database under the same load and cap (heap 4 GB of the 8)
step "load photon"
export PHOTON_DATA=$G/photon/planet
done_ $LO/photon-8G-steps-final2.json || $LB --engine photon --phase warm,steps --rates 50,100,200,500,1000,1500,2000 --tag final2 > $L/load-photon-steps.txt 2>&1
done_ $LO/photon-8G-burst-final2.json || $LB --engine photon --phase warm,burst --tag final2 > $L/load-photon-burst.txt 2>&1
done_ $LO/photon-8G-cold-final2.json || $LB --engine photon --phase cold --tag final2 > $L/load-photon-cold.txt 2>&1
done_ $LO/photon-8G-restart-final2.json || $LB --engine photon --phase restart --tag final2 > $L/load-photon-restart.txt 2>&1
step "done"
echo done > $L/final.done
