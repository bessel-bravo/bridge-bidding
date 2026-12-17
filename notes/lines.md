# Bidding lines under discussion

These are working notes for design discussions. Auctions are written dealer first. `( )` marks the opponents, `?` is the seat to act, and TP means total points.

## 1. Minor game (5m) versus 3NT

- **Now:** 5m needs a proven minor fit and 28+ TP proven. It is never allowed once our side has bid 3NT (`!our_side_bid("3NT")`).
- **Wanted:** never go past a 3NT game *state* to 5m, where the state means 3NT is our contract, bid as a game. Lines that use 3NT for something else can still escape, for example a gambling 3NT: 3NT P 4♣ (pass or correct).
- **Bug it fixes:** 1♣ P 1♠ P / 2NT P 3♦ P / 3NT P 5♣ (responder pulled game to 5♣).

## 2. Second suit needs 5+, in competition only

- **Wanted:** 5+ cards only for a second-suit rebid after the opponents have bid. Uncontested rebids stay at 4+.
  - 1♦ (P) 1♥ (P) 2♣: unchanged, 4+.
  - 1♦ (1♠) P (P) 2♣: needs 5+ (opener reopening with a second suit).
  - 1♦ (1♠) X (P) 2♣: needs 5+.
- **Current state:** the recent change applied 5+ to the uncontested rebids by mistake. It will be reverted.

## 3. Quantitative 4NT and 5NT

- **Now:** 4NT invites 6NT whenever 34+ is possible but not proven, partner's shown range is at most 4 TP wide, and no major is agreed. 5NT invites 7NT the same way at 37.
- **Proposal:** only directly over partner's notrump bid, and only when partner's range is at most 3 wide. 6NT stays at 34 proven.

Lines that keep the invitations:

- 1NT P 4NT (15-17)
- 2NT P 4NT (20-21)
- 1m P 1M P / 1NT P 4NT (12-14)
- 1x P 1y P / 2NT P 4NT (18-19)
- 2♣ P 2♦ P / 2NT P 4NT (22-24)
- 5NT in the same spots, inviting 7NT.

Lines from 2,000 random deals that would lose them:

| Deal | Auction | Why it goes |
|---|---|---|
| 316 | 1♦ P 1♠ P / 2♣ P 2♥ P / 3♦ P 4NT | Partner's range is wide after fourth suit forcing |
| 149 | 1♥ P 1♠ P / 3♥ P 4NT | Not over notrump |
| 228 | 1♣ P 1♥ P / 2NT P 4NT | Stays: responder 13 (opener 18-19) declines |
| 262 | 1♦ P 1♠ P / 2NT P 5NT | Stays: 16 opposite 18-19 |

Also: 1♥ by partner with 15 in responder's hand is never quantitative, since opener is unlimited.

## 4. Deal 25 (fourth suit forcing with 6-4 in the majors)

The agent couldn't rebuild this auction. With opener 6-4 in the majors, our system opens 1♥ and raises spades or rebids hearts, so fourth suit forcing never comes up. If you still have the hands or the calls, the exact line can be checked with `bid`.

## 5. Strong hands that pass because nothing is written

These come from `passes`, in the section "Strong hands (20+ TP) passing below game".

### 5a. Responder over their jump overcall

- **Lines:** 1♣ (2♦) ?, 1♣ (2♥) ?, 1♣ (2♠) ?, 1♦ (2♥) ?, 1♦ (2♠) ?. Responder holds up to 31 TP.
- **What exists:** the negative double, which needs the right shape (support for the unbid suits).
- **What's missing:** a hand with its own long suit or a fit for opener, and no double shape, has nothing to bid. For example, 1♦ (2♠) ? with ♥AKJxxx and 14 has no 3♥.
- **Options:** an approach like 5b — a new suit (forcing, priced by level), a raise of opener (competitive and invitational/cue), 2NT/3NT with a stopper.

### 5b. Over an overcall of our weak two

- **Lines:** 2♥ (2♠) ?, 2♥ (3♣) ?, 2♥ (3♦) ?, 2♠ (3♣) ?, 2♠ (3♦) ?, 2♠ (3♥) ?. Partner of the weak two holds up to 34 TP and passes ("can't compete").
- **Proposal:** reuse the shared competitive answers (first_answers: competitive raise, jump raise, cue raise, new suit, notrump, negative double) with positional adjustments. Then 2♥ (2♠) ? is handled like 1♥ (1♠) ? opposite a narrower, weaker partner:
  - **Competitive raise:** the "fit" is easier (partner shows 6), and the strength bands drop by the gap between an opening (12+) and a weak two (6-10), about 6.
  - **Cue raise / 2NT ask:** game try or game forcing.
  - **New suit:** forcing, 5+ cards.
  - **Negative double:** probably not needed opposite a weak two; penalty-ish instead.
  - **3NT / 4M:** game values proven.

Test case (seed 85, deal 28): P 2♥ (2♠) P (P) P, with South holding AT.QJ.K872.AKQ82 (20) opposite 6-11, which proves 26+ with ♠A stopped. It should bid 3NT; today it passes as "can't compete".

### 5c. Strong 2♣ after interference

- **Interference over 2♣ itself:** not written.
- **Interference later:** passing is the only option. For example:
  - 2♣ P 2♦ P / 2NT (3♠) P (P) ?
  - 2♣ P 2♦ P / 2NT P 3♣ (3♥) ?
  
  Both are marked "messy: pass" and hold up to 33 TP. Nothing about competing after a strong 2♣ has been written.

### 5d. After our negative double

The strong hand here is the **doubler**, not opener. The negative double is 8+ with no upper limit. Opener's answer is passed because the doubler has no next bid written:

- 1♦ (2♠) X (P) / 3♣ (P) ?
- 1♦ (2♥) X (P) / 2NT (P) ?
- 1♣ (2♦) X (P) / 2♥ (P) ?

The doubler holds up to 31 TP. These are marked "no development coded". The missing piece is the doubler's rebid: pass at a minimum; raise or 3NT with game values; cue bid with a strong hand.

### 5e. Fine for now

- Defence to the multi: (2♦) ?, up to 37.
- Defence to their 1NT, up to 29.

## 6. Deal 64 (seed 1): 1♦ (1♥) 1♠ (2♥) ?

- **Opener:** -.AT65.A9643.AKQ2, 19 TP. It bid 2♠ with a void through "compete in our fit". That node trades points for trumps (17+ TP is enough with any length), which is a bug. It needs a proven 8+ card fit first. This fix is now part of the stage work.
- **3NT:** isn't on offer here. With E's 1♠ (8+), we have 27+ proven and ♥A stopped, but the notrump game node isn't available in this messy position, and neither are notrump bids generally. Candidate: the notrump game (3NT with their suits stopped and game values proven) in the messy and reopening stages.

## TODO: "list bids"

At any point in an auction, list the nodes on offer from the calls alone, without the hand: each node's call, its short meaning, and its rank. `tree` already prints this list, after the hand-dependent if/else, as "nodes available here", but it's hard to read. It shows the raw availability formula. Better: show only the available nodes, each with its call and its notes, in preference order.

## 7. Deal 66 (seed 1): 1♦ P 1♥ P / 2♣ P ?

- **Hands:** responder (West) has A832.QJ63.73.K96 (10 TP). Opener shows ♦4-5 and ♣4-5, 12-17.
- **What happens:** West passes 2♣ with three clubs, which is right by the preference rule (2♦ needs at least as many diamonds as clubs). The fit is 4-3 or 5-3.
- **When it goes wrong:** with opener 4-4 in the minors, the contract is a 4-3 fit. 2♦ would be no better (4-2), and 1NT is gone. The only fix is upstream: what opener rebids with 4-4 minors, or 4-1-4-4.
- **Status:** an accepted unacceptable line, as long as uncontested second suits stay 4+ (your call: 5+ only applies when reopening).

# Queue (kept current)

## Done overnight (2026-12-12)
- Generic invite in a fit (invites.rs). It replaces pre-empt: 3M and the opener/responder invite nodes. Band change: opposite opener's 12-17 second suit, responder invites with 8-11 (was 11-12).
- 2/1 rebids: 2NT = 12-14 balanced. 18-19 balanced bids 4NT quantitative, because 15-17 balanced opens 1NT, so a 3NT rebid can't occur.
- 3NT stoppers, first slice: after 1x-2/1-new suit, responder's waiting 2NT promises both majors covered, otherwise 3m; opener bids 3NT with the stopper, otherwise 4m. Deal 69 now stops in 4♣.
- Still to do: the general rule on the notrump game node (25+ and both balanced, or every suspect major stopped); stopper showing after 1m-2NT; a report of lines reaching 3NT with an unstopped suspect major.

## Running
- **Agent:** 5m game state; second suit 5+ in the reopening stage only (uncontested rebids reverted to 4+); quantitative 4NT/5NT limited to partner's natural notrump, 3 wide, with 6NT at 34.
- **Agent:** compete in our fit (8+ fit proven, over their 3-level contract, competitive game 4M), then explicit Stages (each node in exactly one stage, migration with zero diff).

## Next
- **Weak-two and competitive job.** Done 2026-12-13 (see Plan.md: weak twos, "Over our weak two, contested", notrump, opener reopens, over a cue raise).
  - Over our weak two, uncontested: 2M-3M is a pre-emptive raise (barrage, not invitational).
  - Over our weak two, contested: the shared competitive menu with positional pricing: +6 for the side opposite the weak two, -6 on the weak two's side (mirroring the overcaller's adjustments). Test: seed 85 deal 28 should bid 3NT.
  - Responder's competitive 2NT: 11-12 with their suit stopped, 3NT at 13+. Fix the 1-point band, and check the other levels. Test: seed 85 deal 37, 1♦ (2♣) ? with 65.KQ6.KT76.K942 bids 2NT.
  - Reopening double: 18+ needs no particular shape. Test: seed 85 deal 37, E with Q2.AT84.AQJ84.A7 after 1♦ (2♣) P (P).
  - Not doing: reopening notrump on 5-4-2-2; raising 1♦ with four.
- **Messy game-forced menu (4b).** Done 2026-12-14 (part_scores.rs: game forced in competition: major game, own suit (forcing a round, below game), minor fit (below game), 3NT stopped, forcing pass, then a penalty double when a pass would end it, or 3NT/game in partner's suit over our own contract; and "messy: own suit", 6+ priced as competing with six of mine a fit). Was: In game-forced messy positions, in this order: major game; rebid my own 6+ suit (new node, also in messy positions generally, priced like compete in our fit with my length as trumps); compete in our fit (to game when forced); messy 3NT with their suits stopped; a forcing pass last. This replaces the "game forced in competition: 3NT" placeholder.
- **Takeout cue bid (4a), standard structure.** Done 2026-12-14 (first_answers.rs, "over the cue" and "cue-bidder" nodes; Plan.md, answering partner's double). Was: After (1♥) X (P) 2♥ (cue): the doubler bids a 4-card spade suit at 2♠; else 3m with a minimum; 2NT with a heart stopper and a minimum, 3NT with a stopper and extras; 3♥ cue back with a strong hand. It forces until a suit is agreed. This replaces the 3NT placeholder.
- 3NT and 5m game nodes available in every stage. In messy positions, notrump with their suits stopped: 1NT 19-21 expected combined points (as compete in our fit); 2NT in between: 22+ expected but 25 not proven; 3NT at 25+ proven. Measure positions and test time before and after.
- Done 2026-12-17 (games.rs: `notrump_safe`, `show a stopper`, `no stopper, 4m`; `suspect` report 676 lines to 0). Was: 3NT stopper rules and the suspect-major report. Test case, deal 69 (seed 1): P 1♦ P 2♣ / P 2♥ P 2NT / P 3NT with ♠J5 opposite ♠986. Responder's "2/1: waiting 2NT" is the only branch after 1♦-2♣-2♥, so it should promise a spade stopper, with 3♦/3♣ otherwise.
- Generic continuation invitation: "invite in a fit". In the Continuation stage, a fit in partner's last suit, and game possible but not proven (my points plus partner's shown range, the same `inviting` test the cue raise uses): bid 3 of it. It replaces the per-line invitations keyed on lists of earlier nodes: `pre-empt: 3M` (1♥-2♠-3♠, jumps.rs), `opener invites in a fit` (FIT_SHOWN), `responder invites in a fit` (LIMITED), and probably the 3m/2NT tries over the pre-emptive response (to a generic new-suit or notrump invitation). Do it after the stages.
- 2/1 rebids: opener's 2NT = 12-14 balanced, 3NT = 15-17 balanced, in major and minor 2/1s alike (today 2NT is any balanced hand). Pending your OK.
- Quantitative bids: leave a code comment at the quantitative node. Possible extension later: 1x-1y-2NT (18-21), e.g. 15 bids 4NT (opener passes with 18), 16-17 bid 6NT, 18 bids 5NT, 19+ bids 7NT. Not now: only the notrump-system lines and 1m-1M-1NT.
- Opener answering a negative double: a new minor goes back to 4+ (standard). The 5+ rule is for reopening only, and with partner's double this position isn't reopening.
- If positions grow more than about 25%: memoize positions by (stage, menu, shown knowledge).
- "List bids" view (section 6).
- Strong hands passing with nothing written (section 5): over their jump overcall, over an overcall of our weak two (shared competitive menu with a positional discount), 2♣ after interference, the negative doubler's rebid.

## Waiting on you
- Weak jump overcall: the discount for bidding afterwards.
- Drury passed-hand invite bands: keep, or +1.

## Later
- Cue bids (4 level, game forcing with a fit, lowest first); 2♣ help bids; cue bids after Jacoby.
- Deal 37: slam after a pre-empt (key cards aren't entered after a pre-empt).
- Deal 36: split 3♦ (pre-emptive) from the invitation (cue bid).
- Sacrifices (Plan.md TODO). Notrump escapes. The unacceptable-lines gaps.
