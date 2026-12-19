#!/usr/bin/env python3
"""Generate the source-call appendix for docs/18_E3_MENU_CONTEXT_GAP_LOG.md.

The labels and locations come from the Rust call sites, not from a hand-written
list of unique labels.  The small crosswalk below attaches the curated G75+
disposition to each extracted call.  It deliberately fails on drift so a new or
reclassified command cannot disappear silently from the audit.

Run from the repository root:
    python3 tools/generate_menu_audit.py
    python3 tools/generate_menu_audit.py --check
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from bisect import bisect_right
from collections import Counter
from dataclasses import dataclass
from functools import lru_cache
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DOC = ROOT / "docs/18_E3_MENU_CONTEXT_GAP_LOG.md"
SOURCES = ("src/menus.rs", "src/trees.rs", "src/panels.rs")
EXPECTED = {
    "src/menus.rs": (69, 65),
    "src/trees.rs": (67, 23),
    "src/panels.rs": (4, 4),
}
EXPECTED_TOTAL = (140, 85)
EXPECTED_EMPTY = (0, 0)
EXPECTED_ACTIVE = 55
EXPECTED_ACTIVE_BY_FILE = {"src/menus.rs": 31, "src/trees.rs": 23, "src/panels.rs": 1}
EXPECTED_REFERENCE = 26
EXPECTED_FUNCTIONS = {
    ("src/menus.rs", "menu_bar"): (61, 60),
    ("src/menus.rs", "e3_context_menu"): (8, 8),
    ("src/trees.rs", "flatten"): (43, 19),
    ("src/trees.rs", "device_menu"): (10, 10),
    ("src/trees.rs", "strip_node"): (14, 9),
    ("src/panels.rs", "signal_row"): (4, 4),
}

# id: (priority, scope, primary disposition, classification, evidence)
# S = source trace, R = E3 reference trace.  No row claims runtime (V) evidence.
ISSUES = {
    "G75": ("P0", "Core", "Keep planned", "Empty containers replaced with planned entries", "S"),
    "G76": ("P0", "Core", "Implement", "Missing semantics + active miswire", "S+R"),
    "G82": ("P1", "Core", "Implement", "Active duplicate action / missing view", "S+R"),
    "G84":  ("P1", "Core", "Implement", "Partial reuse + missing feature", "S+R"),
    "G85": ("P1", "Core", "Implement", "Missing feature", "S+R"),
    "G86": ("P1", "Core", "Connect", "Partial reuse + incorrect scope", "S+R"),
    "G87": ("P1", "Core", "Implement", "Partial reuse + missing feature", "S+R"),
    "G88": ("P1", "Core", "Connect", "Menu wiring to existing capability", "S+R"),
    "G89": ("P1", "Core", "Connect", "Menu wiring + duplicate command", "S+R"),
    "G90": ("P2", "Core", "Implement", "Partial reuse", "S+R"),
    "G91": ("P2", "Panel module", "Implement", "Partial reuse + module scope", "S+R"),
    "G92": ("P1", "Core", "Implement", "Partial reuse + missing feature", "S+R"),
    "G93": ("P2", "Core", "Implement", "Partial reuse + missing feature", "S+R"),
    "G94": ("P2", "Core", "Implement", "Missing model + incorrect scope risk", "S+R"),
    "G95": ("P2", "Core", "Implement", "Missing feature", "S+R"),
    "G96": ("P1", "Core", "Implement", "Partial reuse + missing feature", "S+R"),
    "G97": ("P2", "Core", "Implement", "Missing feature + partial reuse", "S+R"),
    "G101": ("P2", "DBE module", "Hide/remove", "Intentionally unsupported module", "S+R"),
    "G102": ("P2", "Core", "Implement", "Menu wiring + missing registry", "S+R"),
    "G103": ("P0", "Core", "Keep planned", "Honest unsupported-export labels", "S+R"),
    "G104": ("P3", "Multi-user + variants/packages modules", "Hide/remove", "Intentionally unsupported modules", "S+R"),
    "G105": ("P1", "Core", "Implement", "Menu wiring + missing feature", "S+R"),
    "G106": ("P3", "Fluid + formboard + DBE/panel modules", "Hide/remove", "Intentionally unsupported modules / incorrect Core scope", "S+R"),
    "G107": ("P3", "Panel/3D module", "Hide/remove", "Intentionally unsupported module", "S+R"),
    "G111": ("P3", "Core unless commissioned", "Hide/remove", "Reference-only / unsupported importer", "S+R"),
    "G114": ("P2", "Core", "Implement", "Missing feature + incorrect scope risk", "S+R"),
    "G115": ("P3", "Core/external-document module", "Hide/remove", "Intentionally unsupported external-document model", "S+R"),
    "G116": ("P3", "Licensed/module", "Hide/remove", "Intentionally unsupported licensed/module command", "S+R"),
    "G117": ("P1", "Core", "Implement", "Menu wiring + incorrect scope", "S+R"),
    "G131": ("P3", "Core", "Hide/remove", "Reference-only / missing settings model", "S+R"),
    "G134": ("P1", "Core", "Implement", "Missing export; import is not equivalent", "S+R"),
    "G135": ("P3", "Core symbol module", "Hide/remove", "Unsupported semantics; macros are not equivalent", "S+R"),
    "G136": ("P2", "Core", "Implement", "Partial reuse + missing feature", "S+R"),
}

# Active-trace rows use the same register metadata as planned rows.
ISSUES.update({
    "G77": ("P0", "Core", "Connect", "Active miswire / existing handler unused", "S"),
    "G78": ("P1", "Core", "Connect", "Partial reuse + incorrect menu wiring", "S+R"),
    "G79": ("P0", "Core", "Implement", "Incorrect selection scope", "S"),
    "G80": ("P0", "Core", "Implement", "Incorrect report identity / menu wiring", "S+R"),
    "G81": ("P0", "Core", "Implement", "Incorrect project/table/export scope", "S"),
    "G83": ("P1", "Core", "Connect", "Active miswire + incorrect gate", "S+R"),
})

# Every literal planned label is assigned here, except the two context-sensitive
# labels handled in issue_for().  The appendix rows themselves are extracted.
LABEL_ISSUES = {
    "3D Preview Window": "G107",
    "<Recent Files>": "G85",
    "Adjust Segment Length": "G106",
    "As Image...": "G134",
    "Assembly Properties...": "G93",
    "Assign Options...": "G88",
    "Attribute Text...": "G93",
    "Block...": "G135",
    "Cable Duct...": "G91",
    "Cable...": "G89",
    "Calculation": "G116",
    "Change Signals on Selected Pins": "G92",
    "Clipboard Window": "G97",
    "Connect Open End": "G96",
    "Contour...": "G106",
    "Curve Connection": "G96",
    "Customize...": "G102",
    "DB Object Relations": "G101",
    "Default Hose/Tube": "G106",
    "Default Wire": "G90",
    "Dimension": "G95",
    "Dimension Properties...": "G95",
    "Drawing Export... (writer not implemented)": "G103",
    "DXF/DWG Export... (not implemented; DXF import only)": "G103",
    "Dynamic Symbol": "G135",
    "E3 Project (.e3s) Export... (writer not implemented)": "G103",
    "Export DXF/DWG... (not implemented; DXF import only)": "G103",
    "Export Drawing... (writer not implemented)": "G103",
    "Export Report to Access...": "G116",
    "Export Report to Word...": "G116",
    "Export as Image...": "G134",
    "File...": "G115",
    "Fluid Settings...": "G106",
    "Group Objects": "G94",  # trees.rs is overridden to G114
    "Group Properties...": "G94",
    "Highlight Conductor Logic Lines of Signal": "G82",
    "Hoses/Tubes": "G106",
    "Ignore for Cabling Table": "G87",
    "Allow for Cabling Table": "G87",
    "Insert File...": "G115",
    "Labeling Settings...": "G102",
    "Levels...": "G97",
    "Load Search Configuration...": "G114",
    "Lock Objects": "G94",
    "Lock Structure": "G114",
    "Mark for Hyperlink": "G115",
    "Mount...": "G91",
    "Next Sheet": "G117",
    "Node": "G106",
    "Object...": "G115",
    "Open Referenced Sheets Read-Only": "G85",
    "Open read only": "G85",
    "Paste Extended": "G84",
    "Pin Table": "G87",
    "Place": "G92",
    "Place New Device View...": "G91",
    "Previous Sheet": "G117",
    "Print Setup...": "G131",
    "Reconnect Connection": "G96",
    "Reload Settings...": "G105",
    "Rotate Branch": "G106",
    "Rulers": "G97",
    "Running Dimension": "G95",
    "Save to Database...": "G86",
    "Search Configuration...": "G114",
    "Select Group": "G94",
    "Shared Sheet": "G104",
    "Sheet Overview": "G97",
    "Signal Class Properties...": "G92",
    "Signal Format...": "G92",
    "Signal Properties...": "G92",
    "Structure Node Properties...": "G114",
    "Supply Properties...": "G93",
    "Swap Symbol": "G136",
    "Symbol Properties...": "G94",
    "Template Symbol": "G135",
    "Unconnect Conductors/Hoses/Tubes": "G106",
    "Ungroup Objects": "G94",
    "Update connector pin terminal": "G91",
    "Variant Text...": "G104",
    "Workspace Configurations...": "G97",
    "Cut": "G117",
    "Cut External": "G117",
    "Delete Forced": "G117",
}

EMPTY_RELATED = {
    "Node": "G106",
    "Logic Lines": "G82",
    "Sheet Overview Windows": "G97",
    "Word": "G116",
    "Access": "G116",
    "Labeling systems": "G102",
    "Jump": "G117",
}

# Only active calls with a traced correctness/scope/reuse issue are included;
# healthy active commands are covered by the main coverage index instead.
ACTIVE_LABEL_ISSUES = {
    "Unconnect Keep Signals": "G76",
    "Unconnect Keep Signal": "G76",
    "Unconnect Delete Signals": "G76",
    "Unconnect Delete Signal": "G76",
    "Modify": "G78",
    "Graphic Properties...": "G78",
    "Cut": "G84",
    "Paste": "G84",
    "Duplicate": "G84",
    "Adjust Zoom": "G79",
    "Highlight all symbols": "G79",
    "Highlight Signal": "G79",
    "Highlight Conductor Logic Lines of Signal": "G82",
    "Place New Device View...": "G83",
    "Place Next Unplaced Symbol": "G83",
    "Cabling Table": "G80",
    "Cabling Table...": "G83",
    "Inside Area": "G83",
    "Inside Area Vertical": "G83",
    "Inside Area Horizontal": "G83",
    "Refresh": "G105",
    "Select all": "G105",
    "Update Project from Library": "G86",
    "Save Components to Library...": "G86",
    "PDF...": "G81",
    "Export PDF...": "G81",
    "Print...": "G81",
    "Device Table": "G81",
    "Device Table...": "G81",
    "Sheet Table": "G80",
    "Connection Table": "G80",
    "Bill of Material": "G80",
    "Cables...": "G89",
    "Create Cable List": "G89",
}
ACTIVE_CONTAINER_ISSUES = {
    "Auto Route": "G83",
}

# Reference-led absence checks.  These are not planned-label inventories: an
# absent command has no call site.  Terms use exact normalized ordinary string
# literals in the UI, then source-wide literals plus case-sensitive symbolic
# identifiers.  Hits are leads, never proof of an equivalent handler.
REFERENCE_CHECKS = {
    "G111": ("File › Import (main_file.htm)", ["DGN", "DDS-C", "Promis", "ePLAN", "VarCAD", "CADdy", "Ruplan", "Redlining"]),
    "G112": ("File › Export (main_file.htm)", ["DGN", "VRML", "STEP", "JT", "WebView", "CGM"]),
    "G113": ("File › multi-user (main_file.htm)", ["multi-user", "exclusive", "Shared Sheet"]),
    "G114": ("Project/sheet tree structure and search", ["Lock Structure", "Structure Node Properties", "Search Configuration", "Group Objects"]),
    "G115": ("External documents, embedding and hyperlinks", ["Object...", "File...", "Insert File...", "Mark for Hyperlink", "Save Document", "Paste Extended", "merge"]),
    "G116": ("Tools › Calculation/external reports", ["Calculation", "Word", "Access"]),
    "G117": ("Project/device/strip tree editing", ["Cut External", "Delete Forced", "Copy", "Rename", "Highlight"]),
    "G118": ("Panel/3D context (context_project_panel.htm)", ["Place/Unplace", "2D views", "duct highlighting", "3D transparency", "3D Sheet", "2D projection"]),
    "G119": ("Variants/packages context", ["packages", "configurations", "harness families", "derivatives", "aliases", "visibility", "expression", "locking", "Variant Text"]),
    "G120": ("Project DBE context", ["working area", "bundle", "DBE assignment", "DB Object Relations"]),
    "G121": ("Database component/symbol/misc/window context", ["old version", "hyperlink", "database state", "Update in Project", "Save to Database"]),
    "G122": ("Drawing and Connect/Move/Paste/Edit Points modes", ["spline", "Corner", "Back", "Abort", "pivot", "original position", "delete segment", "close shape", "Edit Points"]),
    "G123": ("Device/table context", ["filter", "columns", "configuration", "CSV", "jump", "Component Table"]),
    "G124": ("Device context operations", ["hierarchy", "pin view", "terminal plan", "merge", "autosolve", "jumper", "conductor", "bundle", "topology", "eCheck"]),
    "G125": ("Formboard/MIL context", ["formboard", "MIL", "Auto Routing", "node", "segment", "branch"]),
    "G126": ("Sheet/panel view context", ["New Document", "3D Sheet", "World", "2D projection"]),
    "G127": ("Main View and window controls", ["Logic Lines", "Workspace Configurations", "Clipboard Window", "Sheet Overview", "Pin Table", "Cabling Table", "3D Preview", "Cascade", "tiling"]),
    "G128": ("Main Insert module commands", ["Busbar", "Symbol as Graphic", "From Area", "To Area", "Panel Autoconnect", "Default Busbar", "Freehand", "redliner", "slot", "drill", "contact arrangement", "STEP"]),
    "G129": ("Main Format definitions", ["Attribute Definitions", "Translations", "colour", "text types", "classification", "connection types", "drills", "functional units", "layers", "technologies", "pin design", "schematic types", "supply", "twisted wires", "wire colours", "materials", "cross-sections", "multilingual"]),
    "G130": ("Tools/Window/Help", ["Customize", "Reload Settings", "Settings", "New View", "Close View", "Close All", "Cascade", "horizontal", "vertical", "Windows dialog", "Contents", "Search", "Index", "Quick Tour", "About"]),
    "G131": ("File › Print Setup/external Save Document", ["Print Setup", "Save Document"]),
    "G132": ("Sheet/tree/mode clipboard and documents", ["New Document", "Paste Extended", "merge", "delete", "original position"]),
    "G133": ("Remaining module-specific reference labels", []),
    "G134": ("File/sheet/folder image export", ["As Image", "Export as Image", "image export", "insert_image"]),
    "G135": ("Blocks/dynamic/template symbols", ["Block", "Dynamic Symbol", "Template Symbol", "Symbol as Graphic", "macro"]),
    "G136": ("Edit › Replace/Swap Symbol", ["Replace", "Swap Symbol", "component/article replacement"]),
}


@dataclass
class Span:
    start: int
    open: int
    close: int
    value: str


@dataclass
class Call:
    file: str
    pos: int
    line: int
    function: str
    label: str
    shortcut: str
    path: tuple[str, ...]
    context: str
    gates: tuple[str, ...]
    issue: str = ""


def mask_source(text: str) -> str:
    """Blank comments and literal contents while preserving offsets/newlines.

    Normal string quotes remain in place so the call regexes can find literal
    spans; the original text is used to decode them.  Braces in strings and
    comments therefore cannot confuse the balanced-brace scanner.
    """
    out = list(text)
    n = len(text)
    i = 0

    def blank(a: int, b: int, keep_quotes: bool = False) -> None:
        for k in range(a, b):
            if out[k] != "\n" and not (keep_quotes and out[k] in "\"'"):
                out[k] = " "

    while i < n:
        if text.startswith("//", i):
            j = text.find("\n", i + 2)
            j = n if j < 0 else j
            blank(i, j)
            i = j
            continue
        if text.startswith("/*", i):
            depth = 1
            j = i + 2
            while j < n and depth:
                if text.startswith("/*", j):
                    depth += 1
                    j += 2
                elif text.startswith("*/", j):
                    depth -= 1
                    j += 2
                else:
                    j += 1
            blank(i, j)
            i = j
            continue
        # Raw strings, including byte raw strings.  None of the audited calls
        # uses one, so blank the whole literal rather than trying to parse it.
        raw = re.match(r'(?:b)?r(#*)"', text[i:])
        if raw:
            hashes = raw.group(1)
            start = i
            i += raw.end()
            terminator = '"' + hashes
            end = text.find(terminator, i)
            i = n if end < 0 else end + len(terminator)
            blank(start, i)
            continue
        if text[i] == '"':
            start = i
            i += 1
            while i < n:
                if text[i] == "\\":
                    i += 2
                    continue
                if text[i] == '"':
                    i += 1
                    break
                i += 1
            blank(start, i, keep_quotes=True)
            continue
        if text[i] == "'":
            # Character literal, not a Rust lifetime such as 'a.
            j = i + 1
            if j < n and text[j] == "\\":
                j += 2
            else:
                j += 1
            while j < n and j < i + 12 and text[j] != "'" and text[j] != "\n":
                j += 1
            if j < n and text[j] == "'":
                j += 1
                blank(i, j, keep_quotes=True)
                i = j
                continue
        i += 1
    return "".join(out)


def literal(original: str, masked: str, span: tuple[int, int]) -> str:
    a, b = span
    token = original[a:b]
    # All audited labels/shortcuts are ordinary Rust string literals.  JSON's
    # escaping is sufficient for these literals and rejects accidental drift.
    try:
        return json.loads(token)
    except Exception as exc:
        raise ValueError(f"Cannot decode literal at {a}:{b}: {token!r}") from exc


def close_brace(masked: str, open_pos: int) -> int:
    depth = 0
    for i in range(open_pos, len(masked)):
        if masked[i] == "{":
            depth += 1
        elif masked[i] == "}":
            depth -= 1
            if depth == 0:
                return i
    raise ValueError(f"Unclosed brace at byte {open_pos}")


def close_paren(masked: str, open_pos: int) -> int:
    depth = 0
    for i in range(open_pos, len(masked)):
        if masked[i] == "(":
            depth += 1
        elif masked[i] == ")":
            depth -= 1
            if depth == 0:
                return i
    raise ValueError(f"Unclosed parenthesis at byte {open_pos}")


def argument_spans(masked: str, open_pos: int, close_pos: int) -> list[tuple[int, int]]:
    """Return top-level argument spans, ignoring nested calls/closures."""
    result = []
    start = open_pos + 1
    depth = 0
    for i in range(start, close_pos):
        char = masked[i]
        if char in "([{":
            depth += 1
        elif char in ")]}":
            depth -= 1
        elif char == "," and depth == 0:
            result.append((start, i))
            start = i + 1
    result.append((start, close_pos))
    return result


def normalized(original: str, span: tuple[int, int]) -> str:
    return re.sub(r"\s+", " ", original[span[0]:span[1]].strip())


def body_after(original: str, masked: str, close_pos: int) -> tuple[str, str]:
    """Return a post-call guard and its braced body without flattening either."""
    i = close_pos + 1
    while i < len(masked) and masked[i].isspace():
        i += 1
    suffix = ""
    if masked.startswith("&&", i):
        brace = masked.find("{", i)
        semi = masked.find(";", i)
        if brace >= 0 and (semi < 0 or brace < semi):
            suffix = "guard: " + normalized(original, (i + 2, brace)) + ";"
            i = brace
    if i < len(masked) and masked[i] == "{":
        close = close_brace(masked, i)
        return suffix, normalized(original, (i, close + 1))
    return suffix, ""


def enabled_spans(original: str, masked: str) -> list[Span]:
    """Find add_enabled_ui(expression, |ui| { ... }) containers."""
    result = []
    for match in re.finditer(r'\badd_enabled_ui\s*\(', masked):
        open_paren = masked.find("(", match.start())
        close_paren_pos = close_paren(masked, open_paren)
        args = argument_spans(masked, open_paren, close_paren_pos)
        if len(args) < 2:
            continue
        brace = masked.find("{", args[1][0], args[1][1])
        if brace < 0:
            continue
        close = close_brace(masked, brace)
        expression = normalized(original, args[0])
        result.append(Span(match.start(), brace, close, f"add_enabled_ui({expression})"))
    return result


def menu_spans(original: str, masked: str) -> list[Span]:
    # String contents are spaces in masked, but its quotes and offsets remain.
    pat = re.compile(r'\bmenu_button\(\s*("(?:[^"\\]|\\.)*")\s*,\s*\|[^|]*\|\s*\{')
    result = []
    for m in pat.finditer(masked):
        open_pos = m.end() - 1
        close = close_brace(masked, open_pos)
        label = literal(original, masked, m.span(1))
        result.append(Span(m.start(), open_pos, close, label))
    return result


def function_at(masked: str, pos: int) -> str:
    matches = list(re.finditer(r'\bfn\s+(\w+)', masked[:pos]))
    return matches[-1].group(1) if matches else "<module>"


def containing(spans: list[Span], pos: int) -> list[Span]:
    return sorted((s for s in spans if s.start <= pos <= s.close), key=lambda s: (s.open, -s.close))


def if_spans(original: str, masked: str) -> list[Span]:
    result: list[Span] = []
    for m in re.finditer(r'\bif\b', masked):
        open_pos = masked.find("{", m.end())
        semi = masked.find(";", m.end())
        if open_pos < 0 or (0 <= semi < open_pos):
            continue
        # Do not cross another statement's closing brace while looking for the
        # condition's body.  Audited menu conditions are deliberately simple.
        between = masked[m.end():open_pos]
        if "}" in between or "\n\n" in between:
            continue
        close = close_brace(masked, open_pos)
        condition = re.sub(r"\s+", " ", original[m.end():open_pos].strip())
        result.append(Span(m.start(), open_pos, close, f"if {condition}"))
        # Include a plain else branch as the negative gate.  Else-if is picked
        # up independently by the next `if` match.
        tail = close + 1
        while tail < len(masked) and masked[tail].isspace():
            tail += 1
        if masked.startswith("else", tail):
            after = tail + 4
            while after < len(masked) and masked[after].isspace():
                after += 1
            if after < len(masked) and masked[after] == "{":
                else_close = close_brace(masked, after)
                result.append(Span(tail, after, else_close, f"else of (if {condition})"))
    return result


def arm_spans(masked: str) -> list[Span]:
    patterns = {
        "match n.kind: K::Project": r'\bK::Project\s*=>\s*\{',
        "match n.kind: K::Folder(document/HLA)": r'\bK::Folder\(key,\s*first\)\s*=>\s*\{',
        "match n.kind: K::Sheet": r'\bK::Sheet\(id\)\s*=>\s*\{',
        "terminal loop": r'\bfor\s*\(no,\s*id\)\s*in\s*terms\s*\{',
    }
    result = []
    for name, pattern in patterns.items():
        for m in re.finditer(pattern, masked):
            open_pos = m.end() - 1
            result.append(Span(m.start(), open_pos, close_brace(masked, open_pos), name))
    return result


def context_at(file: str, function: str, pos: int, menus: list[Span], arms: list[Span]) -> tuple[tuple[str, ...], str]:
    path = tuple(s.value for s in containing(menus, pos))
    arm_names = [s.value for s in containing(arms, pos)]
    if function == "menu_bar":
        context = "Main menu" + (" › " + " › ".join(path) if path else "")
    elif function == "e3_context_menu":
        context = "Canvas/drawing context" + (" › " + " › ".join(path) if path else "")
    elif function == "flatten":
        node = next((x for x in reversed(arm_names) if x.startswith("match n.kind:")), "sheet-tree row")
        node = node.replace("match n.kind: K::", "").replace("match n.kind: ", "")
        node = node.replace("Folder(document/HLA)", "Folder (document/HLA)")
        context = f"Project/sheet tree › {node}"
        if path:
            context += " › " + " › ".join(path)
    elif function == "device_menu":
        context = "Device tree › device" + (" › " + " › ".join(path) if path else "")
    elif function == "folder_menu":
        context = "Device tree › assignment folder"
    elif function == "symbol_node":
        context = "Device tree › symbol" + (" › " + " › ".join(path) if path else "")
    elif function == "strip_node":
        node = "terminal" if "terminal loop" in arm_names else "strip"
        context = f"Strip/terminal tree › {node}" + (" › " + " › ".join(path) if path else "")
    elif function in ("signal_tree", "signal_row"):
        context = "Signal tree › derived potential"
    else:
        context = f"{file} › {function}" + (" › " + " › ".join(path) if path else "")
    return path, context


def issue_for(call: Call) -> str:
    if call.label == "Drawing...":
        return "G111" if "Import" in call.path else "G103"
    if call.label == "Group Objects" and call.file == "src/trees.rs":
        return "G114"
    try:
        return LABEL_ISSUES[call.label]
    except KeyError as exc:
        raise ValueError(f"Unclassified planned call: {call.file}:{call.line} {call.label!r}") from exc


def extract_calls(file: str, original: str, masked: str, menus: list[Span], arms: list[Span], ifs: list[Span], enabled: list[Span]) -> list[Call]:
    pat = re.compile(
        r'(?:\bcrate::menus::)?\bplanned\(\s*ui\s*,\s*'
        r'("(?:[^"\\]|\\.)*")\s*,\s*("(?:[^"\\]|\\.)*")\s*\)'
    )
    calls = []
    for m in pat.finditer(masked):
        pos = m.start()
        label = literal(original, masked, m.span(1))
        shortcut = literal(original, masked, m.span(2))
        function = function_at(masked, pos)
        path, context = context_at(file, function, pos, menus, arms)
        gates = ["hidden unless Show Planned Commands; disabled when shown"]
        if function == "e3_context_menu":
            gates.append("early return if resp.long_touched()")
        elif function == "device_menu":
            gates.append("early return if r.long_touched()")
        gates.extend(s.value for s in containing(enabled, pos))
        gates.extend(s.value for s in containing(ifs, pos))
        arms_here = [s.value for s in containing(arms, pos) if s.value.startswith("match n.kind:")]
        gates.extend(arms_here)
        call = Call(file, pos, original.count("\n", 0, pos) + 1, function, label, shortcut, path, context, tuple(gates))
        call.issue = issue_for(call)
        calls.append(call)
    return calls


def active_issue(file: str, function: str, label: str) -> str | None:
    # the Sheets / Devices tree clipboard is wired (G117 / G132 tree part, fixed)
    if file == "src/trees.rs" and function in ("flatten", "folder_menu") and label in ("Cut", "Copy", "Paste"):
        return None
    # Do not turn healthy global commands into gaps merely because a related
    # tree/canvas command has a scope or wiring problem.
    if label == "Highlight all symbols":
        return None
    if function == "menu_bar" and label in {
        "PDF...", "Export PDF...", "Print...", "Device Table", "Device Table...", "Sheet Table",
        "Connection Table", "Terminal Table", "Terminal Table...", "Bill of Material",
    }:
        return None
    if label in ("Inside Area", "Inside Area Vertical", "Inside Area Horizontal") and function != "e3_context_menu":
        return None
    if label == "Copy":
        return "G81" if file == "src/trees.rs" else "G84"
    if label == "Highlight":
        # the Sheets-tree folder Highlight is wired (G117 folder part, fixed)
        if function == "flatten":
            return None
        return "G82" if function in ("signal_tree", "signal_row") else "G117"
    if label in ("Terminal Table", "Terminal Table..."):
        if function == "flatten":
            return "G81"
        return "G83"
    return ACTIVE_LABEL_ISSUES.get(label)


def active_gates(function: str, pos: int, ifs: list[Span], enabled: list[Span], arms: list[Span], original: str | None = None, item_span: tuple[int, int] | None = None) -> list[str]:
    gates = []
    if function == "e3_context_menu":
        gates.append("early return if resp.long_touched()")
    elif function == "device_menu":
        gates.append("early return if r.long_touched()")
    gates.extend(s.value for s in containing(enabled, pos))
    for span in containing(ifs, pos):
        value = span.value
        # An item's own `if item(...)` is not an outer lexical gate: its enabled
        # argument already has a dedicated column.  Preserve any compound
        # condition around that call, such as `comp_gate && item(...)`.
        if original is not None and item_span is not None and span.start <= item_span[0] and item_span[1] <= span.open:
            before = original[span.start + 2:item_span[0]]
            # Anything following the call is a post-call guard and is rendered
            # in the handler column, not duplicated as a lexical gate.
            residue = re.sub(r"\s+", " ", before).strip()
            residue = re.sub(r"^(?:&&|\|\|)\s*", "", residue)
            residue = re.sub(r"\s*(?:&&|\|\|)$", "", residue).strip()
            if not residue:
                continue
            value = f"outer condition: {residue}"
        gates.append(value)
    gates.extend(s.value for s in containing(arms, pos) if s.value.startswith("match n.kind:"))
    return gates


def extract_active(file: str, original: str, masked: str, menus: list[Span], arms: list[Span], ifs: list[Span], enabled: list[Span]) -> list[dict]:
    rows = []
    # Literal item(ui, label, shortcut, enabled) calls.  Shortcut and enabled
    # expressions are kept as source text because many use keymap::label().
    for match in re.finditer(r'(?:\bcrate::menus::)?\bitem\s*\(', masked):
        open_paren = masked.find("(", match.start())
        close_paren_pos = close_paren(masked, open_paren)
        args = argument_spans(masked, open_paren, close_paren_pos)
        if len(args) < 4 or normalized(original, args[0]) != "ui":
            continue
        label_span = args[1]
        if not masked[label_span[0]:label_span[1]].strip().startswith('"'):
            continue
        label = literal(original, masked, label_span)
        function = function_at(masked, match.start())
        issue = active_issue(file, function, label)
        if issue is None:
            continue
        shortcut = normalized(original, args[2])
        if masked[args[2][0]:args[2][1]].strip().startswith('"'):
            shortcut = literal(original, masked, args[2])
        enabled_expr = normalized(original, args[3])
        suffix, body = body_after(original, masked, close_paren_pos)
        handler = " ".join(x for x in (suffix, body) if x)
        _, context = context_at(file, function, match.start(), menus, arms)
        rows.append({
            "kind": "item", "file": file, "pos": match.start(),
            "line": original.count("\n", 0, match.start()) + 1,
            "context": context, "label": label, "shortcut": shortcut,
            "enabled": enabled_expr, "gates": active_gates(function, match.start(), ifs, enabled, arms, original, (match.start(), close_paren_pos + 1)),
            "handler": handler, "issue": issue,
        })
    # Active menu containers whose contents/gates are the miswire (not merely
    # a healthy submenu).  The body is extracted from the same balanced span.
    for menu in menus:
        issue = ACTIVE_CONTAINER_ISSUES.get(menu.value)
        if issue is None:
            continue
        function = function_at(masked, menu.start)
        _, context = context_at(file, function, menu.start, menus, arms)
        rows.append({
            "kind": "container", "file": file, "pos": menu.start,
            "line": original.count("\n", 0, menu.start) + 1,
            "context": context, "label": menu.value, "shortcut": "",
            "enabled": "menu container", "gates": active_gates(function, menu.start, ifs, enabled, arms),
            "handler": normalized(original, (menu.open + 1, menu.close)), "issue": issue,
        })
    return sorted(rows, key=lambda row: row["pos"])


def extract_empty(file: str, original: str, masked: str, menus: list[Span], arms: list[Span], ifs: list[Span], enabled: list[Span]) -> tuple[list[dict], int]:
    pat = re.compile(r'\badd_enabled_ui\(\s*false\s*,\s*\|[^|]*\|\s*\{')
    rows = []
    containers = 0
    for m in pat.finditer(masked):
        open_pos = m.end() - 1
        close = close_brace(masked, open_pos)
        buttons = []
        for menu in menus:
            if open_pos < menu.start < close and not masked[menu.open + 1:menu.close].strip():
                buttons.append(menu)
        if not buttons:
            continue
        containers += 1
        function = function_at(masked, m.start())
        _, context = context_at(file, function, m.start(), menus, arms)
        container_line = original.count("\n", 0, m.start()) + 1
        gates = [s.value for s in containing(enabled, m.start())]
        if not gates:
            gates = ["add_enabled_ui(false, ...)"]
        gates.extend(s.value for s in containing(ifs, m.start()))
        gates.extend(s.value for s in containing(arms, m.start()) if s.value.startswith("match n.kind:"))
        for button in buttons:
            line = original.count("\n", 0, button.start) + 1
            label = button.value
            if label not in EMPTY_RELATED:
                raise ValueError(f"Unclassified empty button: {file}:{line} {label}")
            related = EMPTY_RELATED[label]
            rows.append({
                "container": containers,
                "file": file,
                "container_line": container_line,
                "line": line,
                "context": context,
                "gates": tuple(gates),
                "label": label,
                "related": related,
            })
    return rows, containers


def esc(value: object) -> str:
    return str(value).replace("|", "\\|").replace("\n", " ").strip()


def markdown_cells(line: str) -> list[str]:
    parts = re.split(r'(?<!\\)\|', line.strip())
    return [part.strip() for part in parts[1:-1]] if line.strip().startswith("|") else []


def reference_metadata(document: str) -> dict[str, tuple[str, str, str, str]]:
    """Read priority/scope/disposition/evidence from the curated G111+ table."""
    section = document.split("## 5. Reference-only", 1)[1].split("## 6. Recommended", 1)[0]
    result = {}
    for line in section.splitlines():
        if not line.startswith("| **G"):
            continue
        cells = markdown_cells(line)
        if len(cells) != 5:
            raise ValueError(f"Cannot parse reference register row: {line[:120]}")
        match = re.match(r'\*\*(G\d+)\*\*', cells[0])
        disposition = re.search(r'\*\*(Hide/remove|Implement|Connect)', cells[4])
        if not match or not disposition:
            raise ValueError(f"Missing reference ID/disposition: {line[:120]}")
        finding = cells[3]
        has_s = "**S" in finding or "**R/S" in finding
        has_r = "**R" in finding or "**R/S" in finding
        evidence = "S+R" if has_s and has_r else ("S" if has_s else "R")
        result[match.group(1)] = (cells[1], cells[2], disposition.group(1), evidence)
    return result


@lru_cache(maxsize=None)
def normalized_label(value: str) -> str:
    return re.sub(r"\s+", " ", value.replace("…", "...").strip().casefold())


def label_match(term: str, value: str) -> bool:
    """Match a reference label to a complete UI literal, not a substring."""
    wanted = normalized_label(term)
    candidate = normalized_label(value)
    if wanted.endswith("..."):
        return candidate.endswith("...") and candidate[:-3].rstrip() == wanted[:-3].rstrip()
    return candidate.rstrip(".").rstrip() == wanted.rstrip(".").rstrip()


def line_offsets(text: str) -> list[int]:
    return [0] + [match.end() for match in re.finditer("\n", text)]


def scan_sources(sources: dict[str, str]) -> tuple[dict[str, list[tuple[str, int]]], dict[str, str], dict[str, list[int]]]:
    """Mask and index each source once for literal and identifier searches."""
    literals = {}
    masked_sources = {}
    source_lines = {}
    for file, text in sources.items():
        masked = mask_source(text)
        offsets = line_offsets(text)
        entries = []
        # Match escapes in the original text, then use the masked source to
        # reject strings inside comments/raw strings.  Matching the masked text
        # directly would mistake an escaped quote for a literal terminator.
        for match in re.finditer(r'"(?:[^"\\]|\\.)*"', text):
            if masked[match.start()] != '"' or masked[match.end() - 1] != '"':
                continue
            try:
                value = literal(text, masked, match.span())
            except ValueError:
                continue
            entries.append((value, bisect_right(offsets, match.start())))
        literals[file] = entries
        masked_sources[file] = masked
        source_lines[file] = offsets
    return literals, masked_sources, source_lines


def reference_hits(term: str, literals: dict[str, list[tuple[str, int]]], masked_sources: dict[str, str], source_lines: dict[str, list[int]], ui_only: bool, limit: int = 4) -> tuple[int, list[str]]:
    total = 0
    hits = []
    for file, entries in literals.items():
        for value, line_no in entries:
            if label_match(term, value):
                total += 1
                if len(hits) < limit:
                    hits.append(f"literal {value!r}@{file}:{line_no}")
    # Only symbolic identifiers (ALL_CAPS or snake_case) are searched in
    # source-wide mode.  Ordinary words such as `copy` or `delete` would
    # otherwise produce hundreds of irrelevant variable-name hits.  Matching
    # is case-sensitive, so STEP does not match an ordinary `step` variable.
    symbolic_identifier = re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*", term) and ("_" in term or (term.isupper() and len(term) > 1))
    if not ui_only and symbolic_identifier:
        pattern = re.compile(r"(?<![A-Za-z0-9_])" + re.escape(term) + r"(?![A-Za-z0-9_])")
        for file, masked in masked_sources.items():
            for match in pattern.finditer(masked):
                total += 1
                if len(hits) < limit:
                    line_no = bisect_right(source_lines[file], match.start())
                    hits.append(f"identifier {term}@{file}:{line_no}")
    return total, hits


def render_reference_checks(document: str) -> str:
    metadata = reference_metadata(document)
    if len(REFERENCE_CHECKS) != EXPECTED_REFERENCE:
        raise ValueError(f"Reference-check inventory drift: got {len(REFERENCE_CHECKS)}, expected {EXPECTED_REFERENCE}")
    if set(metadata) != set(REFERENCE_CHECKS):
        raise ValueError(f"Reference-check crosswalk drift: register={sorted(metadata)}, checks={sorted(REFERENCE_CHECKS)}")
    ui_sources = {file: (ROOT / file).read_text() for file in SOURCES}
    all_sources = {str(path.relative_to(ROOT)): path.read_text() for path in sorted((ROOT / "src").rglob("*.rs"))}
    ui_literals, _, _ = scan_sources(ui_sources)
    all_literals, all_masked, all_lines = scan_sources(all_sources)
    lines = [
        f"**Generated reference checks:** {len(REFERENCE_CHECKS)} reference-led rows. "
        "An absent command has no call site, so these rows use a curated reference-term inventory plus exact normalized UI string-literal and case-sensitive symbolic-identifier/literal searches; they are not hand-copied planned-label rows. "
        "`UI` searches complete ordinary string literals in menus.rs/trees.rs/panels.rs; `source-wide` searches ordinary string literals plus ALL_CAPS/snake_case identifiers in all src/**/*.rs (comments and raw strings masked). Hits are not equivalence claims, and no-hit results are limited to these traced paths. Section 5 retains the broader handler/model evidence.",
        "",
        "| Check | ID | Reference surface | Exact literal/identifier source check (up to four hits per search) | Pri | Scope | Primary disposition | Evidence |",
        "|---|---|---|---|---|---|---|---|",
    ]
    for index, (gap, (surface, terms)) in enumerate(REFERENCE_CHECKS.items(), 1):
        pri, scope, disposition, evidence = metadata[gap]
        if not terms:
            check = "No finite literal term set; manual module-specific review required (catch-all row)."
        else:
            ui_parts = []
            source_parts = []
            for term in terms:
                ui_count, ui_hits = reference_hits(term, ui_literals, {}, {}, ui_only=True)
                source_count, source_hits = reference_hits(term, all_literals, all_masked, all_lines, ui_only=False)
                ui_parts.append(f"{term}: " + (f"{ui_count} hit(s), " + ", ".join(ui_hits) if ui_hits else "no UI exact hit"))
                source_parts.append(f"{term}: " + (f"{source_count} hit(s), " + ", ".join(source_hits) if source_hits else "no source-wide exact hit"))
            check = "UI — " + "; ".join(ui_parts) + ". Source-wide — " + "; ".join(source_parts) + "."
        lines.append(
            f"| RC-{index:03d} | **{gap}** | {esc(surface)} | {esc(check)} | {pri} | {esc(scope)} | **{disposition}** | {evidence} |"
        )
    return "\n".join(lines)


def render_active(rows: list[dict]) -> str:
    lines = [
        f"**Generated active-trace inventory:** {len(rows)} targeted active call sites. "
        "These are source traces of known miswires/scope/reuse issues, not a list of every healthy command and not runtime verification. "
        "Enabled expressions and handler bodies are extracted from the Rust call site; lexical containers are listed separately.",
        "",
        "| Trace | Source | Context | Active label | Shortcut | Enabled expression | Lexical gate | Handler/body trace | ID | Pri | Scope | Class | Disposition | Evidence |",
        "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|",
    ]
    for index, row in enumerate(rows, 1):
        pri, scope, disposition, classification, evidence = ISSUES[row["issue"]]
        gates = "; ".join(row["gates"]) or "—"
        handler = row["handler"] or "—"
        lines.append(
            f"| AC-{index:03d} | `{row['file']}:{row['line']}` | {esc(row['context'])} | `{esc(row['label'])}` | "
            f"{esc(row['shortcut']) or '—'} | {esc(row['enabled'])} | {esc(gates)} | `{esc(handler)}` | **{row['issue']}** | {pri} | {esc(scope)} | "
            f"{esc(classification)} | **{disposition}** | {evidence} |"
        )
    return "\n".join(lines)


def render(calls: list[Call], active: list[dict], empty: list[dict], containers: int) -> tuple[str, str, str]:
    function_counts = Counter((c.file, c.function) for c in calls)
    function_labels = {key: len({c.label for c in calls if (c.file, c.function) == key}) for key in function_counts}
    function_summary = "; ".join(
        f"`{file}:{function}` {function_counts[(file, function)]}/{function_labels[(file, function)]}"
        for file, function in sorted(function_counts)
    )
    lines = [
        f"**Generated inventory:** {len(calls)} calls / {len({c.label for c in calls})} distinct labels; "
        f"{containers} hard-disabled containers / {len(empty)} empty buttons. "
        "Every row is **S+R** unless its evidence column says otherwise; **V is not claimed**. "
        "`planned(...)` itself is hidden by default and disabled when shown; additional lexical gates are listed verbatim modulo whitespace.",
        f"**By function (calls/distinct labels):** {function_summary}.",
        "",
        "| Call | Source | Context | Literal label | Shortcut | Lexical gate | ID | Pri | Scope | Class | Disposition | Evidence |",
        "|---|---|---|---|---|---|---|---|---|---|---|---|",
    ]
    for index, call in enumerate(calls, 1):
        pri, scope, disposition, classification, evidence = ISSUES[call.issue]
        lines.append(
            f"| PC-{index:03d} | `{call.file}:{call.line}` | {esc(call.context)} | `{esc(call.label)}` | "
            f"{esc(call.shortcut) or '—'} | {esc('; '.join(call.gates))} | **{call.issue}** | {pri} | {esc(scope)} | "
            f"{esc(classification)} | **{disposition}** | {evidence} |"
        )
    planned = "\n".join(lines)

    lines = [
        f"**Generated empty-ui inventory:** {containers} containers and {len(empty)} buttons. "
        "These are independent of `Show Planned Commands`: each container is literally `add_enabled_ui(false, ...)` and each listed menu body is empty.",
        "",
        "| Container | Source | Context | Empty button | Lexical gate | Related gap | Pri | Scope | Disposition | Evidence |",
        "|---|---|---|---|---|---|---|---|---|---|",
    ]
    for row in empty:
        # G75 owns the dead control; the related ID owns any future feature.
        pri, _, _, _, _ = ISSUES["G75"]
        related = row["related"]
        related_pri, related_scope, _, _, related_evidence = ISSUES.get(related, ("P2", "Core", "", "", "S+R"))
        scope_text = "Core UI" if related not in ("G106", "G116",) else related_scope
        lines.append(
            f"| EC-{row['container']:02d} | `{row['file']}:{row['container_line']}` (button :{row['line']}) | "
            f"{esc(row['context'])} | `{esc(row['label'])}` | {esc('; '.join(row['gates']))} | **G75** → {related} | {pri} | {esc(scope_text)} | "
            f"**Hide/remove** (feature disposition: {related}, {related_pri}) | S; related: {related_evidence} |"
        )
    empty_md = "\n".join(lines)
    return planned, render_active(active), empty_md


def replace_block(text: str, begin: str, end: str, body: str) -> str:
    pattern = re.compile(re.escape(begin) + r".*?" + re.escape(end), re.S)
    replacement = begin + "\n" + body + "\n" + end
    updated, count = pattern.subn(lambda _: replacement, text, count=1)
    if count != 1:
        raise ValueError(f"Expected one marker block: {begin}")
    return updated


def validate_active(rows: list[dict]) -> None:
    if len(rows) != EXPECTED_ACTIVE:
        raise ValueError(f"Active-trace drift: got {len(rows)}, expected {EXPECTED_ACTIVE}")
    by_file = Counter(row["file"] for row in rows)
    if dict(by_file) != EXPECTED_ACTIVE_BY_FILE:
        raise ValueError(f"Active-trace file drift: got {dict(by_file)}, expected {EXPECTED_ACTIVE_BY_FILE}")
    for row in rows:
        if row["kind"] != "item":
            continue
        if not row["handler"]:
            raise ValueError(f"Missing active handler at {row['file']}:{row['line']} {row['label']}")
        if any(re.search(r"\bitem\s*\(", gate) for gate in row["gates"]):
            raise ValueError(f"Self-referential active gate at {row['file']}:{row['line']} {row['label']}")
        if row["handler"].startswith(("&&", "||")):
            raise ValueError(f"Flattened active guard at {row['file']}:{row['line']} {row['label']}")
    duplicates = [row for row in rows if row["label"] == "Duplicate"]
    if len(duplicates) != 2 or any(row["handler"] != "guard: self.copy_selection(); { self.start_paste(); }" for row in duplicates):
        raise ValueError("Duplicate guard/body extraction drift")
    if any("copy_selection" in gate for row in duplicates for gate in row["gates"]):
        raise ValueError("Duplicate post-call guard leaked into lexical gates")
    if any(row["label"] == "Highlight Conductor Logic Lines of Signal" for row in rows):
        raise ValueError("G82: a logic-line label must stay planned until a real logic-line handler exists")
    device_highlight = [row for row in rows if row["context"] == "Device tree › device" and row["label"] == "Highlight Signal"]
    if len(device_highlight) != 1:
        raise ValueError("Device signal-highlight trace drift")
    row = device_highlight[0]
    if row["enabled"] != "!placed.is_empty()" or row["gates"] != ["early return if r.long_touched()"] or "placed.iter()" not in row["handler"] or "placed.first()" in row["handler"]:
        raise ValueError(f"Device signal-highlight extraction drift: {row}")


def generate() -> tuple[str, dict]:
    all_calls: list[Call] = []
    all_active: list[dict] = []
    all_empty: list[dict] = []
    container_total = 0
    stats = {}
    for file in SOURCES:
        original = (ROOT / file).read_text()
        masked = mask_source(original)
        menus = menu_spans(original, masked)
        arms = arm_spans(masked)
        ifs = if_spans(original, masked)
        enabled = enabled_spans(original, masked)
        calls = extract_calls(file, original, masked, menus, arms, ifs, enabled)
        active = extract_active(file, original, masked, menus, arms, ifs, enabled)
        empty, containers = extract_empty(file, original, masked, menus, arms, ifs, enabled)
        # Container numbers are global across the generated appendix, not reset
        # when the source file changes.
        for row in empty:
            row["container"] += container_total
        stats[file] = (len(calls), len({c.label for c in calls}), containers, len(empty))
        if (len(calls), len({c.label for c in calls})) != EXPECTED[file]:
            raise ValueError(f"Inventory drift in {file}: got {stats[file]}, expected {EXPECTED[file]} plus empty-ui counts")
        all_calls.extend(calls)
        all_active.extend(active)
        all_empty.extend(empty)
        container_total += containers
    actual_functions = Counter((c.file, c.function) for c in all_calls)
    if set(actual_functions) != set(EXPECTED_FUNCTIONS):
        raise ValueError(f"Function inventory drift: {sorted(actual_functions)}")
    for key, expected in EXPECTED_FUNCTIONS.items():
        actual = (actual_functions[key], len({c.label for c in all_calls if (c.file, c.function) == key}))
        if actual != expected:
            raise ValueError(f"Function inventory drift at {key}: got {actual}, expected {expected}")
    total = (len(all_calls), len({c.label for c in all_calls}))
    if total != EXPECTED_TOTAL:
        raise ValueError(f"Total inventory drift: got {total}, expected {EXPECTED_TOTAL}")
    if (container_total, len(all_empty)) != EXPECTED_EMPTY:
        raise ValueError(f"Empty-ui drift: got {(container_total, len(all_empty))}, expected {EXPECTED_EMPTY}")
    validate_active(all_active)
    used_labels = {c.label for c in all_calls}
    mapped_labels = set(LABEL_ISSUES) | {"Drawing..."}
    if used_labels != mapped_labels:
        raise ValueError(f"Crosswalk drift: unmapped={sorted(used_labels-mapped_labels)}, unused={sorted(mapped_labels-used_labels)}")
    planned, active_md, empty = render(all_calls, all_active, all_empty, container_total)
    text = DOC.read_text()
    reference_md = render_reference_checks(text)
    text = replace_block(text, "<!-- BEGIN GENERATED PLANNED CALLS -->", "<!-- END GENERATED PLANNED CALLS -->", planned)
    text = replace_block(text, "<!-- BEGIN GENERATED ACTIVE TRACES -->", "<!-- END GENERATED ACTIVE TRACES -->", active_md)
    text = replace_block(text, "<!-- BEGIN GENERATED EMPTY CONTAINERS -->", "<!-- END GENERATED EMPTY CONTAINERS -->", empty)
    text = replace_block(text, "<!-- BEGIN GENERATED REFERENCE CHECKS -->", "<!-- END GENERATED REFERENCE CHECKS -->", reference_md)
    return text, {"files": stats, "total": total, "active": len(all_active), "reference": len(REFERENCE_CHECKS), "empty": (container_total, len(all_empty))}


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true", help="fail if the generated blocks are stale")
    args = parser.parse_args()
    try:
        updated, stats = generate()
        current = DOC.read_text()
        if args.check:
            if current != updated:
                print("Generated appendix is stale; run python3 tools/generate_menu_audit.py", file=sys.stderr)
                return 1
            print("Generated appendix is up to date")
        else:
            DOC.write_text(updated)
            print(f"Updated {DOC.relative_to(ROOT)}")
        print(f"Inventory: {stats['total'][0]} calls / {stats['total'][1]} labels; active traces: {stats['active']}; reference checks: {stats['reference']}; empty UI: {stats['empty'][0]} containers / {stats['empty'][1]} buttons")
        for file, values in stats["files"].items():
            print(f"  {file}: calls/labels={values[0]}/{values[1]}, containers/buttons={values[2]}/{values[3]}")
        return 0
    except (ValueError, OSError) as exc:
        print(f"menu audit generation failed: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
