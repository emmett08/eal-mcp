"""PPL/1 file and process boundary. Run with sh tools/ppl.sh."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys

from core import Problem, fingerprint, load_json, plan_digest, require, semantics, shape
import rendered
import routes
import sources


def frontend(operation, raw):
    """Call the pinned recognisers with exactly one bounded UTF-8 input."""
    require(len(raw) <= 2**21, "PPL_BUDGET", "Source exceeds 2 MiB")
    cp = os.environ.get("PPL_CLASSPATH")
    require(cp, "PPL_RUNTIME", "Use tools/ppl.sh to build the recognisers")
    try:
        proc = subprocess.run(["java", "-Xmx256m", "-cp", cp, "PPLFrontend", operation],
                              input=raw, capture_output=True, timeout=20)
    except (OSError, subprocess.TimeoutExpired) as exc:
        raise Problem("PPL_RUNTIME", "Recogniser unavailable or timed out") from exc
    if proc.returncode:
        reason = proc.stderr.decode("utf-8", errors="replace").strip()[:512]
        raise Problem("PPL_SYNTAX" if proc.returncode == 2 else "PPL_RUNTIME", reason)
    result = proc.stdout.decode("utf-8")
    return result if operation == "format" else load_json(result)


def final_checks(graph, contract):
    """The reader must still have every final disposition and assessment."""
    steps, imports, optional, shortcuts = graph.args()
    due = set(contract["questions"].values()) | {o["transfer"] for o in contract["outcomes"]}
    last = dict(steps[-1], needs=sorted(set(steps[-1]["needs"]) | due))
    return steps[:-1] + [last], imports, optional, shortcuts


def verify(source, contract, root, *, z3=False, rendered_root=None, details=False, smt_path=None):
    report = dict(structure="fail", issues=[], semantic_adequacy="unassessed",
                  reader_learning="unmeasured", rendered="unverified",
                  solver={"status": "not_requested"})
    try:
        plan = frontend("parse", source)
        if "manuscript" in plan:
            from manuscript import review
            require(smt_path is None, "PPL_INPUT", "Use --smt on an individual chapter")
            return review(plan, contract, root, frontend, final_checks, rendered_root, details)
        graph = shape(contract, plan)
        digest = plan_digest(plan)
        report.update(plan=plan["plan"], digest=digest, contract=plan["contract"],
                      revision=contract["revision"], events=len(graph.steps), units=plan["units"])
        symbols = semantics(contract, graph)
        indexed = sources.documents(root, contract["documents"], frontend)
        trace = sources.resolve(graph, symbols, indexed)
        sites = sources.math_sites(indexed[0], graph.steps)
        if sources.math_references([sites], chapter_only=True):
            report["math_providers"] = "requires manuscript check"
        report.update(sites=len(trace["sources"]), symbols=symbols)
        if contract.get("proof_imports"):
            report["proof_providers"] = "requires manuscript check"
        if details:
            report["trace"] = trace
        args = final_checks(graph, contract)
        result = routes.analyse(*args)
        report["expired"] = result["expired"]
        if details:
            report["active"] = result["active"]
        by = {s["id"]: s for s in graph.steps}
        for issue in result["issues"]:
            event = by[issue["step"]]
            report["issues"].append(dict(issue, line=event["line"], column=event["column"]))
        if smt_path is not None:
            with smt_path.open("x", encoding="utf-8") as stream:
                stream.write(routes.smt(*args))
        if z3:
            solver = routes.solve(*args)
            report["solver"] = solver
            status = solver["status"]
            if status in {"unknown", "unavailable"}:
                raise Problem("PPL_SOLVER", "Z3 supplied no verified result")
            require((status == "sat") == bool(result["issues"]) and status in {"sat", "unsat"},
                    "PPL_DISAGREEMENT", "The route analyses disagree")
        if rendered_root is not None:
            try:
                mapping = rendered.check(rendered_root, contract["editions"], digest, graph.steps)
            except ValueError as exc:
                report["rendered"] = "fail"
                raise Problem("PPL_RENDERED", str(exc)) from exc
            report["rendered"] = "mapped"
            if details:
                report["editions"] = mapping
        if not report["issues"]:
            report["structure"] = "pass"
    except Problem as exc:
        if exc.issue["code"] in {"PPL_RUNTIME", "PPL_SOLVER", "PPL_BUDGET", "PPL_DISAGREEMENT"} and not report["issues"]:
            report["structure"] = "incomplete"
        report["issues"].append(exc.issue)
    except OSError:
        if not report["issues"]:
            report["structure"] = "incomplete"
        report["issues"].append({"code": "PPL_RUNTIME", "message": "Cannot read host inputs or create output"})
    except (ValueError, RuntimeError, OverflowError) as exc:
        report["issues"].append({"code": "PPL_INPUT", "message": str(exc)[:512]})
    return report


def main():
    parser = argparse.ArgumentParser(description="PPL/1 teaching plans")
    modes = parser.add_subparsers(dest="mode", required=True)
    for name in ("parse", "format", "digest", "check", "serve", "discover", "outlines", "synthesise"):
        sub = modes.add_parser(name)
        if name != "serve":
            sub.add_argument("file", type=Path)
        if name == "discover":
            sub.add_argument("--root", type=Path, default=Path.cwd())
        if name in ("check", "serve", "synthesise"):
            sub.add_argument("--requirements", required=True, type=Path)
            sub.add_argument("--root", type=Path, default=Path.cwd())
            sub.add_argument("--z3", action="store_true")
            sub.add_argument("--rendered", type=Path)
        if name == "check":
            sub.add_argument("--details", action="store_true")
            sub.add_argument("--smt", type=Path, help="write the counterexample query to a new file")
    args = parser.parse_args()
    if args.mode == "outlines":
        import outlines
        report = outlines.scan(args.file, frontend)
        print(json.dumps(report, ensure_ascii=False, indent=2))
        return 0 if report["structure"] == "pass" else 1
    if args.mode != "serve":
        raw = sources.read(args.file)
        if args.mode == "discover":
            import discovery
            report = discovery.discover(args.root, load_json(raw.decode("utf-8")), frontend)
            print(json.dumps(report, ensure_ascii=False, indent=2))
            return 0
        if args.mode == "digest":
            print(fingerprint(load_json(raw.decode("utf-8"))))
            return 0
        if args.mode == "format":
            sys.stdout.write(frontend("format", raw))
            return 0
        if args.mode == "parse":
            print(json.dumps(frontend("parse", raw), ensure_ascii=False, indent=2))
            return 0
    contract = load_json(sources.read(args.requirements).decode("utf-8"))
    if args.mode == "synthesise":
        require(isinstance(contract, dict) and contract.get("format") == "PPL-manuscript/1",
                "PPL_INPUT", "Synthesis requires a manuscript inventory")
        args.details, args.smt = True, None
    if args.mode == "serve":
        from server import serve
        serve(contract, args.root, z3=args.z3, rendered_root=args.rendered)
        return 0
    report = verify(raw, contract, args.root, z3=args.z3, rendered_root=args.rendered,
                    details=args.details, smt_path=args.smt)
    print(json.dumps(report, ensure_ascii=False, indent=2))
    if any(i["code"] in {"PPL_SYNTAX", "PPL_INPUT"} for i in report["issues"]):
        return 2
    return {"pass": 0, "fail": 1, "incomplete": 3}[report["structure"]]


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (ValueError, OSError, RuntimeError, OverflowError) as exc:
        issue = exc.issue if isinstance(exc, Problem) else {"code": "PPL_INPUT", "message": str(exc)[:512]}
        print(json.dumps({"issues": [issue]}), file=sys.stderr)
        sys.exit(3 if issue["code"] in {"PPL_MCP", "PPL_RUNTIME", "PPL_BUDGET"} else 2)
