"""Exercise tool discovery and dispatch through an official MCP client."""
import os
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

from core import Problem
import server

try:
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
    from mcp.server.fastmcp import FastMCP
    from mcp.shared.memory import create_connected_server_and_client_session
except ImportError:
    FastMCP = None


@unittest.skipIf(FastMCP is None, "optional mcp>=1.29,<2 unavailable")
class ServerTests(unittest.IsolatedAsyncioTestCase):
    def setUp(self):
        self.contract = {"plan": "abstraction"}
        self.root, self.editions = Path("sources"), Path("editions")
        with patch("main.frontend") as self.frontend, patch("main.verify") as self.verify:
            self.app = server.build_server(self.contract, self.root, z3=True, rendered_root=self.editions)

    async def test_tools_accept_only_text(self):
        async with create_connected_server_and_client_session(self.app) as client:
            tools = (await client.list_tools()).tools
            self.assertEqual({tool.name for tool in tools},
                             {"ppl_parse", "ppl_format", "ppl_verify", "ppl_trace"})
            for tool in tools:
                self.assertTrue(tool.annotations.readOnlyHint)
                self.assertFalse(tool.annotations.openWorldHint)
                self.assertEqual(list(tool.inputSchema["properties"]), ["source"])
                self.assertEqual(tool.inputSchema["required"], ["source"])
                self.assertFalse(tool.inputSchema["additionalProperties"])
                response = await client.call_tool(tool.name, {"source": "x", "root": "../other"})
                self.assertTrue(response.isError)
            for args in ({}, {"source": 10}, {"source": {"path": "a.ppl"}},
                         {"source": "x", "command": "other"}, {"source": "x", "z3": False},
                         {"source": "λ" * (2**20 + 1)}):
                self.assertTrue((await client.call_tool("ppl_verify", args)).isError)
        self.frontend.assert_not_called()
        self.verify.assert_not_called()

    async def test_dispatch_and_host_configuration(self):
        text = "PPL/1 // λ"
        self.frontend.side_effect = [{"steps": []}, "canonical"]
        self.verify.side_effect = [{"structure": "incomplete", "solver": {"status": "unknown"}},
                                   {"structure": "pass", "trace": {"uses": {"s": ["brief:b.e"]}}}]
        async with create_connected_server_and_client_session(self.app) as client:
            for op, expected in [("parse", {"plan": {"steps": []}}), ("format", {"source": "canonical"})]:
                result = await client.call_tool("ppl_" + op, {"source": text})
                self.assertEqual(result.structuredContent, expected)
                self.frontend.assert_called_with(op, text.encode())
            for name in ("ppl_verify", "ppl_trace"):
                result = await client.call_tool(name, {"source": text})
                self.verify.assert_called_with(text.encode(), self.contract, self.root, z3=True,
                                               rendered_root=self.editions, details=name == "ppl_trace")
                if name == "ppl_verify":
                    self.assertEqual(result.structuredContent["structure"], "incomplete")
                    self.assertEqual(result.structuredContent["solver"]["status"], "unknown")
                else:
                    self.assertEqual(result.structuredContent["trace"]["uses"]["s"], ["brief:b.e"])

    async def test_diagnostics_and_host_failure(self):
        self.verify.side_effect = [Problem("PPL_TERM", "Duplicate"), ValueError("Malformed"),
                                   FileNotFoundError("/private/host/config")]
        async with create_connected_server_and_client_session(self.app) as client:
            for code, state in (("PPL_TERM", "fail"), ("PPL_INPUT", "fail"), ("PPL_HOST", "incomplete")):
                result = await client.call_tool("ppl_verify", {"source": "..."})
                self.assertEqual(result.structuredContent["structure"], state)
                self.assertEqual(result.structuredContent["issues"][0]["code"], code)
                self.assertNotIn("/private/", str(result))

    async def test_stdio_runtime_unavailable(self):
        # The client connects to a real subprocess with no recogniser configured.
        params = StdioServerParameters(
            command=sys.executable, cwd=Path(server.__file__).parent,
            args=["-B", "-c", "from pathlib import Path; from server import serve; serve({}, Path.cwd())"],
            env={"PPL_CLASSPATH": ""})
        async with stdio_client(params) as streams:
            async with ClientSession(*streams) as client:
                await client.initialize()
                for name in ("ppl_parse", "ppl_verify"):
                    response = await client.call_tool(name, {"source": "PPL/1"})
                    self.assertEqual(response.structuredContent["structure"], "incomplete")
                    self.assertEqual(response.structuredContent["issues"][0]["code"], "PPL_RUNTIME")

    @unittest.skipUnless(os.environ.get("PPL_CLASSPATH"), "needs the generated Java classes")
    async def test_stdio_board_to_verified_trace(self):
        root = Path(server.__file__).resolve().parents[2]
        board = root / "examples/ppl/board.ppl"
        params = StdioServerParameters(
            command=sys.executable, cwd=root,
            args=["-B", str(Path(server.__file__).with_name("main.py")), "serve",
                  "--requirements", str(board.with_suffix(".requirements.json"))],
            env={"PPL_CLASSPATH": os.environ["PPL_CLASSPATH"]})
        async with stdio_client(params) as streams:
            async with ClientSession(*streams) as client:
                await client.initialize()
                response = await client.call_tool("ppl_trace", {"source": board.read_text(encoding="utf-8")})
                self.assertFalse(response.isError)
                report = response.structuredContent
                self.assertEqual(report["structure"], "pass", report["issues"])
                self.assertEqual(report["trace"]["anchor_uses"]["answers:board.Test"], ["testAnswer"])
                self.assertEqual(report["reader_learning"], "unmeasured")
