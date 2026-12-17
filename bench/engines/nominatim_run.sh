#!/bin/sh
# Nominatim in the mediagis/nominatim:5.3 image, on the host network, in the caller's cgroup (so a systemd scope
# and taskset around this command hold the container's processes too; the CPUs are set again inside the container).
#   taskset -c 16-27 bench/engines/nominatim_run.sh import /osm/bayern-261206.osm.pbf     (the data in $NOM/data)
#   bench/engines/nominatim_run.sh serve                                                   (127.0.0.1:$API_PORT, 8930)
#   bench/engines/nominatim_run.sh stop                    stops and removes every running nominatim-* container
# On SIGTERM `serve` stops cleanly: podman passes the signal on, and the script inside stops gunicorn and Postgres.
# NOM: the engine's folder (default ${LOAD_ROOT:-./bench-data}/engines/nominatim); OSM: the folder mounted at /osm.
# The image is pinned by its digest. An import is stopped when the data disk has less than MIN_FREE_GB (43) free.
set -eu
HERE=$(dirname "$(readlink -f "$0")")
E=${ENGINES:-${LOAD_ROOT:-./bench-data}/engines}
NOM=${NOM:-$E/nominatim}
OSM=${OSM:-$E/osm/dl}
IMAGE=docker.io/mediagis/nominatim@sha256:ebe33d68b77144da943e530fb22d35d49136361d3851de463bb1dce9f08a0ca0
MODE=${1:-}
if [ "$MODE" = stop ]; then
    for c in $("$HERE/pod" ps --format '{{.Names}}' | grep '^nominatim-' || true); do "$HERE/pod" stop -t 30 "$c" >/dev/null || true; "$HERE/pod" rm -f "$c" >/dev/null 2>&1 || true; echo "stopped $c"; done
    exit 0
fi
mkdir -p "$NOM/data"
NAME=nominatim-$MODE-$$
# crun gives the container's first process every CPU again: the caller's CPUs are set again inside
CPUS=$(taskset -cp $$ | sed 's/.*: //')
set -- "$HERE/pod" run --rm --sig-proxy=true --stop-timeout 30 --name "$NAME" --userns=keep-id --network=host --cgroups=disabled \
    -e THREADS -e WORKERS -e API_PORT -e PG_PORT -e NO_WIKI \
    -v "$NOM/data:/data" -v "$OSM:/osm:ro" -v "$HERE/nominatim.sh:/engines/nominatim.sh:ro" \
    --entrypoint /usr/bin/taskset "$IMAGE" -c "$CPUS" /bin/sh /engines/nominatim.sh "$@"
if [ "$MODE" != import ]; then
    exec "$@"
fi
"$@" &
P=$!
MIN=${MIN_FREE_GB:-43}
while kill -0 $P 2>/dev/null; do
    free=$(df -BG --output=avail "$NOM" | tail -1 | tr -dc 0-9)
    echo "$(date +%T) free ${free}G $(du -s -BG "$NOM/data" 2>/dev/null | cut -f1)" >> "$NOM/disk.log"
    if [ "$free" -lt "$MIN" ]; then
        echo "$(date +%T) less than ${MIN}G free: stopping the import" | tee -a "$NOM/disk.log"
        "$HERE/pod" stop -t 30 "$NAME" || true
    fi
    sleep 30
done
wait $P
