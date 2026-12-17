#!/bin/sh
# Pelias for Bavaria from the official pelias/* images (pinned by digest below), on the host network (every
# service on 127.0.0.1, ports 8950-8955), in the caller's cgroup (podman --cgroups=disabled), with
# bench/engines/pelias/pelias.json: OpenStreetMap (venues and addresses), the OSM-derived street polylines and Who's
# On First admin areas for Germany (importPlace 85633111); no OpenAddresses, no interpolation, no Geonames.
#   bench/engines/pelias_run.sh prepare     WOF download, placeholder build, polylines extract (into $PEL/data)
#   bench/engines/pelias_run.sh import      Elasticsearch, the index, then WOF, OSM and polylines imported
#   bench/engines/pelias_run.sh serve       Elasticsearch, libpostal, placeholder, pip, api (127.0.0.1:$API_PORT)
#   bench/engines/pelias_run.sh stop        stops and removes every running pelias-* container
# On SIGTERM `import` and `serve` stop their containers (podman stop, 20 s each) before they exit.
# The steps of pelias/docker's `pelias` CLI (cmd/*.sh), run by hand. ES_HEAP: Elasticsearch's heap (default 1g).
# Elasticsearch's disk watermarks are set as free space (42, 41 and 40 GB): the data disk is over 90 % full, which
# its default percentages would refuse, and 40 GB free is this machine's floor.
# PEL: the engine's folder (default ${LOAD_ROOT:-./bench-data}/engines/pelias); OSM: the folder of the PBF.
set -eu
HERE=$(dirname "$(readlink -f "$0")")
E=${ENGINES:-${LOAD_ROOT:-./bench-data}/engines}
PEL=${PEL:-$E/pelias}
OSM=${OSM:-$E/osm/dl}
API_PORT=${API_PORT:-8950}
ES_HEAP=${ES_HEAP:-1g}
I_ES=docker.io/pelias/elasticsearch@sha256:83a14d5c0b966de1aff3b83344b0040030a961abeef19a36c6a82971fe7ab898
I_SCHEMA=docker.io/pelias/schema@sha256:6613fd0a477c821c750e88a37e8123c88ab787fa74f79d2d1f71b228122e8033
I_API=docker.io/pelias/api@sha256:11341d2455b76a0f81ca1a38b3361ba0a2c7f06931745a580c0fa00e6c0a7978
I_PLACEHOLDER=docker.io/pelias/placeholder@sha256:45cf7c03431ed757d22cd25db3979a9a60052d584052463866dea4274889e2f1
I_PIP=docker.io/pelias/pip-service@sha256:0eb65710990705ec2d99ed599867e0db344dfc32e3625ae0f410189c1fa94d44
I_LIBPOSTAL=docker.io/pelias/libpostal-service@sha256:0ea25a07c63ab11723aa0060a5deffc4ec2f5b975c568e803547af74d40bc34b
I_WOF=docker.io/pelias/whosonfirst@sha256:67e0f47adb0bd8b2b25fb84da38f3681eaaf3795e16e99412153fceb79b44f7e
I_OSM=docker.io/pelias/openstreetmap@sha256:6dcf9f882cc14ebb1be277b2ea38cf5301a847158649bbb54e06eae51d06d59b
I_POLY=docker.io/pelias/polylines@sha256:b6cf0f8aa5b5054688bc0b221182beaf6dc374c39eed932896d4f5b63a4631f7
mkdir -p "$PEL/data/openstreetmap" "$PEL/data/elasticsearch" "$PEL/data/whosonfirst" "$PEL/data/placeholder" "$PEL/data/polylines" "$PEL/data/leveldb"
TAG=$$
# crun gives a container's first process every CPU again: the caller's CPUs are set again inside each container
CPUS=$(taskset -cp $$ | sed 's/.*: //')

run() { # name image [podman options --] command...   (the command runs under taskset with the caller's CPUs; --init
         # so that node, which ignores SIGTERM as a container's first process, stops when asked)
    name=$1; image=$2; shift 2
    opts=""
    while [ $# -gt 0 ] && [ "$1" != "--" ]; do opts="$opts $1"; shift; done
    if [ $# -gt 0 ]; then shift; fi
    # shellcheck disable=SC2086
    "$HERE/pod" run --rm --init --name "pelias-$name-$TAG" --userns=keep-id --user "$(id -u):$(id -g)" --network=host --cgroups=disabled \
        -v "$PEL/data:/data" -v "$OSM:/data/openstreetmap:ro" -v "$HERE/pelias/pelias.json:/code/pelias.json:ro" $opts \
        --entrypoint /usr/bin/taskset "$image" -c "$CPUS" "$@"
}

es() {
    "$HERE/pod" run --rm --name "pelias-es-$TAG" --userns=keep-id --user "$(id -u):0" --network=host --cgroups=disabled \
        -e "ES_JAVA_OPTS=-Xms$ES_HEAP -Xmx$ES_HEAP" -e discovery.type=single-node -e bootstrap.memory_lock=false \
        -e network.host=127.0.0.1 -e http.port=8951 -e transport.port=8952 \
        -e cluster.routing.allocation.disk.watermark.low=42gb -e cluster.routing.allocation.disk.watermark.high=41gb \
        -e cluster.routing.allocation.disk.watermark.flood_stage=40gb \
        -v "$PEL/data/elasticsearch:/usr/share/elasticsearch/data" \
        --entrypoint /usr/bin/taskset "$I_ES" -c "$CPUS" /bin/tini -- /usr/local/bin/docker-entrypoint.sh eswrapper &
    until curl -s "127.0.0.1:8951/_cluster/health?wait_for_status=yellow&timeout=5s" | grep -q '"cluster_name":"pelias-dev".*"status":"\(yellow\|green\)"'; do
        kill -0 $! 2>/dev/null || { echo "elasticsearch stopped"; exit 1; }
        sleep 1
    done
}

stop_all() {
    for c in $("$HERE/pod" ps --format '{{.Names}}' | grep -- "-$TAG\$" || true); do "$HERE/pod" stop -t 20 "$c" >/dev/null 2>&1 & done
    wait
}

case "${1:-}" in
stop)
    for c in $("$HERE/pod" ps --format '{{.Names}}' | grep '^pelias-' || true); do "$HERE/pod" stop -t 20 "$c" >/dev/null || true; "$HERE/pod" rm -f "$c" >/dev/null 2>&1 || true; echo "stopped $c"; done
    ;;
prepare)
    date -u +"prepare start %FT%TZ"
    # (Who's On First admin areas of Germany from data.geocode.earth; skipped when already there)
    [ -s "$PEL/data/whosonfirst/sqlite/whosonfirst-data-admin-de-latest.db" ] || run wof-dl "$I_WOF" -- ./bin/download || exit 1
    run ph-extract "$I_PLACEHOLDER" -- ./cmd/extract.sh || exit 1
    run ph-build "$I_PLACEHOLDER" -- ./cmd/build.sh || exit 1
    run poly "$I_POLY" -- bash ./docker_extract.sh || exit 1
    date -u +"prepare end %FT%TZ"
    ;;
import)
    trap 'stop_all; exit 1' TERM INT
    es
    date -u +"import start %FT%TZ"
    run schema "$I_SCHEMA" -- ./bin/create_index || { stop_all; exit 1; }
    run wof "$I_WOF" -- ./bin/start || { stop_all; exit 1; }
    run osm "$I_OSM" -- ./bin/start || { stop_all; exit 1; }
    run poly "$I_POLY" -- ./bin/start || { stop_all; exit 1; }
    curl -s -X POST "127.0.0.1:8951/pelias/_forcemerge?max_num_segments=5" >/dev/null
    curl -s "127.0.0.1:8951/_cat/indices?v"
    date -u +"import end %FT%TZ"
    stop_all
    rm -rf "$PEL/data/leveldb"
    touch "$PEL/data/import-finished"
    ;;
serve)
    [ -f "$PEL/data/import-finished" ] || { echo "no finished import in $PEL/data"; exit 1; }
    trap 'stop_all; exit 0' TERM INT
    es
    run libpostal "$I_LIBPOSTAL" -- /bin/wof-libpostal-server -host 127.0.0.1 -port 8955 &
    run placeholder "$I_PLACEHOLDER" -e PORT=8953 -e HOST=127.0.0.1 -- ./cmd/server.sh &
    run pip "$I_PIP" -e PORT=8954 -e HOST=127.0.0.1 -- ./bin/start &
    run api "$I_API" -e "PORT=$API_PORT" -e HOST=127.0.0.1 -- ./bin/start &
    wait
    ;;
*)
    echo "prepare | import | serve | stop"; exit 2 ;;
esac
