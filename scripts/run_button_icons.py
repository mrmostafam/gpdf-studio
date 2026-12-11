import glob
import re

ICONS = {
    "merge-run": "Merge",
    "split-run": "Split",
    "extract-run": "Scissors",
    "organize-run": "Layers",
    "rotate-run": "RotateCw",
    "encrypt-run": "Lock",
    "decrypt-run": "LockOpen",
    "optimize-run": "Gauge",
    "overlay-run": "Stamp",
    "attach-add": "Paperclip",
    "inspect-run": "FileSearch",
    "inspect": "Info",
    "validate": "ShieldCheck",
}

for path in glob.glob("src/presentation/views/*.rs"):
    src = open(path, encoding="utf-8").read()
    orig = src
    for btn_id, icon in ICONS.items():
        pat = re.compile(r'button\(\s*"(' + re.escape(btn_id) + r')",')
        def repl(m):
            return f'button_with_icon(\n                        "{m.group(1)}",\n                        Icon::new(IconName::{icon}),'
        src = pat.sub(repl, src, count=1)
    if src != orig:
        if "button_with_icon" not in src.split("fn ")[0] or "use gpui_kit::component::Icon" not in src:
            src = src.replace(
                "use crate::presentation::components::button::button;",
                "use gpui_kit::assets::IconName;\nuse gpui_kit::component::Icon;\n\nuse crate::presentation::components::button::button_with_icon;",
                1,
            )
        open(path, "w", encoding="utf-8").write(src)
        print("icons in", path)
