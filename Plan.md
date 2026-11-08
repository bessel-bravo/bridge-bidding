# Project context: bridge bidding-system library (Rust)

Background and decisions from the planning phase. Read this before making architectural choices. Facts about external crates were checked against their source on 2026-11-05 (contract-bridge 0.1.4, pons 0.11.0).

## 1. What we're building

Three sentences from the design doc:

- A better way to store my bidding system than a very long Google Doc full of if/else logic.
- A better way to practice bidding than bots that play a different system, or other people.
- Both are solved together: store the system as formal code and data, then practice by walking through full auctions against that deterministic logic.

Core pieces:

- **Abstractions.** Logic that turns raw data (hands, auctions) into the abstractions that matter for bidding.
  - Private: facts about my own hand (HCP, losers, shape, …).
  - Public: what the auction has shown about each player's hand (ranges of suit lengths and strength), including what I have shown.
  - Later, play-relevant ones such as "is 4M plausible?" (fit + combined strength first).
- **The system itself.** Ideally it reads more like data than logic, kept crisp (one meaning per hand, no overlaps), with as little hand-authored tree as possible. Many decisions should follow from a few general heuristics ("don't let a plausible game slip away") rather than being written node by node.
- **Practice and inspection.** Step through auctions on given or generated deals, see the abstract state at every call, and get bot partners and opponents that bid my system. CLI first; a web UI maybe later.

Later goals (stay compatible with these, don't build them yet):

- understanding the full distribution space of hands (shape enumeration and Monte Carlo over deals consistent with an auction);
- the information content of bids (entropy relative to a baseline);
- double-dummy evaluation of outcomes;
- card play, and maybe learned play.

## 2. Decisions so far

| Area | Decision |
| --- | --- |
| Language | Rust |
| Data representation (cards, hands, deals, calls, auctions) | Use contract-bridge (crates.io, by jdh8) as-is |
| Rules of bridge (deal validity, auction legality) | Use contract-bridge's enforcement as-is |
| Hand evaluation kernels (HCP, LTC, NLTC, Zar, …) | Use `contract-bridge::eval` |
| Bid-choosing logic | Write our own |
| Abstract-state representations (private and public) | Write our own |
| pons (jdh8's bidding engine on top of contract-bridge) | Reference and inspiration, not a dependency (for now). Keep the option to use it later as a reference opponent, sampler, or double-dummy helper |
| Constraint style | Crisp, checkable constraints. Prefer general rules and heuristics over authoring many trie nodes |

Rationale: pons is a strong, research-grade bot (about 116k lines of Rust, about 52k of that its own 2/1 system), tuned for IMPs against BBA. It isn't aimed at human-readable system notes, it resolves overlapping rules by numeric weight rather than keeping them crisp, and it ships breaking 0.x releases every few weeks. Its lower layer (contract-bridge) is small, stable in shape, and exactly the foundation we want.

## 3. contract-bridge crate: what we get

`contract-bridge = { version = "0.1.4", features = ["rand"] }` (add `"serde"` if we want serde). Edition 2024, MSRV 1.88. Same author as pons.

### Cards and hands (`contract_bridge::hand`)

- `Rank`: 2..=14 (J=11 … A=14). `Card`: rank + suit, packed into 1 byte.
- `Holding`: one suit as a 13-bit bitset (u16).
- `Hand`: four `Holding`s packed into a u64. Bitwise `&` `|` `!` set operations; `contains` / `insert` / `remove` / `toggle`; index by `Suit`.
- Parsing: PBN-style hand strings, spades first: `"T9762.AT54.JT75.".parse::<Hand>()`.
- `Suit` (clubs < diamonds < hearts < spades; `Suit::ASC`), `Strain` (suits + NT).

### Deals (`contract_bridge::deal`), valid by construction

- `Builder`: loose, any four hands, mutable.
- `PartialDeal`: disjoint hands, each ≤ 13 cards (`Builder::build_partial`).
- `FullDeal`: all 52 cards, 13 each (`Builder::build_full`). Index by `Seat`.
- Parses a PBN deal string: `"N:.63.AKQ987.A9732 A8654.KQ5.T.QJT6 ..."`.
- With the `rand` feature, `contract_bridge::deck::full_deal(&mut rng)` makes a random deal and `fill_deals(&mut rng, partial)` completes a partial deal randomly, giving an iterator for Monte Carlo.

### Auctions (`contract_bridge::auction`), legal by construction

- `Call` = `Pass` | `Double` | `Redouble` | `Bid(Bid)`; `Bid` = `Level` + `Strain`.
- `Auction` wraps `Vec<Call>` and derefs to `&[Call]`.
- `try_push(call) -> Result<(), IllegalCall>` and `can_push(call)` (dry run).
- `IllegalCall` names the Law: `InsufficientBid` (Law 27), `InadmissibleDouble` (Law 36), `AfterFinalPass` (Law 39).
- `has_ended()`, `declarer()`, `pop()`, `truncate()`, `try_extend()`.
- Parses from whitespace-separated calls (passes display as `-`).
- `Seat`, `SeatFlags`, `AbsoluteVulnerability`, `RelativeVulnerability`.
- `Contract`, `Penalty`, and scoring live in `contract_bridge::contract`.

### Evaluation (`contract_bridge::eval`)

- `HandEvaluator<T>` trait; `SimpleEvaluator(fn(Holding) -> T)` sums a per-suit function over a hand.
- Per-holding: `hcp`, `hcp_plus`, `shortness`, `ltc`, `nltc`, `fifths`, `bumrap`.
- Constants: `NLTC`, `FIFTHS`, `BUMRAP`, `BUMRAP_PLUS`. Whole-hand: `zar`, `cccc`.
- Example: `eval::SimpleEvaluator(eval::hcp).eval(hand)`.

### Gaps we fill ourselves

- `Auction` carries no dealer and no vulnerability. We need a `Board` (or similar) wrapper: dealer + vulnerability + deal + auction. Seat-to-act is derived from dealer + `auction.len()`.
- No PBN file or LIN parser, only PBN deal and hand strings. A minimal PBN tag-pair reader (`[Dealer "N"]`, `[Vulnerable "NS"]`, `[Deal "..."]`, `[Auction "N"]` + calls) is an early task. LIN (BBO) can come later.
- Double dummy is not in this crate. Options when needed: `ddss` / `dds-bridge` (FFI to C++ DDS, needs a C++ toolchain) or `pons-dds` (pure-Rust port, slower).

## 4. Lessons from pons worth stealing (ideas, not code)

pons source is in `reference/pons/` (see §7). Its key design doc is `reference/pons/docs/bidding-architecture.md`.

- **One constraint, several readings.** A bid's meaning is written once and "folded" several ways: `eval` (does this hand make the bid?), `describe` (human-readable text), `project` (what the bid shows, for public inference), and `project_band` (what a pass denies, from the bids it declined). This is the most important idea for us: system notes, the bidder, and the public-state reader all come from one source.
- **Public state = a sound envelope per player.** Per-suit length range plus strength range, refined call by call. The design principle is soundness over tightness: never claim more than the calls promise. Some bids need a union of boxes ("both majors OR a minor"), so pons added `EnvelopeUnion`.
- **Opaque predicates are a trap.** A rule written as an arbitrary closure can be evaluated but not described or projected, so it can't be decoded or explained. Keep constraints in a small, inspectable vocabulary (`hcp(a..b)`, `len(suit, a..b)`, `balanced`, `support(n..)`, `stoppers`, combined with `and`/`or`/`not`).
- **Completeness is the real wall.** Every hand at every node needs an answer, especially in competitive auctions. pons uses layers: authored book, then a natural "instinct" floor (bids show suits, raises show support, doubles are takeout), then a learned net. Lesson: have an explicit fallback layer and log when it fires; the most frequent fallback auctions are the next things to author.
- **Catch-alls shadow fallbacks.** In pons, a node with any matching catch-all (e.g. "Pass with anything") blocks the fallback for every deeper auction that resolves to it. Design our resolution order deliberately and test it.
- **Write the interference cases with the convention.** A forcing artificial bid isn't done until its "they doubled / they overcalled" continuations exist; otherwise the auction falls to a floor that doesn't know the bid was forcing.
- **Don't author every artificial continuation by hand.** pons once wrote 42 nodes and still missed a family. Prefer general rules.
- **Weight ties are bugs.** pons asserts that no two rules for the same call share a weight. Our crisp-constraint version of this check is in §5.
- **Samplers are the inverse of inference.** Deal hands consistent with the auction's envelopes (rejection sampling); optionally re-run the bidder on each sampled hand and reject hands that wouldn't have made the calls. This is the route to the "distribution space" goals.
- **A single trait boundary for bidders.** pons's `Bidder` trait is "hand + auction + vulnerability → score per call". Every engine (pons's own, BBA, BEN) implements it, which lets any engine sit at a table with any other. Worth copying so we can later plug pons or BBA in as an opponent.

## 5. Our design direction (proposed; refine with me)

### Crate layout (one crate to start, modules split out later)

```text
src/
  board.rs        Board { dealer, vul, deal: FullDeal, auction: Auction }, seat-to-act
  io/pbn.rs       minimal PBN file reader/writer
  abstractions/
    private.rs    HandFacts: hcp, ltc/nltc, shape (sorted pattern + per-suit lengths),
                  shape class, controls, quick tricks, …
    public.rs     Envelope per seat (length ranges per suit, strength range);
                  updated call by call; sound, never over-claims
  constraint.rs   small inspectable constraint vocabulary (and/or/not over atoms),
                  with eval / describe / project
  system/
    format.rs     on-disk system format (TOML/YAML): auction pattern → candidate
                  calls, each with a constraint + meaning text + alert flag
    compile.rs    format → in-memory rule tables
    resolve.rs    pick the call for (hand, board): authored node → general
                  heuristics → natural fallback, with provenance of which fired
  check/
    coverage.rs   deal N random hands into each node: report HOLES (no rule
                  matches) and OVERLAPS (2+ rules match). This is the main
                  value over a Google Doc.
  bin/ or main.rs CLI
```

### Principles

- Use contract-bridge types everywhere; don't redefine `Hand`, `Call`, `Auction`.
- Crisp constraints: at each node the candidate calls' constraints should partition the hand space. Priority/ordering is allowed but must be explicit and visible in the format, never hidden in tuned weights.
- Every bid's meaning feeds three consumers: choosing (private), reading (public envelope update), and explaining (rendered notes). One source.
- Deterministic: same hand + board → same call, always.
- Keep the system file human-readable enough to replace the Google Doc; generate a readable "system notes" rendering from it.

### Proof model (agreed; supersedes the envelope and sampling ideas above where they differ)

Bidding is a tree that works in two directions: a hand's abstract state chooses a call, and the call proves facts about those states. Pass proves whatever the other calls left, so "Pass proves ≤11 HCP" is derived, not authored.

**Rules read abstractions, never raw hands.** V0 has three:

- Personal HCP: one class per value.
- Personal shape: balanced (4432, 5332, 4333), long (a 6+ suit), or unbalanced-unlong (4441, 5422, 5431, 5440, 5521, 5530). These partition all 39 patterns. Inside long, and not disjoint: 2nd-suited (another suit of 4+) and wow (8+, or 7+ and 2nd-suited, or 6-5+).
- Partnership fit per suit: (4+,4+), (5+,3+), (6+,2+). Fits are sided: 1♣ denies opener being the long side of a heart 5-3, but leaves the heart 4-4 open. (7+,0) was dropped, so 7-1 and 8-0 aren't fits either; long-suit hands need their own rules later.

Suits are interchangeable except through named distinguishers (for example, which of two suits is longer).

**The hidden base.** Underneath, every hand reduces to HCP plus exact suit lengths: 15,152 reachable states. Rules can't read it. The checker enumerates it, which makes every check exact, proves new abstractions disjoint, and derives exact counts (5+ hearts and balanced gives exactly 5 hearts). An abstraction can't see anything the base doesn't record, so adding controls or stoppers means widening `HandState`.

**Adding states.** Don't assume the current states are the only ones. A new abstraction is a named partition of the base; nothing in `check.rs` knows which exist. Prefer scoping a new one inside an existing class, so that its boundaries cleave to existing ones, it only matters in a narrow part of the tree, and the search stays small. The checker enforces the scope.

**What the checker proves**, at every node: overlaps, holes, dead rules (including rules contradicting a player's earlier proofs), unsound claims (like 4♥ claiming 25+ when the hands reaching it can't guarantee that), illegal calls, duplicate rules, unreachable nodes, and malformed abstractions. It proves the rules consistent, not that they're good bridge.

### Authoring layers

Systems are authored generically, then compiled to the literal tree that gets proved.

```text
Generic nodes + discriminators      src/system/author.rs   (generic)
        | compile                   src/system/compile.rs
        v
System of Nodes keyed by Vec<Call>  src/system.rs          (literal)
        | check                     src/check.rs           (exact proofs)
        v
Ordered if/else per position        src/system/flatten.rs  (core abstractions)
```

- **Position keys stay `Vec<Call>`**, matching `contract-bridge`, pons and PBN. A compiled `Position` is one literal point in the auction. Literal keys can't share (`1♥` and `P 1♥` differ), so sharing lives in generic nodes, which match on `AuctionView` roles (`src/system/view.rs`).
- **Generic node:** one bidding decision, written once: where it's available, optionally which generic suits it ranges over (`for_each_suit(role)`), what it bids (`bid(level, SUIT)` for the bound suit, or `bid(level, strain)` for a fixed strain), and which hands may bid it. Suit roles are major, minor, any, partner's, unbid and so on, and bind to real suits wherever the node is available. There's no ordering of nodes: at each position, every available node offers its bids.
- **Public goes in `available`, private in `when`.** `available` is data, not code (`src/system/available.rs`), so it prints and explains itself. Its atoms read only public information: `role(...)`, `call_count(n)`, `opening_was(node)` (which generic node made the opening bid), `opening_bid("1C")`, `has_bid(who)`, and `shows(who, fact)` for what a seat's calls have proved, combined with `.and()`, `.or()` and `!`. For example, `role(Role::Responder).and(shows(Who::Partner, at_least(Suit::Diamonds, 4)))`. `when` reads the bidder's own hand. Partnership facts like `partnership(CombinedHcp(25), Proven)` go in `when`, since they combine this hand with partner's proofs.
- **Suit discriminator:** chooses between the suits of one generic node, such as longest suit then higher-ranking. It only ever sees suits, and only a node with `for_each_suit` can have one or bid `SUIT`; the compiler enforces both.
- **Discriminator:** chooses between bids of different nodes, and names the pairs of nodes it may decide between. `in_order(&[...])` prefers whichever is listed first; `prefer(name, winners, losers)` prefers any winner to any loser; `ranked(name, nodes, properties)` prefers the bid with the earlier property, leaving bids of equal rank open. Several discriminators may cover one pair: they're tried in the order listed, and the first with an opinion decides. Two nodes sharing hands with nothing deciding between them is an error, so every choice between nodes is deliberate.
- **Fit effects and bid properties:** at each position the compiler works out what each bid does to every sided fit, from the bid's eligibility (never its compiled proof, so it isn't circular) and partner's public proofs. My half proven and partner's proven: it **confirms**. Mine proven and partner's open: it **proposes**. Mine denied: it **denies**. `confirms_fit(&MAJORS)` and `proposes_fit(&MAJORS)` are bid properties built on these, for use in `ranked`; later properties (like confirming a balanced hand) sit alongside them.
- **Pass** is the default wherever any node is available: it takes every hand no bid takes, and what it proves is derived.
- **Compiled rule:** eligible, and not beaten by any other eligible bid. It's an ordinary `Pred`, so the winner is always eligible and `check` proves discriminators unchanged.
- **Findings from compiling:** `NeedsDiscriminator`, `DiscriminatorCycle` (circular or contradictory, so eligible hands have no winner), `UnusedDiscriminator`, `NeverAvailable`, and `DeadRule` for a node bid that can never fire anywhere. A hand no discriminator decides makes every bid it is eligible for, so `check` reports it as an `Overlap` and what each call proves stays sound.
- **Derived abstractions are free:** `named()` gives a definition a name, and `expand()` decompiles it to core. `check_definable` proves any other abstraction only uses boundaries core can already see, so it adds no proof cost. If it splits a core cell, it needs its own scope or a wider base. Core is `vocabulary::all()`.
- **Flatten is exact:** it only drops a term if the branch still selects the same hands. Only its brevity is best effort.

### Systems

The framework lives in `src/system/`; bidding systems live in `src/systems/`, each a list of generic nodes and a list of discriminators. Nodes and discriminators are plain functions, so a new system mixes and matches them, and the checker proves whatever results. `leo_standard` is the agreements so far; `alex_experimental` starts as a copy, ready for alternatives. Every command takes `--system NAME`, defaulting to `leo_standard`.

### Openings as authored

`src/systems/leo_standard/opening.rs` holds the first real rules: the opening nodes, their discriminators and assertions. Every node is available only while nobody has bid. The opener makes the first bid, and opening bids prove that.

| Node | Proves | Calls |
|---|---|---|
| 1NT opening | balanced, 15-17 | 1NT |
| Major opening | 12+, opening length: 5+ | 1♠, 1♥ |
| Minor opening | 12+, opening length: 4+ diamonds or 2+ clubs | 1♦, 1♣ |
| Weak opening | 6-11, 6+ in the suit | 2♠, 2♥, 2♦, 2♣ (placeholder level) |

Discriminators: within each suited node, the longest suit, then the higher-ranking; between nodes, 1NT, then major, then minor. Weak openings need no discriminator against the others, because no hand is eligible for both.

`cargo run -- ambiguity` shows what's needed before discriminating. With 1♣ needing only 2 clubs, every 12+ hand opens, so Pass proves 11 or fewer.

**Assertions** (`src/prove.rs`) are statements the system should make true, written as test cases with `assert_proves`. Each is proved over every hand that reaches the call, or the test fails listing the hands that break it. `pass_proves_eleven_or_fewer` in `tests/opening.rs` was known false (4=4=3=2 hands had no opening) and marked `should_panic`; it became true when 1♣ moved to 2+ clubs.

**Discriminator necessity**: `check` drops each discriminator in turn and recompiles. It's needed if that leaves ties, and otherwise a choice that only changes calls. Compiling proves a tie-breaker is needed only when dropping it leaves a tie. "Longest suit" isn't needed in that sense, since higher-ranking alone orders every pair; it's a choice that changes calls.

### Major responses

`src/systems/leo_standard/major_responses.rs`, available to responder's first bid after partner opened with a major opening (`opening_was("major opening")`). Each binds to the opening suit and carries notes.

| Node | Hands | Bid |
|---|---|---|
| Single raise | 6-10, exactly 3 support | 2 of the major |
| Jump raise | 6-10, 4+ support | 3 of the major |
| 1NT forcing | 11-12 with 3+ support, or 6-12 with fewer than 3 | 1NT |
| Jacoby 2NT | 13+, 4+ support, game forcing | 2NT |
| Splinter over 1♥ / 1♠ | 10-12, 4+ support, singleton or void | double jump in the short suit; with two, the cheapest |

The nodes never overlap, so no discriminator is needed: four-card support always jump raises. 13+ has no response yet, so it passes. A single raise proves a 5-3 fit (`tests/major_responses.rs`). `src/systems/leo_standard.rs` combines every node and discriminator into the whole system.

### Other responses, and forcing

`src/systems/leo_standard/responses.rs` (after any one-level suit opening) and `src/systems/leo_standard/minor_responses.rs` (after a minor opening). Opening length is one shared function, `opening::opening_length`: 5 in a major, 4 in diamonds, 2 in clubs.

| Node | Hands | Bid | Forcing |
|---|---|---|---|
| Major 1-over-1 | 6+, 4+ cards | 1 of a major ranking above the opening; longest, then hearts with 4-4 and spades with 5-5 | one round |
| Minor 1-over-1 | 6+, 4+ cards | 1♦ over 1♣ | one round |
| 2-over-1 | 13+, opening length | 2 of a suit ranking below the opening; longest, then higher-ranking | game |
| 2♦ over 1♣ | 13+, opening length in ♦ | 2♦, only over 1♣ | game |
| Pre-emptive major | 5-7, 6+ cards | jump to 2 of a major ranking above the opening; longest, then higher | |
| Invitational jump | 11-12, 6+ minor | 3 of a minor over a major; with 6-6, the lower (1♠-3♥ and 1♦-3♣ to check with Leo) | |
| Inverted minor | 11+, 4+ support | 2 of opener's minor | one round |
| Minor jump raise | 6-10, 5+ support | 3 of opener's minor | |
| 1NT / 2NT / 3NT over a minor | balanced, 6-10 / 11-12 / 13+ | 1NT / 2NT / 3NT | 3NT: game |

TODO: 1m-4m (game forcing) and 1m-3M (game forcing, semi-solid major).

**Forcing** is a property of a generic node, checked two ways at every position it's bid (`prove::check_forcing`, shown by `check`), with silent opponents:

- By points: game forcing needs combined 25+ proven from what the bids have shown; one-round forcing needs combined 25+ not denied.
- By outcome: game forcing means every continuation ends in game; one-round forcing means partner never passes next turn.

All points checks pass. Outcome checks fail everywhere except 3NT, which is already game, because nothing is authored after these bids yet.

**Responder's discriminators** (`responses::discriminators`), tried in order:

1. **Major fit first** (`ranked`): confirming a major fit > 1NT forcing with 3+ support > proposing a major fit > anything else. 1NT forcing with support sits between because it's forcing, so the fit can be shown next turn; that property depends on the hand (`BidProperty::of_hands`).
2. **Longer proposal first**: the pre-empt's 6-2 before a major 1-over-1's 4-4.
3. **Splinter before a jump raise** (later, perhaps by a measure of shape interest), and **invitational jump before 1NT forcing**.
4. **Leo's minor order**: 2-over-1 (and 2♦ over 1♣) > inverted minor > minor 1-over-1 > weak jump raise > the notrump lines. Room to do better, with less overlap.

Tests prove what this should mean: over a minor, every response but a major bid denies the 4-4 major fits; over 1♥ a 2-over-1 denies both the spade fit and heart support. 2♣ proves 4+ clubs over 1♥ and 3+ over 1♠.

Responder always responds with 6+ over 1♣, 1♥ and 1♠ (proved in every seat). Over 1♦ it doesn't: 11-12 with 6+ clubs, at most 3 diamonds and no 4-card major has no response (1♦-3♣ covered it before it was removed), and `responder_always_responds_with_six_or_more_over_one_diamond` is marked `should_panic` until it does.

With the notrump lines at the bottom of Leo's order, 3NT over a minor can never be bid (every balanced 13+ hand has a 4-card suit), and 2NT over a minor is nearly unreachable. 1NT over a minor is Leo's catch-all: 6-10, any shape, taking whatever has no other response (6-10 with long clubs over 1♦, say). It might be refined later. Every response is now decided.

`cargo run --release -- check` is much faster than a debug build.

`cargo run -- deals 10 [SEED]` bids random deals with North dealing, and prints the seed so a run can be replayed.

**Current limits.** Rules are Rust data; a file format comes later. Opponents are assumed silent. Partnership facts bound partner's hand independently of ours, which can only make them harder to prove. A node bid that can't fire at some positions it's available in (a 12+ bid by a passed hand) isn't reported; only one that can't fire anywhere is.

## 6. Roadmap

- **V0.** CLI that takes a hand (or PBN deal) and prints private abstractions: HCP, LTC/NLTC, shape, balanced?. Load a board from a PBN file; replay an auction, rejecting illegal calls with the Law name.
- **V0.1.** Public abstractions: replay an auction under a (tiny) system and print each seat's envelope after each call.
- **V0.5.** System file format + compiler + resolver for a small slice (e.g. 1NT opening and responses: Stayman, transfers). The CLI bids a hand; "explain" prints which rule fired and why.
- **V0.6.** Coverage checker (holes/overlaps) on that slice.
- **V1.** Practice loop: random or constrained deal; I bid one seat, bots bid the rest with my system; show the envelope state and where I diverged.
- **Later:** constrained deal generation from envelopes, Monte Carlo over consistent deals, double-dummy outcomes, information-content measures, web UI, card play.

## 7. Reference repositories (read-only)

Cloned into `reference/` (gitignored) so their source can be read:

- `reference/contract-bridge/`: the dependency's source. `src/auction.rs`, `src/hand.rs`, `src/deal.rs`, `src/eval.rs` are the important files.
- `reference/pons/`: inspiration only. Start with `docs/bidding-architecture.md`, then `src/bidding/constraint.rs` (constraint DSL and its folds), `src/bidding/inference/envelope.rs` (`Envelope`), `src/bidding/inference/read.rs` (`Inferences`), `src/bidding/sampler.rs`, `src/bidding/instinct.rs` (the natural fallback ladder, about 6.9k lines, so skim the top-level `instinct()` function), `tests/demo_system.rs` (a thin example system).

Don't copy large chunks of pons; borrow ideas. pons is Apache-2.0, so if any code is copied, keep attribution.

Other prior art, for context:

- **BBA / EPBot** (Edward Piwowar): mature rule-based bot, configurable through convention-card options, not user logic. Has a C ABI; possible future benchmark.
- **BEN** (lorserker): open-source neural bot. No rules, can't configure or explain conventions. The opposite of our approach.
- **SAYCBridge**: a bidder built on the Z3 theorem prover (constraints as SMT). Dormant, but the closest prior art to "system as formal constraints".
- **BBO Full Disclosure**: structured system files used for explanation only; its bots don't bid from them.
