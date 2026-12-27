# Bidding observations

A working list of bidding that doesn't look right. `Plan.md` records what's built; this file is the queue.

**How to use it**

- One item per `###` heading, numbered in order and never renumbered.
- The status goes at the start of the heading:
  - **OPEN**: noticed, not yet discussed.
  - **DECIDED**: we've agreed what to do (write the decision down), but it isn't built yet.
  - **DONE**: built and tested. Add the date and where it lives (a file, a test or a commit), then leave the item alone.
- Write auctions dealer first, in rows of four calls. Put the opponents' calls in `( )` and use `?` for the seat to act. Give hands as `♠.♥.♦.♣` (e.g. `KQ2.A432.KJ432.2`). Strengths are in TP unless the item says HCP.
- A line is enough. I'll fill in what the system does now, why, and the options.

## New

<!-- Add observations here. -->

### 8. DONE (2026-12-26): three overcall menus covering every overcalling position

- **Spec (2026-12-26):** the overcall menu applies when the opponents have bid and our side has made no bid, or only doubles that have since been interrupted (#9). The opponents' auction picks one of three menus:
  - **Natural:** what exists now (takeout double, overcalls, weak jump overcalls, the 1NT overcall).
  - **Notrump:** wherever the opponents haven't shown a suit: 1NT, 2NT, 2♣, 2♣-2♦, 2♣-2♦-2NT, 2♦-2NT and 2♦-2♥-2NT. A hard-coded list for now. TODO: DONT.
  - **Artificial:** the opponents have made an artificial bid. TODO, starting with common ones like the multi 2♦.
- Every pass in these positions is authored. The two TODO menus pass deliberately, with a name that says why.
- **Done:** `overcalls::natural_menu` and `overcalls::NO_SUIT_SHOWN`, with the passes `notrump overcalls: TODO (DONT)` and `artificial overcalls: TODO`. These replace `multi 2♦: wait`, `no defence to notrump yet`, `no defence yet` and `silent defenders: nothing coded`. "Artificial" means their opening or their latest bid is artificial, e.g. 1NT-2♣ Stayman, transfers, Jacoby 2NT or the weak two's 2NT ask.
- **Now:**
  - The natural menu has the right nodes, but its availability is tied to `Role::Overcaller`, `!has_acted(Me)` and `!has_acted(Partner)`.
  - The TODO passes are `no defence to notrump yet`, `no defence yet` and `multi 2♦: wait`.
  - Where no bid is possible, the position has no rules at all (#10).

### 9. DONE (2026-12-26): interrupted doubles

- **Spec (2026-12-26):** a double counts as a bid by our side until an opponent bids over it. This applies to the takeout, negative and reopening doubles alike. Once interrupted, the doubler's partner uses the menu it would use if the double hadn't been made, with d* reading the double's range. The double shows 12-37, which d* reads as 12-22 because a range wider than 14 counts as 10 above its minimum.
- **Examples:**
  - 1♥ X (2♥) ? and 1♥ P 2♥ X / 3♥ ?: the overcall menu.
  - 1♥ P 2♥ X / 3♥ P P ?: the overcall menu, so the doubler may double again.
  - 1♥ P 2♥ X / ?: not interrupted, so the messy menu (compete in our fit, major game, 3NT).
- **Was:** after 1♦ X (2♦) ?, partner of the doubler had only 3NT (15+) or pass. (1♥ P 2♥ X / 3♥ is never reached: opener doesn't bid 3♥ there.)
- **Done:** `view::read_interrupted`, recorded in Plan.md under "Interrupted doubles". The doubler's partner at 1♦ X (2♦) ? now has the natural menu, priced by d*: the overcall at two from 6, the double from 7. The old 3NT is gone, because the overcall menu has no game bids.
- **Follow-on:** a new gap, 1♥ P 1♠ P / 1NT P 2♣ P / 2NT X 3♣ 3♦ / P P P. Our forcing checkback auction is passed out in their 3♦ (pinned in `responses::forcing_bids_without_continuations_are_caught_by_outcome`).

### 10. DONE (2026-12-26): P P P 1♦ / P 1♠ ? has no rules

- **Why:** the two-level overcall over 1x-1y needs 12 TP and the takeout double 13. A passed hand holds at most 11, so nothing can be bid, and no pass is authored either. The same holds for P 1♦ P 1♠ ?, P P 1♦ P 1♠ ? and P 1♥ P 1NT ?.
- **Fix:** an authored pass (#8). Separately, should a passed hand come in lighter?
- **Done:** the point is now a position whose `too weak` pass takes every hand. `tree` lists the bids on offer that no hand there can afford. A passed hand coming in lighter stays open, for later.

### 11. DONE (2026-12-26): 1♣ (1♦) X ? has no raise

- **Now:** the advancer has only 3NT, 4♥, 4♠ or pass. RHO's negative double makes three players acted, so the competitive-support answers (raise, jump raise, cue raise, new suit) are switched off and the messy menu applies. Its compete-in-our-fit node needs the contract to be theirs, and here it's our 1♦, doubled.
- **Wanted:** at least competing in diamonds.
- **Done:** the full competitive-support menu (raise, jump raise, cue raise, new suit, notrump), as if RHO had passed. There is no negative double, because the double is taken. See `first_answers::first_answer`.

## Open questions from the last round

### 1. OPEN: 1♠ P 1NT P / 2♦ P 2NT P / 4♦ misses 4♥

- **Now:** opener with 13-16 and no heart stopper bids 4♦ ("notrump game: no stopper, 4m"), and responder passes it. That misses 4♥ when responder has five hearts and opener three, e.g. an 11-count 2=5=3=3 opposite a 14-count 5=3=3=2 (25 TP, 8 hearts).
- **Proposal:** with three hearts and no stopper, opener bids 3♥ so responder can raise to game.
- **Test:** `major_games::after_one_notrump_forcing_the_minimum_rebids_are_judged`, the only slow test that fails.

### 2. OPEN: the two-level overcall over 1♠ P 2♣ needs 16

- **Now:** since the declined-overcall override (partner's pass of the opening reads as 0-11, not 0-17), Δd* here is -4.5. That moves requirements up 5, so the two-level overcall needs 16 TP (it used to need 12).
- **Options:**
  - Accept it: their 2/1 is strong and partner has passed.
  - Cap how far d* can move requirements.

## Carried over from the old queue (as of 2026-12-14, not rechecked)

### 3. OPEN: strong hands that pass because nothing is written

- **Responder over their jump overcall:** 1♣ (2♦) ?, 1♦ (2♠) ? and the like. Without the shape for a negative double there is nothing to bid. For example, 1♦ (2♠) ? with ♥AKJxxx and 14 has no 3♥.
- **Strong 2♣ after interference:** for example, 2♣ P 2♦ P / 2NT (3♠) ?. These are "messy: pass".
- **The negative doubler's rebid:** for example, 1♦ (2♠) X (P) / 3♣ (P) ?. It's "no development coded". The doubler needs a rebid: pass with a minimum, raise or 3NT with game values, cue bid when strong.
- **Fine for now:** the defences to the multi and to their 1NT.

### 4. OPEN: 3NT in messy positions

- **Example:** deal 64 (seed 1): 1♦ (1♥) 1♠ (2♥) ?, opener holding -.AT65.A9643.AKQ2. We have 27+ proven and ♥A stopped, but the notrump game isn't on offer in the messy stage.

### 5. OPEN: a "list bids" view

At any point in an auction, list from the calls alone the nodes on offer: each one's call, meaning and rank, in preference order. `tree` prints the raw availability formula, which is hard to read.

### 6. OPEN: waiting on you

- The weak jump overcall: the discount for bidding afterwards.
- The Drury passed-hand invite bands: keep them, or add 1.

### 7. OPEN: later

- 2♣ help bids, and cue bids after Jacoby.
- Deal 37: slam after a pre-empt (key cards aren't entered after a pre-empt).
- Deal 36: split the pre-emptive 3♦ from the invitational cue bid.
- Sacrifices, notrump escapes, and the gaps in the unacceptable-lines report.
- Opener's "3 of my suit = no stoppers" after a 2/1. FSF 3♣.
- Remove the 5 redundant discriminators that `check` reports.
