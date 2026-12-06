"""Compile a finite journal's row identifiers into ordinary EAL/4 bindings."""

import argparse
import json
import re
from pathlib import Path

import record_json


def string(value):
    return json.dumps(value, ensure_ascii=True, separators=(",", ":"))


def compile_case(policy_record, journal_record):
    policy = policy_record["value"].get("scope")
    if (
        not isinstance(policy, dict)
        or set(policy) != {"mode", "trace", "route", "change_s", "cutoff_s"}
        or any(
            not isinstance(policy[k], str)
            or not 1 <= len(policy[k].encode("utf-8")) <= 96
            for k in ("mode", "trace", "route")
        )
        or any(type(policy[k]) is not int for k in ("change_s", "cutoff_s"))
    ):
        raise ValueError(
            "scope requires mode, trace, route and integer change_s/cutoff_s"
        )
    scope_statement = string(policy)
    if len(scope_statement.encode("utf-8")) > 4096:
        raise ValueError("scope statement exceeds the registered projection's 4096-byte limit")
    if type(journal_record["value"].get("complete_through_s")) is not int:
        raise ValueError("journal requires integer complete_through_s")
    rows = journal_record["value"]["attempts"]
    if not isinstance(rows, list) or len(rows) > 8:
        raise ValueError("supply a finite journal of up to 8 paired attempts")
    for row in rows:
        if (
            not isinstance(row, dict)
            or any(
                not isinstance(row.get(k), str) or not row[k]
                for k in ("id", "reply_to", "mode", "route", "requested_trace")
            )
            or any(
                type(row.get(k)) is not int
                for k in ("request_s", "reply_s", "http_status")
            )
            or "returned_trace" not in row
            or not (
                row["returned_trace"] is None or isinstance(row["returned_trace"], str)
            )
        ):
            raise ValueError("incomplete or incorrectly typed paired attempt")
    ids = [row["id"] for row in rows]
    if any(
        not isinstance(i, str) or not re.fullmatch(r"[A-Za-z0-9_]{1,40}", i)
        for i in ids
    ) or len(set(ids)) != len(ids):
        raise ValueError(
            "each attempt needs a distinct 1–40 character ASCII alphanumeric/underscore ID"
        )
    base = Path(__file__).with_name("policy.eal").read_text()
    parts = [
        base,
        f"""
evidence selected_scope {{
  kind calculation
  environment replay
  max_age 86400
  input {string({"expected": policy, "actual": None, "rows": None})}
  bind "/actual" from policy "/scope"
  bind "/rows" from journal "/attempts"
  derive object("agrees", equal(actual, expected) and count(rows) == {len(ids)})
  require agrees
}}
claim scope_known {{
  environment replay
  statement {string(scope_statement)}
}}
argument verify_scope = [evidence policy, journal, same_window, selected_scope] via checked => scope_known
""",
    ]
    for index, id_ in enumerate(ids):
        parts.append(f"""
evidence row_{id_} {{
  kind observation
  environment replay
  max_age 86400
  input {{"record":null}}
  bind "/record" from journal "/attempts/{index}"
  derive record
  require id == {string(id_)} and reply_to == id
  require equal(request_s % 1, 0) and equal(reply_s % 1, 0)
  require request_s >= 0 and reply_s >= request_s
  require mode > "" and route > "" and requested_trace > ""
  require equal(http_status % 1, 0) and http_status >= 100 and http_status <= 599
  require not equal(returned_trace, "")
}}
claim attempt_{id_} {{
  environment replay
  statement "The identified request and its own reply qualify."
}}
apply check_{id_} = classify(row=row_{id_}, policy_source=policy, env=replay, rule=checked, admitted=scope_known, witness=attempt_{id_})
argument close_{id_} = [premises attempt_{id_}, journal_checked] via checked => close_check
""")
    conditions = [f"check_{i}.comparison" for i in ids]
    evidence = ", ".join([*(f"row_{i}" for i in ids), *conditions])
    aux = f"evidence {evidence}, " if evidence else ""
    bindings = "\n".join(
        f'  bind "/v{n}" from {name} "/eligible"' for n, name in enumerate(conditions)
    )
    flags = {f"v{n}": None for n in range(len(ids))}
    if not ids:
        # Even an empty finite journal is a retained observation with a measurement time.
        flags["through"] = None
        bindings = '  bind "/through" from journal "/complete_through_s"'
    any_match = " or ".join(f"v{n}" for n in range(len(ids))) or "false"
    parts.append(f"""
claim journal_checked {{
  environment replay
  statement "All listed pairs and comparisons were admitted for the stated coverage."
}}
argument validate_rows = [{aux}premises scope_known] via checked => journal_checked
evidence no_match {{
  kind calculation
  environment replay
  max_age 86400
  input {string(flags)}
{bindings}
  derive object("found", {any_match})
  require found == false
}}
argument reject_all = [evidence no_match, premises journal_checked] via checked => keep_open
""")
    return "".join(parts)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--policy", type=Path, required=True)
    parser.add_argument("--journal", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    try:
        source = compile_case(
            record_json.loads(args.policy.read_text()),
            record_json.loads(args.journal.read_text()),
        )
    except (KeyError, TypeError, ValueError) as error:
        parser.error(str(error))
    with args.output.open("x") as output:
        output.write(source)
