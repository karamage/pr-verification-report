#!/bin/sh
# Wrap the stdout of `rubicon gate <spec> --format json` into a result record
# (results/<source-id>.json) for pr-verification-report.
#
#   rubicon gate spec.md --format json > gate-out.json; code=$?
#   collectors/wrap-rubicon.sh gate "$SHA" "$RUN" "$REVISION" "$code" gate-out.json \
#     > results/gate.json
#
# Run it in the CI job that ran rubicon, with values that job chose. Never
# fill in a SHA or run id afterwards from what the report expects.
# Requires: jq, rubicon on PATH (its --version is recorded as `tool`).
set -eu

if [ "$#" -ne 6 ]; then
  echo "usage: $0 <source-id> <sha> <run> <revision> <exit-code> <rubicon-output.json>" >&2
  exit 2
fi
source_id=$1 sha=$2 run=$3 revision=$4 exit_code=$5 output=$6
case $exit_code in
  ''|*[!0-9]*) echo "exit code must be an integer" >&2; exit 2 ;;
esac
actor=${PVR_ACTOR:-ci}
tool=${PVR_RUBICON_TOOL:-$(rubicon --version)}

# rubicon prints nothing usable on some failures; record an empty payload so
# the report shows the run as broken instead of missing.
if jq -e 'type == "object"' "$output" >/dev/null 2>&1; then
  payload_file=$output
else
  payload_file=$(mktemp)
  trap 'rm -f "$payload_file"' EXIT
  echo '{}' > "$payload_file"
fi

jq -n \
  --arg source "$source_id" --arg sha "$sha" --arg run "$run" \
  --arg revision "$revision" --arg actor "$actor" --arg tool "$tool" \
  --argjson exit_code "$exit_code" --slurpfile payload "$payload_file" \
  '{schema: 1, source: $source, sha: $sha, run: $run, revision: $revision,
    actor: $actor, tool: $tool, exit_code: $exit_code, payload: $payload[0]}'
