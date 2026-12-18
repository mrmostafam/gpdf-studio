//! Arabic visual shaping for GPUI (which has no bidi shaper).
//! Table generated from arabic-reshaper LETTERS_ARABIC data; see scripts/arabic_table.py.

#[derive(Clone, Copy, PartialEq)]
enum Form { Iso, Fin, Ini, Med }

#[derive(Clone, Copy, PartialEq)]
enum Join { Dual, Right, Non }

fn presentation(ch: char, form: Form) -> Option<char> {
    Some(match (ch, form) {
        ('\u{621}', Form::Iso) => '\u{fe80}',
        ('\u{622}', Form::Fin) => '\u{fe82}',
        ('\u{622}', Form::Iso) => '\u{fe81}',
        ('\u{623}', Form::Fin) => '\u{fe84}',
        ('\u{623}', Form::Iso) => '\u{fe83}',
        ('\u{624}', Form::Fin) => '\u{fe86}',
        ('\u{624}', Form::Iso) => '\u{fe85}',
        ('\u{625}', Form::Fin) => '\u{fe88}',
        ('\u{625}', Form::Iso) => '\u{fe87}',
        ('\u{626}', Form::Fin) => '\u{fe8a}',
        ('\u{626}', Form::Ini) => '\u{fe8b}',
        ('\u{626}', Form::Iso) => '\u{fe89}',
        ('\u{626}', Form::Med) => '\u{fe8c}',
        ('\u{627}', Form::Fin) => '\u{fe8e}',
        ('\u{627}', Form::Iso) => '\u{fe8d}',
        ('\u{628}', Form::Fin) => '\u{fe90}',
        ('\u{628}', Form::Ini) => '\u{fe91}',
        ('\u{628}', Form::Iso) => '\u{fe8f}',
        ('\u{628}', Form::Med) => '\u{fe92}',
        ('\u{629}', Form::Fin) => '\u{fe94}',
        ('\u{629}', Form::Iso) => '\u{fe93}',
        ('\u{62a}', Form::Fin) => '\u{fe96}',
        ('\u{62a}', Form::Ini) => '\u{fe97}',
        ('\u{62a}', Form::Iso) => '\u{fe95}',
        ('\u{62a}', Form::Med) => '\u{fe98}',
        ('\u{62b}', Form::Fin) => '\u{fe9a}',
        ('\u{62b}', Form::Ini) => '\u{fe9b}',
        ('\u{62b}', Form::Iso) => '\u{fe99}',
        ('\u{62b}', Form::Med) => '\u{fe9c}',
        ('\u{62c}', Form::Fin) => '\u{fe9e}',
        ('\u{62c}', Form::Ini) => '\u{fe9f}',
        ('\u{62c}', Form::Iso) => '\u{fe9d}',
        ('\u{62c}', Form::Med) => '\u{fea0}',
        ('\u{62d}', Form::Fin) => '\u{fea2}',
        ('\u{62d}', Form::Ini) => '\u{fea3}',
        ('\u{62d}', Form::Iso) => '\u{fea1}',
        ('\u{62d}', Form::Med) => '\u{fea4}',
        ('\u{62e}', Form::Fin) => '\u{fea6}',
        ('\u{62e}', Form::Ini) => '\u{fea7}',
        ('\u{62e}', Form::Iso) => '\u{fea5}',
        ('\u{62e}', Form::Med) => '\u{fea8}',
        ('\u{62f}', Form::Fin) => '\u{feaa}',
        ('\u{62f}', Form::Iso) => '\u{fea9}',
        ('\u{630}', Form::Fin) => '\u{feac}',
        ('\u{630}', Form::Iso) => '\u{feab}',
        ('\u{631}', Form::Fin) => '\u{feae}',
        ('\u{631}', Form::Iso) => '\u{fead}',
        ('\u{632}', Form::Fin) => '\u{feb0}',
        ('\u{632}', Form::Iso) => '\u{feaf}',
        ('\u{633}', Form::Fin) => '\u{feb2}',
        ('\u{633}', Form::Ini) => '\u{feb3}',
        ('\u{633}', Form::Iso) => '\u{feb1}',
        ('\u{633}', Form::Med) => '\u{feb4}',
        ('\u{634}', Form::Fin) => '\u{feb6}',
        ('\u{634}', Form::Ini) => '\u{feb7}',
        ('\u{634}', Form::Iso) => '\u{feb5}',
        ('\u{634}', Form::Med) => '\u{feb8}',
        ('\u{635}', Form::Fin) => '\u{feba}',
        ('\u{635}', Form::Ini) => '\u{febb}',
        ('\u{635}', Form::Iso) => '\u{feb9}',
        ('\u{635}', Form::Med) => '\u{febc}',
        ('\u{636}', Form::Fin) => '\u{febe}',
        ('\u{636}', Form::Ini) => '\u{febf}',
        ('\u{636}', Form::Iso) => '\u{febd}',
        ('\u{636}', Form::Med) => '\u{fec0}',
        ('\u{637}', Form::Fin) => '\u{fec2}',
        ('\u{637}', Form::Ini) => '\u{fec3}',
        ('\u{637}', Form::Iso) => '\u{fec1}',
        ('\u{637}', Form::Med) => '\u{fec4}',
        ('\u{638}', Form::Fin) => '\u{fec6}',
        ('\u{638}', Form::Ini) => '\u{fec7}',
        ('\u{638}', Form::Iso) => '\u{fec5}',
        ('\u{638}', Form::Med) => '\u{fec8}',
        ('\u{639}', Form::Fin) => '\u{feca}',
        ('\u{639}', Form::Ini) => '\u{fecb}',
        ('\u{639}', Form::Iso) => '\u{fec9}',
        ('\u{639}', Form::Med) => '\u{fecc}',
        ('\u{63a}', Form::Fin) => '\u{fece}',
        ('\u{63a}', Form::Ini) => '\u{fecf}',
        ('\u{63a}', Form::Iso) => '\u{fecd}',
        ('\u{63a}', Form::Med) => '\u{fed0}',
        ('\u{640}', Form::Fin) => '\u{640}',
        ('\u{640}', Form::Ini) => '\u{640}',
        ('\u{640}', Form::Iso) => '\u{640}',
        ('\u{640}', Form::Med) => '\u{640}',
        ('\u{641}', Form::Fin) => '\u{fed2}',
        ('\u{641}', Form::Ini) => '\u{fed3}',
        ('\u{641}', Form::Iso) => '\u{fed1}',
        ('\u{641}', Form::Med) => '\u{fed4}',
        ('\u{642}', Form::Fin) => '\u{fed6}',
        ('\u{642}', Form::Ini) => '\u{fed7}',
        ('\u{642}', Form::Iso) => '\u{fed5}',
        ('\u{642}', Form::Med) => '\u{fed8}',
        ('\u{643}', Form::Fin) => '\u{feda}',
        ('\u{643}', Form::Ini) => '\u{fedb}',
        ('\u{643}', Form::Iso) => '\u{fed9}',
        ('\u{643}', Form::Med) => '\u{fedc}',
        ('\u{644}', Form::Fin) => '\u{fede}',
        ('\u{644}', Form::Ini) => '\u{fedf}',
        ('\u{644}', Form::Iso) => '\u{fedd}',
        ('\u{644}', Form::Med) => '\u{fee0}',
        ('\u{645}', Form::Fin) => '\u{fee2}',
        ('\u{645}', Form::Ini) => '\u{fee3}',
        ('\u{645}', Form::Iso) => '\u{fee1}',
        ('\u{645}', Form::Med) => '\u{fee4}',
        ('\u{646}', Form::Fin) => '\u{fee6}',
        ('\u{646}', Form::Ini) => '\u{fee7}',
        ('\u{646}', Form::Iso) => '\u{fee5}',
        ('\u{646}', Form::Med) => '\u{fee8}',
        ('\u{647}', Form::Fin) => '\u{feea}',
        ('\u{647}', Form::Ini) => '\u{feeb}',
        ('\u{647}', Form::Iso) => '\u{fee9}',
        ('\u{647}', Form::Med) => '\u{feec}',
        ('\u{648}', Form::Fin) => '\u{feee}',
        ('\u{648}', Form::Iso) => '\u{feed}',
        ('\u{649}', Form::Fin) => '\u{fef0}',
        ('\u{649}', Form::Ini) => '\u{fbe8}',
        ('\u{649}', Form::Iso) => '\u{feef}',
        ('\u{649}', Form::Med) => '\u{fbe9}',
        ('\u{64a}', Form::Fin) => '\u{fef2}',
        ('\u{64a}', Form::Ini) => '\u{fef3}',
        ('\u{64a}', Form::Iso) => '\u{fef1}',
        ('\u{64a}', Form::Med) => '\u{fef4}',
        ('\u{671}', Form::Fin) => '\u{fb51}',
        ('\u{671}', Form::Iso) => '\u{fb50}',
        ('\u{677}', Form::Iso) => '\u{fbdd}',
        ('\u{679}', Form::Fin) => '\u{fb67}',
        ('\u{679}', Form::Ini) => '\u{fb68}',
        ('\u{679}', Form::Iso) => '\u{fb66}',
        ('\u{679}', Form::Med) => '\u{fb69}',
        ('\u{67a}', Form::Fin) => '\u{fb5f}',
        ('\u{67a}', Form::Ini) => '\u{fb60}',
        ('\u{67a}', Form::Iso) => '\u{fb5e}',
        ('\u{67a}', Form::Med) => '\u{fb61}',
        ('\u{67b}', Form::Fin) => '\u{fb53}',
        ('\u{67b}', Form::Ini) => '\u{fb54}',
        ('\u{67b}', Form::Iso) => '\u{fb52}',
        ('\u{67b}', Form::Med) => '\u{fb55}',
        ('\u{67e}', Form::Fin) => '\u{fb57}',
        ('\u{67e}', Form::Ini) => '\u{fb58}',
        ('\u{67e}', Form::Iso) => '\u{fb56}',
        ('\u{67e}', Form::Med) => '\u{fb59}',
        ('\u{67f}', Form::Fin) => '\u{fb63}',
        ('\u{67f}', Form::Ini) => '\u{fb64}',
        ('\u{67f}', Form::Iso) => '\u{fb62}',
        ('\u{67f}', Form::Med) => '\u{fb65}',
        ('\u{680}', Form::Fin) => '\u{fb5b}',
        ('\u{680}', Form::Ini) => '\u{fb5c}',
        ('\u{680}', Form::Iso) => '\u{fb5a}',
        ('\u{680}', Form::Med) => '\u{fb5d}',
        ('\u{683}', Form::Fin) => '\u{fb77}',
        ('\u{683}', Form::Ini) => '\u{fb78}',
        ('\u{683}', Form::Iso) => '\u{fb76}',
        ('\u{683}', Form::Med) => '\u{fb79}',
        ('\u{684}', Form::Fin) => '\u{fb73}',
        ('\u{684}', Form::Ini) => '\u{fb74}',
        ('\u{684}', Form::Iso) => '\u{fb72}',
        ('\u{684}', Form::Med) => '\u{fb75}',
        ('\u{686}', Form::Fin) => '\u{fb7b}',
        ('\u{686}', Form::Ini) => '\u{fb7c}',
        ('\u{686}', Form::Iso) => '\u{fb7a}',
        ('\u{686}', Form::Med) => '\u{fb7d}',
        ('\u{687}', Form::Fin) => '\u{fb7f}',
        ('\u{687}', Form::Ini) => '\u{fb80}',
        ('\u{687}', Form::Iso) => '\u{fb7e}',
        ('\u{687}', Form::Med) => '\u{fb81}',
        ('\u{688}', Form::Fin) => '\u{fb89}',
        ('\u{688}', Form::Iso) => '\u{fb88}',
        ('\u{68c}', Form::Fin) => '\u{fb85}',
        ('\u{68c}', Form::Iso) => '\u{fb84}',
        ('\u{68d}', Form::Fin) => '\u{fb83}',
        ('\u{68d}', Form::Iso) => '\u{fb82}',
        ('\u{68e}', Form::Fin) => '\u{fb87}',
        ('\u{68e}', Form::Iso) => '\u{fb86}',
        ('\u{691}', Form::Fin) => '\u{fb8d}',
        ('\u{691}', Form::Iso) => '\u{fb8c}',
        ('\u{698}', Form::Fin) => '\u{fb8b}',
        ('\u{698}', Form::Iso) => '\u{fb8a}',
        ('\u{6a4}', Form::Fin) => '\u{fb6b}',
        ('\u{6a4}', Form::Ini) => '\u{fb6c}',
        ('\u{6a4}', Form::Iso) => '\u{fb6a}',
        ('\u{6a4}', Form::Med) => '\u{fb6d}',
        ('\u{6a6}', Form::Fin) => '\u{fb6f}',
        ('\u{6a6}', Form::Ini) => '\u{fb70}',
        ('\u{6a6}', Form::Iso) => '\u{fb6e}',
        ('\u{6a6}', Form::Med) => '\u{fb71}',
        ('\u{6a9}', Form::Fin) => '\u{fb8f}',
        ('\u{6a9}', Form::Ini) => '\u{fb90}',
        ('\u{6a9}', Form::Iso) => '\u{fb8e}',
        ('\u{6a9}', Form::Med) => '\u{fb91}',
        ('\u{6ad}', Form::Fin) => '\u{fbd4}',
        ('\u{6ad}', Form::Ini) => '\u{fbd5}',
        ('\u{6ad}', Form::Iso) => '\u{fbd3}',
        ('\u{6ad}', Form::Med) => '\u{fbd6}',
        ('\u{6af}', Form::Fin) => '\u{fb93}',
        ('\u{6af}', Form::Ini) => '\u{fb94}',
        ('\u{6af}', Form::Iso) => '\u{fb92}',
        ('\u{6af}', Form::Med) => '\u{fb95}',
        ('\u{6b1}', Form::Fin) => '\u{fb9b}',
        ('\u{6b1}', Form::Ini) => '\u{fb9c}',
        ('\u{6b1}', Form::Iso) => '\u{fb9a}',
        ('\u{6b1}', Form::Med) => '\u{fb9d}',
        ('\u{6b3}', Form::Fin) => '\u{fb97}',
        ('\u{6b3}', Form::Ini) => '\u{fb98}',
        ('\u{6b3}', Form::Iso) => '\u{fb96}',
        ('\u{6b3}', Form::Med) => '\u{fb99}',
        ('\u{6ba}', Form::Fin) => '\u{fb9f}',
        ('\u{6ba}', Form::Iso) => '\u{fb9e}',
        ('\u{6bb}', Form::Fin) => '\u{fba1}',
        ('\u{6bb}', Form::Ini) => '\u{fba2}',
        ('\u{6bb}', Form::Iso) => '\u{fba0}',
        ('\u{6bb}', Form::Med) => '\u{fba3}',
        ('\u{6be}', Form::Fin) => '\u{fbab}',
        ('\u{6be}', Form::Ini) => '\u{fbac}',
        ('\u{6be}', Form::Iso) => '\u{fbaa}',
        ('\u{6be}', Form::Med) => '\u{fbad}',
        ('\u{6c0}', Form::Fin) => '\u{fba5}',
        ('\u{6c0}', Form::Iso) => '\u{fba4}',
        ('\u{6c1}', Form::Fin) => '\u{fba7}',
        ('\u{6c1}', Form::Ini) => '\u{fba8}',
        ('\u{6c1}', Form::Iso) => '\u{fba6}',
        ('\u{6c1}', Form::Med) => '\u{fba9}',
        ('\u{6c5}', Form::Fin) => '\u{fbe1}',
        ('\u{6c5}', Form::Iso) => '\u{fbe0}',
        ('\u{6c6}', Form::Fin) => '\u{fbda}',
        ('\u{6c6}', Form::Iso) => '\u{fbd9}',
        ('\u{6c7}', Form::Fin) => '\u{fbd8}',
        ('\u{6c7}', Form::Iso) => '\u{fbd7}',
        ('\u{6c8}', Form::Fin) => '\u{fbdc}',
        ('\u{6c8}', Form::Iso) => '\u{fbdb}',
        ('\u{6c9}', Form::Fin) => '\u{fbe3}',
        ('\u{6c9}', Form::Iso) => '\u{fbe2}',
        ('\u{6cb}', Form::Fin) => '\u{fbdf}',
        ('\u{6cb}', Form::Iso) => '\u{fbde}',
        ('\u{6cc}', Form::Fin) => '\u{fbfd}',
        ('\u{6cc}', Form::Ini) => '\u{fbfe}',
        ('\u{6cc}', Form::Iso) => '\u{fbfc}',
        ('\u{6cc}', Form::Med) => '\u{fbff}',
        ('\u{6d0}', Form::Fin) => '\u{fbe5}',
        ('\u{6d0}', Form::Ini) => '\u{fbe6}',
        ('\u{6d0}', Form::Iso) => '\u{fbe4}',
        ('\u{6d0}', Form::Med) => '\u{fbe7}',
        ('\u{6d2}', Form::Fin) => '\u{fbaf}',
        ('\u{6d2}', Form::Iso) => '\u{fbae}',
        ('\u{6d3}', Form::Fin) => '\u{fbb1}',
        ('\u{6d3}', Form::Iso) => '\u{fbb0}',
        ('\u{200d}', Form::Fin) => '\u{200d}',
        ('\u{200d}', Form::Ini) => '\u{200d}',
        ('\u{200d}', Form::Iso) => '\u{200d}',
        ('\u{200d}', Form::Med) => '\u{200d}',
        _ => return None,
    })
}

fn joining(ch: char) -> Join {
    match ch {
        '\u{626}' | '\u{628}' | '\u{62a}' | '\u{62b}' | '\u{62c}' | '\u{62d}' | '\u{62e}' | '\u{633}' | '\u{634}' | '\u{635}' | '\u{636}' | '\u{637}' | '\u{638}' | '\u{639}' | '\u{63a}' | '\u{640}' | '\u{641}' | '\u{642}' | '\u{643}' | '\u{644}' | '\u{645}' | '\u{646}' | '\u{647}' | '\u{649}' | '\u{64a}' | '\u{679}' | '\u{67a}' | '\u{67b}' | '\u{67e}' | '\u{67f}' | '\u{680}' | '\u{683}' | '\u{684}' | '\u{686}' | '\u{687}' | '\u{6a4}' | '\u{6a6}' | '\u{6a9}' | '\u{6ad}' | '\u{6af}' | '\u{6b1}' | '\u{6b3}' | '\u{6bb}' | '\u{6be}' | '\u{6c1}' | '\u{6cc}' | '\u{6d0}' | '\u{200d}' => Join::Dual,
        '\u{622}' | '\u{623}' | '\u{624}' | '\u{625}' | '\u{627}' | '\u{629}' | '\u{62f}' | '\u{630}' | '\u{631}' | '\u{632}' | '\u{648}' | '\u{671}' | '\u{688}' | '\u{68c}' | '\u{68d}' | '\u{68e}' | '\u{691}' | '\u{698}' | '\u{6ba}' | '\u{6c0}' | '\u{6c5}' | '\u{6c6}' | '\u{6c7}' | '\u{6c8}' | '\u{6c9}' | '\u{6cb}' | '\u{6d2}' | '\u{6d3}' => Join::Right,
        _ => Join::Non,
    }
}

fn is_arabic(ch: char) -> bool {
    ('\u{600}'..='\u{6ff}').contains(&ch) || ('\u{fb50}'..='\u{feff}').contains(&ch)
}

fn shape_forms(chars: &[char]) -> Vec<char> {
    let mut shaped: Vec<char> = Vec::with_capacity(chars.len());
    for (i, &ch) in chars.iter().enumerate() {
        let prev = if i > 0 { Some(chars[i - 1]) } else { None };
        let next = chars.get(i + 1).copied();
        let joins_prev = prev.is_some_and(|p| joining(p) == Join::Dual && matches!(joining(ch), Join::Dual | Join::Right));
        let joins_next = next.is_some_and(|n| joining(ch) == Join::Dual && matches!(joining(n), Join::Dual | Join::Right));
        let form = match (joins_prev, joins_next) {
            (true, true) => Form::Med,
            (true, false) => Form::Fin,
            (false, true) => Form::Ini,
            (false, false) => Form::Iso,
        };
        shaped.push(presentation(ch, form).unwrap_or(ch));
    }
    shaped
}

fn shape_run(chars: &[char]) -> String {
    shape_forms(chars).iter().rev().collect()
}

/// Byte offset of a logical cursor inside `visual(text)` output.
pub fn visual_cursor(text: &str, logical_cursor: usize) -> usize {
    // Callers pass char-aligned cursors, but never slice mid-char (panic):
    // clamp to len and snap down to a boundary first.
    let mut logical_cursor = logical_cursor.min(text.len());
    while !text.is_char_boundary(logical_cursor) {
        logical_cursor -= 1;
    }
    #[derive(Clone, Copy, PartialEq)]
    enum Cls { Ar, Other }
    let mut runs: Vec<(Cls, Vec<char>, usize)> = Vec::new();
    let mut byte_pos = 0usize;
    for ch in text.chars() {
        let cls = if is_arabic(ch) { Cls::Ar } else { Cls::Other };
        match runs.last_mut() {
            Some((c, v, _)) if *c == cls => v.push(ch),
            _ => runs.push((cls, vec![ch], byte_pos)),
        }
        byte_pos += ch.len_utf8();
    }
    if !runs.iter().any(|(c, _, _)| *c == Cls::Ar) {
        return logical_cursor;
    }
    let mut visual_pos = 0usize;
    for (cls, chars, start) in runs.iter().rev() {
        let run_end = start + chars.iter().map(|c| c.len_utf8()).sum::<usize>();
        if logical_cursor >= *start && logical_cursor <= run_end {
            if *cls == Cls::Ar {
                let forms = shape_forms(chars);
                let idx = text[*start..logical_cursor].chars().count().min(forms.len());
                let suffix: usize = forms[idx..].iter().map(|c| c.len_utf8()).sum();
                return visual_pos + suffix;
            }
            return visual_pos + (logical_cursor - start);
        }
        visual_pos += if *cls == Cls::Ar {
            shape_run(chars).len()
        } else {
            chars.iter().map(|c| c.len_utf8()).sum::<usize>()
        };
    }
    visual_pos
}

/// Convert logical-order Arabic text to visual-order presentation forms.
pub fn visual(s: &str) -> String {
    #[derive(Clone, Copy, PartialEq)]
    enum Cls { Ar, Other }
    let mut runs: Vec<(Cls, Vec<char>)> = Vec::new();
    for ch in s.chars() {
        let cls = if is_arabic(ch) { Cls::Ar } else { Cls::Other };
        match runs.last_mut() {
            Some((c, v)) if *c == cls => v.push(ch),
            _ => runs.push((cls, vec![ch])),
        }
    }
    let rtl = runs.iter().any(|(c, _)| *c == Cls::Ar);
    let mut out = String::new();
    let mut rendered: Vec<String> = runs
        .iter()
        .map(|(c, v)| if *c == Cls::Ar { shape_run(v) } else { v.iter().collect() })
        .collect();
    if rtl {
        // Bidi-lite: leading neutral punctuation of an LTR run (e.g. ".pdf")
        // moves to the run's end so it sits next to the Arabic text.
        for r in &mut rendered {
            let punct_len: usize = r
                .chars()
                .take_while(|c| !c.is_alphanumeric() && !c.is_whitespace())
                .map(|c| c.len_utf8())
                .sum();
            if punct_len > 0 && punct_len < r.len() {
                let tail = r.split_off(punct_len);
                *r = format!("{tail}{}", r);
            }
        }
    }
    if rtl {
        for r in rendered.iter().rev() { out.push_str(r); }
    } else {
        for r in &rendered { out.push_str(r); }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::visual;

    // Expected sequences cross-checked against arabic-reshaper + python-bidi.
    #[test]
    fn shapes_words() {
        assert_eq!(visual("دمج"), "\u{fe9e}\u{fee3}\u{fea9}");
        assert_eq!(
            visual("تنظيم الصفحات"),
            "\u{fe95}\u{fe8e}\u{fea4}\u{fed4}\u{febc}\u{fedf}\u{fe8d} \u{fee2}\u{fef4}\u{fec8}\u{fee8}\u{fe97}"
        );
        assert_eq!(visual("ملف.pdf"), "pdf.\u{fed2}\u{fee0}\u{fee3}");
    }

    #[test]
    fn cursor_maps_into_visual() {
        let v = super::visual_cursor("دمج", 0);
        assert_eq!(v, "\u{fe9e}\u{fee3}\u{fea9}".len());
    }

    #[test]
    fn zwnj_is_preserved_and_breaks_joining() {
        // Persian "mi-shavad" with ZWNJ (U+200C) between compound parts:
        // shaping must keep the joiner (stripping it changes the word).
        let out = visual("می‌شود");
        assert!(out.contains('\u{200c}'), "ZWNJ lost in: {out:?}");
    }

    #[test]
    fn persian_and_arabic_letter_variants_stay_distinct() {
        // ی (U+06CC) vs ي (U+064A), ک (U+06A9) vs ك (U+0643): preserved
        // as-is, never normalized into each other.
        assert_ne!(visual("\u{06cc}"), visual("\u{064a}"));
        assert_ne!(visual("\u{06a9}"), visual("\u{0643}"));
        assert!(visual("\u{06cc}").chars().next().is_some());
    }

    #[test]
    fn cursor_tolerates_mid_char_and_out_of_range_offsets() {
        let text = "دمجé"; // é occupies bytes 6..8
        let at_boundary = super::visual_cursor(text, 6);
        assert_eq!(super::visual_cursor(text, 7), at_boundary, "mid-char snaps down, no panic");
        assert_eq!(super::visual_cursor("aé", 2), 1);
        assert_eq!(super::visual_cursor("abc", 99), 3);
        assert_eq!(super::visual_cursor("", 0), 0);
    }
}
