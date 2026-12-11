import re

def wrap(path, start_pat, end_pat, header_en, header_ar):
    lines = open(path, encoding="utf-8").read().split("\n")
    s = next(i for i, l in enumerate(lines) if re.search(start_pat, l))
    e = next(i for i in range(s, len(lines)) if re.search(end_pat, lines[i]))
    indent = "            "
    header = (
        f'                    .child(div().text_base().text_color(rgb(Theme::text()))'
        f'.child(crate::presentation::i18n::tr("{header_en}", "{header_ar}")))'
    )
    opener = [
        f"{indent}.child(",
        f"{indent}    Theme::panel()",
        f"{indent}        .flex()",
        f"{indent}        .flex_col()",
        f"{indent}        .gap_3()",
        header,
    ]
    lines = lines[:s] + opener + lines[s:e + 1] + [f"{indent})"] + lines[e + 1:]
    open(path, "w", encoding="utf-8").write("\n".join(lines))
    print("grouped", path, header_en)

wrap("src/presentation/views/rotate.rs",
     r'Self::label\(&crate::presentation::i18n::tr\("Rotation angle"',
     r'range_input\.clone\(\)',
     "Rotation", "التدوير")
wrap("src/presentation/views/optimize.rs",
     r'Self::label\(&crate::presentation::i18n::tr\("Linearize',
     r'jpeg_input\.clone\(\)',
     "Settings", "الإعدادات")
wrap("src/presentation/views/split.rs",
     r'Self::label\(&crate::presentation::i18n::tr\("Split mode"',
     r'template_input\.clone\(\)',
     "Split options", "خيارات التقسيم")
