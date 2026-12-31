"""UCI smoke tests and opening book tests for Nayeem Chess Engine.

Usage: python3 nayeem.py path/to/nayeem [unittest options]

Needs only the Python standard library and runs on Linux, macOS and Windows.
The upstream suites (perft.sh, reprosearch.sh, instrumented.py) cover the parts
shared with Stockfish in more depth.
"""

import hashlib
import os
import pathlib
import queue
import re
import struct
import subprocess
import sys
import tempfile
import threading
import time
import unittest

ENGINE = None
TIMEOUT = 60

BOOK_SOURCE = pathlib.Path(__file__).resolve().parent.parent / "src" / "book.cpp"


# Reports of the sanitizers. They are looked for in the complete output, because
# without halt_on_error the engine continues and answers as if nothing happened.
SANITIZER_REPORTS = ("Sanitizer:", "runtime error:")


class Engine:
    """A running engine whose output is read by a background thread.

    Leaving the context ends the engine with "quit" and fails the test if it does
    not exit in time, exits with an unexpected code, or printed a sanitizer report.
    """

    def __init__(self, cwd=None, command=None, exit_code=0, timeout=TIMEOUT):
        self.process = subprocess.Popen(
            command or [ENGINE],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            encoding="utf-8",
            errors="replace",
            bufsize=1,
            cwd=cwd,
        )
        self.exit_code = exit_code
        self.timeout = timeout
        self.transcript = []
        self.lines = queue.Queue()
        self.reader = threading.Thread(target=self._read, daemon=True)
        self.reader.start()

    def _read(self):
        for line in self.process.stdout:
            line = line.rstrip("\r\n")
            self.transcript.append(line)
            self.lines.put(line)
        self.lines.put(None)

    def __enter__(self):
        return self

    def __exit__(self, exception_type, *_):
        try:
            if exception_type is None:
                self.quit()
        finally:
            self.close()
        # A report explains a failure better than the missing output it caused
        self.check_reports()
        if exception_type is None and self.process.returncode != self.exit_code:
            raise AssertionError(
                f"exit code {self.process.returncode} instead of {self.exit_code}: "
                f"{self.transcript[-5:]}"
            )

    def close(self):
        """Ends the engine by force if it still runs, and collects its output."""
        if self.process.poll() is None:
            self.process.kill()
        self.process.wait()
        self.reader.join(self.timeout)
        for stream in (self.process.stdin, self.process.stdout):
            try:
                stream.close()
            except OSError:
                pass  # unsent input of an engine that has exited

    def check_reports(self):
        for i, line in enumerate(self.transcript):
            if any(report in line for report in SANITIZER_REPORTS):
                raise AssertionError("\n".join(["sanitizer report", *self.transcript[i : i + 50]]))

    def send(self, *commands):
        for command in commands:
            self.process.stdin.write(command + "\n")
        self.process.stdin.flush()

    def until(self, prefix, timeout=TIMEOUT):
        """Returns all lines up to and including the first one with the prefix."""
        output, deadline = [], time.monotonic() + timeout
        while True:
            try:
                line = self.lines.get(timeout=max(0.01, deadline - time.monotonic()))
            except queue.Empty:
                raise AssertionError(f"no '{prefix}' within {timeout}s: {output[-5:]}")
            if line is None:
                raise AssertionError(f"engine exited before '{prefix}': {output[-5:]}")
            output.append(line)
            if line.startswith(prefix):
                return output

    def silent_for(self, prefix, seconds):
        """Checks that no line with the prefix arrives for some time."""
        try:
            self.until(prefix, seconds)
        except AssertionError as error:
            return "within" in str(error)
        return False

    def ready(self):
        self.send("isready")
        return self.until("readyok")

    def bestmove(self, *commands):
        self.send(*commands)
        return self.until("bestmove")[-1].split()[1]

    def quit(self):
        """Asks the engine to exit, if it still runs, and returns its exit code."""
        try:
            self.send("quit")
        except OSError:
            pass  # has already exited
        try:
            return self.process.wait(self.timeout)
        except subprocess.TimeoutExpired:
            raise AssertionError(f"no exit after quit: {self.transcript[-5:]}")


def last_nodes(output):
    """The nodes searched in the last info line of a search."""
    info = [line for line in output if " nodes " in line]
    if not info:
        raise AssertionError(f"no info line with nodes: {output[-5:]}")
    return int(re.search(r" nodes (\d+)", info[-1]).group(1))


class TestHarness(unittest.TestCase):
    """Checks with a fake engine that problems cannot pass unnoticed."""

    REPORT = "print('WARNING: ThreadSanitizer: data race (pid=1)', file=sys.stderr, flush=True)"
    UNDEFINED = "print('x.cpp:1:1: runtime error: signed integer overflow', flush=True)"

    def play(self, on_go="", on_quit="sys.exit(0)"):
        code = (
            "import sys, time\n"
            "for line in sys.stdin:\n"
            "    if line.startswith('go'):\n"
            f"        {on_go or 'pass'}\n"
            "        print('bestmove e2e4', flush=True)\n"
            "    if line.startswith('quit'):\n"
            f"        {on_quit}\n"
        )
        with Engine(command=[sys.executable, "-c", code], timeout=5) as engine:
            self.assertEqual(engine.bestmove("go"), "e2e4")

    def test_clean_engine_passes(self):
        self.play()

    def test_problems_are_detected(self):
        for name, message, arguments in (
            ("report during a search", "sanitizer report", {"on_go": self.REPORT}),
            ("undefined behaviour", "sanitizer report", {"on_go": self.UNDEFINED}),
            ("report at exit", "sanitizer report", {"on_quit": self.REPORT + "; sys.exit(0)"}),
            ("exit code of a sanitizer", "exit code 66", {"on_quit": "sys.exit(66)"}),
            ("crash during a search", "engine exited", {"on_go": "sys.exit(3)"}),
            ("report and exit", "sanitizer report", {"on_go": self.REPORT + "; sys.exit(66)"}),
            ("hangs at exit", "no exit after quit", {"on_quit": "time.sleep(60)"}),
        ):
            with self.subTest(name), self.assertRaisesRegex(AssertionError, message):
                self.play(**arguments)


class TestUci(unittest.TestCase):
    def test_handshake(self):
        with Engine() as engine:
            engine.send("uci")
            output = engine.until("uciok")
            # The C++ engine, or the Rust port with its version number, which may have a
            # pre-release part such as "-dev"
            name = next(line for line in output if line.startswith("id name "))
            version = r"11\.\d+(\.\d+)?(-[0-9A-Za-z.]+)?"
            self.assertRegex(name, rf"^id name Nayeem ({version} )?Chess Engine( |$)")
            author = next(line for line in output if line.startswith("id author "))
            self.assertIn("Mohamed Nayeem", author)
            self.assertIn("the Stockfish developers", author)
            for option in (
                "Threads type spin default 1",
                "Hash type spin default 16",
                "MultiPV type spin default 1",
                "Ponder type check default false",
                "UCI_Chess960 type check default false",
                "SyzygyPath type string",
                "EvalFile type string",
                "OwnBook type check default false",
                "Book File type string default Nayeem.bin",
                "Best Book Move type check default false",
            ):
                self.assertTrue(
                    any(line.startswith("option name " + option) for line in output), option
                )
            engine.ready()
            self.assertEqual(engine.quit(), 0)

    def test_perft(self):
        # Castling, en passant, promotions and Chess960 castling
        for fen, depth, nodes, chess960 in (
            ("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", 5, 4865609, False),
            ("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1", 4, 4085603, False),
            ("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1", 5, 674624, False),
            ("r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1", 4, 422333, False),
            ("1rqbkrbn/1ppppp1p/1n6/p1N3p1/8/2P4P/PP1PPPP1/1RQBKRBN w FBfb - 0 9", 4, 287739, True),
            ("rbbqn1kr/pp2p1pp/6n1/2pp1p2/2P4P/P7/BP1PPPP1/R1BQNNKR w HAha - 0 9", 4, 890435, True),
        ):
            with self.subTest(fen=fen), Engine() as engine:
                engine.send(
                    f"setoption name UCI_Chess960 value {str(chess960).lower()}",
                    f"position fen {fen}",
                    f"go perft {depth}",
                )
                found = engine.until("Nodes searched")[-1]
                self.assertEqual(int(found.split(":")[1]), nodes)

    def test_special_moves(self):
        for fen, chess960, move in (
            ("4k3/8/8/8/8/8/8/4K2R w K - 0 1", False, "e1g1"),
            ("4k3/8/8/8/8/8/8/4K2R w H - 0 1", True, "e1h1"),
            ("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1", False, "e5d6"),
            ("8/P6k/8/8/8/8/8/4K3 w - - 0 1", False, "a7a8n"),
        ):
            with self.subTest(move=move), Engine() as engine:
                engine.send(f"setoption name UCI_Chess960 value {str(chess960).lower()}")
                self.assertEqual(
                    engine.bestmove(f"position fen {fen}", f"go depth 6 searchmoves {move}"), move
                )

    def test_fixed_depth_is_reproducible(self):
        with Engine() as engine:
            results = []
            for _ in range(3):
                engine.send("ucinewgame", "position startpos moves e2e4 c7c5", "go depth 14")
                output = engine.until("bestmove")
                info = [line for line in output if " depth 14 " in line][-1]
                results.append((output[-1], re.search(r" nodes (\d+)", info).group(1)))
            self.assertEqual(len(set(results)), 1, results)

    def test_fixed_time(self):
        with Engine() as engine:
            engine.ready()
            timings = []
            for limit, minimum, maximum in (
                ("movetime 1000", 0.8, 2.5),
                ("wtime 3000 btime 3000 winc 50 binc 50", 0.0, 2.5),
            ):
                start = time.monotonic()
                engine.send("position startpos", "go " + limit)
                output = engine.until("bestmove")
                elapsed = time.monotonic() - start
                timings.append(f"{limit} {elapsed:.2f}s")
                self.assertTrue(minimum <= elapsed <= maximum, timings[-1])
                if limit.startswith("movetime"):
                    speed = last_nodes(output) / elapsed

            # "go nodes" is checked by the nodes searched: the limit, plus at most 5 % for the
            # nodes until the next check of the limit (at most 529 in 360 trials). The time
            # only guards against a search that does not stop: five times what the speed
            # measured above needs, at least 10 s. An unoptimized build searches about 30
            # times slower, and the runners of the CI differ in speed by more than 1.5 times
            # (#66).
            nodes = 200000
            guard = max(10, round(5 * nodes / speed))
            start = time.monotonic()
            engine.send("position startpos", f"go nodes {nodes}")
            searched = last_nodes(engine.until("bestmove", guard))
            timings.append(f"nodes {nodes} {time.monotonic() - start:.2f}s")
            print(", ".join(timings) + f" ({searched} nodes, guard {guard}s)", file=sys.stderr)
            self.assertTrue(nodes <= searched <= nodes + nodes // 20, f"{searched} nodes")

    def test_stop(self):
        with Engine() as engine:
            for threads in (1, 4):
                engine.send(f"setoption name Threads value {threads}")
                engine.ready()
                engine.send("position startpos", "go infinite")
                self.assertTrue(engine.silent_for("bestmove", 0.5))
                start = time.monotonic()
                engine.bestmove("stop")
                self.assertLess(time.monotonic() - start, 2.0)

    def test_ponder(self):
        with Engine() as engine:
            position = "position startpos moves e2e4 e7e5"
            for end in ("ponderhit", "stop"):
                engine.send(position, "go ponder wtime 1000 btime 1000")
                self.assertTrue(engine.silent_for("bestmove", 1.5), "answered while pondering")
                engine.bestmove(end)

    def test_endless_search_and_new_game_or_go(self):
        # 'ucinewgame' and 'go' wait for the running search in the thread that reads
        # the input, so a search without a limit of its own must be stopped first
        # (Stockfish af27ffb2). 'mate' alone does not limit a search, and neither does
        # the clock of the opponent. The C++ engine of 11.2.0 hangs in every case, its
        # Rust engine after 'go', 'go mate 3' and 'go btime 1000'.
        with Engine() as engine:
            for go in ("go infinite", "go ponder wtime 1000 btime 1000", "go", "go mate 3",
                       "go btime 1000"):
                for then, answers in (("ucinewgame", 1), ("go depth 1", 2)):
                    with self.subTest(go=go, then=then):
                        engine.send("position startpos", go)
                        engine.until("info depth")
                        engine.send(then, "ucinewgame", "isready")
                        output = engine.until("readyok", 10)
                        self.assertEqual(sum(line.startswith("bestmove") for line in output), answers)
            # A search with a limit still runs to it
            engine.send("position startpos", "go depth 10", "ucinewgame")
            output = engine.ready()
            self.assertTrue(any(line.startswith("info depth 10 ") for line in output), output[-3:])

    def test_options_and_new_games(self):
        with Engine() as engine:
            engine.send(
                "setoption name Hash value 64",
                "setoption name Threads value 8",
                "setoption name MultiPV value 3",
                "setoption name UCI_ShowWDL value true",
            )
            for _ in range(5):
                engine.send("ucinewgame")
                engine.ready()
                engine.send("position startpos", "go depth 10")
                output = engine.until("bestmove")
                for line in (" multipv 1 ", " multipv 2 ", " multipv 3 ", " wdl "):
                    self.assertTrue(any(line in info for info in output), line)
            engine.send(
                "setoption name MultiPV value 1",
                "setoption name Clear Hash",
                "setoption name Skill Level value 5",
                "setoption name UCI_LimitStrength value true",
            )
            engine.bestmove("position startpos", "go depth 10")
            self.assertEqual(engine.quit(), 0)

    def test_mate_and_stalemate(self):
        with Engine() as engine:
            engine.send("position fen 7k/5Q2/6K1/8/8/8/8/8 b - - 0 1", "go depth 5")
            self.assertEqual(engine.until("bestmove")[-1], "bestmove (none)")
            engine.send("position fen 6k1/5ppp/8/8/8/8/8/R3K3 w - - 0 1", "go depth 8")
            output = engine.until("bestmove")
            self.assertTrue(output[-1].startswith("bestmove a1a8"))
            self.assertTrue(any("score mate 1 " in line for line in output))

    def test_network(self):
        with Engine(exit_code=1) as engine:
            engine.send("uci")
            default = next(
                line.split()[-1] for line in engine.until("uciok") if "EvalFile" in line
            )
            engine.send("position startpos", "go depth 1")
            self.assertTrue(any(default in line for line in engine.until("bestmove")))

            # A missing network must be reported and must not be searched with
            engine.send("setoption name EvalFile value missing.nnue", "go depth 1")
            self.assertEqual(engine.process.wait(TIMEOUT), 1)
            output = engine.until("info string ERROR")
            self.assertFalse(any(line.startswith("bestmove") for line in output))


def polyglot_randoms():
    numbers = [int(n, 16) for n in re.findall(r"0x([0-9A-F]{16})ULL", BOOK_SOURCE.read_text())]
    assert len(numbers) == 781
    return numbers


def polyglot_key(fen, en_passant_file=None):
    """Hash key of a position. The en passant square of the FEN is not used."""
    randoms = polyglot_randoms()
    board, side, castling = fen.split()[:3]
    key = 0
    for rank, row in enumerate(board.split("/")):
        file = 0
        for char in row:
            if char.isdigit():
                file += int(char)
                continue
            piece = 2 * "pnbrqk".index(char.lower()) + char.isupper()
            key ^= randoms[64 * piece + 8 * (7 - rank) + file]
            file += 1
    for i, right in enumerate("KQkq"):
        if right in castling:
            key ^= randoms[768 + i]
    if en_passant_file:
        key ^= randoms[772 + "abcdefgh".index(en_passant_file)]
    return key ^ (randoms[780] if side == "w" else 0)


def polyglot_move(move):
    """Encodes a move, given in king captures rook notation if it is castling."""
    if isinstance(move, int):
        return move
    square = lambda s: 8 * (int(s[1]) - 1) + "abcdefgh".index(s[0])
    promotion = " nbrq".index(move[4]) if len(move) == 5 else 0
    return promotion << 12 | square(move[:2]) << 6 | square(move[2:4])


START_KEY = 0x463B96181691FC9C


class TestBook(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.path = os.path.join(self.directory.name, "test book.bin")

    def write(self, *entries):
        with open(self.path, "wb") as file:
            for key, move, weight in sorted(entries, key=lambda e: (e[0], -e[2])):
                file.write(struct.pack(">QHHI", key, polyglot_move(move), weight, 0))

    def engine(self, best=False):
        engine = Engine(cwd=self.directory.name)
        engine.send(
            "setoption name OwnBook value true",
            f"setoption name Book File value {self.path}",
            f"setoption name Best Book Move value {str(best).lower()}",
        )
        try:
            return engine, engine.ready()
        except AssertionError:
            engine.close()
            engine.check_reports()
            raise

    def assertSearched(self, output):
        self.assertTrue(any(line.startswith("info depth") for line in output), "no search")

    def assertBook(self, output, move):
        self.assertEqual(output[-1], "bestmove " + move)
        self.assertFalse(any(line.startswith("info depth") for line in output), "searched")

    def test_random_numbers(self):
        # The published keys use only a part of the table, and polyglot_key() reads it
        # from the source. The checksum is that of the table in Stockfish 5.
        table = b"".join(number.to_bytes(8, "big") for number in polyglot_randoms())
        self.assertEqual(
            hashlib.sha256(table).hexdigest(),
            "9aee840377ba74c9a7fe8e254958ad312aa15766257d18823f866b070cbcc9e8",
        )

    def test_published_keys(self):
        # Hash keys from the PolyGlot book format specification,
        # http://hgm.nubati.net/book_format.html, each with a legal move.
        vectors = (
            ("", START_KEY, "h2h4"),
            ("e2e4", 0x823C9B50FD114196, "h7h5"),
            ("e2e4 d7d5", 0x0756B94461C50FB0, "h2h4"),
            ("e2e4 d7d5 e4e5", 0x662FAFB965DB29D4, "h7h5"),
            ("e2e4 d7d5 e4e5 f7f5", 0x22A48B5A8E47FF78, "e5f6"),
            ("e2e4 d7d5 e4e5 f7f5 e1e2", 0x652A607CA3F242C1, "h7h5"),
            ("e2e4 d7d5 e4e5 f7f5 e1e2 e8f7", 0x00FDD303C946BDD9, "h2h4"),
            ("a2a4 b7b5 h2h4 b5b4 c2c4", 0x3C8123EA7B067637, "b4c3"),
            ("a2a4 b7b5 h2h4 b5b4 c2c4 b4c3 a1a3", 0x5C3F9B829B279560, "h7h5"),
        )
        self.write(*((key, move, 1) for _, key, move in vectors))
        engine, output = self.engine()
        with engine:
            self.assertTrue(any("with 9 entries" in line for line in output))
            for moves, _, reply in vectors:
                with self.subTest(moves=moves):
                    engine.send(f"position startpos moves {moves}".strip(), "go wtime 9999 btime 9999")
                    self.assertBook(engine.until("bestmove"), reply)
            self.assertEqual(engine.quit(), 0)

    def test_castling_and_promotion(self):
        castle = "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1"
        promote = "8/P6k/8/8/8/8/8/4K3 w - - 0 1"
        for fen, book_move, reply, chess960 in (
            (castle, "e1h1", "e1g1", False),
            (castle, "e1a1", "e1c1", False),
            (castle, "e1h1", "e1h1", True),
            (promote, "a7a8n", "a7a8n", False),
            (promote, "a7a8q", "a7a8q", False),
        ):
            with self.subTest(move=book_move, chess960=chess960):
                self.write((polyglot_key(fen), book_move, 1))
                engine, _ = self.engine()
                with engine:
                    engine.send(
                        f"setoption name UCI_Chess960 value {str(chess960).lower()}",
                        f"position fen {fen}",
                        "go movetime 100",
                    )
                    self.assertBook(engine.until("bestmove"), reply)

    def test_move_selection(self):
        self.write((START_KEY, "a2a3", 3), (START_KEY, "h2h3", 1), (START_KEY, "b2b3", 0))
        engine, _ = self.engine()
        with engine:
            moves = [engine.bestmove("position startpos", "go movetime 100") for _ in range(400)]
        # Expect 300 with a standard deviation below 9
        self.assertEqual(set(moves), {"a2a3", "h2h3"})
        self.assertTrue(240 <= moves.count("a2a3") <= 360, moves.count("a2a3"))

        self.write((START_KEY, "a2a3", 3), (START_KEY, "h2h3", 4))
        engine, _ = self.engine(best=True)
        with engine:
            moves = [engine.bestmove("position startpos", "go movetime 100") for _ in range(50)]
        self.assertEqual(set(moves), {"h2h3"})

    def test_falls_back_to_search(self):
        go = "go depth 5"
        for name, entries, commands in (
            ("unknown position", [(START_KEY, "h2h4", 1)], ["position startpos moves d2d4", go]),
            ("illegal move", [(START_KEY, "e2e5", 1)], ["position startpos", go]),
            ("zero weight", [(START_KEY, "h2h4", 0)], ["position startpos", go]),
            ("excluded move", [(START_KEY, "h2h4", 1)], ["position startpos", go + " searchmoves e2e4"]),
            ("allowed move", [(START_KEY, "h2h4", 1)], ["position startpos", go + " searchmoves h2h4"]),
            ("mate search", [(START_KEY, "h2h4", 1)], ["position startpos", "go mate 1 depth 5"]),
            (
                "repetition",
                [(START_KEY, "h2h4", 1)],
                ["position startpos moves g1f3 g8f6 f3g1 f6g8", go],
            ),
            (
                "book disabled",
                [(START_KEY, "h2h4", 1)],
                ["setoption name OwnBook value false", "position startpos", go],
            ),
        ):
            with self.subTest(name):
                self.write(*entries)
                engine, _ = self.engine()
                with engine:
                    engine.send(*commands)
                    self.assertSearched(engine.until("bestmove"))

    def test_en_passant(self):
        for name, fen, book_file, book_move in (
            ("legal", "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1", "d", "e5d6"),
            # PolyGlot also counts captures that would leave the king in check, but
            # the engine does not. Such an entry is not found, which is harmless.
            ("illegal, with file", "4r2k/8/8/3pP3/8/8/8/4K3 w - d6 0 1", "d", None),
            ("illegal, without file", "4r2k/8/8/3pP3/8/8/8/4K3 w - d6 0 1", None, "e1d2"),
        ):
            with self.subTest(name):
                self.write((polyglot_key(fen, book_file), book_move or "e1d2", 1))
                engine, _ = self.engine()
                with engine:
                    engine.send(f"position fen {fen}", "go depth 5")
                    output = engine.until("bestmove")
                    if book_move:
                        self.assertBook(output, book_move)
                    else:
                        self.assertSearched(output)

    def test_malformed_entries(self):
        # Null move, all bits set, impossible promotions, a promotion piece or the
        # unused bit on a normal move, moves of the opponent and of empty squares
        h2h4 = polyglot_move("h2h4")
        bad = [0, 0xFFFF, 5 << 12 | h2h4, 7 << 12 | h2h4, 4 << 12 | h2h4, 1 << 15 | h2h4]
        bad += [polyglot_move(move) for move in ("e7e5", "e4e5", "e1g1", "e1h1", "a1a8")]
        entries = [(START_KEY, move, 0xFFFF) for move in bad]
        for name, more, reply in (("only bad", [], None), ("one good", [(START_KEY, h2h4, 1)], "h2h4")):
            with self.subTest(name):
                self.write(*entries, *more)
                engine, _ = self.engine()
                with engine:
                    for _ in range(20):
                        engine.send("position startpos", "go depth 2")
                        output = engine.until("bestmove")
                        if reply:
                            self.assertBook(output, reply)
                        else:
                            self.assertSearched(output)

        with self.subTest("not sorted"):
            with open(self.path, "wb") as file:
                for i in range(1000):
                    file.write(struct.pack(">QHHI", i * 0x9E3779B97F4A7C15 % 2**64, i, i, i))
            engine, _ = self.engine()
            with engine:
                engine.send("position startpos", "go depth 5")
                self.assertSearched(engine.until("bestmove"))

    def test_book_and_search_alternate(self):
        self.write((START_KEY, "h2h4", 1))
        engine, _ = self.engine()
        with engine:
            engine.send("setoption name Threads value 4")
            for _ in range(10):
                engine.send("ucinewgame", "position startpos", "go wtime 9999 btime 9999")
                self.assertBook(engine.until("bestmove"), "h2h4")
                engine.send("position startpos moves h2h4 e7e5", "go nodes 5000")
                self.assertSearched(engine.until("bestmove"))

    def test_nodes_as_time(self):
        # The increment of book moves is available to later searches. With one thread,
        # 'nodes as time' and the same position, the budget and the clock of the first
        # 'go' of the game decide how far the search goes: without the credit for the
        # book moves the search after them would search exactly as many nodes as the
        # search without book moves. How many more it searches with the credit depends
        # on when the search stops (for Stockfish 2d917461 2.4 times as many, for
        # 69c51ed5 1.27 times), so that is tested by its direction only. The credit is
        # the sum of the increments: 30 book moves with 100 and two with 100 and 2900,
        # after the same first 'go', give the same search.
        self.write((START_KEY, "h2h4", 1))
        nodes = []
        for increments in ((), (100,) * 30, (100, 2900)):
            engine, _ = self.engine()
            with engine:
                engine.send("setoption name nodestime value 100", "ucinewgame")
                for inc in increments:
                    engine.send("position startpos", f"go wtime 1000 btime 1000 winc {inc} binc {inc}")
                    self.assertBook(engine.until("bestmove"), "h2h4")
                engine.send("position startpos moves h2h4 e7e5", "go wtime 1000 btime 1000 winc 100 binc 100")
                info = [line for line in engine.until("bestmove") if " nodes " in line][-1]
                nodes.append(int(re.search(r" nodes (\d+)", info).group(1)))
        self.assertGreater(nodes[1], nodes[0], nodes)
        self.assertEqual(nodes[2], nodes[1], nodes)

    def test_commands_while_pondering_on_a_book_move(self):
        self.write((START_KEY, "h2h4", 1))
        engine, _ = self.engine()
        with engine:
            for command in (
                "setoption name Best Book Move value true",
                f"setoption name Book File value {self.path}",
                "setoption name Threads value 2",
            ):
                with self.subTest(command):
                    engine.send("position startpos", "go ponder wtime 1000 btime 1000")
                    self.assertFalse(any(line.startswith("bestmove") for line in engine.ready()))
                    engine.send(command)
                    self.assertBook(engine.until("bestmove"), "h2h4")
                    engine.ready()
            # Leaving the context sends "quit" while pondering
            engine.send("position startpos", "go ponder wtime 1000 btime 1000")

    def test_relative_path_and_changes(self):
        self.write((START_KEY, "h2h4", 1))
        engine, _ = self.engine()
        with engine:
            for name, value, found in (
                ("Book File", "missing.bin", False),
                ("Book File", os.path.basename(self.path), True),
                ("OwnBook", "false", False),
                ("OwnBook", "true", True),
                ("Book File", "<empty>", False),
            ):
                with self.subTest(name=name, value=value):
                    engine.send(f"setoption name {name} value {value}")
                    engine.send("position startpos", "go depth 5")
                    output = engine.until("bestmove")
                    if found:
                        self.assertBook(output, "h2h4")
                    else:
                        self.assertSearched(output)

    def test_bad_files(self):
        for name, content in (
            ("missing", None),
            ("directory", None),
            ("empty", b""),
            ("truncated", b"x" * 17),
        ):
            with self.subTest(name):
                if os.path.isdir(self.path):
                    os.rmdir(self.path)
                elif os.path.exists(self.path):
                    os.remove(self.path)
                if name == "directory":
                    os.mkdir(self.path)
                if content is not None:
                    with open(self.path, "wb") as file:
                        file.write(content)
                engine, output = self.engine()
                with engine:
                    # Not the message for the default book, which is missing as well
                    message = f"info string Could not open book file {self.path},"
                    self.assertTrue(any(line.startswith(message) for line in output), output)
                    engine.send("position startpos", "go depth 5")
                    self.assertSearched(engine.until("bestmove"))
                    self.assertEqual(engine.quit(), 0)

    def test_infinite_and_ponder(self):
        self.write((START_KEY, "h2h4", 1))
        engine, _ = self.engine()
        with engine:
            engine.send("setoption name Threads value 4", "position startpos", "go infinite")
            self.assertTrue(engine.silent_for("bestmove", 0.5))
            engine.send("stop")
            self.assertSearched(engine.until("bestmove"))

            for end in ("ponderhit", "stop"):
                engine.send("position startpos", "go ponder wtime 1000 btime 1000")
                self.assertTrue(engine.silent_for("bestmove", 0.5), "answered while pondering")
                engine.send(end)
                self.assertBook(engine.until("bestmove"), "h2h4")

            # The next search is not affected by the book move
            engine.send("position startpos moves h2h4", "go depth 8")
            self.assertSearched(engine.until("bestmove"))


if __name__ == "__main__":
    if len(sys.argv) < 2 or sys.argv[1].startswith("-"):
        sys.exit(__doc__)
    ENGINE = os.path.abspath(sys.argv.pop(1))
    unittest.main(verbosity=2)
