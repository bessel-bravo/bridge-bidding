# Generic end states

Agreed 2026-12-18. These are working notes; `Plan.md` holds what's built.

## The aim

Every bidding line ends in a generic end-state node:

- **major game**: 4M with a proven fit;
- **notrump game**: 3NT, including the "show a stopper" bid and the 4m fallback;
- **minor game**: 5m;
- **slams**: the slam nodes, quantitative 4NT and 5NT, and key cards;
- **cue bids**: 4-level control bids with a major agreed and 28+ proven (`slam.rs`).

A hard-coded line should get partners to a state, such as fit agreed, game forced, or no fit found, and then hand over to the generic nodes. It shouldn't carry its own copy of the game or slam bids. Where an existing line can feed a generic node, it should.

## Status, 2026-12-18

Built: the shared development (`src/blocks/constructive/development.rs`), Walsh's game-forcing 2M, the FSF changes, 3♦ before 3♣ after 1♥-2♦, and cue bids over Drury. Not yet: opener's "3 of my suit = no stoppers" after a 2/1, responder's 2-level six-card rebid after a 2/1 (2M already exists as opener's), and the inverted-minor rework (kept as is: the user found it good).

## Drury: hand over once the fit is confirmed

The Drury responses (`passed_hand.rs`) set the level, then the generic major game takes over. Cue bids weren't offered over Drury 2♣/2♦, since they're forcing; they are now (2026-12-18).

- Example: South held 19 HCP, could prove 29+ and wanted to cue bid, but the Drury lines offered no way to do it.

## Game forced, no fit yet: shared development

This applies to:

- 2/1;
- Walsh after 1♣-1♦ (responder's game-forcing 2M);
- fourth suit forcing (FSF);
- 1x-1y-2NT (18-19);
- a failed new minor forcing (NMF).

It does **not** apply to the inverted minor (see below).

"Control" here means a **stopper**: a singleton or void is bad for 3NT. A suit already bid naturally with 4+ counts as stopped.

**Opener:**

- **Major fit:** confirm an 8+ fit at the 3 level. This comes first, and leaves room to cue bid.
- **2NT:** 12-14 balanced. Responder can then confirm a fit with six, or use NMF with five of a major or with 4-4.
- **Six cards:** rebid the suit at the 2 level if possible.
- **Second suit:** natural (a reverse needs no extra points). Opener isn't balanced and has no six-card suit, so it holds a second 4+ suit.
- **1♥-2♦-3♣:** 5-5. 2NT (balanced) and 3♦ (4+ diamonds) come first.
- **3 of opener's suit:** no stopper in the missing suits.
- **No 18-19 balanced bid after a 2/1.** Keep that range in reserve for cue bidding later.

**Responder:**

- **Delayed fit:** 3 of opener's major (after a 2/1 with a major, or 1M-1NT-2NT).
- **NMF at the 3 level:** 5 of the major, or 4-4.
- **Six of my major:** 3 of it (then 4M with a fit; 3NT with no fit but a stopper; probably 4M otherwise).
- **3 of opener's minor:** no stopper in the missing suit(s). 3NT shows the stopper.
- **3NT:** the notrump game state, below the searching bids (NMF, fit).
- **A new suit at the 3 level:** 5-5.
- **Both minors bid** (1♦-2♣, say): no NMF, since a major fit is ruled out.
  - 3 of opener's minor: no stopper in either major.
  - 3M: a stopper in one of the two majors.
  - 3NT: both majors stopped.

### The lines

- **1♥ 2♣ 2NT:**
  - 3♥ delayed fit;
  - 3NT ♠ stopper or balanced (balanced opposite balanced is fine), no fit;
  - 3♣ no ♠ stopper (opener 3NT with one).
- **1♦ 1♥ 2NT:**
  - 3♣ NMF (5♥, or 4-4 with ♠);
  - 3♥ six hearts (then 4♥ with a fit; 3NT with no fit but a ♠ stopper; else probably 4♥);
  - 3♦ no ♠ stopper;
  - 3NT ♠ stopper.
- **1♦ 1♥ 2♣ 2♠ (FSF):**
  - opener 2NT 12-14 balanced, then as after 1♦ 1♥ 2NT;
  - 3♣ 4+ clubs (fit in partner's suit);
  - 3♦ no stopper;
  - no 3♥ for now.
- **1♣ 1♥ 1NT 2♦ 2NT (failed NMF):**
  - 3♣ no ♠ stopper;
  - 3NT ♠ stopper.
- **Walsh, 1♣ 1♦ 1NT/2♣/1M 2M:**
  - game forcing;
  - 2M is the Walsh game-force bid, not a fit;
  - 1♣ 1♦ 1NT is balanced and may hold a four-card major;
  - 1♣ 1♦ 2♣ denies one.

## Inverted minor (revise later)

- **1m-2m-2M:** a stopper, 12 TP, invitational.
- **1m-2m-3M:** a stopper, 13+, game forcing.
- **1m-2m-2NT:** no stoppers, 12 TP.
- **1m-2m-3m:** no stoppers, 13+, game forcing.
- With both major stoppers: 3NT.
