"""Run the Android migration SQL against the exported Room schema, in memory."""
import json
import pathlib
import re
import sqlite3

app = pathlib.Path(__file__).resolve().parents[1] / "app"
schemas = next((app / "schemas").glob("*.PortalDb"))
migration = next((app / "src/main").rglob("Db.kt")).read_text()
sql = re.findall(r'db.execSQL\("((?:DROP|CREATE) INDEX [^"]+)"\)', migration)
assert len(sql) == 2

def create(version):
    db = sqlite3.connect(":memory:")
    db.execute("PRAGMA foreign_keys=ON")
    for entity in json.loads((schemas / f"{version}.json").read_text())["database"]["entities"]:
        for item in [entity] + entity.get("indices", []):
            db.execute(item["createSql"].replace("${TABLE_NAME}", entity["tableName"]))
    return db

def add(db, ident):
    for table in ("subjects", "slots"):
        args = []
        for _, name, kind, *_ in db.execute(f"PRAGMA table_info({table})"):
            if name in ("id", "subjectId"):
                args.append(ident)
            elif name == "name":
                args.append(f"Subject {ident}")
            else:
                args.append("" if kind == "TEXT" else 1)
        db.execute(f"INSERT OR REPLACE INTO {table} VALUES ({','.join('?' for _ in args)})", args)

def counts(db):
    return [db.execute(f"SELECT count(*) FROM {t}").fetchone()[0] for t in ("subjects","slots")]

before = create(1)
add(before, 1)
add(before, 2)
assert counts(before) == [1,1]
print("v1 reproduced blank-code replacement: 1 subject, 1 slot after two inserts")
db = create(1)
add(db, 1)
for statement in sql:
    db.execute(statement)
add(db, 2)
assert counts(db) == [2,2]
assert not db.execute("PRAGMA foreign_key_check").fetchall()
assert db.execute("PRAGMA index_list(subjects)").fetchall() == create(2).execute("PRAGMA index_list(subjects)").fetchall()
print("v1 to v2 migration passed: 2 subjects, 2 slots, valid foreign keys and v2 index")
