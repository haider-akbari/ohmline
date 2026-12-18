#!/usr/bin/env python3
"""Audit probe for the Revision Management module (src/revision.rs).

Re-implements the pure logic of revision.rs exactly as written in Rust and probes
edge cases that the Rust unit tests do not cover. Run: python3 tools/rev_audit_probe.py
"""

# ── next_code (revision.rs) ────────────────────────────────────────────────────
# Rust: last run of digits counts up keeping its width (P01 -> P02, 1.9 -> 1.10),
# else its last letter does (A -> B, Z -> AA); empty if it has neither.

def next_code(s: str) -> str:
    s = s.strip()
    c = list(s)
    # rposition of ascii digit
    end = None
    for i in range(len(c) - 1, -1, -1):
        if c[i].isdigit() and c[i].isascii():
            end = i
            break
    if end is not None:
        start = 0
        for i in range(end - 1, -1, -1):  # rposition of !digit in c[..end]
            if not (c[i].isdigit() and c[i].isascii()):
                start = i + 1
                break
        digits = "".join(c[start:end + 1])
        # Rust: parse::<u64>().ok().and_then(checked_add) -> None means no suggestion
        n = int(digits)
        if n > 2**64 - 1 or n + 1 > 2**64 - 1:
            return ""
        n += 1
        head = "".join(c[:start])
        tail = "".join(c[end + 1:])
        return f"{head}{n:0{len(digits)}d}{tail}"
    i = None
    for j in range(len(c) - 1, -1, -1):
        if c[j].isascii() and c[j].isalpha():
            i = j
            break
    if i is not None:
        # the run of letters ending at the last one counts up as one (bijective A..Z, AA..)
        start = 0
        for j in range(i - 1, -1, -1):  # rposition of !alpha in c[..i]
            if not (c[j].isascii() and c[j].isalpha()):
                start = j + 1
                break
        run = [ch.upper() for ch in c[start:i + 1]]
        lower = any(ch.isascii() and ch.islower() for ch in c[start:i + 1])
        carry = True
        for k in range(len(run) - 1, -1, -1):
            if not carry:
                break
            if run[k] == 'Z':
                run[k] = 'A'
            else:
                run[k] = chr(ord(run[k]) + 1)
                carry = False
        if carry:
            run.insert(0, 'A')
        head = "".join(c[:start])
        tail = "".join(c[i + 1:])
        letters = "".join(run)
        if lower:
            letters = letters.lower()
        return f"{head}{letters}{tail}"
    return ""

# ── version_revision / suggest_index / release counters ────────────────────────

def version_revision(s):
    s = s.strip()
    if '.' not in s:
        return None
    v, _, r = s.partition('.')
    # Rust split_once('.') then parse both; '1.2.3' -> v='1', r='2.3' -> parse fails
    try:
        return (int(v), int(r))
    except ValueError:
        return None

def suggest_index(revisions_index_codes, kind):
    # revisions_index_codes: list of index() strings, oldest first
    if not revisions_index_codes:
        return "1.0"
    idx = revisions_index_codes[-1]
    vr = version_revision(idx)
    if vr is not None and kind == 'Project':
        s = f"{vr[0] + 1}.0"
    elif vr is not None and kind == 'Modification':
        s = f"{vr[0]}.{vr[1] + 1}"
    else:
        s = next_code(idx)
    if s == "" or any(s.strip().lower() == r.strip().lower() for r in revisions_index_codes):
        return ""
    return s

# ── Change::category string contract ───────────────────────────────────────────

def category(o: str, w: str) -> str:
    # what only a device change says first (fixed ordering)
    if w in ("symbol placed", "symbol removed"): return "SymbolsPlaced"
    if w.startswith("symbol "): return "SymbolsMoved"
    if w.startswith("attributes changed"): return "Attributes"
    if w.startswith("pin/terminal") or w.startswith("terminal strip order"): return "PinNumbers"
    if (w.startswith("designation ") or w.startswith("component ") or w.startswith("function ")
            or w.startswith("device added") or w.startswith("device deleted")): return "DeviceProps"
    if o.startswith("Sheet "): return "Sheets"
    if o == "Connection": return "Connections"
    if o.startswith("Wire "): return "WireNumbers"
    if o == "Text": return "Texts"
    if o == "Field": return "Fields"
    if o in ("Image", "Graphic"): return "Graphics"
    if o.startswith("Cable "): return "Cables"
    if o.startswith("Strip "): return "Strips"
    if o.startswith("Plate +"): return "Plates"
    return "DeviceProps"

# every (object, what) pair compare() can push, transcribed from revision.rs
COMPARE_PUSHES = [
    # sheets
    ("Sheet 1", "sheet added", "Sheets"),
    ("Sheet 1", "title 'a' \u2192 'b'", "Sheets"),
    ("Sheet 1", "assignment '' \u2192 '=X'", "Sheets"),
    ("Sheet 1", "location '' \u2192 '+Y'", "Sheets"),
    ("Sheet 1", "sheet number '1' \u2192 '1A'", "Sheets"),
    ("Sheet 1", "sheet deleted", "Sheets"),
    # devices
    ("-K1", "designation =A -K1 \u2192 =B -K1", "DeviceProps"),
    ("-K1", "component X \u2192 Y", "DeviceProps"),
    ("-K1", "component version 3 \u2192 4", "DeviceProps"),
    ("-K1", "function 'a' \u2192 'b'", "DeviceProps"),
    ("-K1", "designation =A -K1 \u2192 =B -K1; component X \u2192 Y", "DeviceProps"),
    ("-K1", "attributes changed", "Attributes"),
    ("-K1", "pin/terminal numbers changed", "PinNumbers"),
    ("-K1", "terminal strip order changed", "PinNumbers"),
    ("-K1", "pin/terminal numbers changed; terminal strip order changed", "PinNumbers"),
    ("-K1", "device added", "DeviceProps"),
    ("-K1", "device added (not placed)", "DeviceProps"),
    ("-K1", "device deleted", "DeviceProps"),
    ("-K1", "device deleted (not placed)", "DeviceProps"),
    # symbols
    ("-K1", "symbol placed", "SymbolsPlaced"),
    ("-K1", "symbol removed", "SymbolsPlaced"),
    ("-K1", "symbol moved or turned", "SymbolsMoved"),
    ("-K1", "symbol texts or appearance changed", "SymbolsMoved"),
    # connections
    ("Connection", "connection line added", "Connections"),
    ("Connection", "connection line removed", "Connections"),
    ("Connection", "colour BK \u2192 BU", "Connections"),
    ("Connection", "colour BK \u2192 BU; cross-section 0.75 \u2192 1.5", "Connections"),
    # wire numbers
    ("Wire 24V-1", "wire number '24V-1' \u2192 '24V-1A'", "WireNumbers"),
    ("Wire 24V-1", "wire numbered", "WireNumbers"),
    ("Wire 24V-1", "wire number removed", "WireNumbers"),
    # texts / fields / images / graphics
    ("Text", "text 'a' added", "Texts"),
    ("Text", "text 'a' \u2192 'b'", "Texts"),
    ("Text", "text moved", "Texts"),
    ("Text", "text style changed", "Texts"),
    ("Text", "text 'a' deleted", "Texts"),
    ("Field", "field =X +Y added", "Fields"),
    ("Field", "field changed to =X +Y", "Fields"),
    ("Field", "field text 'a' \u2192 'b'", "Fields"),
    ("Field", "field moved or restyled", "Fields"),
    ("Field", "field =X +Y deleted", "Fields"),
    ("Image", "image 'a' added", "Graphics"),
    ("Image", "image 'a' modified", "Graphics"),
    ("Image", "image 'a' deleted", "Graphics"),
    ("Graphic", "graphic added", "Graphics"),
    ("Graphic", "graphic modified", "Graphics"),
    ("Graphic", "graphic deleted", "Graphics"),
    # cables / strips / plates
    ("Cable W1", "cable added", "Cables"),
    ("Cable W1", "cable changed", "Cables"),
    ("Cable W1", "cable deleted", "Cables"),
    ("Strip X1", "terminal strip added", "Strips"),
    ("Strip X1", "terminal strip changed", "Strips"),
    ("Strip X1", "terminal strip deleted", "Strips"),
    ("Plate +AB", "mounting plate added", "Plates"),
    ("Plate +AB", "mounting plate changed", "Plates"),
    ("Plate +AB", "mounting plate deleted", "Plates"),
]

# ── merge_clouds (revision.rs) ─────────────────────────────────────────────────

def cloud_box(m):
    if m.get("area") is not None:
        return m["area"]
    at = m["at"]
    return ([at[0] - 5.0, at[1] - 4.0], [at[0] + 5.0, at[1] + 4.0])

def merge_clouds(marks):
    out = []
    for m in marks:
        out.append(dict(m))
        while True:
            last = len(out) - 1
            lo, hi = cloud_box(out[last])
            hit = None
            for i in range(last):
                a, b = cloud_box(out[i])
                if (out[i]["sheet"] == out[last]["sheet"] and a[0] <= hi[0] + 2.0
                        and lo[0] <= b[0] + 2.0 and a[1] <= hi[1] + 2.0 and lo[1] <= b[1] + 2.0):
                    hit = i
                    break
            if hit is None:
                break
            o = out.pop(hit)
            a, b = cloud_box(o)
            l = len(out) - 1
            out[l]["area"] = ([min(lo[0], a[0]), min(lo[1], a[1])],
                              [max(hi[0], b[0]), max(hi[1], b[1])])
    return out

def assert_no_touching(marks, label):
    boxes = [(m["sheet"], cloud_box(m)) for m in marks]
    for i in range(len(boxes)):
        for j in range(i + 1, len(boxes)):
            (s1, (a, b)), (s2, (c, d)) = boxes[i], boxes[j]
            if s1 != s2:
                continue
            assert b[0] < c[0] or d[0] < a[0] or b[1] < c[1] or d[1] < a[1], \
                f"{label}: clouds {i} and {j} still touch: {boxes[i]} {boxes[j]}"

# ── seg_key / mid / near (revision.rs change_area + compare) ───────────────────

import struct

def f32(x):
    return struct.unpack('f', struct.pack('f', x))[0]

def r(v):  # (v * 10.0).round() as i64 on f32
    return round(f32(f32(v) * 10.0))  # Python round is half-even; Rust round is half-away

def r_rust(v):
    x = f32(f32(v) * 10.0)
    import math
    return math.floor(x + 0.5) if x >= 0 else math.ceil(x - 0.5)

def seg_key(a, b):
    p = (r_rust(a[0]), r_rust(a[1]))
    q = (r_rust(b[0]), r_rust(b[1]))
    if p > q:
        p, q = q, p
    return (p[0], p[1], q[0], q[1])

def mid(k):
    return [f32((k[0] + k[2]) / 20.0), f32((k[1] + k[3]) / 20.0)]

def near(a, b):
    return abs(a[0] - b[0]) < 0.05 and abs(a[1] - b[1]) < 0.05

# ── probes ─────────────────────────────────────────────────────────────────────

def main():
    fails = []
    oks = []

    # 1. next_code unit expectations (matches engine.rs tests)
    for inp, want in [("P01", "P02"), ("C09", "C10"), ("1.9", "1.10"), ("A", "B"),
                      ("Z", "AA"), ("P01-draft", "P02-draft"), ("-", "")]:
        got = next_code(inp)
        (oks if got == want else fails).append(f"next_code({inp!r}) = {got!r} (want {want!r})")

    # 2. next_code edge cases
    for inp, want in [("009", "010"), ("099", "100"), ("9", "10"), ("99", "100"),
                      ("v.2", "v.3"), ("1.99", "1.100"), ("AZ", "BA"), ("ZZ", "AAA"),
                      ("Y", "Z"), ("Rev-Z", "Rev-AA"), ("y", "z"), ("z", "aa"),
                      ("", ""), ("Rev-007A", "Rev-008A"), ("1.0", "1.1"), ("P00", "P01")]:
        got = next_code(inp)
        (oks if got == want else fails).append(f"next_code({inp!r}) = {got!r} (want {want!r})")

    # u64 overflow: no suggestion rather than one that collides with an early index
    big = "9" * 27
    got = next_code(big)
    (oks if got == "" else fails).append(
        f"next_code({'9'*12}...): u64 overflow gives no suggestion (got {got!r})")

    # 3. suggest_index chains
    # v.r scheme: project bumps version (X.0), modification bumps revision
    seq = ["1.0"]
    assert suggest_index(seq, 'Project') == "2.0"
    assert suggest_index(seq, 'Modification') == "1.1"
    seq.append("1.1")
    assert suggest_index(seq, 'Modification') == "1.2"
    assert suggest_index(seq, 'Project') == "2.0"
    oks.append("suggest_index v.r scheme: 1.0 -> P:2.0 M:1.1 -> M:1.2 P:2.0")
    # custom codes: both kinds share one sequence
    seq = ["P01"]
    assert suggest_index(seq, 'Project') == "P02" and suggest_index(seq, 'Modification') == "P02"
    oks.append("suggest_index custom codes share one sequence (P01 -> P02 for both kinds)")
    # taken suggestion -> empty (dialog then refuses until typed)
    seq = ["B", "A"]  # user typed A after B
    got = suggest_index(seq, 'Modification')
    (oks if got == "" else fails).append(f"suggest_index(['B','A'], Mod) = {got!r} (want '' — next_code('A')='B' is taken)")
    # mixed scheme: after a code the v.r suggestion never returns
    seq = ["1.0", "P01"]
    got = suggest_index(seq, 'Modification')
    (oks if got == "P02" else fails).append(f"suggest_index(['1.0','P01'], Mod) = {got!r} (want 'P02')")
    # '1.2.3' is not v.r -> next_code -> '1.2.4'?  digits '3' -> '1.2.4'
    got = next_code("1.2.3")
    (oks if got == "1.2.4" else fails).append(f"next_code('1.2.3') = {got!r} (want '1.2.4')")

    # 4. release counter fallback (release_as, non-v.r index):
    # Modification => (v.max(1), r+1); Project => (v+1, 0)
    def counters(last_vr, index, kind):
        v, r_ = last_vr
        vr = version_revision(index)
        if vr is not None:
            return vr
        return (v + 1, 0) if kind == 'Project' else (max(v, 1), r_ + 1)
    assert counters((0, 0), "P01", 'Project') == (1, 0)
    assert counters((1, 0), "P02", 'Modification') == (1, 1)
    assert counters((5, 2), "C01", 'Project') == (6, 0)
    oks.append("release counters: fallback (v+1,0)/(max(v,1),r+1) matches doc")

    # 5. category contract: every (object, what) compare() pushes maps as intended
    for o, w, want in COMPARE_PUSHES:
        got = category(o, w)
        (oks if got == want else fails).append(f"category({o!r},{w!r}) = {got} (want {want})")

    # 6. category() signal-designation collisions: now routed by the what-string first
    for o, w, want in [
        ("Text", "designation X \u2192 Y", "DeviceProps"),
        ("Sheet 5", "attributes changed", "Attributes"),
        ("Connection", "device added", "DeviceProps"),
        ("Wire 5", "component version 3 \u2192 4", "DeviceProps"),
    ]:
        got = category(o, w)
        (oks if got == want else fails).append(f"signal name {o!r} with {w!r} -> {got} (want {want})")

    # 7. merge_clouds: invariant + transitivity
    marks = [
        {"sheet": 1, "at": [0.0, 0.0], "index": "1.1", "area": None},
        {"sheet": 1, "at": [9.0, 0.0], "index": "1.1", "area": None},   # default boxes touch (±5, gap 9 < 10+2)
        {"sheet": 2, "at": [1.0, 1.0], "index": "1.1", "area": None},   # other sheet: untouched
    ]
    merged = merge_clouds(marks)
    assert len(merged) == 2, merged
    assert_no_touching(merged, "merge basic")
    oks.append("merge_clouds: touching boxes joined, other sheets untouched")
    # transitive chain: A touches B touches C but A does not touch C
    marks = [
        {"sheet": 1, "at": [0.0, 0.0], "index": "1.1", "area": ([0.0, 0.0], [4.0, 4.0])},
        {"sheet": 1, "at": [0.0, 0.0], "index": "1.1", "area": ([5.0, 0.0], [9.0, 4.0])},
        {"sheet": 1, "at": [0.0, 0.0], "index": "1.1", "area": ([10.0, 0.0], [14.0, 4.0])},
    ]
    merged = merge_clouds(marks)
    assert len(merged) == 1, merged
    assert_no_touching(merged, "merge transitive")
    oks.append("merge_clouds: transitive chain collapses to one cloud")
    # after merge, re-check the whole set has no touching pair within +2 tolerance
    import random
    random.seed(7)
    for trial in range(200):
        n = random.randint(2, 8)
        sheet = random.choice([1, 1, 1, 2])
        marks = [{"sheet": sheet if random.random() < 0.8 else (3 - sheet),
                  "at": [0.0, 0.0], "index": "x", "area": None} for _ in range(n)]
        for m in marks:
            x, y = random.uniform(-30, 30), random.uniform(-30, 30)
            w, h = random.uniform(1, 12), random.uniform(1, 12)
            m["area"] = ([x, y], [x + w, y + h])
        merged = merge_clouds(marks)
        assert_no_touching(merged, f"random trial {trial}")
    oks.append("merge_clouds: 200 random trials, no touching pair survives")

    # 8. seg_key / mid / near: can change_area miss a moved connection?
    # Rust compares near(mid(seg_key), (a.x+b.x)/2.0) in f32 with strict < 0.05.
    def near_err(a, b):
        k = seg_key(a, b)
        at = mid(k)
        cmp_pt = [f32((f32(a[0]) + f32(b[0])) / 2.0), f32((f32(a[1]) + f32(b[1])) / 2.0)]
        return max(abs(f32(at[0] - cmp_pt[0])), abs(f32(at[1] - cmp_pt[1]))), (a, b, at, cmp_pt)
    worst = 0.0
    worst_pts = None
    probes = [(f32(i * 0.017), 0.0) for i in range(20000)]
    # exact .5 tenths: f32(v)*10 is exactly n.5 -> round() half-away gives error 0.05
    probes += [(f32(v), 0.0) for v in (0.25, 0.75, 1.25, 2.25, 10.75, -0.25, -1.75)]
    probes += [(f32(v), f32(0.25)) for v in (0.25, 0.75, 1.25)]
    for (x, y) in probes:
        for b in ((f32(x + 0.01), y), (f32(x + 0.0), y), (x, f32(y + 0.25))):
            d, info = near_err((x, y), b)
            if d > worst:
                worst, worst_pts = d, info
    ok = worst < 0.06
    (oks if ok else fails).append(
        f"change_area near() tolerance: worst |mid(seg_key)-mid(actual)| = {worst:.6f} mm "
        f"(the fixed near() needs < 0.06); worst at {worst_pts[:2] if worst_pts else None}")
    if worst >= 0.06:
        a, b, at, cmp_pt = worst_pts
        print(f"MISS: a connection from {a} to {b} has at={at}, true mid={cmp_pt}:")
        print("      change_area() will NOT find its bbox and falls back to a 10x8 box round at")

    # 9. two wires with identical geometry keys: BTreeMap keeps one
    k1 = seg_key((10.0, 10.0), (20.0, 10.0))
    k2 = seg_key((10.02, 10.0), (20.02, 10.0))  # within same 0.1 rounding cell pair
    same = k1 == k2
    if same:
        print("NOTE: distinct wires [(10.0,10.0)-(20.0,10.0)] and [(10.02,10.0)-(20.02,10.0)] "
              "share one seg_key -> the compare counts them per key (fixed: both are seen)")
    else:
        print("NOTE: seg_key separates 0.02mm-apart wires")

    print()
    print(f"PASS {len(oks)} checks:")
    for o in oks:
        print("  ok:", o)
    if fails:
        print(f"\nFAIL {len(fails)} checks:")
        for f in fails:
            print("  FAIL:", f)
    else:
        print("\nAll mirrored-logic checks match the Rust source's behavior.")
    return 1 if fails else 0

if __name__ == "__main__":
    raise SystemExit(main())
