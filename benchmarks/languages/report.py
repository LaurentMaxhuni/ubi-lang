"""Turn a run.py report into Markdown tables: python report.py results/0.5.0.json"""
import json, sys

report = json.load(open(sys.argv[1], encoding="utf8"))
limit = f"over {report['limit_s']} s"


def cell(value):
    if value is None:
        return "–"
    return f"{value / 1000:.2f} s" if value >= 1000 else f"{value:g} ms"


for part, title in (("speed", "Full size"), ("small", "Small size")):
    programs = report.get(part)
    if not programs:
        continue
    names = list(dict.fromkeys(name for rows in programs.values() for name in rows))
    print(f"### {title}, time\n\n| | {' | '.join(programs)} |\n| --- |{' ---: |' * len(programs)}")
    for name in names:
        cells = [limit if name in rows and rows[name] is None else cell(rows.get(name) and rows[name]["ms"]) for rows in programs.values()]
        print(f"| {name} | {' | '.join(cells)} |")
    print(f"\n### {title}, peak memory in MB\n\n| | {' | '.join(programs)} |\n| --- |{' ---: |' * len(programs)}")
    for name in names:
        print(f"| {name} | {' | '.join(str(rows[name]['peak_mb']) if rows.get(name) and rows[name]['peak_mb'] is not None else '–' for rows in programs.values())} |")
    print()
for size, rows in report.get("builds", {}).items():
    rows = dict(rows)
    lines = rows.pop("lines")
    print(f"### Build, {size} program ({lines.get('ubi', max(lines.values())):,} lines of Ubi)\n\n| | First build | After an edit | Program size |\n| --- | ---: | ---: | ---: |")
    for name, row in rows.items():
        if row is None:
            print(f"| {name} | {limit} | – | – |")
            continue
        kb = row.get("size_kb")
        print(f"| {name} | {cell(row['first_ms'])} | {cell(row['edit_ms'])} | {f'{kb:,} KB' if kb else '–'} |")
    print()
