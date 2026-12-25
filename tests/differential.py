"""Differential tests: runs two engines side by side and compares their output.

Usage: python3 differential.py REFERENCE ENGINE [part ...] [--count N] [--jobs N] [--seed N]

REFERENCE is the C++ engine, ENGINE is the Rust engine. The parts are

  perft      the 20 positions of perft.sh, count for every root move
  positions  random games, standard and Chess960: FEN, key, checks, legal moves
  fen        valid, unusual and invalid FENs
  eval       static evaluation, with every network of the layer stack
  search     fixed depth, nodes, MultiPV, searchmoves, mate: complete output
  time       use of the clock in games, counted in nodes instead of milliseconds
  strength   searches with Skill Level and UCI_Elo, without the random best move
  options    searches after changes of options, which may clear what was learned
  syzygy     endgames with tablebases: results of probes, complete output of
             searches. Needs --syzygy PATH with tables.

Without a part all of them run. Any difference is an error. Needs only the
Python standard library.
"""

import argparse
import concurrent.futures
import pathlib
import random
import re
import shutil
import subprocess
import sys
import tempfile

START = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
PERFT_SH = pathlib.Path(__file__).resolve().parent / "perft.sh"


def relevant(lines):
    """Without empty lines and messages about threads, memory and the network."""
    return [line for line in lines if line and not line.startswith("info string")]


class Engine:
    def __init__(self, path, options=()):
        self.process = subprocess.Popen(
            [path],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            encoding="utf-8",
            errors="replace",
        )
        for name, value in options:
            self.send(f"setoption name {name} value {value}")
        self.ask()

    def send(self, *commands):
        self.process.stdin.write("".join(c + "\n" for c in commands))
        self.process.stdin.flush()

    def read_until(self, end):
        lines = []
        for line in self.process.stdout:
            line = line.rstrip()
            if line.startswith(end):
                return lines, line
            lines.append(line)
        raise RuntimeError(f"engine ended, last output: {lines[-5:]}")

    def ask(self, *commands):
        """The complete output of commands that finish at once."""
        self.send(*commands, "isready")
        return relevant(self.read_until("readyok")[0])

    def search(self, *commands):
        self.send(*commands)
        lines, best = self.read_until("bestmove")
        return relevant(lines) + [best]

    def close(self):
        self.send("quit")
        self.process.wait(20)


def chess960_fen(rng):
    """A random start position, for each side its own."""
    rows = []
    for _ in range(2):
        while True:
            row = list("rnbqkbnr")
            rng.shuffle(row)
            bishops = [i for i, c in enumerate(row) if c == "b"]
            king = row.index("k")
            if (bishops[0] + bishops[1]) % 2 and row.index("r") < king < 7 - row[::-1].index("r"):
                break
        rows.append("".join(row))
    files = lambda row: "".join("abcdefgh"[i] for i, c in enumerate(row) if c == "r")
    black, white = rows
    rights = files(white).upper()[::-1] + files(black)[::-1]
    return f"{black}/pppppppp/8/8/8/8/PPPPPPPP/{white.upper()} w {rights} - 0 1"


def attacked(board, king):
    """Whether the king is attacked. The board starts with a8."""
    target = board.index(king)
    white = king == "K"
    knight = [(a, b) for a in (-2, -1, 1, 2) for b in (-2, -1, 1, 2) if abs(a) != abs(b)]
    lines = [(a, b) for a in (-1, 0, 1) for b in (-1, 0, 1) if a or b]
    for dr, df in knight + lines:
        for n in range(1, 2 if (dr, df) in knight else 8):
            r, f = target // 8 + n * dr, target % 8 + n * df
            if not (0 <= r < 8 and 0 <= f < 8):
                break
            piece = board[8 * r + f]
            if not piece:
                continue
            if piece.isupper() != white:
                kinds = "n" if (dr, df) in knight else "q" + ("br"[not (dr and df)])
                if n == 1 and (dr, df) in lines:
                    kinds += "k" + "p" * (df != 0 and dr == (-1 if white else 1))
                if piece.lower() in kinds:
                    return True
            break
    return False


def endgame_fen(rng, most=8, largest_clock=99, table=None):
    """A few random pieces, which gives promotions, checks, mates and stalemates.
    With a name like "KQvKR", exactly these pieces for either side."""
    while True:
        board = [""] * 64
        pieces = ["K", "k"] + rng.choices("PPPNBRQpppnbrq", k=rng.randint(1, most))
        if table:
            strong, weak = rng.sample(table.split("v"), 2)
            pieces = list(strong.upper() + weak.lower())
        for piece, s in zip(pieces, rng.sample(range(64), len(pieces))):
            board[s] = piece
        side = rng.choice("wb")
        if any(c in "Pp" for c in board[:8] + board[56:] if c):
            continue
        if not attacked(board, "k" if side == "w" else "K"):
            break
    rows = []
    for r in range(8):
        row = "".join(c or "1" for c in board[8 * r : 8 * r + 8])
        rows.append(re.sub("1+", lambda m: str(len(m.group())), row))
    return f"{'/'.join(rows)} {side} - - {rng.randint(0, largest_clock)} {rng.randint(1, 150)}"


def legal_moves(perft_output):
    return [line.split(":")[0] for line in perft_output if re.match(r"[a-h][1-8]\S*: ", line)]


def random_game(rng, reference, chess960, plies=120):
    """FEN and moves of a random game, with the moves from the reference engine."""
    kind = rng.random()
    fen = chess960_fen(rng) if chess960 else START if kind < 0.6 else endgame_fen(rng)
    moves = []
    if not legal_moves(reference.ask(f"position fen {fen}", "go perft 1")):
        return START, []
    for _ in range(rng.randint(1, plies)):
        legal = legal_moves(reference.ask(position(fen, moves), "go perft 1"))
        if not legal:
            break
        moves.append(rng.choice(legal))
    return fen, moves


def position(fen, moves):
    return f"position fen {fen}" + (" moves " + " ".join(moves) if moves else "")


class Pair:
    """Both engines with the same options."""

    def __init__(self, args, options=()):
        self.options = list(options)
        self.reference = Engine(args.reference, options)
        self.engine = Engine(args.engine, options)

    def compare(self, commands, search=False, clean=lambda lines: lines):
        run = Engine.search if search else Engine.ask
        expected = clean(run(self.reference, *commands))
        actual = clean(run(self.engine, *commands))
        if expected == actual:
            return expected
        diff = [
            f"  reference: {a}\n  engine:    {b}"
            for a, b in zip(expected + ["-"] * 99, actual + ["-"] * 99)
            if a != b
        ]
        report = ["different output", *map(str, self.options), *commands, *diff[:4]]
        raise AssertionError("\n".join(report))

    def close(self):
        self.reference.close()
        self.engine.close()


def chunks(args, work, count):
    """Runs work(seed, n) in parallel until count items are done."""
    size = max(1, count // (args.jobs * 4))
    seeds = [(args.seed * 1000003 + i, min(size, count - i)) for i in range(0, count, size)]
    with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        return sum(pool.map(lambda job: work(*job), seeds))


def test_perft(args):
    tests = re.findall(
        r'^run_test "(.*)" (\d+) (\d+) "(true|false)"', PERFT_SH.read_text(), re.MULTILINE
    )

    def run(test):
        text, depth, nodes, chess960 = test
        pair = Pair(args, [("UCI_Chess960", chess960)])
        out = pair.compare([f"position {text}", f"go perft {depth}"])
        pair.close()
        assert f"Nodes searched: {nodes}" in out, (test, out[-3:])
        return int(nodes)

    # The longest first, so that they do not run alone at the end
    tests.sort(key=lambda t: -int(t[2]))
    with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        nodes = sum(pool.map(run, tests))
    return f"{len(tests)} positions, {nodes} nodes"


def test_positions(args):
    def work(seed, games):
        rng = random.Random(seed)
        chess960 = bool(rng.getrandbits(1))
        pair = Pair(args, [("UCI_Chess960", str(chess960).lower())])
        done = 0
        for _ in range(games):
            fen, moves = random_game(rng, pair.reference, chess960)
            # The position with its history and, set up again, without
            out = pair.compare([position(fen, moves), "d", "go perft 3"])
            plain = next(line[5:] for line in out if line.startswith("Fen: "))
            pair.compare([f"position fen {plain}", "d", "flip", "d", "go perft 2"])
            for n in rng.sample(range(len(moves) + 1), min(12, len(moves) + 1)):
                pair.compare([position(fen, moves[:n]), "d", "go perft 1"])
                done += 1
            done += 2
        pair.close()
        return done

    return f"{chunks(args, work, args.count or 1600)} positions"


VALID_FENS = [
    START,
    "8/8/8/8/8/8/8/K1k5 w - - 0 1",
    "r3k2r/8/8/8/8/8/8/R3K2R w KQkq -",
    "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 99 5000",
    "r3k2r/8/8/8/8/8/8/R3K2R w HAha - 0 1",
    "1r2k2r/8/8/8/8/8/8/R3K1R1 w KQkq - 0 1",
    "rnbqkbnr/pp1ppppp/8/2p5/4P3/8/PPPP1PPP/RNBQKBNR w KQkq c6 0 2",
    "rnbqkbnr/ppp1p1pp/8/3pPp2/8/8/PPPP1PPP/RNBQKBNR w KQkq f6 0 3",
    "8/8/8/K2pP2r/8/8/8/7k w - d6 0 1",
    "8/8/8/K2pP3/8/8/8/6bk w - d6 0 1",
    "7k/8/8/3pP3/8/2K5/8/b7 w - d6 0 1",
    "4k3/8/8/8/8/8/8/4K2R w KQkq - 0 1",
    "8/4k3/8/8/8/8/8/4K2R b K -  3   7",
    "4k3/8/8/8/8/8/8/4K3 b - - 0 0",
    "4k3/8/8/8/8/8/8/4K3 w",
    "4k3/8/8/8/8/8/8/4K3 w ",
    "4k3/8/8/8/8/8/8/4K3 w -",
    "4k3/8/8/8/8/8/8/4K3 w - - x 5",
]

# The C++ engine ends at these, so each needs a new process
INVALID_FENS = [
    "8/8/8/8/8/8/8/8 w - - 0 1",
    "8/8/8/8/8/8/8/K7 w - - 0 1",
    "8/8/8/8/8/8/8/K1k6 w - - 0 1",
    "8/8/8/8/8/8/K1k5 w - - 0 1",
    "8/8/8/8/8/8/8/8/K1k5 w - - 0 1",
    "9/8/8/8/8/8/8/K1k5 w - - 0 1",
    "8/8/8/8/8/8/8/K1x5 w - - 0 1",
    "P7/8/8/8/8/8/8/K1k5 w - - 0 1",
    "8/8/8/8/8/8/8/K1k5 x - - 0 1",
    "8/8/8/8/8/8/8/K1k5",
    "8/8/8/8/8/8/8/Kk6 w - - 0 1",
    "4k3/4R3/8/8/8/8/8/4K3 w - - 0 1",
    "4k3/8/8/8/8/8/8/4K3 w KQkqK - 0 1",
    "4k3/8/8/8/8/8/8/4K3 w z - 0 1",
    "4k3/8/8/8/8/8/8/4K3 w - e4 0 1",
    "4k3/8/8/8/8/8/8/4K3 w - e 0 1",
    "4k3/8/8/8/8/8/8/4K3 w - - -1 1",
    "4k3/8/8/8/8/8/8/4K3 w - - 40000 1",
    "4k3/8/8/8/8/8/8/4K3 w - - 0 -1",
    "4k3/8/8/8/8/8/8/4K3 w - - 0 99999999999",
    "4k3/8/8/8/8/8/PPPPPPPP/PNNNK3 w - - 0 1",
    "4k3/8/8/8/8/8/PPPPPPPP/NNNNK3 w - - 0 1",
    "4k3/8/8/8/8/P7/PPPPPPPP/4K3 w - - 0 1",
    "qqqqqqqq/qqqqqqqq/qqqqqqqq/qqqqqqqq/q7/8/8/K1k5 w - - 0 1",
]


def test_fen(args):
    for chess960 in ("false", "true"):
        pair = Pair(args, [("UCI_Chess960", chess960)])
        for fen in VALID_FENS:
            pair.compare([f"position fen {fen}", "d", "go perft 2"])
        pair.close()

    def outcome(path, fen):
        text = f"position fen {fen}\nisready\nd\nquit\n"
        p = subprocess.run([path], input=text, capture_output=True, text=True, timeout=60)
        # Without the first lines, which name the engine
        return p.returncode, [line for line in p.stdout.splitlines()[1:] if line.strip()]

    for fen in INVALID_FENS:
        a, b = outcome(args.reference, fen), outcome(args.engine, fen)
        assert a == b, f"{fen}\n  reference: {a}\n  engine:    {b}"
    return f"{len(VALID_FENS)} valid and {len(INVALID_FENS)} invalid FENs"


def test_eval(args):
    def work(seed, count):
        rng = random.Random(seed)
        pair = Pair(args)
        done = 0
        while done < count:
            fen, moves = random_game(rng, pair.reference, False)
            for n in rng.sample(range(len(moves) + 1), min(25, len(moves) + 1)):
                pair.compare([position(fen, moves[:n]), "eval"])
                done += 1
        pair.close()
        return done

    return f"{chunks(args, work, args.count or 5000)} positions"


def without_time(lines):
    """Removes what depends on the speed: time, nps, and output of long searches."""
    lines = [re.sub(r" (nps|time) \d+", "", line) for line in lines]
    return [line for line in lines if " currmove " not in line]


def test_search(args):
    def work(seed, count):
        rng = random.Random(seed)
        chess960 = rng.random() < 0.25
        options = [("UCI_Chess960", str(chess960).lower()), ("Hash", rng.choice([1, 16, 64]))]
        if rng.random() < 0.3:
            options.append(("MultiPV", rng.randint(2, 5)))
        if rng.random() < 0.3:
            options.append(("UCI_ShowWDL", "true"))
        pair = Pair(args, options)
        for _ in range(count):
            fen, moves = random_game(rng, pair.reference, chess960)
            pos = position(fen, moves)
            limit = rng.choice(
                [f"depth {rng.randint(1, 12)}", f"nodes {rng.randint(1, 60000)}", "mate 2 nodes 30000"]
            )
            legal = legal_moves(pair.reference.ask(pos, "go perft 1"))
            if legal and rng.random() < 0.2:
                limit += " searchmoves " + " ".join(rng.sample(legal, min(3, len(legal))))
            if rng.random() < 0.5:
                pair.compare(["ucinewgame"])
            pair.compare([pos, f"go {limit}"], search=True, clean=without_time)
        pair.close()
        return count

    return f"{chunks(args, work, args.count or 400)} searches"


def test_time(args):
    def work(seed, count):
        rng = random.Random(seed)
        done = 0
        while done < count:
            # At most a million nodes for a game
            base, nodestime = rng.choice([(200, 1000), (3000, 100), (50000, 20), (200000, 5)])
            options = [
                ("nodestime", nodestime),
                ("Move Overhead", rng.choice([0, 10, 10, 200, 1000])),
                ("Ponder", rng.choice(["true", "false"])),
            ]
            pair = Pair(args, options)
            fen, moves = random_game(rng, pair.reference, False, 80)
            clock, inc = [base, base], rng.choice([0, 0, base // 100, base // 10])
            togo = rng.choice([0, 0, 1, 5, 40])
            # The engine remembers the budget of the game, so use several moves
            for n in range(rng.randint(1, 12)):
                go = f"go wtime {clock[0]} btime {clock[1]} winc {inc} binc {inc}"
                go += f" movestogo {togo - n}" if togo > n else ""
                out = pair.compare([position(fen, moves), go], search=True, clean=without_time)
                best = out[-1].split()[1]
                if best == "(none)":
                    break
                moves.append(best)
                clock = [max(1, c * rng.randint(80, 99) // 100 + inc) for c in clock]
                done += 1
            pair.close()
        return done

    return f"{chunks(args, work, args.count or 300)} searches"


def before_random_choice(lines):
    """Without the best move, which depends on the time of day if the strength is
    limited. If it is not the first one, its line is printed after the last depth."""
    result, last = [], 0
    for line in without_time(lines)[:-1]:
        match = re.match(r"info depth (\d+) .* multipv 1 ", line)
        if match:
            if int(match[1]) <= last:
                break
            last = int(match[1])
        result.append(line)
    return result


def test_strength(args):
    def work(seed, count):
        rng = random.Random(seed)
        for _ in range(count):
            options = [("Skill Level", rng.randint(0, 19)), ("MultiPV", rng.choice([1, 2, 6]))]
            if rng.random() < 0.5:
                options = [("UCI_LimitStrength", "true"), ("UCI_Elo", rng.randint(1320, 3190))]
            pair = Pair(args, options)
            pos = position(*random_game(rng, pair.reference, False, 60))
            pair.compare(
                [pos, f"go depth {rng.randint(1, 10)}"],
                search=True,
                clean=before_random_choice,
            )
            pair.close()
        return count

    return f"{chunks(args, work, args.count or 100)} searches"


def test_options(args):
    network = "nn-36f9fbc7c134.nnue"
    changes = [
        ["setoption name NumaPolicy value none"],
        ["setoption name NumaPolicy value auto"],
        ["setoption name NumaPolicy value 0:zzz"],
        [f"setoption name EvalFile value {network}"],
        ["setoption name EvalFile value missing.nnue", f"setoption name EvalFile value {network}"],
        ["setoption name Threads value 1"],
        ["setoption name Hash value 16"],
        ["setoption name Hash value 2"],
        ["setoption name Clear Hash"],
        ["setoption name Move Overhead value 30"],
        ["setoption name SyzygyPath value nowhere"],
        ["ucinewgame"],
        [],
    ]
    positions = ["startpos", "fen r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1"]

    def run(change):
        pair = Pair(args)
        for pos in positions:
            for go in ("go depth 10", "go nodes 20000", "go nodes -1 depth 9"):
                pair.compare([f"position {pos}", go], search=True, clean=without_time)
                pair.reference.ask(*change)
                pair.engine.ask(*change)
        pair.close()

    with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        list(pool.map(run, changes))
    return f"{len(changes)} changes, {len(changes) * 6} searches"


def test_syzygy(args):
    if not args.syzygy:
        return "nothing done without --syzygy PATH"
    tables = pathlib.Path(args.syzygy).resolve()
    names = sorted(file.stem for file in tables.glob("*.rtbw"))
    assert names and list(tables.glob("*.rtbz")), f"no tables in {tables}"
    # Large tables are rare in a random choice of pieces
    largest = max(map(len, names))
    names = [name for name in names if len(name) == largest]

    def work(seed, count, wdl_only):
        rng = random.Random(seed)
        options = [
            ("SyzygyPath", wdl_only if rng.random() < 0.25 else tables),
            ("Syzygy50MoveRule", rng.choice(["true", "true", "false"])),
            ("SyzygyProbeDepth", rng.choice([1, 1, 4])),
            ("SyzygyProbeLimit", rng.choice([3, 4, 7, 7])),
            ("MultiPV", rng.choice([1, 1, 3])),
        ]
        pair = Pair(args, options)
        for _ in range(count):
            # Up to 5 pieces, or those of one of the largest tables
            table = rng.choice([None, rng.choice(names)])
            pos = position(endgame_fen(rng, 3, rng.choice([0, 99]), table), [])
            pair.compare([pos, "d"])
            if rng.random() < 0.3:
                go = f"go depth {rng.randint(1, 12)}"
                pair.compare(["ucinewgame", pos, go], search=True, clean=without_time)
        pair.close()
        return count

    with tempfile.TemporaryDirectory() as directory:
        for file in tables.glob("*.rtbw"):
            shutil.copy(file, directory)
        run = lambda seed, count: work(seed, count, directory)
        return f"{chunks(args, run, args.count or 2000)} positions, {largest - 1} pieces"


PARTS = {
    "perft": test_perft,
    "positions": test_positions,
    "fen": test_fen,
    "eval": test_eval,
    "search": test_search,
    "time": test_time,
    "strength": test_strength,
    "options": test_options,
    "syzygy": test_syzygy,
}


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("reference")
    parser.add_argument("engine")
    parser.add_argument("parts", nargs="*", metavar="part")
    parser.add_argument("--count", type=int, help="number of games, positions or searches")
    parser.add_argument("--jobs", type=int, default=6, help="engine pairs at the same time")
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--syzygy", help="folder with tablebases")
    args = parser.parse_args()
    args.reference = str(pathlib.Path(args.reference).resolve())
    args.engine = str(pathlib.Path(args.engine).resolve())
    failed = False
    for name in args.parts or PARTS:
        try:
            print(f"{name}: OK, {PARTS[name](args)}", flush=True)
        except (AssertionError, RuntimeError) as e:
            failed = True
            print(f"{name}: FAILED\n{e}", flush=True)
    sys.exit(failed)


if __name__ == "__main__":
    main()
