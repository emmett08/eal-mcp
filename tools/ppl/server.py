"""Optional PPL/1 tools for the official Python MCP SDK (mcp>=1.29,<2)."""
from subprocess import SubprocessError
from typing import Any

from core import Problem


def build_server(contract, root, *, z3=False, rendered_root=None):
    try:
        from mcp.server.fastmcp import FastMCP
        from mcp.types import ToolAnnotations
    except ImportError as exc:
        raise Problem("PPL_MCP", "Install 'mcp>=1.29,<2' to serve PPL over stdio") from exc

    from main import frontend, verify

    class SourceServer(FastMCP):
        # FastMCP 1.x can silently discard extra arguments. Reject them before
        # dispatch and advertise the same closed input schema to clients.
        async def list_tools(self):
            tools = await super().list_tools()
            for tool in tools:
                tool.inputSchema["additionalProperties"] = False
            return tools

        async def call_tool(self, name, arguments):
            if set(arguments) != {"source"} or not isinstance(arguments["source"], str):
                raise ValueError("Supply only source, the complete PPL/1 text")
            if len(arguments["source"].encode("utf-8")) > 2**21:
                raise ValueError("PPL source exceeds 2 MiB")
            return await super().call_tool(name, arguments)

    app = SourceServer("PPL/1", log_level="WARNING")
    hints = ToolAnnotations(readOnlyHint=True, destructiveHint=False, openWorldHint=False)

    def run(operation, source):
        raw = source.encode("utf-8")
        try:
            if operation == "parse":
                return {"plan": frontend("parse", raw)}
            if operation == "format":
                return {"source": frontend("format", raw)}
            return verify(raw, contract, root, z3=z3, rendered_root=rendered_root,
                          details=operation == "trace")
        except Problem as exc:
            exhausted = exc.issue["code"] in {"PPL_RUNTIME", "PPL_BUDGET", "PPL_SOLVER", "PPL_DISAGREEMENT"}
            return {"structure": "incomplete" if exhausted else "fail", "issues": [exc.issue]}
        except ValueError as exc:
            return {"structure": "fail", "issues": [{"code": "PPL_INPUT", "message": str(exc)}]}
        except (OSError, SubprocessError):
            return {"structure": "incomplete", "issues": [
                {"code": "PPL_HOST", "message": "Host inputs or verification tools unavailable"}]}

    @app.tool(annotations=hints)
    def ppl_parse(source: str) -> dict[str, Any]:
        """Parse a PPL/1 chapter or manuscript. Chapter steps include source locations."""
        return run("parse", source)

    @app.tool(annotations=hints)
    def ppl_format(source: str) -> dict[str, Any]:
        """Return canonical PPL/1 text without changing any files."""
        return run("format", source)

    @app.tool(annotations=hints)
    def ppl_verify(source: str) -> dict[str, Any]:
        """Check structure against the host's teaching contract. Learning remains unmeasured."""
        return run("verify", source)

    @app.tool(annotations=hints)
    def ppl_trace(source: str) -> dict[str, Any]:
        """Verify and return two-way traces. Manuscripts include synthesised orders."""
        return run("trace", source)

    return app


def serve(contract, root, *, z3=False, rendered_root=None):
    app = build_server(contract, root, z3=z3, rendered_root=rendered_root)
    app.run(transport="stdio")
