# 14 - AI-agent-native language design

Date: 2026-12-30. Method note: WebSearch and WebFetch returned gateway errors this session, so every page below was fetched with curl and read directly. No open-ended web search was possible; coverage is limited to the listed sources.

## 1. Key findings

- **Grammar-constrained decoding is mature and deployed.** XGrammar is described as the default structured-generation backend in vLLM, SGLang, TensorRT-LLM and MLC-LLM. llguidance powers OpenAI Structured Outputs (JSON Schema only) and also accepts Lark-style context-free grammars, regex and JSON Schema subsets.
- **Mask overhead is now small.** Both engines report microsecond-to-low-millisecond per-token cost, so the decoder is rarely the bottleneck. These are vendor claims.
- **Tool calling is the new target.** XGrammar-2 (May 2026) adds "Structural Tag", a JSON protocol for describing tool-call and reasoning-channel formats, exposed through serving-engine APIs.
- **Constraints guarantee syntax, not meaning.** SynCode removes most syntax errors in Python and Go, but type and semantic errors remain. A compile-and-repair loop is still needed.
- **Machine-readable diagnostics already have a good template.** rustc's JSON output carries spans, nested children, a pre-rendered string, and `suggested_replacement` with a `suggestion_applicability` level (for example `MachineApplicable`).
- **Repair loops help, but modestly.** Self-repair studies find gains vary and are bottlenecked by the quality of feedback. RustAssistant reached a peak of about 74% on real Rust compile errors.
- **MCP is a moving target.** The spec page labels revision 2026-07-28 as latest. It removes protocol-level sessions and the initialize handshake and adds `server/discover`. The page also lists a 2026-11-24 entry whose status I did not determine.

## 2. Numbers

| Metric | Value | Source | Date |
|---|---|---|---|
| llguidance mask time | ~50 us CPU per token, 128k tokenizer | llguidance README | undated (UNVERIFIED date) |
| llguidance typical JSON schema | ~1.5 ms full mask; <1% of masks over 1 ms; 0.001% over 10 ms | llguidance README | undated |
| XGrammar vs prior engines | up to 100x speedup; near-zero end-to-end overhead | arXiv 2411.15100 | 2024-11-22 |
| XGrammar-2 vs XGrammar | up to 80x grammar-compile speedup (10 to 500 tools) | MLC blog | 2026-05-04 |
| XGrammar-2 repetition compression | 534 ms to 5.37 ms | MLC blog | 2026-05-04 |
| XGrammar-2 cross-grammar cache | ~50% of structures reused (50-tool JSON Schema) | MLC blog | 2026-05-04 |
| SynCode | 96.07% fewer syntax errors (Python, Go) | arXiv 2403.01632 | 2024-03-03 |
| RustAssistant | ~74% peak fix accuracy | arXiv 2308.05177 | 2023-08-09 |
| JSONSchemaBench | 10K real-world schemas, six frameworks compared | arXiv 2501.10868 | 2025-01-18 |
| XGrammar release | v0.2.9 | GitHub API | 2026-11-09 |
| llguidance release | tag v1.11.0 (release date not retrieved) | GitHub API | UNVERIFIED |

UNVERIFIED (nothing fetched): token counts of syntax styles across languages; per-framework JSONSchemaBench results; the size of self-repair gains; on-device mask overhead; agent accuracy on a brand-new language.

## 3. Implications for Voo

1. **Publish the grammar as an artifact.** Generate a Lark/EBNF file from the single grammar source so llguidance and XGrammar can consume it. Keep it context-free with a simple lexer; avoid context-sensitive tokens (inference, not measured).
2. **Make diagnostics a stable JSON contract from day one.** Stable error codes, byte spans, nested notes, a rendered string, and fixes carrying an applicability level modeled on rustc.
3. **Report all errors in one pass,** deterministically, so each loop iteration gives the model the most feedback.
4. **Keep a fast incremental `voo check --json`** as the core loop primitive.
5. **Treat MCP as a thin adapter.** Wrap check, fmt, run and test in an MCP server, but keep the CLI and JSON as the stable core, since the protocol changed substantially within about eight months.
6. **Ship one canonical formatter** so there is one way to write each construct and less output variance.
7. **Map Voo data and tool types to JSON Schema** so constrained decoders and Structural Tags can use them directly.
8. **Choose syntax by tokenizer measurement,** not intuition: regular structure and common-word keywords are a hypothesis to test.

## 4. Recommendation

Make a rustc-style JSON diagnostic and fix protocol, together with a published context-free grammar, the primary agent interface, and build MCP as a thin layer on top.

**Main tradeoff:** the diagnostic schema becomes a compatibility commitment that is costly to change. Designing for regular, LLM-friendly syntax may also cost some terseness that human users would prefer.

## 5. Open questions

- Does terse or regular syntax actually improve agent accuracy? Voo needs its own tokenizer-level measurement.
- What is the mask overhead on tiny on-device models? All fetched numbers are for server-side inference.
- Can type-aware constraints go beyond context-free grammars without breaking speed?
- How well do models write a brand-new language without fine-tuning? No evidence was retrieved.
- Is MCP 2026-11-24 a release or a draft?
- What are the per-framework JSONSchemaBench coverage and quality results?

## 6. Sources

- https://raw.githubusercontent.com/guidance-ai/llguidance/main/README.md
- https://raw.githubusercontent.com/mlc-ai/xgrammar/main/README.md
- https://blog.mlc.ai/2026/05/04/xgrammar-2-fast-customizable-structured-generation
- https://api.github.com/repos/mlc-ai/xgrammar/releases/latest
- https://api.github.com/repos/guidance-ai/llguidance/tags
- https://arxiv.org/abs/2411.15100
- https://arxiv.org/abs/2501.10868
- https://arxiv.org/abs/2403.01632
- https://arxiv.org/abs/2306.09896
- https://arxiv.org/abs/2308.05177
- https://modelcontextprotocol.io/specification/latest
- https://modelcontextprotocol.io/specification/2026-07-28/changelog
- https://doc.rust-lang.org/rustc/json.html
