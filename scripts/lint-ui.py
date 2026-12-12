#!/usr/bin/env python3
"""Lint the Slint UI against the design system rules (DESIGN.md decisions 7 and 20).

Usage: lint-ui.py [--self-test]

Every .slint file under ui/ has one role:
  theme       design/theme.slint, generated: exempt.
  exceptions  design/exceptions.slint, generated: the only place for a drawn value. Each value must be
              listed under the same name in allow-list.txt, which names the design node it comes from.
  base        any other .slint under design/ outside design/screens.
  screen      every .slint under design/screens/, subfolders included, and every .slint under ui/
              outside design/, except LEGACY_FILE_NAMES.

Rules, by id:
  hex-colour        no #rgb/#rrggbb, no rgb()/hsl() calls and no named colour (red, Colors.blue);
                    colours come from Theme, or from Ink in exceptions.slint.
  length-literal    no length literal in px, phx, pt, em, rem, mm, cm or in, whatever the spacing or
                    exponent (`12 px`, `1.5e1px`). 0px is fine, and so is `/ 1px`, which turns a length
                    into a number. Use a Theme token or an Exception. Arithmetic that only scales tokens
                    and unitless numbers (`Theme.spacing-8 * 2`) holds no length literal.
  font-size-number  `font-size` set to a bare number (no unit, no Theme token or property).
  exception-not-listed  a value in exceptions.slint that no allow-list names with that value.
  hand-built-touch  a screen uses a TouchArea, a FocusScope or a Rectangle, as an element or as what a
                    component inherits: all three belong to a base component.
  own-component     a screen declares a component whose name says button, row or menu,
                    or builds a menu from PopupWindow.

Exit status 1 when anything is reported. Standard library only.
"""

import re
import sys
from pathlib import Path

REPOSITORY = Path(__file__).resolve().parent.parent
UI_DIRECTORY = REPOSITORY / "crates/fonoteca-client/ui"
BASE_DIRECTORY = UI_DIRECTORY / "design"
SCREEN_DIRECTORY = BASE_DIRECTORY / "screens"
THEME_FILE_NAME = "theme.slint"
EXCEPTIONS_FILE_NAME = "exceptions.slint"
ALLOW_LIST_PATH = BASE_DIRECTORY / "allow-list.txt"
FIXTURE_DIRECTORY = Path(__file__).resolve().parent / "lint-ui-fixtures"

# The old UI, kept until its screens are rewritten. Remove a name here when its screen is
# rewritten: from then on the screen rules cover it.
LEGACY_FILE_NAMES = {"app.slint", "components.slint", "tabs.slint", "workbench.slint"}

ROLE_THEME, ROLE_EXCEPTIONS, ROLE_BASE, ROLE_SCREEN = "theme", "exceptions", "base", "screen"

OWN_COMPONENT_WORDS = {"Button", "Row", "Menu"}
INK_GLOBAL_NAME = "Ink"
INK_ENTRY_PREFIX = "ink-"

# The CSS colour names, which Slint accepts as `red` and as `Colors.red`.
NAMED_COLOURS = """aliceblue antiquewhite aqua aquamarine azure beige bisque black blanchedalmond blue blueviolet
brown burlywood cadetblue chartreuse chocolate coral cornflowerblue cornsilk crimson cyan darkblue darkcyan
darkgoldenrod darkgray darkgreen darkgrey darkkhaki darkmagenta darkolivegreen darkorange darkorchid darkred
darksalmon darkseagreen darkslateblue darkslategray darkslategrey darkturquoise darkviolet deeppink deepskyblue
dimgray dimgrey dodgerblue firebrick floralwhite forestgreen fuchsia gainsboro ghostwhite gold goldenrod gray
green greenyellow grey honeydew hotpink indianred indigo ivory khaki lavender lavenderblush lawngreen
lemonchiffon lightblue lightcoral lightcyan lightgoldenrodyellow lightgray lightgreen lightgrey lightpink
lightsalmon lightseagreen lightskyblue lightslategray lightslategrey lightsteelblue lightyellow lime limegreen
linen magenta maroon mediumaquamarine mediumblue mediumorchid mediumpurple mediumseagreen mediumslateblue
mediumspringgreen mediumturquoise mediumvioletred midnightblue mintcream mistyrose moccasin navajowhite navy
oldlace olive olivedrab orange orangered orchid palegoldenrod palegreen paleturquoise palevioletred papayawhip
peachpuff peru pink plum powderblue purple rebeccapurple red rosybrown royalblue saddlebrown salmon sandybrown
seagreen seashell sienna silver skyblue slateblue slategray slategrey snow springgreen steelblue tan teal
thistle tomato turquoise violet wheat white whitesmoke yellow yellowgreen""".split()

HEX_COLOUR = re.compile(r"#[0-9a-fA-F]{3,8}\b|\b(?:rgb|rgba|hsl|hsv|argb)\s*\(")
# A colour name is only a colour where a value can start: after `:`, `?`, `,`, `(` or `[`.
NAMED_COLOUR = re.compile(
    r"\bColors\.[\w-]+|(?<=[:?,(\[])\s*(?:" + "|".join(NAMED_COLOURS) + r")(?![\w.-])"
)
ENUM_DECLARATION = re.compile(r"\benum\s+[\w-]+\s*\{[^}]*\}")
LENGTH_LITERAL = re.compile(r"(?<![\w.])(\d*\.?\d+(?:[eE][+-]?\d+)?)\s*(px|phx|pt|rem|em|mm|cm|in)\b")
FONT_SIZE_VALUE = re.compile(r"\bfont-size\s*:([^;{}]*)")
HAND_BUILT_ELEMENT = re.compile(r"\b(?:TouchArea|FocusScope|Rectangle)\b")
POPUP_WINDOW = re.compile(r"\bPopupWindow\b")
COMPONENT_DECLARATION = re.compile(r"\bcomponent\s+([A-Za-z_][\w-]*)")
CAMEL_WORD = re.compile(r"[A-Z][a-z0-9]*")
GLOBAL_BLOCK = re.compile(r"\bexport\s+global\s+([\w-]+)\s*\{(.*?)\n\}", re.S)
VALUE_PROPERTY = re.compile(r"\bout\s+property\s*<(length|color|float|int)>\s*([\w-]+)\s*:\s*([^;]+);")


def blank_comments_and_strings(source):
    """Replace comments and string contents with spaces, keeping line numbers and offsets."""
    result = []
    index = 0
    while index < len(source):
        pair = source[index : index + 2]
        if pair == "//":
            end = source.find("\n", index)
            end = len(source) if end == -1 else end
        elif pair == "/*":
            end = source.find("*/", index + 2)
            end = len(source) if end == -1 else end + 2
        elif source[index] == '"':
            end = index + 1
            while end < len(source) and source[end] != '"':
                end += 2 if source[end] == "\\" else 1
            result.append('"' + _spaces(source[index + 1 : end]) + '"')
            index = end + 1
            continue
        else:
            result.append(source[index])
            index += 1
            continue
        result.append(_spaces(source[index:end]))
        index = end
    return "".join(result)


def _spaces(text):
    return "".join(character if character == "\n" else " " for character in text)


def load_allow_list(path):
    """Return {entry name: value} from the tab separated allow-list."""
    allowed = {}
    for line in path.read_text().splitlines():
        if not line or line.startswith("#"):
            continue
        name, value, _where = line.split("\t", 2)
        allowed[name] = value
    return allowed


def role_of(path):
    """The role of a .slint file under ui/, or None when the file is not linted."""
    if not path.is_relative_to(BASE_DIRECTORY):
        return None if path.name in LEGACY_FILE_NAMES else ROLE_SCREEN
    if path.is_relative_to(SCREEN_DIRECTORY):
        return ROLE_SCREEN
    if path.parent == BASE_DIRECTORY and path.name == THEME_FILE_NAME:
        return ROLE_THEME
    if path.parent == BASE_DIRECTORY and path.name == EXCEPTIONS_FILE_NAME:
        return ROLE_EXCEPTIONS
    return ROLE_BASE


def line_of(text, offset):
    return text.count("\n", 0, offset) + 1


def check_colours(text):
    without_enums = ENUM_DECLARATION.sub(lambda match: _spaces(match.group()), text)
    for match in HEX_COLOUR.finditer(text):
        yield line_of(text, match.start()), "hex-colour", f"colour literal {match.group().strip()}: use a Theme colour"
    for match in NAMED_COLOUR.finditer(without_enums):
        yield line_of(text, match.start()), "hex-colour", f"named colour {match.group().strip()}: use a Theme colour"


def is_length_to_number_conversion(text, match):
    """`length / 1px` is how Slint turns a length into a number; it draws nothing."""
    return float(match.group(1)) == 1 and match.group(2) == "px" and text[: match.start()].rstrip().endswith("/")


def check_length_literals(text):
    for match in LENGTH_LITERAL.finditer(text):
        if float(match.group(1)) == 0 or is_length_to_number_conversion(text, match):
            continue
        yield line_of(text, match.start()), "length-literal", f"{match.group()}: use a Theme token or an Exception"


def check_font_size_numbers(text):
    for match in FONT_SIZE_VALUE.finditer(text):
        value = match.group(1)
        if re.search(r"[A-Za-z_]", re.sub(r"[\d.]+\s*(px|phx)\b", "", value)):
            continue
        if not re.search(r"(?<![\w.])\d*\.?\d+(?!\w)", value):
            continue
        yield line_of(text, match.start()), "font-size-number", f"font-size:{value.rstrip()} has no Theme token"


def check_exceptions(text, allowed):
    for global_match in GLOBAL_BLOCK.finditer(text):
        prefix = INK_ENTRY_PREFIX if global_match.group(1) == INK_GLOBAL_NAME else ""
        for match in VALUE_PROPERTY.finditer(global_match.group(2)):
            _kind, name, value = match.groups()
            if allowed.get(prefix + name) == value.strip():
                continue
            offset = global_match.start(2) + match.start()
            yield line_of(text, offset), "exception-not-listed", f"{name}: {value.strip()} is in no allow-list under that name"


def check_screen_structure(text):
    for match in HAND_BUILT_ELEMENT.finditer(text):
        yield line_of(text, match.start()), "hand-built-touch", f"{match.group()} in a screen: use a base component"
    for match in POPUP_WINDOW.finditer(text):
        yield line_of(text, match.start()), "own-component", "PopupWindow in a screen builds a menu: use the base menu"
    for match in COMPONENT_DECLARATION.finditer(text):
        name = match.group(1)
        if OWN_COMPONENT_WORDS & set(CAMEL_WORD.findall(name)):
            yield line_of(text, match.start()), "own-component", f"screen declares {name}: buttons, rows and menus are base components"


def lint_source(source, role, allowed):
    """Return sorted (line, rule id, message) findings for one file's text."""
    text = blank_comments_and_strings(source)
    findings = []
    if role == ROLE_EXCEPTIONS:
        findings += check_exceptions(text, allowed)
    if role in (ROLE_BASE, ROLE_SCREEN):
        findings += check_colours(text)
        findings += check_length_literals(text)
        findings += check_font_size_numbers(text)
    if role == ROLE_SCREEN:
        findings += check_screen_structure(text)
    return sorted(findings)


def lint_repository():
    allowed = load_allow_list(ALLOW_LIST_PATH)
    failed = False
    for path in sorted(UI_DIRECTORY.rglob("*.slint")):
        role = role_of(path)
        if role is None:
            continue
        for line, rule, message in lint_source(path.read_text(), role, allowed):
            print(f"{path.relative_to(REPOSITORY)}:{line}: [{rule}] {message}")
            failed = True
    return failed


# Fixture names carry the role and the verdict: `<role>-<rule id>.slint` must report exactly that
# rule (`--<variant>` after the id tells several fixtures of one rule apart); `good-<role>.slint`
# must report nothing. Fixtures use their own small allow-list.
FIXTURE_ALLOW_LIST = {"size-80": "80px", "glyph-stroke-ratio": "0.07", "ink-scrim": "#00000073"}
FIXTURE_ROLES = {"base": ROLE_BASE, "screen": ROLE_SCREEN, "exceptions": ROLE_EXCEPTIONS}

# (path under ui/, expected role): where a file lives decides which rules cover it.
ROLE_EXAMPLES = [
    ("design/theme.slint", ROLE_THEME),
    ("design/exceptions.slint", ROLE_EXCEPTIONS),
    ("design/actions.slint", ROLE_BASE),
    ("design/screens/albums.slint", ROLE_SCREEN),
    ("design/screens/library/albums.slint", ROLE_SCREEN),
    ("design/screens/library/tabs/theme.slint", ROLE_SCREEN),
    ("design/screens/exceptions.slint", ROLE_SCREEN),
    ("design/widgets/screens/albums.slint", ROLE_BASE),
    ("design/screens.slint", ROLE_BASE),
    ("pages/albums.slint", ROLE_SCREEN),
    ("app.slint", None),
]


def self_test():
    failed = False
    fixtures = sorted(FIXTURE_DIRECTORY.glob("*.slint"))
    for path in fixtures:
        name = path.stem.removeprefix("good-")
        role = FIXTURE_ROLES[name.split("-", 1)[0]]
        expected = set() if path.stem.startswith("good-") else {path.stem.split("--")[0].split("-", 1)[1]}
        rules = {rule for _line, rule, _message in lint_source(path.read_text(), role, FIXTURE_ALLOW_LIST)}
        if rules != expected:
            print(f"FAIL {path.name}: expected {sorted(expected)}, got {sorted(rules)}")
            failed = True
    for relative, expected_role in ROLE_EXAMPLES:
        role = role_of(UI_DIRECTORY / relative)
        if role != expected_role:
            print(f"FAIL role of {relative}: expected {expected_role}, got {role}")
            failed = True
    if not fixtures:
        print("FAIL: no fixtures found")
        failed = True
    print("self-test " + ("failed" if failed else f"passed ({len(fixtures)} fixtures, {len(ROLE_EXAMPLES)} roles)"))
    return failed


if __name__ == "__main__":
    if sys.argv[1:] == ["--self-test"]:
        sys.exit(self_test())
    if len(sys.argv) > 1:
        sys.exit(__doc__)
    sys.exit(lint_repository())
