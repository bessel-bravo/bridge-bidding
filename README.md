# bridge-bidding

A bridge bidding system encoded as rules the checker can prove: every hand has
an answer at every point of the auction. See `Plan.md` for the design.

## Practice rounds

1. Install Rust from <https://rustup.rs> (a recent version: the project uses
   the 2024 edition).
2. Download and build:

   ```
   git clone https://github.com/bessel-bravo/bridge-bidding.git
   cd bridge-bidding
   cargo build --release
   ```

3. Play:

   ```
   target/release/bridge-bidding practice
   ```

   You sit South; partner (North) bids the system; East and West bid it too.
   The first start takes about a minute to compile the system, then it's
   cached. Type `help` at the prompt for the commands.

4. Variations:

   ```
   target/release/bridge-bidding practice 42             # the same deals every time (seed 42)
   target/release/bridge-bidding practice 42 --silent    # East and West always pass
   ```

It needs about 7 GB of memory at peak, so a machine with 16 GB or more.
