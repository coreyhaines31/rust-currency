#!/bin/sh
# Smoke test for a built currency CLI: tools/smoke.sh ./target/release/currency
set -u
bin=${1:-./target/release/currency}
failures=0

expect() {
    want_status=$1
    want_out=$2
    shift 2
    got_out=$("$bin" "$@" 2>/dev/null)
    got_status=$?
    if [ "$got_status" != "$want_status" ] || { [ -n "$want_out" ] && [ "$got_out" != "$want_out" ]; }; then
        echo "FAIL: currency $*"
        echo "  want status $want_status, output: $want_out"
        echo "  got  status $got_status, output: $got_out"
        failures=$((failures + 1))
    else
        echo "ok: currency $*"
    fi
}

nbsp=$(printf '\302\240')
expect 0 "12.35" round 12.345 USD
expect 0 "12.34" round 12.345 USD --mode half-even
expect 0 "1.234,50${nbsp}€" format 1234.5 EUR --locale de-DE
expect 0 "₹12,34,567.89" format 1234567.89 INR --locale en-IN
expect 0 '{"code":"JPY","numeric":"392","name":"Japanese Yen","minor_units":0,"kind":"circulating"}' info jpy --json
expect 0 "1234" to-minor 12.34 USD
expect 0 "15.00" from-minor 1500 USD
expect 0 "" list
expect 0 "" --help
expect 1 "" info ZZZ
expect 1 "" round 1,000 USD
expect 2 "" bogus
expect 2 "" format 1 USD --locale pt-BR
expect 2 ""

count=$("$bin" list | wc -l | tr -d ' ')
if [ "$count" != "177" ]; then
    echo "FAIL: currency list printed $count lines, want 177"
    failures=$((failures + 1))
fi

if [ "$failures" -ne 0 ]; then
    echo "$failures smoke check(s) failed"
    exit 1
fi
echo "all smoke checks passed"
