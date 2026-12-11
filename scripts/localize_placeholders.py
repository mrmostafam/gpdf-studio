"""Convert TextInput::new(cx, &tr("EN","AR"), ...) to dynamic localized placeholders."""
import glob
import re

pat_new = re.compile(r'TextInput::new\(cx, &crate::presentation::i18n::tr\(("(?:[^"\\]|\\.)*"),\s*("(?:[^"\\]|\\.)*")\)')
pat_with = re.compile(r'TextInput::new_with\(cx, &crate::presentation::i18n::tr\(("(?:[^"\\]|\\.)*"),\s*("(?:[^"\\]|\\.)*")\)')

for path in glob.glob("src/presentation/views/*.rs"):
    src = open(path, encoding="utf-8").read()
    new = pat_with.sub(r"TextInput::new_localized_with(cx, \1, \2)", src)
    new = pat_new.sub(r"TextInput::new_localized(cx, \1, \2)", new)
    if new != src:
        open(path, "w", encoding="utf-8").write(new)
        print("converted", path)
