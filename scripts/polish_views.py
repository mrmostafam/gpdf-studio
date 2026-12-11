import glob

SINGLES = ["info", "validate", "split", "rotate", "organize", "extract",
           "encrypt", "decrypt", "optimize", "overlay", "attachments", "inspect"]

for name in SINGLES:
    path = f"src/presentation/views/{name}.rs"
    lines = open(path, encoding="utf-8").read().split("\n")
    # 1) ml_auto on fixed-width input wrappers
    lines = [
        l.replace(".max_w(px(320.0))", ".max_w(px(320.0)).when(crate::presentation::i18n::is_ar(), |d| d.ml_auto())")
         .replace(".max_w(px(200.0))", ".max_w(px(200.0)).when(crate::presentation::i18n::is_ar(), |d| d.ml_auto())")
        for l in lines
    ]
    # 2) hide the first file_row until a file is picked (drop zone shown instead)
    start = next((i for i, l in enumerate(lines) if ".child(file_row(" in l), None)
    if start is None:
        print("no file_row in", name)
        continue
    lines[start] = lines[start].replace(".child(file_row(", ".when(self.picked.is_some(), |c| c.child(file_row(")
    indent = len(lines[start]) - len(lines[start].lstrip())
    for j in range(start + 1, len(lines)):
        if lines[j].strip() == "))" and (len(lines[j]) - len(lines[j].lstrip())) == indent:
            lines[j] = lines[j].replace("))", ")))")
            break
    open(path, "w", encoding="utf-8").write("\n".join(lines))
    print("polished", name)
