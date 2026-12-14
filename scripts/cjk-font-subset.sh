#!/usr/bin/env bash
# The Chinese font of the editor, cut down to what it needs.
#
# egui draws only the glyphs of the fonts it is given, and none of them holds
# a Chinese character. Noto Sans CJK SC whole is 16 MB; the editor ships the
# 3,755 most common characters (GB 2312 level 1, which covers nearly all of
# everyday text), the punctuation rows of GB 2312, and every character its
# own Chinese text uses — under 1 MB.
#
# Run it again after the Chinese catalog (crates/newera-app/src/i18n/zh.rs,
# or the generated names in i18n/names.rs) gains a character the font
# lacks: the test `i18n::tests::the_chinese_font_draws_every_chinese_label`
# names it.
#
#   scripts/cjk-font-subset.sh [path/to/NotoSansCJK-Regular.ttc]
#
# Needs fonttools (pip install fonttools). The default source is the copy
# Debian and Ubuntu install with fonts-noto-cjk.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
source_font="${1:-/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc}"
out="$root/crates/newera-app/assets/NotoSansSC-Regular-subset.otf"
text="$(mktemp)"
trap 'rm -f "$text"' EXIT

python3 - "$root" > "$text" <<'PY'
import sys

root = sys.argv[1]
chars = set()
# GB 2312: rows 1-9 are punctuation and symbols, rows 16-55 level 1.
for high in list(range(0xA1, 0xAA)) + list(range(0xB0, 0xD8)):
    for low in range(0xA1, 0xFF):
        try:
            chars.add(bytes([high, low]).decode("gb2312"))
        except UnicodeDecodeError:
            pass
for path in (
    "crates/newera-app/src/i18n/zh.rs",
    "crates/newera-app/src/i18n/names.rs",
    "crates/newera-app/src/i18n.rs",
):
    with open(f"{root}/{path}", encoding="utf-8") as source:
        chars.update(c for c in source.read() if ord(c) >= 0x2E80)
sys.stdout.write("".join(sorted(chars)))
PY

# Font number 2 of the collection is the Simplified Chinese face.
pyftsubset "$source_font" --font-number=2 --text-file="$text" \
  --output-file="$out" --layout-features='' --no-hinting \
  --name-IDs='*' --name-languages='*'
ls -l "$out"
