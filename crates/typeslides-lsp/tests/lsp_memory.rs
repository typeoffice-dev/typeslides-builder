//! The language server holds a bounded amount however many edits it builds
//! (`docs/design/agent-authoring.md`, latency budget, memory): after K builds that each
//! follow an edit, the allocations alive are what they were after the first few.

mod lsp_client;

use lsp_client::{Client, quarterly};
use serde_json::json;
use typecore_alloc_count::{Counting, alive};

#[global_allocator]
static ALLOCATOR: Counting = Counting;

const PLAN: &str = "slides/plan.tsx";

#[test]
fn the_allocations_held_stay_level_over_edits_that_each_build() {
    let mut c = Client::start(quarterly(), json!({}));
    c.open(PLAN);
    c.built();
    let mut held = Vec::new();
    for round in 0..24 {
        // Two edits that leave the text as it was, each built.
        for (from, to) in [("\"20cm\"", "\"19cm\""), ("\"19cm\"", "\"20cm\"")] {
            let at = c.text(PLAN).find(from).unwrap();
            c.change(PLAN, at..at + from.len(), to);
            c.built();
        }
        // What the client keeps is the test's, not the server's.
        c.notifications.clear();
        c.notifications.shrink_to_fit();
        let hover = c.request(
            "textDocument/hover",
            json!({ "textDocument": { "uri": lsp_client::uri(PLAN) }, "position": c.at(PLAN, "<SmartArt", 1) }),
        );
        assert!(hover.is_ok());
        held.push((round, alive()));
    }
    // The first rounds fill what is kept (the memo, the build history); after them the count
    // holds level (it held to the allocation in 24 rounds), give or take what a channel or a
    // thread keeps between messages. One build kept beyond the bound adds about 600.
    let settled = held[8].1;
    let worst = held[9..].iter().map(|(_, n)| *n).max().unwrap();
    assert!(
        worst - settled < 64,
        "allocations alive per round: {held:?}"
    );
    c.shutdown();
}
