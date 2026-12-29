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
- Double dummy is not in this crate. We use `pons-dds` (a pure-Rust port of DDS, no C++ toolchain) to show what makes at the end of a practice deal (`src/double_dummy.rs`). For bulk solving, `ddss` (FFI to C++ DDS) is faster.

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

The layout as it is (reorganised 2026-12-07, with no change to any output):

```text
src/
  abstractions/   facts every system shares: the hidden base (state), named
                  classes (vocabulary: balanced, stoppers, lengths), fits,
                  what a set of hands proves (knowledge), tricks (tables)
  constraint.rs   the predicate language rules are written in
  system/         the engine: authoring (author, available, view, line,
                  adjust, goal, part_score), compile, flatten
  check.rs, prove/  exact proofs over the base: consistency, forcing, goals
  blocks/         generic nodes any system opts in to, each block a module
                  offering package(): constructive/, notrump/, weak_twos/,
                  competitive/, games.rs
  systems/        recipes: which blocks, in what order, and their glue
  main.rs         the CLI
```

The sketch below is the original proposal, kept for history.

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
- **Fork on shown hand facts, not on the path** (agreed 2026-11-11). Wherever possible, a node's availability and conditions, and the discriminators between acceptable bids, read what the auction has shown: partner's proven HCP range, lengths, fits, stoppers, and partnership facts derived from them (`fit(suit)`, combined HCP). Avoid "partner's last bid came from node X". For example, opener corrects 1NT-2♣-2♥-3NT to 4♠ because responder has shown four spades, not because 3NT came from the "no hearts" node. Facts survive restructuring and are shared by every auction that shows them: different paths that show the same thing then reach the same nodes, so a few generic nodes (major game, 3NT, …) can serve many auctions, with thresholds derived from the goal instead of written per line. Keying on the node (`last_bid_was`) is a fallback for what facts can't express yet, such as an artificial bid's meaning before its continuations are written.

### Proof model (agreed; supersedes the envelope and sampling ideas above where they differ)

Bidding is a tree that works in two directions: a hand's abstract state chooses a call, and the call proves facts about those states. Pass proves whatever the other calls left, so "Pass proves ≤11 HCP" is derived, not authored.

**Rules read abstractions, never raw hands.** V0 has three:

- Personal total points: one class per value. Total points are HCP plus a per-hand upgrade of 0-3 (agreed 2026-12-11; `HandState::points`): in half points, +0.5 a singleton, +1.5 a void, +0.5 a 9+ suit; the longest suit (5+) +0.5 for the A, +0.5 for the K, +0.5 more for AKQ; the second longest (4+) +0.5 for the A, +0.5 more for AKQ (ties to the higher-ranking suit); a singleton A or K -0.5; capped at 3, rounded down. Every strength condition reads total points, notrump included; HCP are kept for display (TP|HCP) and for what the deck allows (40 HCP between the four hands).
- Personal shape (agreed 2026-12-07): balanced (4-4-3-2, 5-3-3-2, 4-3-3-3), unbalanced (4-4-4-1, 5-4-2-2, 5-4-3-1, 5-4-4-0, 5-5-2-1, 5-5-3-0), long (6-3-2-2, 6-3-3-1, 6-4-2-1, 7-2-2-2, 7-3-2-1) or wow (6-4-3-0, 6-5-1-1, 6-5-2-0, 6-6-1-0, 7-4-1-1, seven with a void, every 8+). These partition all 39 patterns, and describe a hand. Within long and wow: 2nd-suited (a 6+ suit and another of 4+). What bidding aims to show cuts across them, as named predicates like confirming a fit: a six-card suit (`six_card_suit`), two four-card suits (`two_four_card_suits`).
- Partnership fit per suit: (4+,4+), (5+,3+), (6+,2+). Fits are sided: 1♣ denies opener being the long side of a heart 5-3, but leaves the heart 4-4 open. (7+,0) was dropped, so 7-1 and 8-0 aren't fits either; long-suit hands need their own rules later.

Suits are interchangeable except through named distinguishers (for example, which of two suits is longer).

**The hidden base.** Underneath, every hand reduces to HCP, its upgrade to total points (0-3), exact suit lengths, and whether each short suit (1-3 cards) holds an honour stopper (A, Kx, Qxx): 81,488 reachable states (15,152 without the upgrade or the stopper bits). The minors joined `STOPPER_SUITS` on 2026-12-30: the base grew from 52,072, the slam layer from 1,219,992 to 1,273,598, about 0.5 GB more at peak and no measurable compile time. 4+ cards count as covering a suit without a bit. Rules can't read it. The checker enumerates it, which makes every check exact, proves new abstractions disjoint, and derives exact counts (5+ hearts and balanced gives exactly 5 hearts). An abstraction can't see anything the base doesn't record, so adding controls or stoppers means widening `HandState`.

**Adding states.** Don't assume the current states are the only ones. A new abstraction is a named partition of the base; nothing in `check.rs` knows which exist. Prefer scoping a new one inside an existing class, so that its boundaries cleave to existing ones, it only matters in a narrow part of the tree, and the search stays small. The checker enforces the scope.

**What the checker proves**, at every node: overlaps, holes, dead rules (including rules contradicting a player's earlier proofs), unsound claims (like 4♥ claiming 25+ when the hands reaching it can't guarantee that), illegal calls, duplicate rules, unreachable nodes, and malformed abstractions. It proves the rules consistent, not that they're good bridge.

### Cost (measured 2026-12-20)

- A `StateSet` and the parts of a `Pred` are shared: a clone costs a pointer. Sets kept in an `Analysis`, or read from the cache, stay packed until looked into. Before this a command took 47 GB; now 1.2 GB, and 6 GB to compile afresh.
- Hold sets for long only through `StateSet::packed`, find positions and proofs through `System::position` and `Analysis::proof`, and give provers a `Context` from the cache rather than compiling again.
- Compile time is set arithmetic on the slam layer (1.2M hands against the base's 52,000).
- 341 nodes compile to 66,724 positions with 8,209 distinct rule lists; 200,000 random deals reach 24,123 of them.

**Canonical set forms, measured 2026-12-20.** Shared decision diagrams (a BDD over suit lengths, then points, then the rest) are unique per set, like our sets. On real sets: in the base 13 MB against 17 MB packed (a tenth of them), median 120 nodes a set against 814 words; in the slam layer 37 MB against 95 MB packed (9,020 sets), median 385 nodes, 90th percentile 4,413, against 19,062 words. The order matters: key cards first takes 3.6 times the nodes. Estimated, not timed: an AND over words is a few microseconds, and a few hundred hashed nodes cost at least that, so it would save memory, not time. Not worth it for two layers; the form to reach for if a third layer makes the universe much larger.

**Is each discriminator needed? (2026-12-20)** `prove::necessity` drops each at each position and works the calls out again as sets, from the steps the compiled rules already keep: nothing is recompiled, so all of them take seconds, not 20 s each, and `check` reports it again. It judges each position with the calls before it as they are, so `changes` isn't a count of downstream knock-on changes; `ties` agrees exactly with the old recompiling test on the small systems.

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
- **Public goes in `available`, private in `when`.** `available` is data, not code (`src/system/available.rs`), so it prints and explains itself. Its atoms read only public information: `role(...)`, `call_count(n)`, `bid_count(n)`, `opening_was(node)` (which generic node made the opening bid), `opening_bid("1C")`, `opening_level(n)`, `natural_opening(n)`, `has_bid(who)`, `has_acted(who)`, `balancing()`, and `shows(who, fact)` for what a seat's calls have proved, combined with `.and()`, `.or()` and `!`. For example, `role(Role::Responder).and(shows(Who::Partner, at_least(Suit::Diamonds, 4)))`. `when` reads the bidder's own hand. Partnership facts like `partnership(CombinedHcp(25), Proven)` go in `when`, since they combine this hand with partner's proofs.
- **Suit discriminator:** chooses between the suits of one generic node, such as longest suit then higher-ranking. It only ever sees suits, and only a node with `for_each_suit` can have one or bid `SUIT`; the compiler enforces both.
- **Discriminator:** chooses between bids of different nodes, and names the pairs of nodes it may decide between. `in_order(&[...])` prefers whichever is listed first; `prefer(name, winners, losers)` prefers any winner to any loser; `ranked(name, nodes, properties)` prefers the bid with the earlier property, leaving bids of equal rank open. Several discriminators may cover one pair: they're tried in the order listed, and the first with an opinion decides. Two nodes sharing hands with nothing deciding between them is an error, so every choice between nodes is deliberate.
- **Fit effects and bid properties:** at each position the compiler works out what each bid does to every sided fit, from the bid's eligibility (never its compiled proof, so it isn't circular) and partner's public proofs. My half proven and partner's proven: it **confirms**. Mine proven and partner's open: it **proposes**. Mine denied: it **denies**. `confirms_fit(&MAJORS)` and `proposes_fit(&MAJORS)` are bid properties built on these, for use in `ranked`; later properties (like confirming a balanced hand) sit alongside them.
- **Pass** takes every hand no bid takes, and what it proves is derived. It is never a default: pass nodes name it, each of a kind (below, "What a pass means"), and a pass no node names is unauthored and reported.
- **Compiled rule:** eligible, and not beaten by any other eligible bid. It's an ordinary `Pred`, so the winner is always eligible and `check` proves discriminators unchanged.
- **Findings from compiling:** `NeedsDiscriminator`, `DiscriminatorCycle` (circular or contradictory, so eligible hands have no winner), `UnusedDiscriminator`, `NeverAvailable`, and `DeadRule` for a node bid that can never fire anywhere. A hand no discriminator decides makes every bid it is eligible for, so `check` reports it as an `Overlap` and what each call proves stays sound.
- **Derived abstractions are free:** `named()` gives a definition a name, and `expand()` decompiles it to core. `check_definable` proves any other abstraction only uses boundaries core can already see, so it adds no proof cost. If it splits a core cell, it needs its own scope or a wider base. Core is `vocabulary::all()`.
- **Flatten is exact:** it only drops a term if the branch still selects the same hands. Only its brevity is best effort.

### Systems

The framework lives in `src/system/`; generic nodes live in blocks (`src/blocks/`), and bidding systems in `src/systems/` are recipes of blocks: a list of generic nodes and a list of discriminators. Nodes and discriminators are plain functions, so a new system mixes and matches them, and the checker proves whatever results. `leo_standard` is the agreements so far; `alex_experimental` starts as a copy, ready for alternatives. Every command takes `--system NAME`, defaulting to `leo_standard`.

**Blocks and recipes** (2026-12-07). Each block offers `package()`: its nodes and discriminators (and situations, for the overcaller) as an `Authored`, consistent on its own. A recipe adds packages with `Authored::with` in order (the order discriminators are tried in), sets its margins, and adds the generic games last (`games::package(&system)`, which needs the rest to know which nodes are contested). Blocks name each other's nodes through constants their defining block exports, the hooks (`openings::MAJOR_OPENING`, `major_responses::SPLINTER`, `overcalls::NOTRUMP_OVERCALL`, ...), never by retyping the string. Blocks that follow others take their names as parameters where they can (`stayman_transfers::after(&[(notrump, stayman, when)])`). **Parameters** (2026-12-08): a block's numbers are its parameters (HCP ranges as `Points`, a `Copy` range), passed to `package(&params)` and its nodes, with Leo's as the defaults; notes quoting numbers are generated from them, and no block writes an HCP range in. Each was verified to change no output. Openings, overcalls, first answers and weak twos have their own `Params`. The notrump continuations take the notrump ranges and derive the rest (invite 8-9 = 25 less 15-17, decline 15, accept 16-17, super accept 17, Stayman where game is possible). The constructive blocks share Leo's opener and responder bands (`strength::Bands`: opener 12, 13-14, 15-17, 18-19, 20-21; responder 6-7, 8-10, 11-12, 13+), with the responses written in terms of them (single raise 6-10 = responder low to accept, inverted minor = from responder invite, 12-13 and 14+ after it = short of and with game opposite 11), plus three of their own: the pre-emptive major 5-7, the splinter 10-12, and the stopper invitation over a minor limit raise 16-17. A test swaps in a 12-14 notrump. TODO: finer blocks (the raises without the splinters).

**Binding several suits.** A generic node binds one suit per role, as a binding: `for_each_suit(SuitRole::Unbid).with_suit(SuitRole::OpeningSuit)` makes the splinter one node, with `when(|[short, major]| ...)`. Suits come from public auction state through roles, never from another node's internals; every binding has distinct suits, and `within` narrows the suit bound last. The bid's `SUIT` target is the first suit. Suit discriminators compare whole bindings: `SuitDiscriminator::new` by first suit, `of_bids` by the bids (`cheapest()`). Next: a call target for doubles (a negative double binds the opponents' suit and partner's), which needs competitive auctions.

**Alternative packages.** Some blocks offer alternatives that swap: `weak_twos::openings::natural()` (2♦/2♥/2♠, 6+) or `weak_twos::openings::multi()` (multi 2♦, 5-4 2♥/2♠); Leo plays the multi. `notrump::stayman_transfers::after(&[nodes])` adds Stayman and transfers after whichever notrump bids are named.

### Weak twos (`blocks/weak_twos/openings.rs`): Leo plays the multi

| Seat | Call | Meaning |
|---|---|---|
| Opener | 2♦ | 6-11 with 6+♥, or 6-11 with 6+♠, or 22-23 balanced (beats a 1-level opening, and a 5-4 with 6+ in a major) |
| Opener | 2♥ / 2♠ | 6-11, exactly 5 in the major, 4+ in a lower suit (agreed 2026-12-29: 4♠-5♥ doesn't open 2♥; 5-5 majors open 2♠) |
| Responder | 2♥ | Pass or correct, and forced: any hand without a better response |
| Responder | 2NT | 15+, asks; forcing one round |
| Responder, over 2♥ / 2♠ | 3♥ / 3♠ | 8-14 TP, 3+ support: a raise below the 2NT ask (agreed 2026-12-29, replacing the 0-10 barrage of 2026-12-13; `weak two: raise`). 0-7 with a fit passes; the ask and the generic games are unchanged |
| Opener, over 2♥ | P / 2♠ / 2NT | Hearts / spades / 22-23 balanced |
| Opener, over 2NT | 3♣ / 3♦ / 3♥ / 3♠ | ♥ 6-8 / ♠ 6-8 / ♥ 9-11 / ♠ 9-11 (6-6 majors: open) |

The strong arm is system on (agreed 2026-11-13): after 2♦-P-2♥-P-2NT, the same notrump package as after 1NT and 2NT (Stayman from 2 HCP with a 4-card major, transfers) and the generic notrump nodes, with game at 24 combined as after a 2NT opening. Over the 2NT ask, 22-23 bids 7NT through the generic notrump grand slam (37+ proven), not a node of its own.

TODO: 3NT to play (perhaps unified with other paths' to-play game rules).

### Three-level pre-empts (`openings::three_level_preempt`, 2026-12-11)

3 of any suit: 8-11 HCP and 7+ cards, pre-emptive (so not in fourth seat). It beats a weak two in the same suit (the multi, or a natural 2♦/2♥/2♠): a 6-11 hand with seven in a major opens 3M from 8, and still the multi with 6-7. Responder (`blocks/preempts.rs`, kept small): 4M with a fit (2+) and game values (16+ opposite 8-11), else 3NT with game values (the generic notrump game), else pass. Not yet: 5 of a minor, raising further to pre-empt, new suits. The overcaller takes the same -3 over every 2- or 3-level natural opening ("over a pre-emptive opening"), so over 3♦ an overcall at three needs 11 (8 +6 -3), takeout 15-17 (12 +6 -3), and the strong double stays 18+; over 3♠ only the doubles, since generic overcalls stay below 3NT.

**TODO: vulnerability-sensitive pre-empts** (weak twos and three-level openings alike): sounder vulnerable, lighter at favourable; waits on vulnerability in the system (side project 7).

### Notrump (`blocks/notrump/stayman_transfers.rs`), after 1NT and 2NT openings

Everything is bid at the cheapest level, so one node serves every notrump level.

- **Stayman**: clubs; forcing. Each notrump brings its own Stayman node and condition (`notrump::after(&[(opening, stayman name, when)])`); opener's replies follow any of them: diamonds with no major, hearts with hearts, spades with spades but not hearts.
- **Transfers**: the suit below a 5+ major (`SUIT_BELOW`), spades with 5-5; forcing. Opener completes in the suit above (`SuitRole::PartnerLast`, `SUIT_ABOVE`).

Leo's ranges and continuations (`blocks/notrump/continuations.rs`), over 1NT 15-17: invitations are 8-9 and always go through Stayman (with or without a major); 10+ with a 4-card major uses Stayman, without one bids 3NT; 5+ in a major transfers. Opener declines with 15, accepts with 16-17.

- 1NT-2♣-2♥: 3♥ invites with hearts; 2NT invites with spades (opener: 4♠/3NT accept, 3♠/pass decline); 2♠ invites with neither (3NT/2NT); 10+: 4♥, else 3NT, which opener with spades corrects to 4♠.
- 1NT-2♣-2♠: 3♠ invites, 2NT without spades; 10+: 4♠ or 3NT. 1NT-2♣-2♦: 2♥ invites with spades, 2♠ with hearts, 2NT with neither; 10+: 3NT.
- After a transfer: 2NT = 8-9 with five, 3M = 8-9 with six, 3NT = 10+ with five, 4M = 10+ with six; opener picks the fit with three. Super accept: 17 with four trumps jumps to 3M; responder with 8+ bids game.
- Over 2NT, Stayman (4+ with a major) and transfers lead to game: 4M with a fit, else 3NT; 4+ without a major bids 3NT.

### Properties of bids

Declared on a node, and proved by the checker (`check` prints each). Toward a goal, a node `invites`, `accepts`, `declines`, or bids it `to_play`. What a bid does about a major fit is derived, not declared (`prove::goals::fit_move`): it **confirms** a fit (8 cards proven after it, not before), **rules it out**, or **explores** it (still open, but the bidder's possible major lengths, taken jointly, narrowed).

- **Forcing** (one round, game): by points and by outcome.
- **Pass or correct**: at partner's next turn, partner passes only with the bid's suit as one of their longest.
- **Artificial**: a suit bid that doesn't promise 3+ cards (`NATURAL_LENGTH`), or notrump that doesn't promise balanced. A declared bid that's natural everywhere it's bid fails (natural in one seat by accident is fine: new minor forcing by a passed hand over 1♥-1♠-2NT always holds three clubs); bids artificial without declaring it are listed: transfer completions (opener may hold 2), 1♣ (2+), 1♦-2♣, 1NT forcing, 1♦-1NT.

Bound bids carry their node's properties, so discriminators can read them: `forcing(Forcing::OneRound)` is a `BidProperty` (game forcing counts too).

**Never an unauthored pass.** `prove::falls_back_to_pass(authored, universe, nodes)` returns, wherever the named nodes are available, the hands left to a pass no node names. Tests hold Stayman's replies and transfer completions to empty; the multi's ask answers aren't yet (22-23 balanced).

Availability can ask which node made a seat's latest bid (`last_bid_was`), which is how answers find Stayman, transfers and the multi's 2♥ and 2NT.

### Openings as authored

`src/blocks/constructive/openings.rs` holds the first real rules: the opening nodes, their discriminators and assertions. Every node is available only while nobody has bid. The opener makes the first bid, and opening bids prove that.

| Node | Proves | Calls |
|---|---|---|
| 1NT opening | balanced, 15-17 | 1NT |
| 2NT opening | balanced, 20-21 | 2NT |
| Major opening | 12+, opening length: 5+ | 1♠, 1♥ |
| Minor opening | 12+, 3+: the longer minor; with equal length diamonds at 4+, else clubs (so 1♦ holds three only with 4=4=3=2; agreed 2026-12-10) | 1♦, 1♣ |
| Three-level pre-empt | 8-11, 7+; pre-emptive | 3 of the suit |

Discriminators: within each suited node, the longest suit, then the higher-ranking; between nodes, 1NT, then 2NT, then major, then minor; a three-level pre-empt before a weak two. Weak twos are a package (above).

`cargo run -- ambiguity` shows what's needed before discriminating. Every 12+ hand without a five-card major has a three-card minor, so every 12+ hand opens and Pass proves 11 or fewer.

**Assertions** (`src/prove.rs`) are statements the system should make true, written as test cases with `assert_proves`. Each is proved over every hand that reaches the call, or the test fails listing the hands that break it. `pass_proves_eleven_or_fewer` in `tests/opening.rs` was known false (4=4=3=2 hands had no opening) and marked `should_panic`; it became true when 1♣ moved to 2+ clubs.

**Discriminator necessity**: `check` drops each discriminator in turn and recompiles (the slow part, one compile per discriminator). It's **needed** if that leaves ties, **decides** if it leaves none but changes calls (a higher-priority rule: "longest suit" before "higher-ranking", since without it 6♥-5♠ would open 1♠), and **redundant** if it changes nothing. A one-compile version is possible (the compiler knows which step decided each tied state; dropping a step hands its states to the later ones), missing only knock-on effects on later positions; not done, since the slow tests are fine while development slows.

### Strong 2♣ (`blocks/constructive/strong_two_clubs.rs`, agreed 2026-12-11), uncontested

- Responder's first bid, natural positives (2026-12-27, replacing the control steps of 2026-12-12): 2♦ waiting (one round forcing) with no five-card major, six-card minor or 5-5 minors, or 0-1 controls (A=2, K=1); else, game forcing, 2♥/2♠ with five or more (balanced too), 2NT with 5-5+ minors, 3♣/3♦ with six or more. A positive needs an ace or two kings (controls 2+), read in the slam layer (below). Between positives: a five-card major first (5♥-6♣: 2♥; 5-5 majors: 2♠), then 2NT with both minors.
- Opener over 2♦: 2NT balanced (24+), with Stayman and transfers on (an entry in `continuations::stayman`, as for the multi's 2NT); 2♥/2♠ with 5+, 3♣/3♦ with 6+ (cheapest, longest then higher), game forcing; 3NT otherwise (TODO: clunky, work through with Leo). 2♣-2♦-2NT is not passable: the 22 bar makes 3NT with nothing.
- Opener over a positive: three of responder's major with three or more; else a suit as above (cheapest; a major responder hasn't bid; no minor over a minor positive, which would pass 3NT), else cheapest notrump.
- Then generic nodes by availability: the 2/1 `confirm the fit` (3M with three) follows opener's suit, the key-card ask follows a major agreed with 28 proven (so 2♣-2♥-3♥ with 7+ asks), the generic games end the rest with a 22 bar (`opening_was(strong 2♣)`).
- TODO: cue bids (none exist), responder's own suit after opener's, opener's sixth card or a minor game after 3NT.

### Major responses

`src/blocks/constructive/major_responses.rs`, available to responder's first bid after partner opened with a major opening (`opening_was("major opening")`). Each binds to the opening suit and carries notes.

| Node | Hands | Bid |
|---|---|---|
| Single raise | 6-10, exactly 3 support | 2 of the major |
| Jump raise | 6-10, 4+ support | 3 of the major |
| 1NT forcing | 11-12 with 3+ support, or 6-12 with fewer than 3 | 1NT |
| Jacoby 2NT | 13+, 4+ support, game forcing | 2NT |
| Splinter | 10-12, 4+ support, singleton or void | double jump in the short suit; with two, the cheapest bid (one node binding the short suit and opener's major) |

The nodes never overlap, so no discriminator is needed: four-card support always jump raises. 13+ has no response yet, so it passes. A single raise proves a 5-3 fit (`tests/major_responses.rs`). `src/systems/leo_standard.rs` is the recipe combining every block into the whole system.

### Other responses, and forcing

`src/blocks/constructive/responses.rs` (after any one-level suit opening) and `src/blocks/constructive/minor_responses.rs` (after a minor opening). Opening length is one shared function, `openings::opening_length`: 5 in a major, 4 in diamonds, 2 in clubs.

| Node | Hands | Bid | Forcing |
|---|---|---|---|
| Major 1-over-1 | 6+, 4+ cards | 1 of a major ranking above the opening; longest, then hearts with 4-4 and spades with 5-5 | one round |
| Minor 1-over-1 | 6+, 4+ cards; Walsh: with 4+♦ and a 4+ major, 1♦ with game values (2026-12-18) | 1♦ over 1♣ | one round |
| 2-over-1 | 13+, opening length | 2 of a suit ranking below the opening; longest, then higher-ranking | game |
| 2♦ over 1♣ | 13+, opening length in ♦, no 4-card major (Walsh) | 2♦, only over 1♣ | game |
| Pre-emptive major | 5-7, 6+ cards | jump to 2 of a major ranking above the opening; longest, then higher | |
| Invitational jump | 11-12, 6+ in a suit below the opening suit | A jump to 3: 1♥-3♦/3♣, 1♠-3♥/3♦/3♣, 1♦-3♣; with 6-6, the lower (2NT is an alternative) | |
| Inverted minor | 11+, 4+ support | 2 of opener's minor | one round |
| Minor jump raise | 6-10, 5+ support | 3 of opener's minor | |
| 1NT / 2NT / 3NT over a minor | balanced, 6-10 / 11-12 / 13+ | 1NT / 2NT / 3NT | 3NT: game |

TODO: 1m-4m (game forcing) and 1m-3M (game forcing, semi-solid major).

**Forcing** is a property of a generic node, checked two ways at every position it's bid (`prove::check_forcing`, shown by `check`), with silent opponents:

- By points: game forcing needs combined 25+ proven from what the bids have shown, less the system's margin (so 24 with Leo's); one-round forcing needs combined 25+ not denied.
- By outcome: game forcing means every continuation ends in game; one-round forcing means partner never passes next turn.

All points checks pass. Outcome checks fail everywhere except 3NT, which is already game, because nothing is authored after these bids yet.

**Responder's discriminators** (`responses::discriminators`), tried in order:

0. **Walsh** (`responses::walsh`, the user's rule, 2026-12-11; game values only from 2026-12-18, when weaker hands bid the major, and a balanced opener rebids 1NT whatever its majors; after 1♣-1♦-1NT/2♣ responder's 2M is then game forcing, `development::walsh_game_force`, opener answering 3M with four, 2♠, 2NT balanced, 3♦ with four or 3♣ without a stopper): over 1♣, 4+♦ and a 4+ major bid 1♦ (so 2♦ GF denies a major). Not over the pre-emptive major (5-7, 6+ in the major). Opener then shows a four-card major up the line before 1NT, a second suit or rebidding clubs (`major_games::walsh_major`, 12-14; 15-17 still jumps), and responder's return to the major is game forcing: 1♣-1♦-1♥-2♥ is a fit and game values (`walsh_raise`), opener then bidding game. Weaker responders pass 1M (6-10) or invite with 3M (11-12). **Cost:** a weak or invitational responder with 4♦ and a 4-card major finds the 4-4 fit only when opener bids the major; over 1♣-1♦-1NT (opener now denies a major) nothing is lost, but over 1♣-1♦-2♣ or the 15-17 jumps in the other major it can't show it below game.
1. **Major fit first** (`ranked`): confirming a major fit > 1NT forcing with 3+ support > proposing a major fit > anything else. 1NT forcing with support sits between because it's forcing, so the fit can be shown next turn; that property depends on the hand (`BidProperty::of_hands`).
2. **Longer proposal first**: the pre-empt's 6-2 before a major 1-over-1's 4-4.
3. **Splinter before a jump raise** (later, perhaps by a measure of shape interest), and **invitational jump before 1NT forcing**.
4. **Leo's minor order**: 2-over-1 (and 2♦ over 1♣) > inverted minor > minor 1-over-1 > weak jump raise > the notrump lines. Room to do better, with less overlap.

Tests prove what this should mean: over 1♦, every response but a major bid denies the 4-4 major fits (over 1♣, Walsh's 1♦ doesn't); over 1♥ a 2-over-1 denies both the spade fit and heart support. 2♣ proves 4+ clubs over 1♥ and 3+ over 1♠.

Responder always responds with 6+ over every one-level suit opening (proved in every seat).

With the notrump lines at the bottom of Leo's order, 3NT over a minor can never be bid (every balanced 13+ hand has a 4-card suit), and 2NT over a minor is nearly unreachable. 1NT over a minor is Leo's catch-all: 6-10, any shape, taking whatever has no other response (6-10 with long clubs over 1♦, say). It might be refined later. Every response is decided: 11-12 with six clubs and four diamonds over 1♦ jumps to 3♣ rather than raising to an inverted 2♦ (agreed 2026-11-13).

### Passed-hand responses (uncontested; `src/blocks/constructive/passed_hand.rs`, `tests/passed_hand.rs`)

`available::passed_hand(who)`: the seat called (passed) before the opening bid, so P-P-1♥-P-? or P-P-P-1♥-P-?. A passed hand holds 0-11 (every 12+ opens). The 2-over-1, 2♦ over 1♣, Jacoby 2NT, the splinter and the plain single and jump raises are available only to an unpassed responder. Over a major the raises are Drury:

| Node | Hands | Bid |
|---|---|---|
| Drury: 2M | 6-9, exactly 3 support | 2M |
| Drury: 2♣ | 10-12 (10-11 in practice), exactly 3 support; artificial, one-round forcing | 2♣ |
| Drury: 2♦ | 6-9, 4+ support; artificial, one-round forcing | 2♦ |
| Drury: 3M | 10-12, 4+ support | 3M |
| passed hand: 2NT | 11-12 balanced, fewer than 3 support; invites 3NT; beats 1NT, loses to a major 1-over-1 | 2NT |

Opener over 2♣: 2M signs off with 12, 3M invites with 13-14, game (the generic node) with 15+. Over 2♦: 2M with 12-14, 3M with 15-17, game with 18+. Over 2M: the single raise's lines (`opener invites in a fit`, 15-17). Over 3M: no room to invite, so the generic game with 14+ (a margin of 24 after Drury 3M). Responder accepts 3M through the generic game: 8-9 after 2M or 2♦ (the 23 margin, as opposite any 15-17 invitation), 11 after 2♣ (24). Everything else (1-over-1, 1NT, minor raises, pre-empts, invitational jumps, 2NT over a minor) keeps its meaning; 10-11 with a long suit uses the invitational jump or 1NT as before, so no new hole.

Known, kept as agreed: the bands are the unpassed ones, cut for a responder who can hold 10 (single raise 6-10). Opposite a passed 6-9 a 15-count can't reach 25, and opposite a passed 10-11 a 13-count can't, so the checker flags those invitations (and the games they reach) as ruled out. Moving each band up one (16-17 over 2M/2♦, 14 over 2♣, game from 15) would clear it.

### Goals: working backwards from where the auction stops

`src/system/goal.rs`, checked by `prove::goals::check_goal` and shown by `cargo run --release -- games`.

**The partnership state is a rectangle.** Each partner's calls depend only on their own hand and the public auction, so the pairs of hands reaching any point are every hand one partner can hold against every hand the other can. Combined HCP and combined suit lengths are read straight off the two sets: no paired state is stored. Card sharing (13 in a suit, 40 HCP) is ignored.

**A fit is a partnership predicate.** `knowledge::fit(suit)` is "8+ cards between us, proven", resolved against what partner has shown: three cards opposite a five-card suit, four opposite a one-over-one, two opposite a six-card rebid. Length bands now run 1-8 so any such length is expressible.

**A goal** is a threshold on the pair (`Goal::ALL`, all 25 combined HCP):

- **Major game**: an 8-card major fit, in 4M.
- **Notrump game**: both hands balanced, and each major covered: 5+ cards between the hands, or a stopper (A, Kx, Qxx, or 4+ cards) in either. Opponents' suits will need covering too.
- **Game values**: points alone. A hand certain of 25 must bid a game or force (a 1-over-1 or inverted minor counts), and a game-forcing auction mustn't stop below 3NT (4♣/4♦ escapes allowed until minor games). A hand with game values must have a line into a game-forcing state: fourth suit forcing, new minor forcing, 1m-1M-1NT-3NT.

One threshold, two obligations (agreed 2026-11-11):

- 25 proven (opposite every hand partner holds), with a fit: **must** bid game or force. Inside a game-forcing auction every bid counts as forcing.
- 25 ruled out: **must** stop below game (part-score logic; for now, pass).
- Otherwise game is open: bidding it is allowed (so 8 may accept 15-17: shape will justify it later), and passing below game misses it.
- Passing may use a wider margin where the system says so (`Margin::wider_for_passing`): Leo's 1M-P passes need 27 ruled out.
- Game-forcing bids are checked by points against 24 (`Margin::hcp`, default 1).

**What's reported** (indicative, not obligations: HCP and fit alone don't settle game), with silent opponents, including passes where nothing is authored. Pairs where either hand is a wow hand are left out until wow hands get their own treatment:

| Verdict | Means |
|---|---|
| reaches game | the auction stops in 4M and no hand has game ruled out |
| missed game | it stops below game and some pair holds 25 with a fit (27 at 1M-P) |
| proves game but doesn't bid it | a hand proving 25 with a fit makes a call that's neither 4M nor forcing |
| bids or invites game where it's ruled out | a 4M bid, or a bid declared `.invites(goal)`, by hands with no pair reaching 25 with a fit |
| bad game | it stops in 4M (3NT) and some hands rule it out; for 3NT, unbalanced hands or majors no partner can cover |
| stops below game in a game-forcing auction | the game-values goal: a force passed below 3NT |
| leaves an open major fit unexplored | game is live, a major fit is open, and the bid (below game) neither explores, confirms nor rules it out |

Notrump game is ruled out for bidding or inviting on points alone, since game-forcing auctions fall back to 3NT whatever the shape. `cargo run --release -- findings` is the fast consistency part of `check`.

Hands that can't sit opposite partner's at all (over 40 HCP, or over 13 cards in a suit, judged from minimums) are skipped.

**Second suits** (`SuitRole::SecondSuit`, from `author::six_plus_five_four_separable`): a 5-4 shows its second suit only where partner can return to the first suit no higher than it could have been rebid, and the bid isn't used for something else; otherwise it folds into rebidding the first suit. So 1♥-1NT-2♦, 1♠-1NT-2♦/2♥, 1♦-1M-2♣, 1m-1♥-1♠ (and 2♠ jump with 15-17), anything over 1♣-1♦; 2♣ after 1M-1NT is the balanced minimum, and new-suit 3-level jumps are 5-5 game forces.

**Generic games** (`blocks/games.rs`, agreed 2026-11-11; the game states 2026-12-29). Every line ends in a generic node, which reads only shown facts. They reach back only in continuation, competitive support and messy auctions (the stages, `Stage`); over 1NT, 2NT and the three-level pre-empts the responding copies of 3NT, the notrump slams and the quantitative bids act as the coded responses.

- **The game states** (agreed 2026-12-29, `notes/3nt.md`), best first, one priority order (`game states: ...`):
  1. **Major game**: 4M with an 8+ fit proven, or 7+ in one hand (mine, or partner's shown; not past a fit in the other major), and game values. Not as a first response, where raises, transfers and Jacoby show the fit first and 4M can be a splinter.
  2. **Shapely major game** (`major game: shapely`): a 9+ fit and a singleton or void (mine or partner's shown), 22+ proven. Marked `.shape_game()`, so the goal checker doesn't judge its hands by points.
  3. **Notrump game, stoppers proven** (`notrump game`): game values, every major covered between us (`notrump_safe`) or both hands balanced; their suits stopped in competition.
  4. **Minor game**: 5m with a 9+ fit and game values, or an 8+ fit and 28+; never a pull from our 3NT.
  5. **Notrump game, stoppers unproven**: game values, no major's stopper disproven (partner showed none and I don't cover it).
  6. **5-2 major game** (`major game: 5-2`): a 7-card major fit and game values.
  7. **4m escape** (`minor escape: 4m`): game values, a major's stopper disproven, a 7+ minor fit (ideally 8+); partner bids 5m by the minor game.
  8. **Notrump game, last resort**: game values and nothing else, rather than stop short.
  States 2 and 5-8 are in continuation and messy auctions (not competitive support, where I haven't bid; not game-forced competitive auctions, which have their coded menu), keep out of the opponents' suits, and never pull our own game except the relay's 3NT after 1M-1NT-2NT, which denies a stopper. Over our 1NT and 2NT openings the major game, the minor game and the unproven 3NT are responder's too (`(responding)` copies). The game's suit: the longest proven fit, then the more even split (4-4 before 5-3 before 6-2), then the higher. Lines that check stoppers end here: a "no stopper" bid disproves 3NT, and the escape follows (the coded escapes went).
- **Notrump slams and quantitative invitations** (2026-12-12): 6NT with 34 proven, 7NT with 37. Only directly over partner's natural notrump (not artificial) with partner's points shown within 3, and no major agreed: 4NT invites 6NT where 34 is possible but not proven, and 5NT invites 7NT likewise at 37 (34 proven). So 1NT, 2NT and 1m-1M-1NT, not after fourth suit forcing, a suit rebid, or opposite an unlimited hand; 1x-1y-2NT (18-21, artificial) and 2♣-2♦-2NT (22+) don't qualify here; partner accepts through the generic slam once the points are proven, and declines 4NT by passing, 5NT by 6NT. No shape gate; every other node (key cards, fit lines) outranks them, and a major game comes before 4NT. With a major agreed, 4NT stays key-card.

**Game values** (`knowledge::game_values`) are a partnership fact whose bar the compiler sets per position (`Authored::game_bar`), read against what partner has shown, so no node writes a threshold:

- Mandatory: 25 proven, or 24 proven with 27 still possible (`GameBar::MANDATORY`). So 10 opposite a 15-17 1NT, and nothing opposite a decline.
- Accepting, when partner's last bid is declared `invites`: 24 proven (`GameBar::ACCEPT`). So 13 opposite 11-12, 16 opposite 8-9.
- Exceptions as data (`Margin::wider_for_bidding`, in `games::margin`): 23 for responder opposite opener's 15-17 invitations (8 accepts: shape), 22 after a splinter and throughout a strong 2♣ auction, 24 over a 2NT opening and after the weak twos' asks are answered (no room to invite).

Every other node outranks the generic games (`Discriminator::last`), so 3NT is what's left when nothing explores. The checker's "ruled out" uses the same bar. Positions where no hand can make any bid aren't compiled (implicit passes), which keeps the generic games from doubling the tree; they still cost about 50% more compile time than before (13s for `findings`).

Some answers moved with the derived bar: after 1M-3M opener bids game with 18+; after 1M-1NT-3M responder with a doubleton accepts in 3NT (flagged when opener has six); stoppers no longer gate 3NT (they stay a quality check).

**Leo's ranges** (`blocks/constructive/strength.rs`): opener min 12, low 13-14 (accepts), invite 15-17, game force 18-19, strong 20-21; responder low 6-8, accept 9-10, invite 11-12, game force 13+.

**Lines** (`blocks/constructive/major_games.rs`):

- Raise in a fit to 2/3/4 by opener's band (after a raise or a major 1-over-1, so 1H-1S too); responder invites (11-12) or bids game (13+) after opener limits; acceptances.
- After 1M-1NT (forcing; agreed 2026-12-10): 2♥ over 1♠ = 12-17 (mostly 12-14), 4+ hearts, five spades (six only at 12-14); 2♠ over 1♥ = the reverse, 15-17, five hearts and 4+ spades, inviting and not forcing; else 2 of the better minor = 12-17 with five in the major (the longer minor, with equal length diamonds at 4+, else clubs: so 5-3-3-2 bids its three-card minor, and 4=5=2=2 bids 2♣ on two); 2M = 12-14, 6+; 3M = 15-17, 6+; a jump in a new suit = 18-21, 5-5, game forcing (responder: the game states, so 4M with three, a stopped 3NT, 5m, an unstopped 3NT); 3NT = 18+, balanced or five-four with a minor, the other major stopped (2026-12-29; responder 4M with three); 2NT = 18-21 otherwise, game forcing, then 3♣ relay or 3M with 11-12 and support. Over the relay opener bids 3M with 6+, else 3♦ (4+, denying the other major's stopper) or the other major (4+), else 3NT (balanced, or clubs, denying the stopper); responder over 3♦ or 3NT passes or bids 3NT with the stopper, else the game states (the 5-2 4M, 4m), pulling the relay's 3NT. Over the 2-level rebids responder confirms a fit at 3 (11-12; over the 12-17 second suits a 12 invites too rather than bid game on 24, 2026-12-29) or bids 2NT (11-12, no major fit); opener passes 2NT with 12 and bids 3NT with 13+. Over the better minor, 3m = 9-10 with 4+ diamonds or 5+ clubs (2026-12-29), inviting 3NT, which opener bids with 15+ (TODO: minor games, and choosing 3NT or 5m). So some 15-17 openers can't invite a 9-10 responder without a fit in the better minor. TODO: 18-19 with a six-card major (today 2NT); responder's corrections over the reverse; 1M-3m (11-12, six of my minor, the invitational jump) continuations.
- After 1m-1y (a one-over-one over a minor; agreed 2026-12-10): an opener splinter first (18-19, 4+ of responder's major, a double jump in a singleton or void: 1♦-1♥-3♠ or 4♣, game forcing), then a fit raise, then 1NT = 12-14 balanced (even with four spades), 2NT = 18-21 game forcing (responder: 4M with a fit, else 3NT), the reverse (a higher new suit at the 2 level: 15-17, five of mine and 4+ of it, inviting, not forcing: 1♣-1M-2♦, 1♦-1♠-2♥), a second suit cheaply (4+: 12-14 at the 1 level, 12-17 at the 2 level, as 1♦-1♠-2♣) or a major jump (15-17), else the minor at 2 (12-14) or 3 (15-17, 6+). The second suit is 4+ uncontested (2026-12-12: the brief 5+ rule is reverted); once the opponents have bid, opener's reopening new suit needs 5+; a new minor answering the negative double is back to 4+, as standard (2026-12-12). After the two-suiter (2026-12-12): responder 6-10 bids at the 2 level (back to opener's first suit with at least as many of it as the second, or six of mine), 11-12 at the 3 level (a major fit, six of my major, a fit in opener's minor) or 2NT; after the 2-level preference opener invites with 15-17 by raising it to 3, and responder accepts like any 15-17 invitation.
- After 1m-1M-1NT (`notrump_games.rs`): 2M = five cards, 11-12, inviting (opener: 4M with three, 3NT without, 13-14); 2♠ after 1m-1♥ = 4-4 majors, 11-12 (4♠, 3NT, 2NT with 12); 3m = 5+ in opener's minor, 11-12 (opener: 3NT with the missing major stopped, 3 of that major without, then responder 3NT or 4m); 2NT = 11-12 balanced (3NT with 13-14); 3NT = 13+ when new minor forcing has nothing to find; six cards raise (3M 11-12, 4M 13+). The 6-10 six-card 2M rebid is gone: 2M is the five-card invite. Or responder uses new minor forcing: 13+, game forcing, with 4 of the other major or 5 of mine. Opener shows the lower major that works at the 2 level (3 of responder's, 4 of the other) or 2NT; responder bids 4M with a fit, found by `fit` from what opener showed (even 2NT can prove three hearts), else 3NT; opener corrects 3NT to 4♠ holding both majors.

Known findings (tests in `tests/major_games.rs`): the 12-17 second suits after 1M-1NT miss some games opposite 8-10 (1♠-1NT-2♦ passed with five hearts opposite 17 and three: accepted, 2026-12-10); after 2M a responder with a doubleton can't tell 6-2 from 5-2 and may land in 3NT; 1m-1M-1NT with 10-12 and five in the major passes 1NT (NMF needs 13); after 1m-1y-1NT a 4-4 spade fit can hide; responder's continuations after the new minor rebids aren't written yet; 1M-3M has no rebids; the splinter isn't forcing. Inverted minor raises are 11+ with 4+ (confirmed 2026-12-10). After a 2/1, raising partner's minor needs a fit (four over 2♦, five over 2♣, which may be three).

**Stoppers over a minor raise** (`notrump_games.rs`, reworked 2026-12-29): after 1m-2m, opener bids 2M (12-13, not balanced, a stopper in that major and none in the other; inviting), 2NT (every other 12-13: balanced, neither stopper, or both), 3M (14+, one stopper, game forcing), 3m (14+, no major stopper, game forcing) or 3NT (14+, both; the generic game). Over 2M responder bids 3m with 11-12, else the game states (3NT with the other stopper). Over 2NT responder passes 11-12; with game values 3M (one stopper), 3m (none) or 3NT (both). After 1m-2NT: 3NT with 13+ balanced, 3M with 14+ and a stopper, 3m with 12-13 unbalanced. Five-four in the minors without a major stopper shows the second minor: 1♣-2♣-2♦ (12-13; responder 3♣ with 11-12), 1♣-2♣-3♦ or 1♦-2♦-3♣ (14+, game forcing). **After a 2/1** (2026-12-29): opener's 3 of the opened suit denies a stopper in the majors neither of us has bid, 3M (both majors unbid) shows that one only, 3NT all of them; responder's 3 of a minor and 3M the same after opener's 2NT, six-card rebid or new major (2NT there is 13-15 balanced). A failed new minor forcing goes to the game states directly.

**Fourth suit forcing**: after 1m-1M and opener's second suit, the fourth suit is 13+, game forcing, artificial; opener bids 2NT with 12-14 semi-balanced (no singleton or void; a minimum, 2026-12-12), 3NT with a stopper in the fourth suit, else rebids the minor (no stopper; 2026-12-18, when the three-card raise went: a 4-3 fit is a poor game); responder then develops as below. Over opener's minimum rebids, responder otherwise invites with 2NT (11-12) or bids 3NT (13+).

**After 2-over-1** (`two_over_one.rs`), opener: raise partner's major with a fit; rebid six (2M = 6+); jump in a new suit with 5-5 (where the cheapest bid is at the 2 level); a new four-card suit at the cheapest level (2♦/2♥: every 5-4, and 6-4 in the majors, which shows the sixth card next); 2NT balanced; 3 of partner's minor with four. Responder confirms a fit in opener's major at the 3 level (below game, room for slam later), else 2NT waiting after a 2-level new suit (opener then shows the sixth card, else support), else the shared development, else the generic games. Opener raises partner's minor before a new suit at the 3 level (2026-12-18).

**Game forced, no fit: the shared development** (`development.rs`, agreed 2026-12-18; `notes/end-states.md`). After opener's game-forcing 2NT (2/1, 1m-1y-2NT, FSF, failed NMF, Walsh) or new suit after a 2/1, responder: a fit in opener's major at 3; new minor forcing where it's on; six of my major at 3 (opener raises, bids 3NT covered, else 4M); after a 2/1, a new minor at 3 with 5-5; a stopper shown (the generic node, never in my own suit, at most the 3 level, never with a major agreed); else 3 of opener's minor (mine over a major) without a stopper, opener answering 3NT with one, else 4 of partner's minor; else 3NT. Drury hands over too: cue bids are on over Drury 2♣/2♦. Jacoby 2NT: 4M minimum, 3M with 15+ (then 4M). After 1M-1NT-2NT-3♣ and the answer: 4M with a fit, else 3NT.

**After 1m-1NT and 1m-3m** (6-10): opener with 16-17 bids the cheapest major it stops (an invitation, artificial); responder accepts with the generic 3NT, or declines back to the minor; without a stopper opener passes. 18+ is the generic 3NT.

**New minor forcing over 2NT**: after 1m-1M-2NT (18-21) too, at the 3 level; its strength is game values, so 13+ over 1NT and anything over 2NT. **Pre-emptive major** (`jumps.rs`): opener with 18-19 invites with 3M (fit; every balanced hand), 3m (five+ minor, no fit) or 2NT (catch-all); responder signs off in 3M without game values.

**Weak twos' 2NT ask** (`weak_two_responses.rs`, 15+): over the multi, 3♣/3♦ are minimums in hearts/spades and 3♥/3♠ maximums (6-6: hearts, the lower); over the five-four 2♥/2♠, a minimum bids its side suit at the 3 level and a maximum 3M. Responder bids 4M with a fit or 3NT with game values (always opposite a maximum, 17+ opposite a minimum), else signs off in 3M.

**Refining the bar (open).** One threshold minus a margin can't tell "12 opposite 12, game" from "11 opposite 13, invite": both are what partner's range allows. Candidates: a separate must-bid bar (25) from the may-bid bar (24); a bar that depends on the auction (a wider margin where precision is spent, like the 1M-P exception); or the probability of 25+ over the rectangle, weighted by how many real hands each state stands for.

### Competitive bidding (started 2026-11-12)

The space gets complicated fast, so some exactness is traded away: in competition, proofs matter mostly for game and slam, which are rarer.

**Roles.** Opener and responder for the side that opened. For the other side, the **overcaller** is the first of the side to act (bid or double), or the player to call while neither has. Their partner is the **advancer**. So 1♠-P-P-? is an overcaller seat, as 1♠-? is.

**Uncontested by default.** Every node is available only while the opponents haven't bid or doubled since our side first did (`AuctionView::interfered`). So the opening side's system stops after 1♥-1♠, and a 1NT overcall's "system on" stops once the opening side bids again. A node opts in to contested auctions with `.contested()`. With nothing authored after an overcall yet, the opening side passes.

**Doubles** are a call target (`.double()`), bound like any other, so the takeout double binds the opponents' suit. Several nodes may make the same call (a strong and a takeout double). They never need a discriminator, compile to one rule, and the call shows either; its origin lists both (`strong double / takeout double`), and `last_bid_was` matches either.

**Strength that moves** (`src/system/adjust.rs`). A competitive node states its default strength (`.strength(8..=16, cost)`) as if over a one-level suit opening in the direct seat. The auction moves only the minimum, never the maximum:

- **Situation:** named public facts, the first that applies deciding (`Authored::adjustments`). Leo's, for the overcaller (agreed 2026-11-13), matched as auction lines (`system::line`: `1M P 2M P P`, with `x`/`y` any suit, `m` a minor, `M` a major, the same letter the same suit): 1x P 1y +2; 1x P 1y P 1N 0; 1x P 1y P 1N P P -1; 1M P 1N +2; 1M P 2M +1; 1M P 2M P P -5 (-3 balancing, -2 for the fit we presume); 1m P 3M or over a pre-emptive jump response -1; then the balancing seat (a pass would end the auction) -3 and a two-level opening -3; and any other line they've bid +2 (their auction shows more than an opening). Most of their auctions are stronger than a bare 1♥, so these are the cheapest places to come in.
- **Price** (`Cost`), at 3 HCP a level (`hcp_per_level`): `Above(n)` for each level of the bid above n (overcalls from one); `Rank` for the rank of the contract doubled, in bands of five strains that step at the majors (every double asking partner to bid, agreed 2026-12-11): stated over 1♥ to 2♦, 3 fewer over 1♣/1♦, 3 more over 2♥ to 3♦, 6 more over 3♥ to 4♦, and so on. Takeout 12-17 (maximum fixed), so 1♦-X 9, 2♠-X 15 and 3♠-X 18, before situations; negative 8+ (no maximum), so 5+ over 1♦; reopening 9, so 12 over a 2♥ or 2♠ overcall; `Advance` for each level above two that partner needs to bid the lowest unbid suit (the takeout answers' bands); `Free` otherwise.

The shifted range is a plain `hcp` predicate in the compiled rule, so what each bid proves stays exact at every position.

**Pre-emptive bids** (`.preemptive()`: the jump overcall, the competitive jump raise, the pre-emptive major response, the weak five-four 2♥/2♠, the three-level pre-empts; not the multi, which holds 22-23 too) are only made while the opponents may hold 26+ between them, read from what their calls have shown (`Adjustments::preempt_needs`). So no weak two in fourth seat after three passes.

**Overcaller** (`blocks/competitive/overcalls.rs`), over a natural opening (the opener showed 2+ in its suit, so not a strong 2♣ or notrump; the multi below), always available while only the opponents have bid and their contract is below 3NT (agreed 2026-11-13; generic overcalls never reach game level, and their suit bids stay below 3NT). The 1NT and jump overcalls are only over the opening bid itself (direct or balancing). Over their other openings (notrump, strong 2♣, the multi before its major shows) and their 2NT ask over a weak two (2♥-P-2NT; later the notrump defence), the deliberate passes below apply. Ties go in this order:

| Node | Default | Call |
|---|---|---|
| 1NT overcall | 15-17 balanced, their suit stopped | 1NT; Stayman and transfers on |
| Strong double | 18+, any shape; will bid again | X |
| Jump overcall | 6-10, 6+; pre-emptive | 2 of a suit ranking above theirs |
| Overcall | 8-16, 5+ | cheapest level; +3 a level above one |
| Takeout double | 12-17, 3+ in every unbid suit | X; over 1♥ to 2♦, -3 over 1♣/1♦, +3 for each band of five strains from 2♥ |

"System on" is the notrump convention package (Stayman over the overcall, transfers, the replies) and the generic games, which now serve either side once partner has bid. Leo's 1NT-specific invitations stay with the 1NT opening, since a balancing 1NT is 12-17. Minor stoppers are 4+ cards until the base records minor honours.

**States.** *Competitive*: players from both sides have acted (bid or doubled). *Complex*: three or more players have. In the soup, nothing is written yet unless a system is on; many uncontested proofs don't apply in competition.

**First answers** (`blocks/competitive/first_answers.rs`), before the auction is complex. A node can bid Pass on purpose (the penalty pass), which shares the position's default pass, and can need a stopper in every suit the opponents have bid (`.stops_their_suits()`).

- **The cue raise is an invitation by construction** (2026-12-10): made only where 25 between us is possible (my hand and partner's most, as shown) and not proven (partner's least); with game proven, game comes first. Priced by the situation like the other answers. It invites any game: accepting bids 4 of a major, or 3NT in a minor (TODO 5m). So a passed partner's balancing 1♦ (5-11) is never cue-raised by 11.

**Game forcing ends at 3NT or higher** (2026-12-22): a game force may stop in 4♣ or 4♦ (minor games need more), and the forcing check now accepts it. The competitive cue bid forces game: the cue-bidder never passes a minimum answer (`cue-bidder: pass` is gone), and raises partner's major with a fit alone. After 1M-1NT-2m, game needs 25 proven: 12 with a fit invites with 3M (`Margin::without_room`).

**Answering partner's double** (agreed 2026-11-12; 4-card major before notrump, penalty pass at 19, 2026-11-13): the takeout double (advancer), the negative double (opener) and opener's reopening double (responder), the opponent after passing, share one set of answers (`competition::Answers`), in one order: cue bid (game values opposite the double, a four-card unbid major; game forcing) > penalty pass (5+ of theirs, 19+ between us) > partner's suit (reopening only: 3+) > my suit (negative only: 6+) > notrump (the competitive notrumps, their suit stopped) > the longest unbid suit; but with a four-card unbid major a suit comes before notrump. Each kind sets its suit bands and what moves them: takeout and reopening 0-8 cheapest, 9-11 a jump, 12+ a double jump (minor; with a major, cue-bid), +3 to the band for each level above two partner answers at (`Strength::band`); negative (opener, 12+) 12-14, 15-17, 18+, unmoved. A major jump only over a one-level contract. The passed responder has no major jump or double jump. HCP choices are mine, not yet agreed: opener's bands.
- Shared by the advancer (partner overcalled a suit) and the responder (they overcalled or doubled partner's natural one of a suit), in order: cue raise (10-15, a fit, invites), competitive jump raise (5-7, 4+, pre-emptive), competitive raise (6-9, a fit), new suit (8+, 5+, +3 a level above one), notrump, negative double (responder only: 8+ over 1♥ to 2♦ with no maximum, 3 fewer over 1♦, +3 for each band of five strains from 2♥ (`Cost::Rank`), agreed 2026-12-11, 3+ in both unbid suits).
- **Notrump** with their suits stopped, from partner's shown minimum: 1NT at a combined 18, 2NT at 23, 3NT at 25 (over a 12+ takeout double: 6-10, 11-12, 13+; over a one-level overcall, 8+: 10-14, 15-16, 17+). The responder's are free bids: 2 more for 1NT, and 2NT from 23 (over a 12+ opening: 8-10, 11-12, 13+; 2026-12-13, it was 24, which left the 2NT band one point wide, 12 only, so 1♦ (2♣) ? with 11 and clubs stopped passed). Opposite a weak two (6+): 2NT 17-18, 3NT 19+. The advancer's are 2 wide or more everywhere (over a 12+ double 11-12; opposite an 8+ overcall 15-16; opposite an 11+ two-level overcall 12-13).
- Over a cue raise: 3 of our suit declines, 4 accepts (game values, opposite an invitation). In a minor with game values: 3NT with their suits stopped, the minor game at 28 proven, else 5m (`cue raise: minor game`, 2026-12-13; 5m rather than 4m since nothing is written over 4m). It fills the hole the deleted cue-raise 3NT left (seed 85 deal 6 passed the cue bid).
- Over the cue bid (2026-12-14, standard structure; takeout, negative and reopened alike): the doubler bids, in order, a four-card unbid major cheapest (the cheaper with two), a four-card unbid minor cheapest with a minimum (below 16 TP), 2NT with their suit stopped and a minimum, 3NT stopped with 16+, else the cue back. The cue-bidder: 4 of partner's major with a fit (2026-12-22: the cue forces game, so never a pass); 3NT over 2NT, or with their suit stopped; 5 of a minor (7+ between us shown, or four of mine); else 4 of the unbid major the cue promised, so 3NT needs their suit stopped by one of us. The generic major game waits over the cue bid itself. The cue bid needs game values opposite the double, so 12+ over a direct double; in the balancing seat, opposite a passed advancer, the pair may hold only 24.

**Over the multi 2♦** (agreed 2026-11-12). Directly over the 2♦, pass and wait (the artificial overcall menu's `artificial overcalls: TODO`, below; TODO a direct defence: Dixon's sound actions are paused). Once their major shows, the defenders read the auction as a natural weak two (`AuctionView::with_history`): the opponents' latest 2♥ or 2♠ before our side acts is the opening, and their calls before it are passes. So 2♦-P-2♥-? is 2♥-P-P-? (the fourth seat acts at once: Ryall, "you may never get another bid"), 2♦-P-2♥-P-P-? is 2♥-P-P-?, and 2♦-P-2♥-P-2♠-? is 2♠-?. Hacky (2♥ is pass or correct, not hearts), but fine in most cases. After the 2NT ask or a strong rebid nothing is read yet. Sources: Chris Ryall's "Defending the multi", Bernard Magee's glossary, ACBL option 2 on bridgebum, Wikipedia.

**Strong doubler's rebid** (`overcalls::strong_double_rebid`): with game values and a 5+ major, game in it; otherwise cheapest, never in their suit: a 4+ major, else a 5+ minor, else notrump (every other hand, so no stopper). The strong double is always 18+: situations only lower the minimum of bids near their thresholds (the takeout double's, the overcall's), and the rebid repeats the 18+.

**Price: every bid whose level varies pays 3 a level** (`Cost`): the overcall and competitive new suit above 1; the competitive raise and cue raise above 2; the competitive jump raise above 3; the takeout, negative and reopening doubles by the rank of the bid doubled (`Cost::Rank`: -3 over 1♣/1♦, 0 over 1♥ to 2♦, +3 over 2♥ to 3♦, ...); the takeout answers as a whole band. Fixed-level bids don't pay: 1NT overcall, jump overcall (always 2), strong double (18+ anywhere). A raise to 4♥ over 2♠-3♥ needs 12 and stops at 9, so never; a price that crosses the maximum just takes the bid off offer there. Answers are priced only (`.strength_priced`): the overcaller's situations don't move them. A bid whose price leaves no range isn't on offer there, like an illegal call.

**Opener reopens** (agreed 2026-11-12), 1x-(1y or 2y)-P-P-?, priced at 3 a level and not moved by the situation. Short in their suit (0-1): X, 9+ over 1♥ to 2♦, 6+ over 1♦, 12+ over 2♥ or 2♠ (`Cost::Rank`: the rank of what's doubled). With 2+ of theirs, cheapest, in order: six of my suit, a new four-card suit, notrump with their suit stopped; 12+ at the one level, 15+ at two. Otherwise (long in theirs, say) pass. With 18+ TP the double needs no shape (2026-12-13, as the overcaller's strong double), after a six-card or new suit to show and before notrump (doubling first made the 3-level suit bids dead rules). TODO: opener's rebid after the strong reopening double (today it passes partner's answer: 1♣ (1♠) P (P) X (P) 2♣ (P) P). Responder then answers as to any competitive auction (the shared first answers: a cue raise of opener's new suit, say), and the reopening double as a takeout double (below).

**In competition, a proven game comes first** (agreed 2026-11-12: the opponents take room, so get there). A proven major fit with game values bids 4M ahead of every contested node (`games::discriminators`), and the major game is available once I've acted (a double counts) or the auction is competitive, never in their suit. The strong doubler with game values bids 3NT rather than describe, or 4M with five. So the cue raise is 10-15: with more it bids game.

**Known jank, getting to game in competition** (not yet fixed):

- The situations don't stack: the balancing seat over a weak two takes 3 off, as the direct seat does. So 2♦-P-2♥-? (read as 2♥-P-P-?) needs 12 for takeout of hearts (partner may answer at 3♣), and a 10-count 4=0=5=4 passes.

- Over a cue raise the decline is always 3 of our suit; it should probably be the cheapest (P 1♣ P P 1♥ P 2♣ P: 2♥). A balancing 1♥ by a passed hand can never accept (14 needed opposite 10+), and the cue raiser has nothing written after a decline.
- Opener has nothing after responder's competitive new suit: 1♣-(2♠)-3♥ (14, five hearts) is passed by a 14-count with three hearts, missing 28 combined and a fit. Three players have acted, so it's soup.
- ~~Responder has nothing over a weak-two opening's interference.~~ Done 2026-12-13, below.

**Over our weak two, contested** (2026-12-13). The weak two's partner (`2♥ (2♠) ?`) answers with the shared first answers, and its opener reopens (`2♥ (2♠) P (P) ?`) with the reopening menu. Pricing is by side (`Adjustments::sides`, `first_answers::sides`): every strength moves +6 opposite our weak two (partner shows 6-11, not 12+) and -6 on the weak two's own side, the first side that applies deciding, on top of the situation and the price; unlike a situation, it moves the priced answers too. The result at `2♥ (2♠) ?`: the competitive raise, jump raise and cue raise price themselves out (their maximums don't move), so with a fit the raise (8-14, its contested copy) bids 3M, and 18+ (game values opposite 6+) bids 4M; 2NT and 3NT by combined points from partner's 6 (their suit stopped). Judgement calls: the double is **penalties** opposite a weak two (`weak two: penalty double`: 4+ of theirs, priced as the negative double, 17+ over 2♠, before notrump; nothing written after it, so opener passes), since a 5-4 weak two has shown its hand; the competitive new suit is **not offered** opposite a weak two (20+ at the three level is always game values, and nothing follows it), so the games answer; opener's reopening notrump is left out (a weak two doesn't reopen in notrump), while its double (short in theirs, 6+ after the -6, so any weak two) and own suit stay. TODO: an invitation with a fit (11-17 with three trumps passes), and the reopening double's -6 is generous.

### Part scores, roles and deliberate passes (agreed 2026-11-13)

**Writing auctions.** An auction longer than four calls is written in rows of four from the first call, so each column is one player (practice mode's table does this, a column per seat):

```text
1m  P   1M  P
1NT P   P   ?
```

**Roles in competition**, which decide where nodes are written:

| Role | Who | Nodes |
|---|---|---|
| Opener, responder, overcaller | the first actions | openings, responses, overcalls |
| Advancer, competitive responder | partner of the overcaller; responder after interference | the shared first answers: the same nodes, differing only in earlier forcing lines |
| Re-opener, competitive opener | opener when neither advancer nor responder has bid | opener reopens; the weak two opener after interference |
| Messy bidder | anyone, once three or more players have bid or doubled | uniform nodes reading partnership facts: for now compete in our fit, else `messy: pass` (TODO), outside forcing lines (forced answers still come first) |

**Bidding stages** (agreed 2026-12-12; `Stage` in `system/view.rs`). Every position has exactly one stage, computed from the auction view; a double or redouble counts as having bid, passes don't. Every generic node declares exactly one stage (`.stage(..)`), and is available nowhere else.

| Stage | Definition | Examples |
|---|---|---|
| Opening | nobody has bid | `P P ?` |
| Responding | partner has bid, the opponents haven't, my first bid | `1♥ P ?`, `P 1♥ P ?` |
| Overcalling | an opponent has bid, our side hasn't | `(1♥) ?`, `(1♥) P (P) ?` |
| Reopening | I opened, partner hasn't bid, the opponents have | `1♦ (1♠) P (P) ?`, `1♦ (1♠) P (2♠) ?`, `2♥ (2♠) P (P) ?` |
| Competitive support | both sides have bid, I haven't, partner bid first for us | `(1♥) 1♠ (2♥) ?`, `1♥ (1♠) ?`, `1♥ (X) ?`; one shared menu |
| Continuation | the opponents haven't bid, both of us have | `1♥ P 1♠ P ?`, `1♥ P 1♠ P 2♦ P ?` |
| Messy | everything else | `1♥ P 1♠ (2♦) ?`, `1♥ (1♠) 2♥ (P) ?`, the overcaller's rebid `(1♥) 1♠ (P) 2♠ (P) ?` or `(1♥) 1♠ (2♥) P (P) ?` |

The definitions are applied strictly. Competitive support is tested before messy, so the advancer is in competitive support although three players have bid; a responder who passed and now hears opener reopen (`1♥ (1♠) P (P) 2♥ (P) ?`) is too. Opener answering a negative double, and the overcaller over the advancer's Stayman after a 1NT overcall, are messy.

A node whose menu applies in several stages is written once and split with `GenericNode::per_stage`: one node per stage, each with its own `pub const` name, each available only in its stage. The copies answer to the first node's name (`menu()`) in the auction's history and in discriminators, so whatever follows or beats the node treats its copies alike, and the split changes no bid. The compiler reports a node with no stage, and a node whose availability (ignoring its stage) holds in another stage (`findings`). The stage is the first, cheap filter: an ordinary compile (tests, deals, practice) never reads a node's availability outside its stage; only `findings` and `check` do (`compile_checking_stages`), to report strays. Measured 2026-12-12: no gain (`deals 300 1` 117s either way, under load); a profile puts the time in set operations (`span`, `Pred::set`, `within_deal`), not availability.

**Deliberate passes** (`blocks/competitive/part_scores.rs`), each a placeholder that says why it passes: `notrump overcalls: TODO (DONT)` and `artificial overcalls: TODO` (the overcall menus, below), `messy: pass` (TODO messy nodes), `1m-1y-1NT: don't escape` and `1NT: don't escape` (TODO escapes, below). Each comes after every other bid at its position. The compiler treats a position whose only bids are passes as quiet, like one with none: recorded, but two quiet positions in a row end the line, as two silent seats always have. `messy: pass` is only a label (`.label()`): it names the pass where other bids are on offer, and never makes a position by itself, since the messy region is large.

**The overcall menus** (agreed 2026-12-26). Wherever the opponents have bid and our side hasn't, or our only calls are doubles they've since bid over, one of three menus answers, and every pass in them is named:

- **Natural** (`overcalls::natural_menu`): a natural opening (the multi's 2♥/2♠ read as one), their latest bid natural, and not an auction below. The overcalls, takeout and strong doubles, jump overcalls and the 1NT overcall, priced by the situations and d*; below 3NT, and `no competing at 3NT or higher yet` above. Where every bid on offer is out of reach (a passed hand over 1♦ P 1♠ needs 12 for any of them), the point is still a position, its `too weak` pass taking every hand (`Compiler::too_weak_for_all`), and `tree` names the bids on offer.
- **Notrump** (`overcalls::NO_SUIT_SHOWN`): their bids exactly 1NT, 2NT, 2♣, 2♣-2♦, 2♣-2♦-2NT, 2♦-2NT or 2♦-2♥-2NT, showing no suit. `notrump overcalls: TODO (DONT)`.
- **Artificial**: everything else below 3NT (the multi 2♦, Stayman, transfers, Jacoby 2NT, the weak two's 2NT ask). `artificial overcalls: TODO`, starting with the multi.

**DONT** (agreed 2026-12-29, `notes/dont.md`, `competitive::dont`): over their suitless bids (`over_no_suit_shown`), X = one 6+ suit (11+, priced by partner's relay), a suit cheapest = 5+ of it and 4+ of a higher (11+, +3 a level above two), 2♠ = six spades 8-10; d* moves them. The advancer relays (the cheapest bid, `SuitRole::Cheapest`), asks for the second suit (4+ in every candidate, or 3+ and at most one of partner's), asks with 2NT (12+), or bids its own 6+ suit; the overcaller passes or corrects, and answers the ask (after X: six minimum at 3, a maximum 3NT with a minor or 4M; after a two-suiter: 3♣ minimum, the second suit at 3 maximum). Our defence over our 1NT: the shared competitive menu (`first_answers::responding`) and a takeout double of their suit, answered as a negative double.

**Interrupted doubles** (agreed 2026-12-26; `view::read_interrupted`). A double counts as our side's action until an opponent bids over it, before our side bids again; then the seat about to call reads it as a pass for its stage, role, who has acted and the lines, while what the double showed stays shown, so d* reads it (a takeout double's 12-37 counts as 12-22). Only a bid interrupts (redoubles: later). So 1♥ X (2♥) ? and 1♥ P 2♥ X (3♥) ? are back in the overcall menu (and 1♥ P 2♥ X (3♥) P (P) ? may double again); 1♣ (1♠) X (2♠) ? is opener reopening; 1♣ (1♠) P (P) X (2♠) ? is responder's competitive support; 1♥ X (2♥) 3♦ (P) ? is the doubler in competitive support, as if partner had overcalled. The reopening double's answers gain the double jump after responder's own interrupted negative double (1♥ (1♠) X (2♠) X (P) ? with 15+: 5m), and the takeout double's answers reach a three-level contract (2♠ X (3♠) X (P) ?). Separately, the advancer whose RHO doubles partner's overcall answers as if RHO had passed ((1♣) 1♦ (X) ?: raises, cue raise, new suit, notrump; no negative double).

**What a pass means** (agreed 2026-12-08; `blocks/passes.rs`, `PassKind`). There's no default pass: every pass is named by the nodes that make it, each of one kind, and a pass none names is unauthored.

- **Authored**: passed on purpose where the system has nothing better yet, saying why: the placeholders above, and the generic `no development coded` (partner's natural, non-forcing bid, nothing written after it), `no competing at 3NT or higher yet` and `doubled: no rescue coded`. These last three only name a pass where no bid is on offer and no other node names it (`.nothing_else()`).
- **Too weak** (`too weak`, 2026-12-12): where strength alone decides and the hand can't afford any bid on offer: opening, a first response to partner's natural bid, a first overcall, or accepting partner's invitation (a bid declared `invites`).
- **To play** (`to play`): partner's last call a natural, non-forcing bid, not below game in a game-forcing auction, and we'd rather play it than pay for the development on offer (except where it's too weak). After our major game it's to play, since 4NT is on offer.
- **Can't compete** (`can't compete`): the opponents called last, and we can't afford the competing bids on offer. There should always be some: where nothing is on offer it's a hole, or an authored placeholder.
- **Punitive**: partner doubled their contract (the penalty passes).

To play and can't compete decline something, so they only name a pass beside bids; where nothing is on offer (an implicit pass: the point isn't compiled), only an authored or punitive pass can. The compiler records every pass and what names it (`Compiled::passes`), and `cargo run -- passes` reports them, then the unauthored ones by situation. On adding the kinds (no call changed): 208 first-seat points unauthored, all real holes: the overcalling side after opener reopens (1♠ 2♥ P P 3♦ ?), opener with no reopening over their 1NT (1♠ 1NT P P ?), and a few after partner's artificial bids (1♠ P 1NT P 2♣ P ?, responder after the 12-14 balanced 2♣; Stayman by the 1NT overcaller's partner with a weak hand) or reopening double.

**Answering partner's double in the messy auction** (2026-11-13): a takeout double of their two suits (P-P-1♦-P-1♠-P-2♠-X-P) is answered like any takeout double, while their contract is at the two level, without the cue bid (the advancer passed before). The penalty pass binds to the suit of the contract doubled, not any suit of theirs.

**Layered universe** (2026-12-08). The base (HCP, upgrade, lengths, short-suit stoppers: 81,488 states since 2026-12-30) serves the whole tree. A key-card layer per major as trumps refines each base state by its aces and that major's king and queen (242,069 states each, 147,166 before the upgrade; `HandState::keys`, unknown in the base, and tracking only its major's honours), built on first use. Sets move between layers exactly (`Universe::convert`), and the deal bounds a layer too: four aces between the hands, the trump king and queen in one hand each. A position is compiled in the layer of the agreed major only where a node reading key cards (`.key_cards()`) is on offer; each rule records the layer its call leads into (`Position::leads_into`): only the key-card nodes' calls stay in the layer, the rest go back to the base, and the checker follows the same record. The cost of going back: a call there may prove something about key cards (a 4♠ that didn't ask holds none) which the base forgets, so a few lines below it no deal reaches. Checks that read only base facts (goals, forcing, natural or artificial) take the analysis projected to the base (`Analysis::in_base`). Cost: about 3,200 positions in a layer, each about 5 times the work; practice starts in about 22 seconds, not 10 (about 55 with total points, 2026-12-11: twice the states and a third more positions). TODO: sparse sets for the layers' few-hand positions (the answers and decisions), which pay for the whole layer's size.

**Controls layer** (2026-12-12). Like the key-card layer: `Layer::Controls` refines each base state by each suit's ace and king (`HandState::controls`, unknown elsewhere), giving controls (A=2, K=1, `control_count`) and per-suit `SuitControl` (first round: the ace or a void; second: the king or a singleton) for the cue bids to come. Built on first use; the deal bounds it too (each ace and king in one hand). Nodes reading it say `.controls()`; a position is compiled there only where one is on offer, which is only responder's first bid over 2♣, and only those nodes' calls keep the line there (the opponents' next call, after which everything is back in the base). Vocabulary: `controls(counts)`, `suit_control(suit, at_least)`.

**One slam layer** (2026-12-13). The two key-card layers and the controls layer are now one, `Layer::Slam`: each base state refined by each suit's ace and king and each major's queen (`Controls`, unknown in the base). Key cards for either major (aces plus its king), the trump queen, controls (A=2, K=1) and first/second-round control (with the lengths) all derive from it. 1,219,992 states (the key-card layers were 241,989 each, the controls layer 627,002; a per-major variant with one queen would be 884,853), built in about 0.7 s. Positions compiled there: 6,612 of 41,356, unchanged. Cost: an uncached compile went from about 33 s to about 78 s (set work grows with the layer: the key-card positions are 5 times bigger). The deal bounds it per card: each ace, king and recorded queen in one hand. Nodes still say `.key_cards()` or `.controls()`; both mean this layer (key-card nodes enter it only with a major agreed). TODO: sparse sets for the layer's few-hand positions.

**Cue bids** (2026-12-13, `slam.rs`). With a major agreed and 28+ TP between us proven (the cue may itself prove it, and forces game), the cheapest 4-level side suit with first- or second-round control (A, K, singleton, void); skipping denies. Over hearts 4♠ is a cue too. No cue when a side suit is known to be uncontrolled (partner denied it, I lack it). 4M signs off and ends cue bidding; over it the cuer passes (`cue bids: pass the sign-off`) unless it can ask. Not over partner's forcing bid other than a cue (Jacoby 2NT asks for description). The ask (4NT) now needs every side suit controlled between us (mine, or shown by partner's cues) instead of a key card. Public entry: agreed major, 28 possible, uncontested, below 4NT. Cost: 52,240 positions (was 41,356), about 3-4 min uncached compile+check on a loaded machine (was about 1.5 min after the one layer, under 1 min before). NOTE: 28-30 can make slam; the 28 bar may need reform.

**Cue bids by default** (2026-12-29, `notes/3nt.md`): cue values are 28 proven or 27 with 30 possible (the game bar's room, three higher). Cue bids follow any agreed fit unless partner's last bid asks: natural forcing bids, Drury, and every Jacoby answer now allow them. Over opener's Jacoby shortness, responder first shows a singleton or void of its own at the 3 level, cheapest, with slam possible (`Jacoby: responder's shortness`); then both cue bid up the line.

**Back to the major** (2026-12-20, `cue bids: back to the major`). With hearts agreed, 4♠ is past 4♥, so there's no sign-off below it: partner asks with 4NT or bids 5♥, and never passes (it used to pass, playing 4♠ in no fit, or pull to 5 of a minor). The minor game never pulls game in an agreed major. The goal checker needs no list of slam bids: a bid partner never passes counts as forcing, the opponents doubled counts as honouring a game force, and a bid made by both a cue and a game node is judged as a game only for the game node's hands.

**Cue bids agreeing partner's suit** (2026-12-13). Over partner's natural, non-forcing, narrow bid (at most 4 TP wide) with no major agreed, uncontested, 28 possible: a cue bid (same cheapest-control rule) agrees partner's major when partner showed 6+ and I hold the rest of 8, with 28+ from my hand and partner's minimum (`cue bid agreeing partner's suit`, with a responding-stage copy for pre-empts and weak twos). Deal 37 (seed 1): 3♠ P 4♥ P 4NT P 5♦ P 6♠ (was 4♠). Cost: 54,364 positions (was 52,240), 19,654 in the slam layer (was 17,166); an uncached compile about 178 s against 135 s on a heavily loaded machine (load 30-40), so the timing is noisy. Not widened further.

**Slam, a toy** (`blocks/slam.rs`, agreed 2026-12-08). 4NT asks for key cards (1430) in a game-forcing auction or once we've bid game, with a major both of us have shown 8+ cards in, 28+ between us proven, and a key card (asking with none: TODO). Answers: 5♣ one or four, 5♦ none or three, 5♥ two without the trump queen, 5♠ two with it; five can't happen (the asker holds one) and joins 5♣. The asker reads the answer against their own key cards first, then against partner's shown HCP (four key cards need 15, three need 11), else the higher: random deals with 28+ between us make the higher right 89% of the time at 15 HCP and nearly always above. 6 of the major with 4+ key cards between us, else the major cheapest (over 5♠ with hearts, 6♥). The notrump slams by points stay below 4NT. TODO: real slam bidding.

**Formal to-play contracts**, top down. A to-play bid is one partner may pass; forcing bids never are, and below game nothing after a game-forcing 2/1 is.

| Contract | Proves | Status |
|---|---|---|
| Suited grand slam | | TODO: an upgrade of the suited slam |
| 7NT / 6NT | 37+ / 34+ HCP proven (`games.rs`: notrump grand and small slam) | done, HCP only; TODO quantitative invitations. The multi's strong arm reaches 7NT through it. |
| Suited small slam | enough tricks, key cards and controls | a toy: 28+ and 4 of 5 key cards (below); TODO tricks and controls |
| Major game | an 8+ fit and 25 (24 in some places) | done: the highest to-play node for now |
| Shapely major game | after the splinter (22) | TODO: generalise |
| Games after 2♣ | 22 proven (game force) | started 2026-12-11: generic games at 22 all the way after a 2♣ opening; TODO slam (cue bids, controls) |
| Minor game (5m) | | TODO: probably a branch of the 4m escape, failed 3NT games |
| 4m escape | a few minor-heavy lines end there | TODO: generalise |
| 3NT | 25+ | done; doesn't disprove a major fit (reported). It does rule out the shape bids that find one being available; TODO tighten |
| Part scores | everything else | generic part-score nodes: by proof when uncontested (TODO), by expectation in competition (below) |

**What bids say.** Most bids carry information on three axes: shape, fit and HCP. Bids can also be to play, forcing (never to play), or artificial (completing an obligation, like a transfer completion). Many do several jobs: 1♥-2♥ is to play, confirms the fit and bounds HCP; 1♥ explores a major fit, rules out weak hands, and is to play. Some invitations are to play (1♥-P-2♥-P-3♥: partner's pass plays 3♥) and some aren't (1♦-(2♦) cue raise: declining bids 3♦). A decline is a pass that plays partner's contract or a correction to another to play. 1♥-P-2♥-P-3♥-P-P is a pass to play (below). Passes of their contract are either deliberate defence (the part-score fight) or deliberate placeholders ("don't defend here yet").

**Part scores by expectation** (the tables in `src/abstractions/tricks.rs`, the estimates in `src/system/part_score.rs`; both unit tested). Games are bid on proof; competitive part scores can't wait for it.

- Expected tricks in a suit contract, by trumps between the hands and combined HCP, rounded (`expected_tricks`):

  | Trumps | 0-11 | 12-15 | 16-18 | 19-21 | 22-24 | 25-28 | 29+ |
  |---|---|---|---|---|---|---|---|
  | ≤6 | 1.3 | 2.5 | 3.6 | 4.7 | 5.9 | 7.2 | 8.9 |
  | 7 | 2.8 | 4.5 | 5.8 | 7.1 | 8.4 | 9.6 | 11.1 |
  | 8 | 4.4 | 5.9 | 7.1 | 8.3 | 9.3 | 10.5 | 11.7 |
  | 9 | 5.6 | 7.1 | 8.1 | 9.1 | 10.1 | 11.0 | 12.0 |
  | 10 | rare | 7.8 | 8.7 | 9.6 | 10.4 | 11.2 | rare |
  | 11+ | rare | rare | 9.3 | 9.8 | rare | rare | rare |

- Tricks we take defending their 8-card fit (`defensive_tricks`), for the penalty pass and correcting away from doubles (TODO: use it; vulnerability should move it, perhaps 5+ trumps vulnerable, 6+ not):

  | Our trumps | 16-18 | 19-21 | 22-24 |
  |---|---|---|---|
  | ≤3 | 7.3 | 8.5 | 9.5 |
  | 4 | 6.8 | 8.0 | 9.1 |
  | 5+ | 6.2 | 7.3 | 8.2 |

- **How high to compete** (`compete_level`): at equal vulnerability, rather our 8-card fit at the two level with 16-18 between us than their contract. Each moves it a level: vulnerable -1 (TODO: vulnerability isn't in the system yet, so equal), each trump above 8 +1 (up to 10), each band above 16-18 +1 (19-21, 22-24, 25+). Never below 16-18 (TODO: sacrifices). That's one level above the tricks the table says we make (they'd make theirs), except 10 trumps with 22-24 (two).
- **Probable partnership values** (`partner_hcp`, `partner_length`; competing reads the HCP, and counts only the trumps partner has shown): each of the other three seats starts at the middle of the range its calls have shown (its top counted as at most twice an even share, so a seat that's shown nothing starts near a quarter of the deck); all three then move by the same amount, within their ranges, until they hold exactly what I can't see (40 HCP, or 13 cards of the suit, less mine). Rounded. Partner's estimate plus mine gives the band and the fit. Simple, and only as good as the shown ranges: a partner who passes where nothing is written (over a weak two's interference, say) has a wide range, and so a generous estimate.
- **Presuming a fit** is a situational discount, not an estimate (agreed 2026-11-13): when they've found a fit and stopped low (1♥-P-2♥-P-P-?), we're short in their suit and long elsewhere, so a fit of our own is likely though unfound, and their stopping low says partner has values. So the overcaller's minimums there take -2 on top of the balancing seat's -3: a takeout double from 10 (12, +3 for their two-level bid, -5), 2♠ from 6, a three-level suit from 9.

**Competing nodes** (`blocks/competitive/part_scores.rs`), never 3NT or higher (games are proved elsewhere), after every other bid:

- **Compete in our fit** (and a jump to it): the contract theirs at the three level or lower (2026-12-12; it was two) and natural (not over a transfer or Stayman), a suit our side has bid, never in a game-forcing auction; bid it to the level our trumps (mine plus what partner has *shown*: a fit we know of) and the HCP we expect reach, at once (our limit) and once per side. In the messy auction, and the weak two opener after interference (2♥-2♠-P-P: with partner showing no hearts, nothing). A proven fit comes first (2026-12-12): 8+ trumps between my length and partner's shown, so points never stand in for trumps (1♦ (1♥) 1♠ (2♥) with a spade void and 19 no longer bids 2♠). So after 1♥-1♠-2♥-2♠ opener with 12-17 and five hearts opposite a raise competes 3♥ (19-21 between us); after 1♥-X-P-2♣ opener competes only with eight hearts.
- **Competitive game** (`competitive game`, 2026-12-12): where competing in our fit applies and our level reaches four in a major, 4M at once, by expectation: separate from the proven major game, which comes first. It also needs 22+ TP expected between us (the expectation competing uses; 2026-12-12), so nine trumps with 19-21 compete to three, not four: P P 1♠ (2♥) 2♠ (3♥) ? with six spades and 13 TP (20 expected) bids 3♠, with 15 (22) 4♠. In 2,000 random deals it now fires 43 times, not 86. The competitive new suit stops at 4♥: 4♠ was reached only over their 4♥ competitive game (2♦ P 2♥ P P 3♦ 4♥ ?), which the 22 removed. Never 3NT; once per side, with the other competing nodes.
- **Notrump in the messy auction** (2026-12-12): with partner having bid, their natural contract, not game forced, and every suit of theirs stopped: `messy notrump: 1NT` with 19-21 TP expected between us (`expects_combined`, the expectation competing reads), `messy notrump: 2NT` with 22+ expected and 25 not proven, and the notrump game's messy copy (25+ proven), now offered after interference (`contested_with_their_suits_stopped`; uncontested, it was never on offer there). After competing in our fit, before the messy pass. 1♦ (1♥) 1♠ (2♥) ? with -.AT65.A9643.AKQ2 (19, partner's free 1♠ 8+) bids 3NT. Partner's estimate opposite an unlimited response is generous, so 1♣ P 1♦ (1♥) ? bids 2NT from 12 with a heart stopper, and 1NT is rarely reached. Not in reopening (partner hasn't bid; opener's reopening 1NT is there). Positions 32,913 to 41,116 (+24% over the 33,191 at the start of the day; offering 3NT after interference in every messy position, not just over their natural contract, made 43,245).
- **Where the games are written, by stage** (reviewed 2026-12-12). 3NT: continuation, responding, competitive support (uncontested copy; after interference a second copy with their suits stopped, which replaced the first answers' competitive 3NT on 2026-12-13, so every natural 3NT goes through the generic game; the notrump game is available once partner has acted, a double included, so it answers a takeout or negative double), messy (contested, their suits stopped). 5m: continuation, competitive support and messy, contested, never past our 3NT game (`our_notrump_game()`). Not in opening, overcalling or reopening: the generic games need partner to have bid (`has_bid(Partner)`), and in reopening partner hasn't, so game can't be proven short of 25 in one hand. Nothing added: positions were already at +24% over the day's start. Next for speed: memoize positions by (stage, menu, shown knowledge).
- **Book 3NTs** (agreed 2026-12-13; `FixedNode::book_game`, `GenericNode::is_book_game`). A few 3NTs are accepted as known exceptions to the 3NT rules: the 2♣ opener's 3NT over 2♦ (`opener_other`: unbalanced without a five-card major or six-card minor, basically 5-4 minors) and the 1M-1NT-2NT relay's 3NT (`relay_notrump`: balanced, or 5-5 with clubs; a proven major game comes first). They are our 3NT game (`our_notrump_game()`) like any other. TODO: the coming stopper rule (suspect majors) and the `games` suspect-major report skip book 3NTs.
- **Game forced in competition: 3NT** (placeholder): our side made a game-forcing bid and they've bid into it; with nothing else written (a proven major game comes first), 3NT. TODO: the opening side's continuations after interference in a game-forcing auction.
- **Balancing over their fit** (1M-P-2M-P-P, for now): the plain overcalls with the presumed-fit discount above. With the balancing seat's -3 alone, a hand that passed directly could never overcall here (the discount only pays for the extra level).

**Non-competitive part scores** (TODO): keep them simple. After 1m-1M-1NT, escape a bad notrump hand to 2M (six, or perhaps a 5-4) or 2m: `don't escape` for now. Same over 1NT beyond the transfers. After 1a-1b-1c or 2c (opener's new suit): 2b with six (or a 5-4) and 2a (preference) are the natural to-play escapes, and 3b invites with 11-12. Suit part scores have escapes (below); notrump ones don't yet.

**Escapes from unacceptable suit part scores** (`blocks/constructive/escapes.rs`, `tests/escapes.rs`, agreed 2026-12-11). A suit contract is *acceptable* with 6-0, 5-2 or 4-4 or better in trumps (`fit::is_acceptable`; 4-3 and 5-1 are not), read against what partner has shown with `knowledge::acceptable(suit)` (`PairFact::Acceptable`). Where partner's natural, non-forcing, uncontested bid below 3NT can leave us unacceptable, and I've already bid (so never over an opening), the weak hand escapes, cheaper first: back to partner's first suit with 2+ where that's acceptable (1♥-1NT-2♦-2♥), or a six-card suit: one our side has bid (up to the 3 level, 1♦-1♥-2♣-2♥), or a new one that isn't the fourth suit (at the 2 level, or a minor at the 3; the fourth suit is forcing, and a new 3-level major is never made). Every other bid comes first, so invitations and raises keep their places; nobody escapes from partner's escape. These replace the two old `second suit: escape` nodes. `cargo run --release -- unacceptable` (`prove::fits::check_unacceptable`) lists the uncontested lines that can still stop in an unacceptable suit contract (openings passed out excepted), counting (bidder, passer) state pairs independently, so a pair needing 14 cards in a suit can count: 152 lines before the escapes, 120 after (the remaining ones are mostly 4-4-4-1 openers, 5-5 responders with no six-card suit, the fourth-suit case, and the 2♦/weak-two relay lines). TODO: escapes from notrump part scores.

**Public facts the compiler adds to the view**, since only it knows the nodes' properties: whether our side is in a game-forcing auction (`game_forced()`), and whether the latest bid was declared artificial (`last_bid_artificial()`).

**Cost.** Competing reaches far more of the tree: 5,100 positions became 12,800 (the overcaller wherever they bid alone, competing once per side), and practice starts in about 10 seconds, not 4. The compiler now finds each call's node through an index rather than a scan, which was quadratic.

**Side projects**, each separable:

1. A defence to 1NT (and 2NT), and over their Stayman and transfers.
2. A direct defence to the multi 2♦.
3. Uniform messy nodes beyond competing in our fit: doubles of their part score, new suits.
4. Redouble and the opening side's rebids after a takeout double; opener after a balancing overcall.
5. Responder over a weak two's interference.
6. The penalty pass and correcting away from doubles, from the defence table and vulnerability.
7. Vulnerability in the system, moving `compete_level` and sacrifices.
8. Notrump part-score escapes (suit ones are done, above), and named declines: passes that play partner's contract.
9. Slams: suited small and grand slams (tricks, key cards, controls), quantitative notrump invitations.
10. The 2♣ lines' slam bidding (cue bids, controls), 5m games, generalising the 4m escape and the shapely major game.

`cargo run --release -- check` is much faster than a debug build.

**Tests** (2026-12-11). Every integration test is a module of one binary, `tests/suite/` (`main.rs` lists them), so Leo's system compiles and checks once for all of them: `tests/suite/common.rs` holds it (`CONTEXT`, a `prove::Context`) and the shared helpers (`choose`, `has_rules`). A helper never compiles; a test that changes the system builds its own. The `prove` checks each have an `_in` form taking a `Context`. Two tiers:
- **Fast** (`cargo test --release`, about a minute): everything else. While adding a line: the build, its module (`cargo test --release responses::`), and `cargo run --release -- findings`.
- **Slow** (`cargo test --release -- --ignored`, at the end): the CLI tests (each starts the binary), the goal sweeps over the whole system (`major_games`, `game_lines`, the Drury sweeps in `passed_hand`), and discriminator necessity (one compile per discriminator; the cheap version is `findings`' "never decides anything").

**Speed** (2026-12-13). Compiling and checking run in parallel over subtrees (rayon), joined in tree order, so output is unchanged; the goal judge runs in parallel per decision. The compiled and checked system is cached on disk (`src/cache.rs`, `target/bidding-cache/`), keyed by the system's name and a fingerprint of the library source (`build.rs`: a system is mostly closures, so its data alone can't key it; `main.rs`, `practice.rs` and the tests are left out). The test fixture and every CLI command read it; `BRIDGE_NO_CACHE=1` turns it off; a corrupt or stale entry recompiles.

`cargo run -- deals 10 [SEED]` bids random deals with North dealing, and prints the seed so a run can be replayed.

`cargo run --release -- frequency [COUNT] [SEED]` (default 1000 deals, seed 1) bids random deals as `deals` does and, for every generic node, prints the deals using it at least once, that as a share of deals, and its total uses, most used first; nodes never used are listed last. A call credits the nodes whose own condition the hand meets (compiled `Rule::why`), falling back to every node naming it. Passes credit their pass node, `default pass`, or `unauthored pass` where nothing is authored.

`cargo run --release -- practice [SEED] [--silent]`: you bid South (type 1H, 2NT, P; q quits), North, East and West bid the system (`--silent`: East-West pass), and the dealer rotates. A miss shows the system's call, its node and notes, why, and what both calls prove; the auction then goes on with the system's call. When it ends: all four hands, the contract, and what each North-South call proved. **The practice screen** (2026-12-10, `src/practice.rs`) is redrawn in place on every call, about 80 columns wide, laid out like a bridge diagram: North's table on top, West's and East's either side of the auction grid, South's below, each with its hand newspaper-style underneath (mine always, all four once the bidding ends); a table per player of what their calls have proved (TP|HCP, then each suit: `5+` up to ten or more, `8-` from none, `any`), bold where that player has bid (the suit, or anything for TP|HCP), with a column of true values (mine from the start, everyone's at the end); the auction; and for my latest call the node, the flattened branch's logic ("because …") and the node's notes. A pass where nothing is on offer names the pass node that records it (`no development coded`, say). Commands: a call, `help`, `q`; after the bidding, Enter for the next deal or `explain` to step through every call (Enter for the next), the tables following along. The end-of-deal list of what each call proved is gone.

**Current limits.** Rules are Rust data; a file format comes later. Opponents act only as overcallers (above); otherwise they pass. Partnership facts bound partner's hand independently of ours, which can only make them harder to prove. **The deal bounds every seat** (agreed 2026-11-11): after each call, compiler and checker take off each seat's hands that the others' make impossible (`Universe::within_deal`: 40 HCP and 13 cards a suit between the four hands, to a fixpoint). So after 1NT every other seat has at most 25, and 1NT-3NT proves 10-25. Pairs are still checked by ranges, not exact card sharing. A node bid that can't fire at some positions it's available in (a 12+ bid by a passed hand) isn't reported; only one that can't fire anywhere is.

**TODO: sacrifices** (2026-12-11). With total points the deal (40 real HCP) leaves the doubler of our 2-over-1 room to bid on over our 3NT (1♥ P 2♣ X / 3NT P P 4♦); nothing of ours answers it. Left for sacrificial play: when to double them, when to bid on. `tests/suite/responses.rs` pins the five known lines.

## 6. Roadmap

- **V0.** CLI that takes a hand (or PBN deal) and prints private abstractions: HCP, LTC/NLTC, shape, balanced?. Load a board from a PBN file; replay an auction, rejecting illegal calls with the Law name.
- **V0.1.** Public abstractions: replay an auction under a (tiny) system and print each seat's envelope after each call.
- **V0.5.** System file format + compiler + resolver for a small slice (e.g. 1NT opening and responses: Stayman, transfers). The CLI bids a hand; "explain" prints which rule fired and why.
- **V0.6.** Coverage checker (holes/overlaps) on that slice.
- **V1.** Practice loop: random or constrained deal; I bid one seat, bots bid the rest with my system; show the envelope state and where I diverged.
- **Next steps (agreed 2026-11-09):**
  - To-play bidding: work backwards from a desired partnership state, starting with "play when fit". Started 2026-11-10 with the major game (see Goals); next: 3NT, minor games, slams.
  - Competitive bidding: also working backwards from end states ("don't let them play at the 1 level with 22- HCP", "move up a level to improve a 5-2 fit to 5-4").
  - The rest of the conventions: 2♣ lines, Jacoby 2NT continuations, Blackwood 4NT, cue bids (competitive and at the 4 level).
  - Generic handling of wow hands.
  - UI: practice mode against bots that really bid, with the option to expand the bidding tree.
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

## Difference points: d* (2026-12-17, `src/system/dstar.rs`)

Partner's expected strength from what every seat has shown, replacing the hand-written positional adjustments.

- **d of a seat** from its shown TP range [min, max]: (min + max + c)/3 - 10, c the end nearer 10. A range wider than 14 (6+ responses, a takeout double, passes that strong hands make where nothing is written) counts as min to min + 10. A seat yet to call has d = 0; a pass has called.
- **d_me** = my TP - 10 (private). **unbid_opps**: opponents yet to call. **resid** = -(d_me + d_lho + d_rho)/(unbid_opps + 1). **d\*** = ½ resid + ½ d_partner once partner has called, else resid. Partner's expected TP = 10 + d*.
- **Index hands**, the auctions each stage's strengths are stated over, with d* as the compiled system gives it: overcalling `1♦ ?` -2.5 (d_me 0); competitive support `1♦ (1♥) ?` +2.33 (d_me 0; the design notes' 1.75 assumed an 11-17 overcall, ours is 8-16); opener's rebid `1♦ (1♥) P (P) ?` -1.33 (d_me 2, the 12 TP opener; the notes' -3.5 assumed passes of 0-11 and 0-14, ours show 0-29 and 0-15). A test-free check: `dstar` at those auctions prints "requirements move +0".
- **Thresholds** (`Adjustments::position`): a requirement moves by -(d*_here - d*_index), rounded, both taken at the index's reference d_me (so my own hand never enters the shift; within each stage the slope in d_me is the same at the index and almost everywhere else, so this equals "d_me excluded"). Then the price (`Cost`) as before. Applies in overcalling (situational strengths only: the strong double stays 18+), competitive support and reopening (every strength but the takeout answers' bands). It replaces the overcaller's situations (`PLAIN_LINES`, balancing -3, pre-emptive opening -3, their auction shows more +2), the weak two's sides (+6/-6), and the 1♣/1♦ band of `Cost::Rank` (1♣ and 1♦ now price as 1♥).
- **LOTT**, non-vulnerable only (TODO: vulnerability; everything is taken as non-vulnerable): -3 when the opponents' shown minimum lengths add to 8 in a suit, -6 at 9+; overcalling and reopening only.
- **Declining to overcall** (2026-12-22, the user's override, for this case only): a seat that passed the opening on its right and has only passed since reads as at most 11 (`DECLINED_MAX`), though it shows up to 17, when its shown range stops at 17 (`DECLINED_FROM`; a pass of the multi shows anything, waiting, and reads as shown). So in `1♦ P 1♥ ?` partner's d is -2.67, not +1.33, and requirements move one more. Effects: the balancing seat `1♠ P P ?` needs 9 for 2♥ and 10 to double; `1x P 1y P 1NT P P ?` needs 11 at two; the overcall over `1♠ P 2♣` needs 16 (was 12; Δd* -4.5); in `1♣ P 1♦ 1♥ ?` opener's 13 with a stopper expects 22+ again, 2NT.
- **Δd\*** = d* here less the index hand's d*, both at the index's reference d_me; requirements move by minus it, rounded. `dstar` prints it, and practice shows it beside South's d* where a stage is priced by an index.
- **Display**: practice shows a `d` row in every seat's box and South's d* (and the LOTT) above South's hand; `cargo run --release -- dstar [--hand HAND] [CALL...]` prints each seat's range and d, unbid_opps, resid, d*, the move against the index and the LOTT. `minima` prints every competitive node's TP range per position, for diffing.
- **Competing in our fit by d\*** (step 3): the combined TP we expect is my TP + 10 + d* (partner's expected TP kept within partner's shown range), replacing `share()` for strength (`partner_hcp`, `competes`, `competes_to_game`, `rebids_own_suit`, `expects_combined`); `share()` stays for suit lengths. Trumps are unchanged: mine plus partner's shown length, 8+ proven (or six of my own). The competitive game (22+ expected) and the messy notrumps (1NT 19-21, 2NT 22+ expected, 25 not proven) read the same expectation.
- **Generalised** (step 4): opener's rebid (`reopening()`, stage Reopening) is also offered over their raise `1x (1y) P (2y) ?` and over their bid after partner's pass `1x (P) P (1y/2y) ?`, priced by d* against the reopening index; the balancing seat as before. Over two suits of theirs or after a double it waits (the reopening double's answers aren't written over two suits). The cue raise picks the cheaper cue when they hold two suits. Positions 66,431 to 70,560 (+6%). The responder over their takeout double (`1♥ (X) ?`) was already competitive support, so since step 2 it is priced by d* against the competitive-support index. **Deferred**: opener after our negative double (messy; its answers are bands relative to opener's own hand, which d* doesn't price), reopening over two suits of theirs or after a double, and the messy stage generally.
- **Open questions** (2026-12-17): the wide-range rule (WIDEST 14); balancing over their single raise (`1♥ P 2♥ P P`) is gone (d* 0, LOTT -3 is not enough for a passed hand); the weak two no longer reopens and the advancer opposite an 8-16 overcall pays about +3 everywhere; the 1m takeout and negative doubles price as over 1♥.

### Decisions, 2026-12-18

- **Passes are read as shown.** Only a bid or double wider than 14 counts as min to min + 10. Strong hands shouldn't pass, so a pass's maximum is real.
- **No strong passes over 1m (overcall).** 3 of opener's minor is game values, 3+ in the minor, and no stopper in their suit, forcing to game. It replaces the pre-emptive jump raise there. Opener then uses the game-forced menu, whose order is now: major game, six-card suit, 3NT with their suits stopped, our minor fit below game (4m, the fallback; from 2♦ up), forcing pass. Responder's pass in 1♦ (1♥) ? is now 0-11.
- **Index values are the compiled ones:**

  | Index | d* |
  |---|---|
  | overcall, 1♦ ? | −2.5 |
  | competitive support, 1♦ (1♥) ? | 2.25 |
  | opener's rebid at 12 TP, 1♦ (1♥) P (P) ? | −2.83 |
  | **advancer**, 1♦ (1♥) P ? (its own index) | −0.67 |

  The advancer's own index keeps its raises and new suits at the written bands.
- **Doubles over 1♣/1♦ are 3 cheaper,** as a price (`Cost::Rank`): over a minor, partner answers at the same level.
- **The overcall is 8-17.**
- **The weak two doesn't reopen.**
- **The reopened cue bid is gone.** Responder passed, so it can't hold game values.
- **Equal major fits in the game-forced menu:** spades.
