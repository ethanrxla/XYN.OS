"""Run with: python3 crates/xyn-tui/tests/terminal.py target/debug/xyn-tui."""

import fcntl
import json
import os
from pathlib import Path
import pty
import select
import signal
import socket
import struct
import subprocess
import sys
import tempfile
import termios
import threading
import time


def serve(listener):
    with listener.accept()[0] as connection, connection.makefile("rb") as stream:
        size = struct.unpack(">I", stream.read(4))[0]
        request = json.loads(stream.read(size))
        assert request["command"] == "project.get"
        response = json.dumps({
            "requestId": request["requestId"], "status": "applied",
            "revision": 0, "result": {"tracks": {}},
        }).encode()
        connection.sendall(struct.pack(">I", len(response)) + response)


def set_size(slave, rows, columns):
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", rows, columns, 0, 0))


def check(binary, path, exit_key, resize=False):
    master, slave = pty.openpty()
    set_size(slave, 24, 80)
    before = termios.tcgetattr(slave)
    process = subprocess.Popen(
        [binary, "--socket", path], stdin=slave, stdout=slave, stderr=slave,
        env={**os.environ, "TERM": "xterm"},
    )
    received = bytearray()

    def expect(marker):
        deadline = time.monotonic() + 5
        while marker not in received:
            assert select.select([master], [], [], max(0, deadline - time.monotonic()))[0], received
            received.extend(os.read(master, 4096))

    try:
        if exit_key is not None:
            expect(b"Xyn Mixer")
            assert not termios.tcgetattr(slave)[3] & termios.ICANON
            if resize:
                received.clear()
                set_size(slave, 12, 60)
                os.kill(process.pid, signal.SIGWINCH)
                expect(b"Xyn Mixer")
            os.write(master, exit_key)
        assert process.wait(timeout=5) == (1 if exit_key is None else 0)
        expect(b"\x1b[?1049l")
        assert termios.tcgetattr(slave) == before
    finally:
        if process.poll() is None:
            process.kill()
            process.wait()
        os.close(master)
        os.close(slave)


if __name__ == "__main__":
    binary = Path(sys.argv[1]).resolve()
    with tempfile.TemporaryDirectory() as directory:
        for number, (key, resize) in enumerate([(b"q", False), (b"\x03", False), (b"q", True)]):
            path = str(Path(directory) / f"control-{number}.sock")
            with socket.socket(socket.AF_UNIX) as listener:
                listener.bind(path)
                listener.listen()
                thread = threading.Thread(target=serve, args=(listener,), daemon=True)
                thread.start()
                check(binary, path, key, resize)
                thread.join(timeout=5)
                assert not thread.is_alive()
        check(binary, Path(directory) / "absent.sock", None)
    print("Terminal restored after quit, Ctrl-C, resize and connection error.")
