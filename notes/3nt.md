# 3NT rework: checked and unchecked 3NT

Agreed 2026-12-29 (the user's spec, with four answers). Working notes;
`Plan.md` holds what's built. Feedback F1, F5, F6, F7 are folded in here.

## The idea

Requiring stoppers for every 3NT led to crazy lines and clashes. Instead:

- **Unchecked 3NT** ("sus 3NT"): game values are enough. Partner passes:
  no escape, no stopper hunt.
- **Checked 3NT**: a line that asks about stoppers and proves one missing
  may escape (to 4m). Only those lines escape.
- The generic stopper hunt (`notrump game: show a stopper`, `notrump game:
  no stopper, 4m`) goes (answer 1).
- **Stoppers are majors only** (answer 2): minors are never checked.
  "Missing stoppers" means the majors nobody has bid.
- Enough development checks stoppers; it won't be every 3NT line.

## Inverted minors: 1m-2m (11+)

Opener (answer 3):

- 2M: 12-13, a stopper in it, inviting (hearts first). One of two.
- 2NT: 12-13 balanced, or any 12-13 with no major stopper.
- 3M: 14+, a stopper in it (one of two), game forcing.
- 3m: 14+, no major stopper, game forcing.
- 3NT: 14+, both majors stopped.

Responder over 2NT (12-13):

- 3m: 13+, game forcing, no major stopper.
- 3M: 13+, game forcing, one stopper (in the major bid).
- 3NT: 13+, both stoppers.

## 2/1: 1x-2y

Opener:

- 2M (above x and y): 4+. Responder can bid 2NT next, 13-15 balanced.
- 2NT: 12-14 balanced. Responder: 3x delayed fit; 3y no missing stopper;
  3M one of two missing (1♦-2♣ or 1♣-2♦); 3NT both missing, or balanced
  (balanced opposite balanced).
- 2x: 6+ x. Responder: 2NT 13-15 balanced, 3x fit, 3y no missing
  stopper, 3M one of two missing, 3NT both missing.
- 3y: a fit in y (3+ hearts, 4+ diamonds, 5+ clubs). Responder: 3x delayed
  fit, or 3NT (unchecked).
- 3x: none of the missing stoppers.
- 3M: one of two missing stoppers (1♦-2♣ or 1♣-2♦).
- 3NT: both stoppers.

Many of these nodes can be shared between opener and responder; mostly a
question of order.

## 1m-1M-2NT

- 3 of the other minor: NMF, 5M or 4-4 majors. Bid the lower major first.
  Failing to find a major: 3NT (unchecked).
- 3M: 6+.
- 3m: missing the other major's stopper.
- 3NT: the other stopper.

## Fourth suit forcing: 1♣-1♥-2♦-2♠, say

- 2NT: 12-14. Responder: NMF, 3M with 6+, else 3NT (unchecked). Or 3 of
  the original minor: no stopper in the fourth suit.
- 3 of the original minor: no stopper in the fourth suit.

## Walsh: 1♣-1♦-1NT-2♥ (answer 4: Walsh, the other major)

- A fit in the major: raise.
- No fit: 3♣ = no stopper in the other major; 3NT = the stopper.

## More lines (2026-12-29, second message)

- 1m-1M-1NT-2NT (11-12 invite): pass declines; 3m = 13-14, no stopper in
  the other major, game forcing (responder: 3NT with the stopper, else 4m,
  a checked line); 3NT = accept with the stopper.
- 1M-1NT-2M/3M: accepting 3M in 3NT with game values and no stopper is
  fine (an unchecked 3NT).
- 1M-1NT-3x (5-5, 18+, game forcing): the generic game states, in order
  (below).
- 1M-1NT-3NT: 18+, balanced or 5-4 with a minor and the other major
  stopped. Responder can bid 4M; cue bids can prove the fit.
- 1M-1NT-2NT (18+, game forcing, not 2M/3M/3NT): responder 3M delayed fit,
  else the forced 3♣. Opener then:
  - 3M: 6+. Responder 4M or 3NT (unchecked).
  - 3♦: 4+ diamonds, no stopper in the other major. Responder: 3NT with
    the stopper, else the game states (4M with two, 4♦/5♦).
  - 3♠ (after 1♥): 5-4 with spades. A stopped 3NT, or 4♠ with four.
  - 3NT: 5-4 with clubs, or balanced, no stopper in the other major.
    Responder passes with the stopper, else the game states.
- 1M-1NT-2m (not forcing):
  - 2NT: 11-12 invite. Opener passes to decline, bids 3NT to accept.
    (Responder with three of the major would have bid 3M, so opener's
    3M-no-stopper reply isn't needed: 3NT always.)
  - 3m: a fit (4+ diamonds, 5+ clubs), 9-10. Opener's 3NT is then 15-17,
    stopped or not; responder may go on to 5m when strong enough.

## Generic game states (the user's write-up, 2026-12-29)

**Where they reach back**, by stage (`Stage`, already disjoint):

| Stage | Generic games and slam bids |
|---|---|
| Opening | no |
| Responding | no: direct game and slam responses are hard-coded nodes |
| Continuation (constructive development) | yes |
| Overcalling | no |
| Competitive support | yes |
| Reopening | no |
| Messy | yes |

They rank below every development bid we've coded. Different generic bids
mustn't clash at the same node unless the clash is explicitly okayed. Okayed:
the strong double and the takeout double; the several 4M and 3NT states (the
same call, in priority order).

**The states, in priority order:**

1. **Standard major game**: an 8+ fit proven, or 7+ in one hand (my own 7,
   or partner's pre-emptive 3M). The current TP range (25+, with the 24
   wiggle room). Cue bids are a stronger version of this state (3 more: 28,
   or 27 with the wiggle room), on by default wherever they don't clash with
   the coded tree, for both players.
2. **Shapely major game**: a 9+ fit and a singleton or void, 22+ TP. Today
   only over splinters; general from now on.
3. **Proven-stops 3NT**: 25+. The major stoppers proven (or both hands
   balanced), and the opponents' suits stopped.
4. **Minor game**: 5m with a 9+ fit and 25+, or an 8+ fit and 28+ (the cue
   bidding range).
   Beyond the game states: **slam interest**, when someone proves 28+ with a
   cue bid.
5. **Unproven-stops 3NT**: 25+. Major stoppers neither proven nor disproven
   (many 3m lines disprove them). The opponents' suits must be stopped.
6. **Crappy major game**: 4M on a 5-2 fit (1M-1NT-3x, perhaps
   1M-1NT-2m-2NT-?).
7. **4m escape**: ideally an 8+ fit; for now 7+.

**Cue bids and shortness** (answer 2026-12-29): open to both opener and
responder. After Jacoby 2NT, e.g. 1♠-2NT-3♣, responder can bid 3♦
(shortness), 3♥, 4♣, 4♦, 4♥ (cue bids need the extra strength, or partner
having started cue bidding: the partnership's strength proven). Cheapest
first: both players bid up the line.

**Inverted minors, more detail**: 1♣-2♣-2♦ = 5-4, 12-13, no major stopper;
1♣-2♣-3♦ = 5-4, 14+, no stopper; 1♦-2♦-3♣ = 5-4, 14+, no stopper. These
help show the 8+ fit for the escape.

Example that needs them: `tree P 1S P 2NT P 3C P` has no shortness or cue
bids for responder.

TODO: the 1M-1NT lines above.

## Status, 2026-12-29

Built: unchecked 3NT; the generic stopper hunt and the coded escapes gone;
inverted minors and 2/1 stopper bids; a failed NMF goes to the game states;
the game states 1-7 plus a last-resort 3NT (`games.rs`), the new ones in
continuation only; `.shape_game()` for the shapely game; the weak five-four's
side suit below the major.

Since (2026-12-29, second pass): the game suit by longest fit, then the
more even split; the states over our 1NT and 2NT; the inverted-minor
five-four bids; the states in messy auctions; the 1M-1NT lines (3NT with
the stopper, the relay's 3♦/3NT denying it, the 4-card diamond raise).

Cue bids (2026-12-29): responder's own 3-level shortness over opener's
Jacoby shortness, cheapest, with slam possible, before anything else; cue
bids after every Jacoby answer and over any natural forcing bid (not one
that asks); cue values 28 proven or 27 with 30 possible.
