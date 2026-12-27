"""Opens `ubi setup` from a piped shell script, as `curl | sh` does.

Usage: python3 setup-menu.py <ubi>. Needs macOS or Linux.
"""
import fcntl
import os
import pty
import select
import struct
import sys
import tempfile
import termios
import time

ubi = os.path.abspath(sys.argv[1])


def run(home, keys):
    env = {**os.environ, 'HOME': home, 'UBI_HOME': home + '/ubi', 'SHELL': '/bin/zsh', 'TERM': 'xterm-256color', 'UBI': ubi}
    script = """printf '"$UBI" setup --dir "$HOME/bin" </dev/tty; echo "code=$?"' | sh; stty -a"""
    pid, terminal = pty.fork()
    if pid == 0:
        os.execvpe('sh', ['sh', '-c', 'sleep 0.3; ' + script], env)
    fcntl.ioctl(terminal, termios.TIOCSWINSZ, struct.pack('HHHH', 30, 100, 0, 0))
    seen = b''

    def wait_for(text):
        nonlocal seen
        end = time.time() + 20
        while text not in seen:
            if time.time() > end:
                sys.exit(f'never saw {text!r} in {seen!r}')
            if select.select([terminal], [], [], 0.1)[0]:
                try:
                    seen += os.read(terminal, 65536)
                except OSError:
                    sys.exit(f'closed before {text!r}: {seen!r}')
        seen = seen.split(text, 1)[1]

    for text, key in keys:
        wait_for(text)
        os.write(terminal, key)
    wait_for(b'\x1b[?1049l')
    return seen, wait_for, lambda: seen


with tempfile.TemporaryDirectory() as home:
    _, wait_for, rest = run(home, [(b'continue', b'\x1b')])
    wait_for(b'code=130')
    wait_for(b' icanon')  # `-icanon` would mean a raw terminal
    assert not os.path.exists(home + '/bin'), 'cancelling installed something'

    _, wait_for, rest = run(home, [(b'continue', b'\r'), (b'install', b'\r'), (b'close', b'\r')])
    wait_for(b'code=0')
    assert os.access(home + '/bin/ubi', os.X_OK)
    with open(home + '/.zshrc') as profile:
        assert profile.read().count(home + '/bin') == 1
print('The menu opens, cancels and installs from a piped script.')
