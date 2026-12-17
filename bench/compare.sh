#!/bin/sh
# One engine against the same questions and the same load as every other, for one region (docs/benchmark.md, "The
# full measurement"): the sealed questions of that region (answers recorded, counts only), then the load ladder with
# sessions drawn from the region's dev set, in its own scope with the memory cap and the server CPUs of load.py.
#
#   sh bench/compare.sh ENGINE REGION        ENGINE: ortolan, photon, typesense, nominatim, pelias; REGION: de, by
#
# de: Germany (sealed set of 2026-12-08, 5,210 questions; load from the dev set of seed 9).
# by: Bavaria, the same sets cut by Geofabrik's bayern.poly (805 sealed questions, 841 for load), for the engines
# that hold only Bavaria (Nominatim and Pelias did not fit on the disk with Germany).
# Ortolan holds its German shard, Photon its import of the German export, both for either region. Every engine
# runs under the 8 GB cap (Typesense's index of Germany takes 2.6 GB of memory).
# The engine must be ready to start (bench/engines/ for the three others). Results: bench/results/final2/.
set -eu
E=$1; RG=$2
G=${LOAD_ROOT:-./bench-data}
R=$(cd "$(dirname "$0")/.." && pwd)
D=$G/idx-dev2
L=$G/logs/final2
F=$R/bench/results/final2
REC2=$D/rec-final2
mkdir -p $L $F $REC2
cd $R
case $RG in
  de) QSET=bench/queries/sealed/de-view-20261208.json; LSET=bench/queries/de-view-9.json;;
  by) QSET=bench/queries/sealed/by-view-20261208.json; LSET=bench/queries/by-view-9.json;;
  *) echo "region: de or by"; exit 2;;
esac
CAP=8G
J=${JAVA:-java}
JAR=${PHOTON_JAR:-./photon-1.3.0.jar}
export ORTOLAN_DATA=${ORTOLAN_DATA:-$D/final/de.idx} PHOTON_DATA=${PHOTON_DATA:-$G/photon/de-own}
ORTOLAN_BIN=${ORTOLAN_BIN:-$G/load/bin/ortolan-final2}
export LOAD_GENERATOR=$ORTOLAN_BIN
TAG_SUFFIX=${TAG_SUFFIX:-final2}
RES_DIR=${RES_DIR:-$R/bench/results/final2}
F=$RES_DIR
mkdir -p $L $F $REC2
# (ready when a search answers with something: an engine behind the adapter may answer empty while it loads)
wait_up() { for i in $(seq 1 1200); do curl -s -m 2 "http://127.0.0.1:$1$2" | grep -q '"features": *\[ *{' && return 0; sleep 0.5; done; return 1; }

# ---- quality: the engine alone, then its answers recorded under its name and the region
if [ ! -s $F/sealed-$RG-$E.json ]; then
  echo "== $(date -Is) quality $E $RG" >> $L/steps.log
  case $E in
    ortolan) taskset -c 0-7 $ORTOLAN_BIN serve --data $ORTOLAN_DATA --listen 127.0.0.1:8971 --answer-cache-mb 0 2>> $L/serve.log & P=$!; URL=http://127.0.0.1:8971; UP="/api?q=wien";;
    photon) taskset -c 0-7 $J -Xmx4g -jar $JAR serve -data-dir $PHOTON_DATA -listen-port 2471 > $L/photon-$RG.log 2>&1 & P=$!; URL=http://127.0.0.1:2471; UP="/api?q=wien";;
    typesense) taskset -c 0-7 $G/engines/typesense/bin/typesense-server --data-dir=$G/engines/typesense/data --api-key=bench-typesense \
                 --api-address=127.0.0.1 --api-port=8908 --peering-address=127.0.0.1 --peering-port=8909 > $L/$E-serve.log 2>&1 & P=$!;;
    *) taskset -c 0-7 sh bench/engines/${E}_run.sh serve > $L/$E-serve.log 2>&1 & P=$!;;
  esac
  if [ -z "${URL:-}" ]; then
    port=$(python3 -I -c "import sys; sys.path.insert(0, 'bench'); import load; print(load.ENGINES['$E']['port'])")
    python3 -I bench/engines/adapter.py --engine $E --upstream http://127.0.0.1:$port --listen 127.0.0.1:8972 > $L/adapter-$E.log 2>&1 & A=$!
    URL=http://127.0.0.1:8972; UP="/api?q=m%C3%BCnchen"
  fi
  if wait_up ${URL##*:} "$UP"; then
    python3 -I bench/run.py --sealed --set $QSET --engine $E-$RG=$URL --passes 0 --record $REC2 --json $F/sealed-$RG-$E.json > $L/sealed-$RG-$E.txt 2>&1
    # Pelias also by its search endpoint (whole questions parsed by libpostal), as a client asks once a question is complete
    if [ $E = pelias ]; then
      kill $A 2>/dev/null || true; PELIAS_SEARCH=1 python3 -I bench/engines/adapter.py --engine $E --upstream http://127.0.0.1:$port --listen 127.0.0.1:8972 > $L/adapter-$E-search.log 2>&1 & A=$!
      wait_up 8972 "$UP" && python3 -I bench/run.py --sealed --set $QSET --engine $E-search-$RG=$URL --passes 0 --record $REC2 --json $F/sealed-$RG-$E-search.json > $L/sealed-$RG-$E-search.txt 2>&1
    fi
  else
    echo "$E did not come up" >> $L/steps.log
  fi
  if [ -n "${A:-}" ]; then kill $A 2>/dev/null || true; fi
  kill $P 2>/dev/null || true; wait $P 2>/dev/null || true
  case $E in nominatim|pelias) sh bench/engines/${E}_run.sh stop > /dev/null 2>&1 || true;; esac
fi

# ---- load: the ladder from 25 a second until the engine breaks, sessions of the region
TAG=$RG-$TAG_SUFFIX
RATES=25,50,100,200,500,1000,1500,2000,2500,3000
EXTRA=""
if [ "$E" = ortolan ]; then EXTRA="--ortolan $ORTOLAN_BIN --serve-args=--answer-cache-mb=0"; fi
[ -s $R/bench/results/load/$E-$CAP-steps-$TAG.json ] || { echo "== $(date -Is) load $E $RG" >> $L/steps.log; \
  python3 -I bench/load.py --engine $E $EXTRA --cap $CAP --from-set $LSET --phase warm,steps --rates $RATES --tag $TAG > $L/load-$E-$RG.txt 2>&1; }
