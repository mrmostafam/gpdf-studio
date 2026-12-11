import re

path = "src/presentation/views/encrypt.rs"
lines = open(path, encoding="utf-8").read().split("\n")

def find(pat, start=0):
    for i in range(start, len(lines)):
        if re.search(pat, lines[i]):
            return i
    raise SystemExit(f"not found: {pat}")

def wrap(seg_start_pat, seg_end_pat, header_en, header_ar):
    global lines
    s = find(seg_start_pat)
    e = find(seg_end_pat, s)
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

# bottom-up so indices stay valid
wrap(r'\.child\(file_row\(', r'"Output file"', "Output", "الإخراج") if False else None
# Output card: wrap the Output file_row segment (start at its .child(file_row( line,
# end at the line where that call closes: the line containing 'save_file' block end is hard;
# instead wrap from the output file_row start to its closing '))' at same indent.
s = find(r'\.child\(file_row\(')
# find the output file_row: the one whose following lines contain 'encrypted.pdf'
out_start = s
for i in range(s, len(lines)):
    if "encrypted.pdf" in lines[i]:
        # walk back to the .child(file_row( line above
        for j in range(i, s - 1, -1):
            if ".child(file_row(" in lines[j]:
                out_start = j
                break
        break
indent = "            "
# find closing line of that file_row call: first following line trimmed == '))'
e = out_start
for j in range(out_start + 1, len(lines)):
    if lines[j].strip() == "))":
        e = j
        break
header = ('                    .child(div().text_base().text_color(rgb(Theme::text()))'
          '.child(crate::presentation::i18n::tr("Output", "الإخراج")))')
opener = [
    f"{indent}.child(",
    f"{indent}    Theme::panel()",
    f"{indent}        .flex()",
    f"{indent}        .flex_col()",
    f"{indent}        .gap_3()",
    header,
]
lines = lines[:out_start] + opener + lines[out_start:e + 1] + [f"{indent})"] + lines[e + 1:]

wrap(r'Self::label\(&crate::presentation::i18n::tr\("Printing"', r'"enc-cleartext"', "Permissions", "الأذونات")
wrap(r'Self::label\(&crate::presentation::i18n::tr\("User password', r'owner_input\.clone\(\)', "Passwords", "كلمات المرور")

open(path, "w", encoding="utf-8").write("\n".join(lines))
print("grouped encrypt")
