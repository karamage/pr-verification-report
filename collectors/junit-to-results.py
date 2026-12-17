#!/usr/bin/env python3
"""Convert JUnit XML reports into a CI result record for pr-verification-report.

    python3 collectors/junit-to-results.py --source tests \
        --sha "$SHA" --run "$RUN" --revision "$REVISION" --tool csv-regression@1 \
        --check regression=reports/csv-regression.xml \
        > results/tests.json

Each --check maps one check id of the approved list to one or more JUnit files
(repeat the option, or use a glob). Only counts are converted:

    executed  test cases that ran (not skipped)
    failed    test cases with <failure>, i.e. assertion mismatches
    skipped   test cases with <skipped>

A test case with <error> did not reach its assertion, so the check becomes
`error` rather than `fail`. A check whose files are all missing is left out of
the record, which the report shows as "記録に該当する検査がない". Use
--job-status to record a job that was cancelled or timed out.

Failure messages are never copied: they may contain values that were not
cleared for publication. Add `cases` yourself only for public test data.

Uses only the standard library. Run it on reports produced by your own CI.
"""
import argparse
import glob
import json
import sys
import xml.etree.ElementTree as ET


def count(paths):
    executed = failed = skipped = errors = 0
    for path in paths:
        root = ET.parse(path).getroot()
        for case in root.iter("testcase"):
            if case.find("skipped") is not None:
                skipped += 1
                continue
            executed += 1
            if case.find("error") is not None:
                errors += 1
            elif case.find("failure") is not None:
                failed += 1
    return executed, failed, skipped, errors


def main():
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("--source", required=True, help="source id in the approved list")
    p.add_argument("--sha", required=True, help="full SHA of the commit the tests ran on")
    p.add_argument("--run", required=True, help="run id, unique per attempt")
    p.add_argument("--revision", required=True, help="revision of the approved list")
    p.add_argument("--tool", required=True, help="job or tool name with version")
    p.add_argument("--actor", default="ci", choices=["ai", "ci", "human"])
    p.add_argument("--check", action="append", default=[], metavar="ID=GLOB", help="check id and JUnit file(s)")
    p.add_argument(
        "--job-status",
        choices=["completed", "cancelled", "timeout"],
        default="completed",
        help="how the test job ended; anything but completed marks every check",
    )
    args = p.parse_args()

    checks = []
    for spec in args.check:
        check_id, sep, pattern = spec.partition("=")
        if not sep or not check_id or not pattern:
            p.error(f"--check expects ID=GLOB")
        if args.job_status != "completed":
            checks.append({"id": check_id, "status": args.job_status})
            continue
        paths = sorted(glob.glob(pattern))
        if not paths:
            continue
        try:
            executed, failed, skipped, errors = count(paths)
        except ET.ParseError:
            checks.append({"id": check_id, "status": "error"})
            continue
        if errors:
            status = "error"
        elif failed:
            status = "fail"
        else:
            status = "pass"
        checks.append(
            {"id": check_id, "status": status, "executed": executed, "failed": failed, "skipped": skipped}
        )

    record = {
        "schema": 1,
        "source": args.source,
        "sha": args.sha,
        "run": args.run,
        "revision": args.revision,
        "actor": args.actor,
        "tool": args.tool,
        "payload": {"checks": checks},
    }
    json.dump(record, sys.stdout, ensure_ascii=False, indent=2)
    sys.stdout.write("\n")


if __name__ == "__main__":
    main()
