#!/bin/bash
set -u
D=$(cd "$(dirname "$0")/.." && pwd)
OUT=$D/bench/out/$1; shift
FLAGS="$1 -d xdebug.output_dir=$OUT/prof"; shift
mkdir -p $OUT/prof
rm -f $OUT/*.log $OUT/*.jsonl $OUT/*.err
cd $D
./temporal server start-dev --headless --port 7477 --http-port 7478 --metrics-port 7479 --log-level error --dynamic-config-value history.timerProcessorMaxTimeShift=\"10ms\" > $OUT/temporal.log 2>&1 &
TP=$!
for i in $(seq 1 100); do nc -z 127.0.0.1 7477 2>/dev/null && break; sleep 0.2; done
PHP_INI_SCAN_DIR=${BENCH_INI_SCAN:-/nonexistent} BENCH_PHP_FLAGS="$FLAGS" BENCH_BUSY_LOG=$OUT/busy.log ./rr serve -c bench/rr.yaml -w $D > $OUT/rr.log 2>&1 &
RP=$!
sleep 3
PHP_INI_SCAN_DIR=/nonexistent php -d opcache.enable_cli=1 bench/client.php "$@" > $OUT/phases.jsonl 2> $OUT/client.err
echo "client exit=$?"
kill $RP; wait $RP 2>/dev/null
kill $TP; wait $TP 2>/dev/null
php bench/busy.php $OUT
