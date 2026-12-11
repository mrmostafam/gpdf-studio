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
    fn validates_against_page_count() {
        let r = PageRange::parse("1-20").unwrap();
        assert!(r.validate(Some(10)).is_err());
        assert!(r.validate(Some(20)).is_ok());
        assert!(r.validate(None).is_ok());
        assert!(PageRange::parse("r99").unwrap().validate(Some(10)).is_err());
    }
}
