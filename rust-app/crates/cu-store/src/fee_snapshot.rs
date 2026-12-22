//! The pinned Room schema has no reported-balance column. Preserve opaque
//! legacy `extra` and the physical schema: a bounded, versioned source tag
//! describes the monetary fields seen together and their transaction receipt.
//! A backup never recreates official provenance or receipt IDs.
use crate::{Error, Result};
pub(crate) const MAX_PAISE: u64 = 9_000_000_000_000;
#[derive(Clone, Copy)]
pub(crate) struct Evidence {
    pub receipt: Option<i64>,
    pub amount: bool,
    pub paid: bool,
    pub due: Option<u64>,
}
impl Evidence {
    pub fn tag(self) -> String {
        let kind = if self.receipt.is_some() {
            "cuims-webview"
        } else {
            "import"
        };
        let mask = u8::from(self.amount) + 2 * u8::from(self.paid);
        let d = self.due.map_or_else(|| "-".into(), |x| x.to_string());
        format!("{kind}:fee:v2:{}:{mask}:{d}", self.receipt.unwrap_or(0))
    }
    pub fn parse(s: &str) -> Option<Self> {
        if s.len() > 96 {
            return None;
        }
        let (official, tail) = if let Some(t) = s.strip_prefix("cuims-webview:fee:v2:") {
            (true, t)
        } else {
            (false, s.strip_prefix("import:fee:v2:")?)
        };
        let mut parts = tail.split(':');
        let n = parts.next()?.parse::<i64>().ok()?;
        let receipt = if official && n > 0 {
            Some(n)
        } else if !official && n == 0 {
            None
        } else {
            return None;
        };
        let flags = parts.next()?.parse::<u8>().ok()?;
        if flags > 3 {
            return None;
        }
        let token = parts.next()?;
        let due = if token == "-" {
            None
        } else {
            Some(token.parse::<u64>().ok().filter(|v| *v <= MAX_PAISE)?)
        };
        let e = Self {
            receipt,
            amount: flags & 1 != 0,
            paid: flags & 2 != 0,
            due,
        };
        // Admit canonical tags only; malformed v2 tags never authorize old
        // physical values, even when those values happen to be positive.
        (parts.next().is_none() && e.tag() == s).then_some(e)
    }
}
pub(crate) fn known(v: f64) -> Result<u64> {
    if !v.is_finite() || v < 0. || v > MAX_PAISE as f64 / 100. {
        return Err(Error::Invalid("invalid monetary observation"));
    }
    let n = v * 100.;
    let r = n.round();
    if r / 100.0 != v {
        return Err(Error::Invalid("unsupported currency precision"));
    }
    Ok(r as u64)
}
pub(crate) fn fields(
    s: &str,
    a: f64,
    p: f64,
) -> (Option<f64>, Option<f64>, Option<u64>, Option<i64>) {
    if let Some(e) = Evidence::parse(s) {
        return (
            e.amount.then_some(a).filter(|v| known(*v).is_ok()),
            e.paid.then_some(p).filter(|v| known(*v).is_ok()),
            e.due,
            e.receipt,
        );
    }
    if s.starts_with("cuims-webview:fee:v2:") || s.starts_with("import:fee:v2:") {
        return (None, None, None, None);
    }
    let (fa, fp) = crate::views::fee_flags(s);
    (
        crate::views::observed_money(a, fa),
        crate::views::observed_money(p, fp),
        None,
        None,
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn malformed_tags_never_enable_old_values_or_round_tiny_values_to_zero() {
        for tag in [
            "cuims-webview:fee:v2:0:3:5",
            "cuims-webview:fee:v2:1:8:0",
            "cuims-webview:fee:v2:1:3:000",
            "import:fee:v2:4:3:1",
            "cuims-webview:fee:v2:3:3:9000000000001",
        ] {
            assert!(Evidence::parse(tag).is_none());
            assert_eq!(fields(tag, 11., 12.), (None, None, None, None));
        }
        for v in [0.00000001, 1.001, f64::NAN, -1., f64::INFINITY] {
            assert!(known(v).is_err());
        }
        for (v, p) in [(0., 0), (0.29, 29), (20000000.99, 2000000099)] {
            assert_eq!(known(v).unwrap(), p);
        }
    }
}
