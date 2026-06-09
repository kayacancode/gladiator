# Token cost-efficiency — research notes (2026)

Background research for Gladiator's cost advisor and for fixing daily token burn.
Sources at the bottom.

## Anthropic — Claude models, prices, limits

| Model | Input /1M | Output /1M | Context | Notes |
|---|---|---|---|---|
| Haiku 4.5 | $1 | $5 | 200K | fastest/cheapest |
| Sonnet 4.6 | $3 | $15 | 1M | balanced; 1M ctx at flat rate |
| Opus 4.7 | $5 | $25 | 1M | most capable; **new tokenizer can emit ~35% more tokens** for the same text, so effective cost/request can rise ~35% even though per-token price is unchanged |

- **Prompt caching:** cache reads = 0.1× input (−90%); 5-min cache writes = 1.25×, 1-hr writes = 2×.
  Break-even: pays off after **1 cache read** (5-min) or **2 reads** (1-hr). Real-world hit rates
  cluster 50–80%; up to 74–84% on stable agent workloads once dynamic content is moved out of the
  cacheable prefix.
- **Batch API:** 50% cheaper, all models. For non-realtime work.
- These discounts **stack** (caching × batch × etc.).

## OpenAI — Codex plans, limits

- **As of Apr 2, 2026**, Codex bills by **API token usage** (input / cached input / output), not
  per-message. Credits are still the purchased unit; usage is credits-per-million-tokens.
- A typical GPT-5.5 Codex task ≈ **5–45 credits**; **fast mode** burns faster.
- Available across Free, Go, Plus, Pro, Business ($30/user/mo, Codex included), Edu, Enterprise.
- Usage counts toward an **agentic usage limit** shared with ChatGPT-for-Excel / Workspace Agents.
- Typical spend ≈ **$100–200/developer/month**, high variance by model + concurrency + fast mode.

## The five levers (stack for ~70–95% savings)

1. **Prompt caching** — cache stable context (system prompts, tool defs, docs). −90% on cached input.
2. **Model routing** — classify task difficulty; send easy work to **Haiku ($1)**, reserve
   **Opus ($5)** for turns where quality changes the outcome. Saves 40–70% (60–80% reported on
   well-suited tasks).
3. **Batch API** — 50% off non-realtime work: reports, classification, scraping, moderation.
4. **Context compaction** — trim/prune conversation history before each call (verbatim deletion of
   redundant turns). 40–60% when combined with caching.
5. **Budget caps + spike alerts** — cap per-agent daily spend, alert on sudden spikes. **This is
   what Gladiator enforces.**

## How this maps to common agent problems
- **Daily token burn** → caps + spike alerts (Gladiator) + routing routine cron work to
  Haiku + caching the stable parts of each agent's prompt.
- **Cron morning reports** → batch-eligible (50% off), and a prime caching target (same prefix daily).
- **Opus on everything** → likely overkill + the +35% tokenizer tax; route down where quality allows.

## Sources
- [Anthropic API pricing 2026 — Finout](https://www.finout.io/blog/anthropic-api-pricing)
- [Prompt caching — Claude API Docs](https://platform.claude.com/docs/en/build-with-claude/prompt-caching)
- [Pricing — Claude API Docs](https://platform.claude.com/docs/en/about-claude/pricing)
- [Claude API cache pricing — TokenMix](https://tokenmix.ai/blog/claude-api-cache-pricing)
- [Opus 4.7 pricing / tokenizer note — Finout](https://www.finout.io/blog/claude-opus-4.7-pricing-the-real-cost-story-behind-the-unchanged-price-tag)
- [Codex rate card — OpenAI Help](https://help.openai.com/en/articles/20001106-codex-rate-card)
- [Codex pricing — OpenAI Developers](https://developers.openai.com/codex/pricing)
- [Codex pricing 2026 — Verdent](https://www.verdent.ai/guides/codex-pricing-2026)
- [LLM cost optimization: 5 levers — Morph](https://www.morphllm.com/llm-cost-optimization)
- [Multi-model routing — MindStudio](https://www.mindstudio.ai/blog/ai-agent-token-cost-optimization-multi-model-routing)
