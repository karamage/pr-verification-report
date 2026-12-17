#!/bin/sh
# Rebuild examples/csv-export from the recorded rubicon outputs in fixtures/
# and the reference collectors. Needs jq and python3; rubicon is not needed.
#
#   scripts/make-examples.sh            # rewrite records and reports
#   cargo test --test examples          # checks the reports are up to date
set -eu
cd "$(dirname "$0")/.."

cargo build --quiet
bin=target/debug/pr-verification-report
ex=examples/csv-export
fx=fixtures/rubicon-0.2.0
export PVR_RUBICON_TOOL="rubicon 0.2.0"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

junit() { # name tests failures skipped
  {
    echo "<testsuite name=\"csv-regression\" tests=\"$2\">"
    i=0
    while [ "$i" -lt "$2" ]; do
      if [ "$i" -lt "$3" ]; then
        echo "  <testcase name=\"case$i\"><failure message=\"assertion failed\"/></testcase>"
      else
        echo "  <testcase name=\"case$i\"/>"
      fi
      i=$((i + 1))
    done
    echo "</testsuite>"
  } > "$tmp/$1.xml"
}

scenario() { # dir sha run rubicon-fixture rubicon-exit junit-name claims
  dir=$ex/$1
  rm -rf "$dir/results"
  mkdir -p "$dir/results"
  cat > "$dir/context.json" <<JSON
{
  "schema": 1,
  "repository": "example/saas",
  "pr": 42,
  "sha": "$2",
  "run": "$3",
  "revision": "csv-v1",
  "ai_claims": $7
}
JSON
  collectors/wrap-rubicon.sh gate "$2" "$3" csv-v1 "$5" "$fx/$4.json" > "$dir/results/gate.json"
  python3 collectors/junit-to-results.py --source tests --sha "$2" --run "$3" \
    --revision csv-v1 --tool csv-regression@1 --check "regression=$tmp/$6.xml" \
    > "$dir/results/tests.json"
  for format in markdown json; do
    ext=md; [ "$format" = json ] && ext=json
    code=0
    "$bin" --policy "$ex/policy.json" --context "$dir/context.json" \
      --results "$dir/results" --format "$format" > "$dir/report.$ext" || code=$?
    echo "$1: $format exit $code"
  done
}

junit failing 12 1
junit passing 12 0

scenario before-fix 89abcdef0123456789abcdef0123456789abcdef 41-3-1 before-fix 1 failing '{"mode": "ran"}'
scenario after-fix 0123456789abcdef0123456789abcdef01234567 42-7-1 after-fix 0 passing '{"mode": "ran", "regression": "not_run"}'
scenario all-pass fedcba9876543210fedcba9876543210fedcba98 43-1-1 all-pass 0 passing '{"mode": "ran", "regression": "not_run"}'
