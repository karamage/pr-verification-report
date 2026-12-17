#!/usr/bin/env python3
"""Validate the shipped examples against schemas/ (needs the jsonschema package).

The CLI is the authority on input; the schemas are an editor aid. This check
keeps the two from drifting apart on everything the examples exercise.
"""
import glob
import json
import os
import sys

import jsonschema

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def load(path):
    with open(os.path.join(ROOT, path), encoding="utf-8") as f:
        return json.load(f)


def check(schema_name, pattern):
    schema = load(f"schemas/{schema_name}.schema.json")
    jsonschema.Draft7Validator.check_schema(schema)
    files = sorted(glob.glob(os.path.join(ROOT, pattern)))
    if not files:
        sys.exit(f"no files match {pattern}")
    for path in files:
        jsonschema.validate(load(path), schema)
        print(f"ok  {schema_name:8} {os.path.relpath(path, ROOT)}")


check("policy", "examples/*/policy.json")
check("context", "examples/*/*/context.json")
check("result", "examples/*/*/results/*.json")
check("report", "examples/*/*/report.json")
