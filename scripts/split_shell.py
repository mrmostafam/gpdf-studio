import re

path = "src/presentation/shell.rs"
lines = open(path, encoding="utf-8").read().split("\n")

def find(pat, start=0):
    for i in range(start, len(lines)):
        if re.search(pat, lines[i]):
            return i
    raise SystemExit(f"not found: {pat}")

def dedent(block):
    out = []
    for l in block:
        out.append(l[4:] if l.startswith("    ") else l)
    return out

# --- extract blocks by marker line ranges (0-based, end exclusive) ---
ti = find(r"^fn tool_icon")
ti_end = next(i for i in range(ti, len(lines)) if lines[i] == "}")
tool_icon = lines[ti:ti_end + 1]

si = find(r"    fn sidebar_item")
ch = find(r"    fn chip", si)
si_end = ch
sidebar_item = dedent(lines[si:si_end])

wi = find(r"    fn workspace", ch)
chip = dedent(lines[ch:wi])

tc = find(r"    fn tool_card")
hm = find(r"    fn home\(", tc)
tool_card = dedent(lines[tc:hm])

si2 = si
home = dedent(lines[hm:si2])

tb = find(r"    fn titlebar\(")
to = find(r"    fn toasts_overlay", tb)
titlebar = dedent(lines[tb:to])

# --- transform signatures/bodies ---
def fix_sidebar_item(block):
    out = []
    for l in block:
        l = l.replace("fn sidebar_item(entity: Entity<Self>,", "pub fn sidebar_item(entity: Entity<ShellView>,")
        out.append(l)
    return out

def fix_chip(block):
    out = []
    for l in block:
        l = l.replace("fn chip(entity: Entity<Self>,", "pub fn chip(entity: Entity<ShellView>,")
        out.append(l)
    return out

def fix_tool_card(block):
    out = []
    for l in block:
        l = l.replace("fn tool_card(entity: Entity<Self>,", "pub fn tool_card(entity: Entity<ShellView>,")
        out.append(l)
    return out

def fix_home(block):
    out = []
    for l in block:
        if "fn home(&self, cx: &mut Context<Self>, cols: usize)" in l:
            l = "pub fn home(entity: Entity<ShellView>, engine: &crate::application::EngineHandle, cols: usize) -> gpui_kit::Div {"
        elif l.strip() == "let entity = cx.entity();":
            continue
        elif "self.engine.lock()" in l:
            l = l.replace("self.engine.lock()", "engine.lock()")
        elif "Self::tool_card" in l:
            l = l.replace("Self::tool_card", "tool_card")
        out.append(l)
    return out

def fix_titlebar(block):
    out = []
    for l in block:
        if "fn titlebar(&self, entity: Entity<Self>)" in l:
            l = "pub fn titlebar(entity: Entity<ShellView>) -> impl IntoElement {"
        out.append(l)
    return out

sidebar_rs = "\n".join([
    "use gpui_kit::{div, prelude::*, px, rgb, Entity, MouseButton};",
    "use gpui_kit::assets::IconName;",
    "use gpui_kit::component::Icon;",
    "",
    "use crate::presentation::shell::ShellView;",
    "use crate::presentation::state::Tool;",
    "use crate::presentation::theme::Theme;",
    "",
] + tool_icon + [""] + fix_sidebar_item(sidebar_item) + [""] + fix_chip(chip)) + "\n"

home_rs = "\n".join([
    "use gpui_kit::{div, prelude::*, px, rgb, Entity, MouseButton};",
    "use gpui_kit::assets::IconName;",
    "use gpui_kit::component::Icon;",
    "",
    "use crate::presentation::shell::ShellView;",
    "use crate::presentation::sidebar::tool_icon;",
    "use crate::presentation::state::Tool;",
    "use crate::presentation::theme::Theme;",
    "",
] + fix_tool_card(tool_card) + [""] + fix_home(home)) + "\n"

titlebar_rs = "\n".join([
    "use gpui_kit::{div, prelude::*, px, rgb, Entity, MouseButton, WindowControlArea};",
    "use gpui_kit::assets::IconName;",
    "use gpui_kit::component::Icon;",
    "",
    "use crate::presentation::shell::ShellView;",
    "use crate::presentation::theme::Theme;",
    "",
] + fix_titlebar(titlebar)) + "\n"

open("src/presentation/sidebar.rs", "w", encoding="utf-8").write(sidebar_rs)
open("src/presentation/home.rs", "w", encoding="utf-8").write(home_rs)
open("src/presentation/titlebar.rs", "w", encoding="utf-8").write(titlebar_rs)

# --- remove blocks from shell.rs (bottom-up by index) ---
ranges = sorted([(ti, ti_end + 1), (si, wi), (tc, si2), (tb, to)], reverse=True)
for s, e in ranges:
    del lines[s:e]
text = "\n".join(lines)
text = text.replace("Self::sidebar_item(", "crate::presentation::sidebar::sidebar_item(")
text = text.replace("Self::chip(", "crate::presentation::sidebar::chip(")
text = text.replace("self.home(cx, cols)", "crate::presentation::home::home(cx.entity(), &self.engine, cols)")
text = text.replace("self.titlebar(entity.clone())", "crate::presentation::titlebar::titlebar(entity.clone())")
text = text.replace("    fn navigate(&mut self, tool: Tool) {", "    pub(crate) fn navigate(&mut self, tool: Tool) {")
text = text.replace("    saved_bounds: Option<gpui_kit::Bounds<gpui_kit::Pixels>>,",
                    "    pub(crate) saved_bounds: Option<gpui_kit::Bounds<gpui_kit::Pixels>>,")
open(path, "w", encoding="utf-8").write(text)
print("split done")
