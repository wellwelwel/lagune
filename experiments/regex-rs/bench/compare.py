"""Compares TypeScript and Rust assess outputs line by line, printing every divergence"""
import json, sys

corpus = [json.loads(line) for line in open(sys.argv[1]) if line.strip()]
ts = [json.loads(line) for line in open(sys.argv[2]) if line.strip()]
rs = [json.loads(line) for line in open(sys.argv[3]) if line.strip()]
key = lambda record: (record['verdict'], record.get('reason'), record.get('scope'))
diffs = [(index, key(left), key(right)) for index, (left, right) in enumerate(zip(ts, rs)) if key(left) != key(right)]
print(f"{len(ts)} TS results, {len(rs)} Rust results, {len(diffs)} divergences")
for index, left, right in diffs[: int(sys.argv[4]) if len(sys.argv) > 4 else 40]:
    print(json.dumps(corpus[index]), '\n   TS  ', left, '\n   Rust', right)
