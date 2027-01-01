"""Bind independently pinned sources to PPL/1 chapters before constructing routes."""
from core import Problem, fingerprint, identifiers, load_json, plan_digest, require, same_keys, semantics, shape
import discovery
import development
import inquiry
import planner
import practice
import progression
import rendered
import routes
import sources


HEADER = {"format", "manuscript", "order", "chapters", "profiles", "skills", "lessons", "routes"}
CHAPTER = {"plan", "requirements", "discovery", "practice", "imports", "preview"}
INCOMPLETE = {"PPL_RUNTIME", "PPL_BUDGET", "PPL_SOLVER", "PPL_DISAGREEMENT"}


def _chapter(name, spec, root, frontend, final_checks, rendered_root, details, *, prior_scans=None):
    require(same_keys(spec, CHAPTER) and identifiers(spec["preview"]), "PPL_CHAPTER",
            f"Invalid chapter declaration for {name}")

    def read(field):
        return discovery.read_pinned(root, spec[field])

    def record(field):
        return load_json(read(field).decode("utf-8"))

    # Discover from the evidence inventory without using the plan or its contract.
    inventory = record("discovery")
    found = discovery.discover(root, inventory, frontend, prior_scans=prior_scans)
    plan = frontend("parse", read("plan"))
    require(plan.get("plan") == name, "PPL_CHAPTER", f"Expected the chapter plan {name}")
    c = record("requirements")
    graph = shape(c, plan)
    audit = discovery.check(found, graph.steps, c)
    if inventory.get("shared_tex"):
        audit["shared_tex"] = inventory["shared_tex"]
    symbols = semantics(c, graph)
    index = sources.documents(root, c["documents"], frontend)
    trace = sources.resolve(graph, symbols, index)
    applications = practice.check(graph.steps, record("practice"), proof_imports=c.get("proof_imports", {}))
    args = final_checks(graph, c)
    result = routes.analyse(*args)
    solver = routes.solve(*args)
    require(solver["status"] in {"sat", "unsat"}, "PPL_SOLVER", f"Unverified routes in {name}")
    require((solver["status"] == "sat") == bool(result["issues"]), "PPL_DISAGREEMENT",
            f"Route analyses disagree in {name}")
    if result["issues"]:
        issue = result["issues"][0]
        raise Problem(issue["code"], f"{name}.{issue['step']} {issue['message']}")
    digest = plan_digest(plan)
    summary = dict(digest=digest, revision=c["revision"], events=len(graph.steps), solver=solver,
                   inventory=audit, practice=applications, expired=result["expired"])
    if c.get("proof_imports"):
        summary["proof_imports"] = c["proof_imports"]
    if details:
        summary["trace"] = trace
    else:
        summary["inventory"]["blocks"] = len(audit["blocks"])
        del summary["inventory"]["locations"]
    if rendered_root is not None:
        try:
            mapping = rendered.check(rendered_root / name, c["editions"], digest, graph.steps)
        except ValueError as exc:
            raise Problem("PPL_RENDERED", f"{name} {exc}") from exc
        if details:
            summary["editions"] = mapping
    # Publish only direct scans, after all the chapter checks have succeeded.
    scanned = {t["file"]["path"]: t["file"]["sha256"] for t in inventory.get("tex", {}).values()}
    return dict(graph=graph, requirements=c, preview=spec["preview"], active=set(result["active"]),
                scanned=scanned,
                by={s["id"]: s for s in graph.steps}, index=index, summary=summary)


def review(book, contract, root, frontend, final_checks, rendered_root, details):
    fields = HEADER | ({"inquiry"} if "inquiry" in book else set())
    if isinstance(contract, dict) and "development" in contract:
        fields = fields | {"development"}
    require(same_keys(contract, fields) and contract["format"] == "PPL-manuscript/1"
            and contract["manuscript"] == book["manuscript"], "PPL_CONTRACT", "Expected PPL-manuscript/1")
    require(fingerprint(contract) == book["contract"], "PPL_DIGEST", "Manuscript requirements changed")
    order = book["chapters"]
    require(order == contract["order"] and same_keys(contract["chapters"], order),
            "PPL_CHAPTER", "Check chapter coverage and order")
    require(0 < len(order) <= 128, "PPL_BUDGET", "Expected at most 128 chapters")
    progression.knowledge(contract, book)
    root = root.resolve(strict=True)
    record = inquiry.load(book, contract, root)
    chapters, total, scans = {}, 0, {}
    for name in order:
        chapter = _chapter(name, contract["chapters"][name], root, frontend, final_checks,
                           rendered_root, details, prior_scans=scans)
        scans[name] = chapter["scanned"]
        chapters[name] = chapter
        total += len(chapter["graph"].steps)
        require(total <= 8192, "PPL_BUDGET", "Manuscript exceeds 8192 events")
    sources.math_references(sources.math_sites(chapters[name]["index"][0], chapters[name]["graph"].steps)
                            for name in order)
    entry, links = progression.dependencies(book, contract, chapters)
    report = dict(manuscript=book["manuscript"], digest=fingerprint(book), contract=book["contract"],
                  chapters={k: v["summary"] for k, v in chapters.items()}, events=total,
                  imports=links, entry=entry, routes={}, issues=[], structure="pass",
                  rendered="mapped" if rendered_root is not None else "unverified",
                  semantic_adequacy="unassessed", reader_learning="unmeasured")
    teaching = []
    if "development" in contract:
        report["development"], teaching = development.bind(root, contract, chapters)
    obligations = inquiry.Inquiry(record, chapters) if record is not None else None
    if obligations is not None:
        report["inquiry"] = dict(obligations.summary, sha256=book["inquiry"])
    for name, route in book["routes"].items():
        known = book["profiles"][route["profile"]]
        try:
            result = progression.schedule(chapters, contract, entry, known, route["style"], planner.solve)
            development.check_order(teaching, result["order"], name)
            if obligations is not None:
                obligations.check_order(result["order"])
                result["capabilities"] = "covered"
            result["length"] = len(result["order"])
            if not details:
                del result["order"]
                del result["instruction"]
            report["routes"][name] = dict(route, **result)
        except Problem as exc:
            state = "incomplete" if exc.issue["code"] in INCOMPLETE else "fail"
            report["issues"].append(dict(exc.issue, route=name))
            report["routes"][name] = dict(route, status=state)
            if report["structure"] != "fail":
                report["structure"] = state
    return report
