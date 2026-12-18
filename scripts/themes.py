#!/usr/bin/env python3
"""Pack the tinted-theming base16 schemes into app-ui's two theme assets.

    git clone --depth 1 --branch spec-0.11 https://github.com/tinted-theming/schemes /tmp/schemes
    python3 -I scripts/themes.py /tmp/schemes

Writes `app-ui/assets/themes/`:

- `colors.bin`: one fixed 33-byte record per scheme, in `names.txt` order: the eleven
  roles ksic reads (see `ROLES`), three bytes each. No header, no padding.
- `names.txt`: one line per scheme, sorted: `id` or `id|Display name`. The name is
  stored only when it is not the id in title case.
- `CREDITS.md`: every scheme's author, the source commit and the MIT licence text.

Both binaries are `include_*!`d, so they live in read-only pages the kernel loads on
first touch: no parsing at startup and no heap. The run is deterministic.
"""
import os
import re
import subprocess
import sys

# base00 background, 01 chrome, 02 selection, 03 dim text, 05 text, 08 red, 0A yellow,
# 0B green, 0C cyan, 0D blue, 0E magenta. The other five are never read.
ROLES = ["00", "01", "02", "03", "05", "08", "0A", "0B", "0C", "0D", "0E"]
# Dark when base00's relative luminance is under this: the point where white text and
# black text have the same contrast. `app-ui/src/theme/scheme.rs` applies the same rule.
DARK_BELOW = 0.179


def luminance(hex6):
    def channel(i):
        c = int(hex6[i : i + 2], 16) / 255
        return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4

    return 0.2126 * channel(0) + 0.7152 * channel(2) + 0.0722 * channel(4)


def parse(path):
    scheme = {"palette": {}}
    in_palette = False
    for line in open(path, encoding="utf-8"):
        line = line.rstrip("\n")
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        if not line.startswith(" "):
            key, _, value = line.partition(":")
            value = value.strip().strip("\"'")
            in_palette = key == "palette"
            if not in_palette:
                scheme[key] = value
            continue
        match = re.match(r'^\s+base([0-9A-F]{2}):\s*"?#?([0-9A-Fa-f]{6})"?', line)
        if in_palette and match:
            scheme["palette"][match.group(1)] = match.group(2).lower()
    return scheme


def title_case(slug):
    return " ".join(word[:1].upper() + word[1:] for word in slug.split("-"))


def squash(text):
    return re.sub(r"[^a-z0-9]", "", text.lower())


def main(root):
    out = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "app-ui", "assets", "themes")
    os.makedirs(out, exist_ok=True)
    schemes = []
    base = os.path.join(root, "base16")
    for file in sorted(os.listdir(base)):
        if not file.endswith(".yaml"):
            continue
        slug = file[:-5]
        data = parse(os.path.join(base, file))
        assert re.fullmatch(r"[a-z0-9-]+", slug), slug
        assert len(data["palette"]) == 16, (slug, "needs 16 colours")
        dark = luminance(data["palette"]["00"]) < DARK_BELOW
        assert dark == (data["variant"] == "dark"), (slug, "variant disagrees with base00")
        schemes.append((slug, data))
    schemes.sort(key=lambda item: item[0])

    names, colors, credits = [], bytearray(), []
    for slug, data in schemes:
        name = " ".join(data["name"].split())
        explicit = squash(name) != squash(slug)
        names.append(f"{slug}|{name}" if explicit else slug)
        for role in ROLES:
            colors += bytes.fromhex(data["palette"][role])
        credits.append(f"| {name} | {data.get('author', '').replace('|', '/')} |")
    assert len(colors) == 33 * len(schemes)

    commit = subprocess.run(
        ["git", "-C", root, "rev-parse", "HEAD"], capture_output=True, text=True, check=True
    ).stdout.strip()
    licence = open(os.path.join(root, "LICENSE"), encoding="utf-8").read().strip()
    with open(os.path.join(out, "names.txt"), "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(names) + "\n")
    with open(os.path.join(out, "colors.bin"), "wb") as f:
        f.write(colors)
    with open(os.path.join(out, "CREDITS.md"), "w", encoding="utf-8", newline="\n") as f:
        f.write(
            "# Theme credits\n\n"
            "The bundled colour schemes are the base16 schemes of\n"
            "[tinted-theming/schemes](https://github.com/tinted-theming/schemes) "
            f"(branch `spec-0.11`, commit `{commit}`), under the MIT licence below.\n"
            "`scripts/themes.py` packs them; each author keeps the credit for their scheme.\n\n"
            f"```\n{licence}\n```\n\n"
            "| Scheme | Author |\n|---|---|\n" + "\n".join(credits) + "\n"
        )
    print(f"{len(schemes)} schemes, colors.bin {len(colors)} B, names.txt {sum(map(len, names)) + len(names)} B")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
