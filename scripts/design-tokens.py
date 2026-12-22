#!/usr/bin/env python3
"""Generate the Slint Theme and the allow-list from the figcraft design file.

Usage: design-tokens.py <path to .figcraft file>   read the design, refresh design-data.json, write the rest
       design-tokens.py --from-data               write the rest from design-data.json alone (what CI runs)

Writes, next to the Slint sources, in crates/fonoteca-client/ui/design:
  design-data.json  everything read from the design: the only input of the rendering step
  theme.slint       the Theme global
  exceptions.slint  the Exception and Ink globals: every value the components use that is not a Theme token
  allow-list.txt    each exception with the design node it comes from; the lint checks exceptions.slint against it

Same input gives byte-identical output. Standard library only.
"""

import json
import sys
import zipfile
from collections import defaultdict
from pathlib import Path

DESIGN_DIRECTORY = Path(__file__).resolve().parent.parent / "crates/fonoteca-client/ui/design"
THEME_PATH = DESIGN_DIRECTORY / "theme.slint"
EXCEPTIONS_PATH = DESIGN_DIRECTORY / "exceptions.slint"
ALLOW_LIST_PATH = DESIGN_DIRECTORY / "allow-list.txt"
DATA_PATH = DESIGN_DIRECTORY / "design-data.json"

# A value becomes a token when this many nodes use it. Radii break from 11 uses
# to 4 and spacing from 10 to 7; sizes have no break (10 and 9 uses sit side
# by side), so 10 is the round number nearest the breaks that exist.
REPEAT_THRESHOLD = 10

PAGE_CLIENT = 2
PAGE_COMPONENTS = 3

INK_PREFIX = "ink-"

FONT_WEIGHTS = {"Regular": 400, "Medium": 500, "SemiBold": 600, "Bold": 700}

CATEGORY_PREFIX = {
    "spacing": "spacing",
    "radius": "radius",
    "size": "size",
    "border_width": "border-width",
    "font_size": "font-size",
    "line_height": "line-height",
}


def load_document(figcraft_path):
    with zipfile.ZipFile(figcraft_path) as archive:
        return json.loads(archive.read("document.json"))


def hex_colour(rgba):
    channels = [round(rgba[key] * 255) for key in "rgb"]
    if rgba["a"] < 1:
        channels.append(round(rgba["a"] * 255))
    return "#" + "".join(f"{channel:02x}" for channel in channels)


def colour_tokens(variables):
    """Return [(slint name, light, dark)], failing if a mode value is missing."""
    colour_collection = next(c for c in variables["collections"] if c["name"] == "Color")
    mode_ids = {mode["name"]: mode["id"] for mode in colour_collection["modes"]}
    for required in ("Light", "Dark"):
        if required not in mode_ids:
            sys.exit(f"error: colour collection has no {required} mode")

    tokens = []
    for variable in variables["variables"]:
        if variable["resolvedType"] != "color":
            continue
        values = {}
        for mode_name in ("Light", "Dark"):
            entry = variable["values"].get(mode_ids[mode_name])
            if not entry or entry.get("type") != "color":
                sys.exit(f"error: variable '{variable['name']}' has no {mode_name} colour value")
            values[mode_name] = hex_colour(entry["value"])
        tokens.append((variable["name"].replace("/", "-"), values["Light"], values["Dark"]))
    return tokens


class DesignWalker:
    """Finds the nodes that define the design: the originals, not their copies."""

    def __init__(self, nodes):
        self.nodes = nodes

    def node(self, node_id):
        return self.nodes[str(node_id)]

    def ancestors(self, node):
        parent_id = node["parent"]
        while str(parent_id) in self.nodes:
            parent = self.node(parent_id)
            yield parent
            parent_id = parent.get("parent")

    def page_of(self, node):
        return next(a["id"] for a in self.ancestors(node) if a["type"] == "page")

    def defining_nodes(self):
        """Yield (page id, node, where it lives) for every node that sets its own values.

        Skipped: instance copies (they carry `source`), the dashed catalogue
        frames around component variants and the documentation chrome on the
        Components page (neither is UI), and the artboards on the Client page.
        """
        for node in self.nodes.values():
            if node["type"] in ("page", "componentSet") or "source" in node:
                continue
            ancestors = list(self.ancestors(node))
            page = ancestors[-1]["id"]
            if page == PAGE_CLIENT:
                if len(ancestors) == 1:
                    continue
                yield page, node, ancestors[-2]["name"]
            elif page == PAGE_COMPONENTS:
                component = next((a for a in [node, *ancestors] if a["type"] == "component"), None)
                if component is None:
                    continue
                yield page, node, self.component_name(component)

    def component_name(self, component):
        parent = self.node(component["parent"])
        return parent["name"] if parent["type"] == "componentSet" else component["name"]


def spacing_values(node):
    layout = node.get("layout")
    if not layout or layout["mode"] not in ("vertical", "horizontal"):
        return set()
    values = {layout["gap"], *layout["padding"]}
    if layout["wrap"]:
        values.add(layout["cross_gap"])
    return values


def size_values(page, node):
    # Client artboards and screen frames carry viewport geometry, not
    # design-system sizes, so only component definitions set size tokens.
    if page != PAGE_COMPONENTS or node["type"] in ("text", "vector"):
        return set()
    child_layout = node.get("child_layout")
    if child_layout is None:
        return {node["width"], node["height"]} if node["type"] == "component" else set()
    values = set()
    if child_layout["sizing_h"] == "fixed":
        values.add(node["width"])
    if child_layout["sizing_v"] == "fixed":
        values.add(node["height"])
    return values


def collect_uses(walker):
    """Return {category: {value: [(where, node name), ...]}}, one entry per node and value."""
    uses = defaultdict(lambda: defaultdict(list))

    def record(category, values, where, node):
        for value in values:
            if value != 0:
                uses[category][value].append((where, node["name"]))

    for page, node, where in walker.defining_nodes():
        record("spacing", spacing_values(node), where, node)
        record("size", size_values(page, node), where, node)
        if "corners" in node:
            record("radius", set(node["corners"]["radii"]), where, node)
        if node.get("strokes") and "stroke" in node and node["type"] != "vector":
            record("border_width", {node["stroke"]["weight"]}, where, node)
        if node["type"] == "text":
            style = node["style"]
            record("font_size", {style["font_size"]}, where, node)
            record("line_height", {style["line_height"]["value"]}, where, node)
            record("font_weight", {style["font_style"]}, where, node)
    return uses


def format_number(value):
    return f"{value:g}"


def token_name(category, value):
    if category == "font_weight":
        return "font-weight-" + value.lower()
    return f"{CATEGORY_PREFIX[category]}-{format_number(value).replace('.', '-')}"


def sort_key(value):
    return (isinstance(value, str), value)


def split_by_threshold(uses):
    tokens, exceptions = [], []
    for category, by_value in uses.items():
        for value in sorted(by_value, key=sort_key):
            entries = by_value[value]
            if len(entries) >= REPEAT_THRESHOLD:
                tokens.append((category, value, len(entries)))
            else:
                exceptions.extend((category, value, where, name) for where, name in sorted(set(entries)))
    return tokens, exceptions


# Values the design draws once and the repeat rule never sees: positions, shadows, strokes, the
# widths of fluid frames and the colours painted without a variable. Each entry is
# (name, what to read, names from a component set down to the node, which of several equal-named
# nodes by id). A path that finds no node, or nodes that disagree, stops the generator.
ARTIST_HEADER = "Components/Client/Shared/Artist header"
LOGO_IN_RINGS = "Components/Client/Onboarding/Logo in rings"
PERSON_TILE = "Components/Client/Tiles/Person tile"
PHONE_PERSON_TILE = "Components/Client/Tiles/Phone person tile"
ALBUM_TILE = "Components/Client/Tiles/Album tile"
SETTING = "Components/Client/Settings/Setting"
BAND_HEADINGS = "Components/Client/Settings/Band headings"
SEEK_BAR = "Components/Client/Seek bar"
GENRE_TILE = "Components/Client/Catalogue/Genre tile"
BANNER_TILE = "Components/Client/Tiles/Banner tile"
HOVERED_ARTWORK = (PERSON_TILE, "State=Hovered", "artwork")
SELECTABLE_MARK = (ALBUM_TILE, "State=Selectable", "artwork", "mark")
DESKTOP_LOGO_TILE = (LOGO_IN_RINGS, "Form=Desktop", "logo tile")
WAVEFORM = (SEEK_BAR, "Form=Desktop, Look=Waveform", "played")

MEASURED_LENGTHS = [
    ("size-26", "height", ("Components/Sidebar", "brand", "mark", "clef"), None),
    ("size-35", "height", ("Components/Client/Playlist nav item", "Kind=Playlist, State=Active"), None),
    ("size-144", "width", DESKTOP_LOGO_TILE, None),
    ("size-260", "height", (ARTIST_HEADER, "Form=Phone", "banner"), None),
    # The four rings are told apart by their order: 232, 360, 500, 660.
    ("size-500", "width", (LOGO_IN_RINGS, "Form=Desktop", "ring"), 2),
    ("artist-picture-top-desktop", "y", (ARTIST_HEADER, "Form=Desktop", "picture"), None),
    ("artist-picture-top-phone", "y", (ARTIST_HEADER, "Form=Phone", "picture"), None),
    ("artist-actions-top-desktop", "y", (ARTIST_HEADER, "Form=Desktop", "actions"), None),
    ("artist-actions-top-phone", "y", (ARTIST_HEADER, "Form=Phone", "actions"), None),
    ("brand-logo-top", "y", ("Components/Client/Onboarding/Brand panel", "logo"), None),
    ("logo-shadow-blur", "shadow-blur", DESKTOP_LOGO_TILE, None),
    ("logo-shadow-offset", "shadow-offset-y", DESKTOP_LOGO_TILE, None),
    ("ring-width", "stroke-weight", (LOGO_IN_RINGS, "Form=Desktop", "ring"), 0),
    ("round-inset-desktop", "x", (PERSON_TILE, "State=Selectable", "artwork", "mark"), None),
    ("round-inset-phone", "x", (PHONE_PERSON_TILE, "Size=Phone shelf, State=Selectable", "artwork", "mark"), None),
    ("menu-size", "width", (*HOVERED_ARTWORK, "menu"), None),
    ("mark-size", "width", SELECTABLE_MARK, None),
    ("badge-size", "width", ("Components/Client/Tiles/Badge", "Meaning=Downloaded"), None),
    ("shadow-blur", "shadow-blur", SELECTABLE_MARK, None),
    ("shadow-offset", "shadow-offset-y", SELECTABLE_MARK, None),
    ("size-34", "width", ("Components/Client/Settings/Accent swatch", "Form=Phone, Color=System, State=Chosen", "disc"), None),
    ("size-9-5", "y", (SETTING, "Form=Desktop, Control=Select, Notes=None", "control", "Field"), None),
    ("size-13", "y", (SETTING, "Form=Phone, Control=Select, Notes=None", "control", "Value"), None),
    ("waveform-pitch", "vertex-pitch", WAVEFORM, None),
    ("waveform-bar-width", "stroke-weight", WAVEFORM, None),
    ("band-filter-column", "width", (BAND_HEADINGS, "Filter"), None),
    ("band-number-column", "width", (BAND_HEADINGS, "Hz"), None),
    ("mini-title-size", "child-font-size", ("Components/Client/Mini player", "Source=Work", "bar", "words", "title line"), None),
    ("size-800", "width", ("Album · Desktop · Light", "page", "head", "about"), None),
    # The player bar's middle at the design's 1440 px window: wider windows give the sides the rest.
    ("size-559", "width", ("Components/Client/Player bar", "Source=Track", "zones", "transport"), None),
    ("text-area-height", "height", ("Settings · Sound processing · paste AutoEQ · Desktop · Light", "scrim", "window", "dialog/Paste AutoEQ settings", "AutoEQ settings"), None),
    ("glyph-stroke-ratio", "stroke-ratio", (*HOVERED_ARTWORK, "badge", "icon/download", "glyph"), None),
]

MEASURED_COLOURS = [
    ("on-artwork", "fill", (*HOVERED_ARTWORK, "menu"), None),
    ("shade-end", "gradient-end", (GENRE_TILE, "Form=Desktop, State=Default", "shade"), None),
    ("tint-green", "fill", (BANNER_TILE, "Form=Desktop, Tint=Green", "wash"), None),
    ("tint-blue", "fill", (BANNER_TILE, "Form=Desktop, Tint=Blue", "wash"), None),
    ("tint-red", "fill", (BANNER_TILE, "Form=Desktop, Tint=Red", "wash"), None),
    ("logo-shadow", "shadow-colour", DESKTOP_LOGO_TILE, None),
    ("scrim", "fill", ("Components/Client/Tiles/Badge", "Meaning=Downloaded"), None),
    ("hover-veil", "fill", (*HOVERED_ARTWORK, "veil"), None),
    ("mark-shadow", "shadow-colour", SELECTABLE_MARK, None),
    ("on-artwork-muted", "fill", (GENRE_TILE, "Form=Desktop, State=Default", "words", "0 albums"), None),
    ("toast-shadow", "shadow-colour", ("Components/Client/Shared/Selection bar", "Form=Desktop, Offers=Menu"), None),
    ("menu-glyph", "fill", (*HOVERED_ARTWORK, "menu", "icon/more", "glyph"), None),
    ("page-veil", "fill", ("Albums · Sort menu · Phone · Light", "scrim"), None),
    ("lightbox", "fill", ("Booklet · Desktop · Light", "lightbox"), None),
    ("tint-opacity", "opacity", (BANNER_TILE, "Form=Desktop, Tint=Green", "wash"), None),
]

# Not drawn, so no node can give them. Each reason says why the number is what it is.
NOT_DRAWN_LENGTHS = [
    ("unbounded", "100000px", "a maximum size no screen reaches, standing for 'no maximum' where Slint has no such value"),
]

# Values the app needs that no design node draws, so they are not read from the design file. Unlike
# NOT_DRAWN_LENGTHS they are part of the design system and live in Theme, not Exception.
NON_DESIGN_TOKENS = [
    ("phone-breakpoint", "700px", "the window width below which the app lays out as a phone; the design has a Phone form but no width for it"),
    ("settings-list-breakpoint", "1250px", "the window width below which the Settings pages leave out the list of pages beside them and the list becomes a page of its own; the sidebar, the list and the widest page, the EQ, need 1244px"),
    ("compact-actions-breakpoint", "1100px", "the window width below which a title bar draws Filters, Columns and Play as icons alone; the words do not fit beside the sidebar"),
    ("home-cards-breakpoint", "1350px", "the window width below which Home sets its five figure cards three to a row; their words do not fit side by side beside the sidebar"),
    ("gesture-reach", "72px", "how far a finger pulls a page down from its top, or swipes in from a side, for letting go to count; no design node draws a gesture"),
    ("gesture-edge", "20px", "how wide the strips are at a page's sides that a swipe back or forward starts from"),
    ("home-rankings-breakpoint", "1100px", "the window width below which Home shows one ranking at a time, as on a phone; three do not fit beside the sidebar"),
]

# figcraft stores no stroke weight for a stroke left at its default, which is 1.
DEFAULT_STROKE_WEIGHT = 1.0


def solid_hex(paint):
    return hex_colour({**paint["color"], "a": paint["color"]["a"] * paint["opacity"]})


def effect_of(node):
    return node["effects"][0]


def child_text(node, walker):
    return walker.node(node["children"][0])


READ_LENGTHS = {
    "width": lambda node, walker: node["width"],
    "height": lambda node, walker: node["height"],
    "x": lambda node, walker: node["transform"][4],
    "y": lambda node, walker: node["transform"][5],
    "shadow-blur": lambda node, walker: effect_of(node)["radius"],
    "shadow-offset-y": lambda node, walker: effect_of(node)["offset"][1],
    "stroke-weight": lambda node, walker: node["stroke"]["weight"] if "stroke" in node else DEFAULT_STROKE_WEIGHT,
    "vertex-pitch": lambda node, walker: node["network"]["vertices"][2]["x"] - node["network"]["vertices"][0]["x"],
    "child-font-size": lambda node, walker: child_text(node, walker)["style"]["font_size"],
}
READ_NUMBERS = {
    "opacity": lambda node, walker: node["opacity"],
    "stroke-ratio": lambda node, walker: node["stroke"]["weight"] / walker.node(node["parent"])["width"],
}
READ_COLOURS = {
    "fill": lambda node, walker: solid_hex(node["fills"][0]),
    "gradient-end": lambda node, walker: hex_colour(node["fills"][0]["stops"][-1]["color"]),
    "shadow-colour": lambda node, walker: hex_colour(effect_of(node)["color"]),
}


def find_by_path(walker, names_index, path, nth):
    """The nodes whose names, read from the page down, end with the path."""
    matches = []
    for node in names_index[path[-1]]:
        chain = [node["name"], *(ancestor["name"] for ancestor in walker.ancestors(node))]
        if chain[: len(path)] == list(reversed(path)):
            matches.append(node)
    matches.sort(key=lambda node: node["id"])
    if not matches:
        sys.exit(f"error: no design node at {' > '.join(path)}")
    return matches if nth is None else [matches[nth]]


def read_measured(walker, names_index, name, reading, path, nth):
    """Return (type, value text, where) for one measured entry; the matching nodes must agree."""
    if reading in READ_LENGTHS:
        kind, read, show = "length", READ_LENGTHS[reading], lambda value: f"{format_number(round(value, 4))}px"
    elif reading in READ_NUMBERS:
        kind, read, show = "float", READ_NUMBERS[reading], lambda value: format_number(round(value, 4))
    else:
        kind, read, show = "color", READ_COLOURS[reading], str
    values = {show(read(node, walker)) for node in find_by_path(walker, names_index, path, nth)}
    if len(values) != 1:
        sys.exit(f"error: {name}: nodes at {' > '.join(path)} disagree: {sorted(values)}")
    return kind, values.pop(), " > ".join(path)


def measured_entries(walker):
    names_index = defaultdict(list)
    for node in walker.nodes.values():
        names_index[node["name"]].append(node)
    entries = []
    for prefix, table in (("", MEASURED_LENGTHS), (INK_PREFIX, MEASURED_COLOURS)):
        for name, reading, path, nth in table:
            kind, value, where = read_measured(walker, names_index, name, reading, path, nth)
            entries.append([prefix + name, kind, value, where])
    return entries


def slint_value(category, value):
    """Return (slint type, value text) for a drawn size or font weight."""
    if category == "font_weight":
        return "int", str(FONT_WEIGHTS[value])
    return "length", f"{format_number(value)}px"


def exception_rows(data):
    """Return [(name, slint type, value text, where)]: repeat-rule exceptions, measured values, then values not drawn."""
    rows = []
    for category, value, where, node_name in data["exceptions"]:
        kind, text = slint_value(category, value)
        rows.append((token_name(category, value), kind, text, f"{where} > {node_name}"))
    rows.extend(tuple(row) for row in data["measured"])
    rows.extend((name, "length", text, f"not drawn: {reason}") for name, text, reason in NOT_DRAWN_LENGTHS)
    return rows


def render_global(name, rows):
    lines = [f"export global {name} {{"]
    seen = {}
    for row_name, kind, text, _where in rows:
        if row_name in seen:
            if seen[row_name] != text:
                sys.exit(f"error: {row_name} is {seen[row_name]} and {text}")
            continue
        seen[row_name] = text
        lines.append(f"    out property <{kind}> {row_name.removeprefix(INK_PREFIX)}: {text};")
    lines.append("}")
    return "\n".join(lines) + "\n"


def render_exceptions(rows):
    ink_rows = [row for row in rows if row[0].startswith(INK_PREFIX)]
    other_rows = [row for row in rows if not row[0].startswith(INK_PREFIX)]
    return "\n".join([
        "// Generated by scripts/design-tokens.py from the figcraft design file. Do not edit.",
        "// Every value the components use that is not a Theme token: the values the design draws once, and",
        "// what it paints without a variable (Ink, the same in Light and Dark). allow-list.txt says which",
        "// design node each one comes from.",
        render_global("Exception", other_rows),
        render_global("Ink", ink_rows),
    ])


def render_theme(colours, tokens):
    lines = [
        "// Generated by scripts/design-tokens.py from the figcraft design file. Do not edit.",
        "import { Palette } from \"std-widgets.slint\";",
        "",
        "export global Theme {",
        "    // Anything but Dark, including an unknown system setting, shows Light.",
        "    out property <bool> dark: Palette.color-scheme == ColorScheme.dark;",
        "",
    ]
    for name, light, dark in colours:
        lines.append(f"    out property <color> {name}: root.dark ? {dark} : {light};")
    lines.append("")
    for category, value, _count in tokens:
        kind, text = slint_value(category, value)
        lines.append(f"    out property <{kind}> {token_name(category, value)}: {text};")
    lines.append("")
    for name, text, reason in NON_DESIGN_TOKENS:
        lines.append(f"    // Not from the design: {reason}.")
        lines.append(f"    out property <length> {name}: {text};")
    lines.append("}")
    return "\n".join(lines) + "\n"


def render_allow_list(rows):
    lines = [
        "# One named exception per line: name, value, the design node it comes from.",
        "# Generated by scripts/design-tokens.py. Do not edit.",
    ]
    lines.extend(f"{name}\t{text}\t{where}" for name, _kind, text, where in rows)
    return "\n".join(lines) + "\n"


def extract_data(document):
    walker = DesignWalker(document["nodes"])
    tokens, exceptions = split_by_threshold(collect_uses(walker))
    return {
        "colours": colour_tokens(document["variables"]),
        "tokens": tokens,
        "exceptions": exceptions,
        "measured": measured_entries(walker),
    }


def dump_data(data):
    """JSON with one row per line, so a changed design shows as a small diff."""
    sections = []
    for key, rows in data.items():
        row_lines = ",\n".join("  " + json.dumps(row, ensure_ascii=False) for row in rows)
        sections.append(f' "{key}": [\n{row_lines}\n ]')
    return "{\n" + ",\n".join(sections) + "\n}\n"


def write_outputs(data):
    rows = exception_rows(data)
    THEME_PATH.write_text(render_theme(data["colours"], data["tokens"]))
    EXCEPTIONS_PATH.write_text(render_exceptions(rows))
    ALLOW_LIST_PATH.write_text(render_allow_list(rows))


def print_report(data):
    print(f"colours: {len(data['colours'])} (Light and Dark)")
    print(f"repeat threshold: a value used by at least {REPEAT_THRESHOLD} nodes becomes a token")
    print(f"size tokens: {len(data['tokens'])}, one-off sizes: {len(data['exceptions'])}, measured values: {len(data['measured'])}")


def main():
    if sys.argv[1:] == ["--from-data"]:
        data = json.loads(DATA_PATH.read_text())
    elif len(sys.argv) == 2:
        data = extract_data(load_document(sys.argv[1]))
        DESIGN_DIRECTORY.mkdir(parents=True, exist_ok=True)
        DATA_PATH.write_text(dump_data(data))
    else:
        sys.exit(__doc__)
    write_outputs(data)
    print_report(data)


if __name__ == "__main__":
    main()
