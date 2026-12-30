# EAL/4 in Rust

EAL turns an engineering argument into an executable evidence programme. The
source names the claim, the observations it needs and the conditions under which
those observations support it. An operator-owned TOML manifest connects that
programme to commands, MCP tools, HTTP services or retained measurements.

Start with the **[documentation](docs/index.md)**. It follows one argument from
installation and collection through assessment, inspection and later reuse.
The [first-run guide](docs/getting-started.md) executes a complete synthetic
example. The [EngArg guide](https://github.com/emmett08/engarg/blob/main/docs/index.md)
covers model-assisted authoring and generating missing tool implementations.

The standalone [PPL/1 guide](docs/ppl.md) shows how to check teaching plans,
from a first engineering question through proof, application and transfer.
[Manuscript checks](docs/ppl-manuscript.md) resolve cross-chapter
prerequisites and synthesise routes for different reader profiles.

For incident analysis, the [discovery guide](docs/root-cause-discovery.md)
and [runnable case](examples/executable/root-cause/) show how to test a rival
explanation, identify missing upstream evidence and assess a repair separately.
[Revision advice](docs/revision-advice.md) identifies routes that can support a
claim even when an observation contradicts a required condition.

For local adapter inference, [the optional model host](docs/local-model-host.md)
loads a verified Qwen model and the original tool-use LoRA weights, then proposes
calls to the native MCP server.

```sh
eal-host run case.eal --tools tools.toml --workspace run
```

This command calls `eal_execute` through MCP and retains both collection and
assessment. A completed operation can report a supported, unsupported or contested
claim. The result preserves that distinction and the evidence needed to explain it.

The workspace uses Rust 1.90.0 and edition 2024. Build and contributor checks are
in [development](docs/development.md). The repository uses GPLv3. Required
attribution is in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
