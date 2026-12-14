use super::error::{AppError, AppResult};

/// A parsed QPDF page range, e.g. `1-3,5,z,r1`.
/// Segments keep source order; `z` = last page, `rN` = Nth from end, `x…` excludes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageRange(pub Vec<Segment>);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Segment {
    Single(u32),
    Range(u32, u32),
    FromEnd(u32),
    RangeFromEnd(u32, u32),
    Last,
    Exclude(Box<Segment>),
}

impl PageRange {
    /// Parse user input. Empty input means "all pages" → `1-z`.
    pub fn parse(input: &str) -> AppResult<Self> {
        let input = input.trim();
        if input.is_empty() {
            return Ok(Self(vec![Segment::Range(1, u32::MAX)]));
        }
        let mut segs = Vec::new();
        for raw in input.split(',') {
            segs.push(parse_segment(raw.trim())?);
        }
        Ok(Self(segs))
    }

    /// Validate page numbers against a known page count (0 = unknown, skip).
    pub fn validate(&self, page_count: Option<u32>) -> AppResult<()> {
        let Some(n) = page_count.filter(|&n| n > 0) else { return Ok(()) };
        for seg in &self.0 {
            validate_segment(seg, n)?;
        }
        Ok(())
    }

    /// Expand against a known page count for UI preview: order and
    /// duplicates preserved, pages clamped to `1..=total`, `x…` segments
    /// removed from the result wherever they appear. Total 0 → empty.
    pub fn expand(&self, total: u32) -> Vec<u32> {
        if total == 0 {
            return Vec::new();
        }
        let mut excluded: std::collections::HashSet<u32> = std::collections::HashSet::new();
        for seg in &self.0 {
            if let Segment::Exclude(inner) = seg {
                excluded.extend(expand_segment(inner, total));
            }
        }
        let mut out = Vec::new();
        for seg in &self.0 {
            if matches!(seg, Segment::Exclude(_)) {
                continue;
            }
            for p in expand_segment(seg, total) {
                if !excluded.contains(&p) {
                    out.push(p);
                }
            }
        }
        out
    }

    /// Compact a page list back to range syntax: ascending consecutive
    /// runs become `a-b`, everything else stays comma-separated.
    pub fn render_pages(pages: &[u32]) -> String {
        if pages.is_empty() {
            return String::new();
        }
        let mut parts: Vec<String> = Vec::new();
        let mut start = pages[0];
        let mut prev = pages[0];
        for &p in &pages[1..] {
            if p == prev + 1 {
                prev = p;
            } else {
                parts.push(if start == prev { start.to_string() } else { format!("{start}-{prev}") });
                start = p;
                prev = p;
            }
        }
        parts.push(if start == prev { start.to_string() } else { format!("{start}-{prev}") });
        parts.join(",")
    }

    /// Render back to QPDF syntax. `u32::MAX` renders as `z`.
    pub fn to_qpdf(&self) -> String {
        self.0.iter().map(render).collect::<Vec<_>>().join(",")
    }
}

fn render(seg: &Segment) -> String {
    match seg {
        Segment::Single(p) => p.to_string(),
        Segment::Range(a, b) if *b == u32::MAX => format!("{a}-z"),
        Segment::Range(a, b) => format!("{a}-{b}"),
        Segment::FromEnd(n) => format!("r{n}"),
        Segment::RangeFromEnd(a, b) => format!("r{a}-r{b}"),
        Segment::Last => "z".into(),
        Segment::Exclude(inner) => format!("x{}", render(inner)),
    }
}

fn parse_segment(s: &str) -> AppResult<Segment> {
    let (exclude, s) = match s.strip_prefix('x') {
        Some(rest) => (true, rest),
        None => (false, s),
    };
    if s.is_empty() {
        return Err(AppError::InvalidPageRange("empty page selection".into()));
    }
    let seg = if s == "z" {
        Segment::Last
    } else if let Some((a, b)) = s.split_once('-') {
        parse_range(a.trim(), b.trim(), s)?
    } else {
        parse_atom(s).ok_or_else(|| AppError::InvalidPageRange(s.into()))?
    };
    Ok(if exclude { Segment::Exclude(Box::new(seg)) } else { seg })
}

fn parse_atom(s: &str) -> Option<Segment> {
    if let Some(rest) = s.strip_prefix('r') {
        rest.parse::<u32>().ok().filter(|&n| n > 0).map(Segment::FromEnd)
    } else {
        s.parse::<u32>().ok().filter(|&n| n > 0).map(Segment::Single)
    }
}

fn parse_range(a: &str, b: &str, whole: &str) -> AppResult<Segment> {
    let err = || AppError::InvalidPageRange(whole.into());
    let a_end = b == "z";
    let (na, a_from_end) = if let Some(r) = a.strip_prefix('r') {
        (r.parse::<u32>().map_err(|_| err())?, true)
    } else {
        (a.parse::<u32>().map_err(|_| err())?, false)
    };
    if na == 0 {
        return Err(err());
    }
    if a_end {
        return Ok(if a_from_end { Segment::RangeFromEnd(na, 1) } else { Segment::Range(na, u32::MAX) });
    }
    let (nb, b_from_end) = if let Some(r) = b.strip_prefix('r') {
        (r.parse::<u32>().map_err(|_| err())?, true)
    } else {
        (b.parse::<u32>().map_err(|_| err())?, false)
    };
    if nb == 0 {
        return Err(err());
    }
    match (a_from_end, b_from_end) {
        (true, true) => Ok(Segment::RangeFromEnd(na, nb)),
        (false, false) => Ok(Segment::Range(na, nb)),
        _ => Err(AppError::InvalidPageRange(whole.into())),
    }
}

fn expand_segment(seg: &Segment, total: u32) -> Vec<u32> {
    let in_range = |p: u32| (1..=total).contains(&p);
    match seg {
        Segment::Single(p) => {
            if in_range(*p) { vec![*p] } else { Vec::new() }
        }
        Segment::Range(a, b) => {
            let hi = if *b == u32::MAX { total } else { (*b).min(total) };
            let lo = *a;
            if *a <= *b {
                (lo..=hi).filter(|p| in_range(*p)).collect()
            } else {
                // Reversed ranges are legal QPDF (7-3 → 7,6,5,4,3).
                let bottom = (*b).max(1);
                let top = (*a).min(total);
                (bottom..=top).rev().filter(|p| in_range(*p)).collect()
            }
        }
        Segment::FromEnd(n) => {
            let p = total.wrapping_add(1).wrapping_sub(*n);
            if in_range(p) { vec![p] } else { Vec::new() }
        }
        Segment::RangeFromEnd(a, b) => {
            let start = total as i64 + 1 - *a as i64;
            let end = total as i64 + 1 - *b as i64;
            let mut out = Vec::new();
            let mut cur = start;
            loop {
                if (1..=total as i64).contains(&cur) {
                    out.push(cur as u32);
                }
                if cur == end {
                    break;
                }
                cur += if end > start { 1 } else { -1 };
            }
            out
        }
        Segment::Last => vec![total],
        Segment::Exclude(inner) => expand_segment(inner, total),
    }
}

fn validate_segment(seg: &Segment, n: u32) -> AppResult<()> {
    let bad = |s: &Segment| AppError::InvalidPageRange(format!("{s:?} out of range 1-{n}"));
    match seg {
        Segment::Single(p) if *p > n => Err(bad(seg)),
        Segment::Range(a, b) if *a > n || (*b != u32::MAX && *b > n) => Err(bad(seg)),
        Segment::FromEnd(k) | Segment::RangeFromEnd(k, _) if *k > n => Err(bad(seg)),
        Segment::RangeFromEnd(_, k) if *k > n => Err(bad(seg)),
        Segment::Exclude(inner) => validate_segment(inner, n),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_renders() {
        assert_eq!(PageRange::parse("1-3,5").unwrap().to_qpdf(), "1-3,5");
        assert_eq!(PageRange::parse("z").unwrap().to_qpdf(), "z");
        assert_eq!(PageRange::parse("r2").unwrap().to_qpdf(), "r2");
        assert_eq!(PageRange::parse(" 1 - 10 , x3-4 ").unwrap().to_qpdf(), "1-10,x3-4");
        assert_eq!(PageRange::parse("").unwrap().to_qpdf(), "1-z");
    }

    #[test]
    fn rejects_garbage() {
        assert!(PageRange::parse("abc").is_err());
        assert!(PageRange::parse("0").is_err());
        assert!(PageRange::parse("1-").is_err());
        assert!(PageRange::parse("1,,2").is_err());
    }

    #[test]
    fn reversed_range_is_legal_qpdf_syntax() {
        // QPDF: 7-3 means pages 7,6,5,4,3 — parse must keep order.
        assert_eq!(PageRange::parse("7-3").unwrap().to_qpdf(), "7-3");
    }

    #[test]
    fn expand_resolves_order_duplicates_and_last() {
        assert_eq!(PageRange::parse("1-3,5").unwrap().expand(10), vec![1, 2, 3, 5]);
        assert_eq!(PageRange::parse("1,1,2-3").unwrap().expand(10), vec![1, 1, 2, 3]);
        assert_eq!(PageRange::parse("8-z").unwrap().expand(10), vec![8, 9, 10]);
        assert_eq!(PageRange::parse("z").unwrap().expand(10), vec![10]);
        assert_eq!(PageRange::parse("").unwrap().expand(3), vec![1, 2, 3]);
    }

    #[test]
    fn expand_handles_reversed_from_end_and_excludes() {
        assert_eq!(PageRange::parse("7-3").unwrap().expand(10), vec![7, 6, 5, 4, 3]);
        assert_eq!(PageRange::parse("r2").unwrap().expand(10), vec![9]);
        assert_eq!(PageRange::parse("r3-r1").unwrap().expand(10), vec![8, 9, 10]);
        assert_eq!(PageRange::parse("1-z,x4").unwrap().expand(5), vec![1, 2, 3, 5]);
        assert_eq!(PageRange::parse("x5,1-z").unwrap().expand(5), vec![1, 2, 3, 4]);
    }

    #[test]
    fn expand_clamps_to_known_total() {
        assert_eq!(PageRange::parse("9-20").unwrap().expand(10), vec![9, 10]);
        assert_eq!(PageRange::parse("99").unwrap().expand(10), Vec::<u32>::new());
        assert_eq!(PageRange::parse("r99").unwrap().expand(10), Vec::<u32>::new());
        assert_eq!(PageRange::parse("1-3").unwrap().expand(0), Vec::<u32>::new());
    }

    #[test]
    fn render_pages_compacts_consecutive_runs() {
        assert_eq!(PageRange::render_pages(&[]), "");
        assert_eq!(PageRange::render_pages(&[5]), "5");
        assert_eq!(PageRange::render_pages(&[1, 2, 3, 5]), "1-3,5");
        assert_eq!(PageRange::render_pages(&[3, 1, 2]), "3,1-2");
        assert_eq!(PageRange::render_pages(&[7, 6, 5]), "7,6,5");
        assert_eq!(PageRange::render_pages(&[1, 1, 2]), "1,1-2");
        assert_eq!(PageRange::render_pages(&[1, 3, 5, 6, 7, 9]), "1,3,5-7,9");
    }

    #[test]
    fn validates_against_page_count() {
        let r = PageRange::parse("1-20").unwrap();
        assert!(r.validate(Some(10)).is_err());
        assert!(r.validate(Some(20)).is_ok());
        assert!(r.validate(None).is_ok());
        assert!(PageRange::parse("r99").unwrap().validate(Some(10)).is_err());
    }
}
