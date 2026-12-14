"""Create or check a synthetic SQLite fixture for the Android v8 -> v9 smoke."""
from contextlib import closing
from hashlib import sha256
from pathlib import Path
import sqlite3
import sys

MIGRATIONS = ('schema', 'index', 'upload', 'folders', 'status', 'plan', 'snapshot', 'source-state')
SQL_ROOT = Path(__file__).resolve().parent.parent / 'crates/tg-core/src/queue'
record_bytes = b''.join(len(part).to_bytes(8, 'big') + sha256(part).digest()
                        for part in (b'abcd', b'efgh'))
job = (83001, 83002, 83003, 83004, 1, 1, 7, 8,
       sha256(b'tg-cloud-upload-plan-v1\0' + record_bytes).digest(),
       b'\x01' + record_bytes, 'a' * 32, 0, 0)
columns = ('id, account, space, object, state, checkpoint, generation, lease_until, '
           'upload_plan, plan_bytes, snapshot_key, source_blocked, store_started')


def create(path):
    path.touch(exist_ok=False)
    with closing(sqlite3.connect(path)) as db:
        for step in MIGRATIONS:
            db.executescript((SQL_ROOT / f'{step}.sql').read_text())
        db.execute(f'INSERT INTO jobs ({columns}) VALUES ({", ".join("?" for _ in job)})', job)
        db.execute('UPDATE gate SET cooldown_until=900, last_clock=7 WHERE singleton=1')
        db.commit()
        assert db.execute('PRAGMA user_version').fetchone() == (8,)


def verify(path, version=10):
    with closing(sqlite3.connect(path.resolve().as_uri() + '?mode=ro', uri=True)) as db:
        assert db.execute('PRAGMA user_version').fetchone() == (version,), 'unexpected schema version'
        assert db.execute('PRAGMA quick_check').fetchall() == [('ok',)], 'fixture integrity failed'
        active_columns = columns + ', guarded_claim' if version >= 9 else columns
        expected = job + (0,) if version >= 9 else job
        assert db.execute(f'SELECT {active_columns} FROM jobs').fetchall() == [expected], (
            'migration changed the historical job or granted it a dispatch guard'
        )
        assert db.execute('SELECT cooldown_until, last_clock FROM gate').fetchall() == [(900, 7)], (
            'startup changed the clock or cooldown'
        )


if __name__ == '__main__':
    command, filename = sys.argv[1:]
    path = Path(filename)
    if command == 'verify-v8':
        verify(path, version=8)
    else:
        {'create': create, 'verify': verify}[command](path)
