//! Cost advisor — encodes the 2026 token-efficiency research (see TOKEN_EFFICIENCY.md) and turns
//! it into concrete suggestions for the registered agents.

use crate::store;
use crate::tokens;

pub fn run() {
    println!("Gladiator cost advisor — token-efficiency levers (2026 data)\n");

    println!("Anthropic price (per 1M tokens):");
    println!("  Haiku 4.5    $1 in  / $5 out    (200K ctx)");
    println!("  Sonnet 4.6   $3 in  / $15 out   (1M ctx)");
    println!("  Opus 4.7     $5 in  / $25 out   (1M ctx; new tokenizer ~+35% tokens)");
    println!("OpenAI Codex: token-based credits since Apr 2026; ~$100-200/dev/mo typical.\n");

    println!("Levers (stack for ~70-95% savings):");
    println!("  1. Prompt caching      -90% on cached input; pays off after 1 read (5m) / 2 (1h)");
    println!("  2. Model routing       -40-70%: route easy tasks to Haiku, reserve Opus for hard turns");
    println!("  3. Batch API           -50% on non-realtime work (reports, classification, scraping)");
    println!("  4. Context compaction  trim conversation history before each call");
    println!("  5. Budget caps + spike alerts   <- Gladiator enforces these\n");

    let agents = store::load_agents();
    if agents.is_empty() {
        println!("(register agents with `gladiator agent add` for per-agent suggestions)");
        return;
    }
    println!("Per-agent suggestions:");
    for a in &agents {
        let b = tokens::check_budget(&a.name);
        let mut tips: Vec<String> = Vec::new();
        if b.over {
            tips.push("OVER budget -> enable prompt caching + route routine calls to Haiku".into());
        }
        let p = a.provider.to_lowercase();
        if p.contains("opus") {
            tips.push("on Opus: confirm each turn needs it; new tokenizer inflates tokens ~35%".into());
        }
        if p.contains("openai") || p.contains("codex") {
            tips.push("Codex bills per-token now; move batchable work to off-peak/batch".into());
        }
        if tips.is_empty() {
            tips.push("within budget -> turn on prompt caching for steady wins".into());
        }
        println!("  {}: {}", a.name, tips.join("; "));
    }
}
