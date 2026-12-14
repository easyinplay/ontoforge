//! Strict private `SIED` v1 parser for the typed snapshot seam.
//!
//! Two real passes over the same immutable plaintext share one field walker:
//! [`validate`] checks the complete format and bounds without allocating
//! owned identity collections, and [`materialize`] re-walks the validated
//! bytes to build the owned `Principal`. Borrowed metadata never escapes.

use ontoforge_expr::rowpred::{AttrValue, Attrs, Scalar};

use crate::authn::principal::{Principal, PrincipalId};
use crate::session_identity::{
    MAX_AGGREGATE_BYTES, MAX_ATTR_NAME_BYTES, MAX_ATTRS, MAX_EXTERNAL_GROUPS, MAX_STRING_BYTES,
};
use crate::session_snapshot::IdentitySnapshotError;
use crate::session_snapshot::cursor::{Bad, PResult, Reader, bad};
use crate::session_snapshot::value::{ValueView, read_value};

/// Fixed-size borrowed metadata returned by the validation pass.
pub(crate) struct Meta<'a> {
    pub issuer: &'a str,
    pub subject: &'a str,
    pub issued_at: i64,
    pub verified_at: i64,
    pub token_expires_at: i64,
    pub fingerprint: [u8; 32],
}

fn header<'a>(r: &mut Reader<'a>) -> PResult<(&'a str, &'a str)> {
    r.expect(b"SIED")?;
    if r.u16()? != 1 {
        return bad();
    }
    // Declared lengths bound before take/UTF-8; `|` splits identity on its
    // first byte, so an issuer containing `|` can never match and rejects.
    let issuer = r.bounded_text(1, MAX_STRING_BYTES)?;
    let subject = r.bounded_text(1, MAX_STRING_BYTES)?;
    if issuer.contains('|') {
        return bad();
    }
    Ok((issuer, subject))
}

fn tail(r: &mut Reader<'_>) -> PResult<(i64, i64, i64, [u8; 32])> {
    let iat = r.i64()?;
    let vat = r.i64()?;
    let exp = r.i64()?;
    let fp: [u8; 32] = r.take(32)?.try_into().map_err(|_| Bad)?;
    if !r.is_done() {
        return bad();
    }
    Ok((iat, vat, exp, fp))
}

/// Logical-budget charge of one already-bounded value: text bytes of strings
/// and string-list elements, 8 per int element, 1 per bool.
fn logical_bytes(v: &ValueView<'_>) -> PResult<usize> {
    match v {
        ValueView::Str(s) => Ok(s.len()),
        ValueView::Int(_) => Ok(8),
        ValueView::Bool(_) => Ok(1),
        ValueView::StrList { count, items } => {
            let prefix = usize::try_from(*count)
                .ok()
                .and_then(|c| c.checked_mul(4))
                .ok_or(Bad)?;
            items.len().checked_sub(prefix).ok_or(Bad)
        }
        ValueView::IntList { count, .. } => usize::try_from(*count)
            .ok()
            .and_then(|c| c.checked_mul(8))
            .ok_or(Bad),
        ValueView::Null | ValueView::EmptyList => Ok(0),
    }
}

/// The single field walker shared by validation and materialization. Runs
/// the complete format, bound, ordering and budget checks; format failures
/// map to `InvalidEvidence` through `From<Bad>`. The two closures run per
/// group and per attribute after that field has passed; their failures
/// propagate unchanged.
pub(crate) fn walk<G, A>(
    data: &[u8],
    mut on_group: G,
    mut on_attr: A,
) -> Result<Meta<'_>, IdentitySnapshotError>
where
    G: FnMut(&str) -> Result<(), IdentitySnapshotError>,
    A: FnMut(&str, &ValueView<'_>) -> Result<(), IdentitySnapshotError>,
{
    if data.len() > crate::session_crypto::MAX_SNAPSHOT_PLAINTEXT_BYTES {
        return Err(IdentitySnapshotError::InvalidEvidence);
    }
    let mut r = Reader::new(data);
    let mut budget = 0usize;
    let mut charge = |n: usize| -> PResult<()> {
        budget = budget.checked_add(n).ok_or(Bad)?;
        if budget > MAX_AGGREGATE_BYTES {
            return bad();
        }
        Ok(())
    };
    let (issuer, subject) = header(&mut r)?;
    charge(issuer.len())?;
    charge(subject.len())?;
    let groups = r.u32()?;
    if usize::try_from(groups).map_err(|_| Bad)? > MAX_EXTERNAL_GROUPS {
        return Err(Bad.into());
    }
    let mut prev_group: Option<&str> = None;
    for _ in 0..groups {
        let g = r.bounded_text(0, MAX_STRING_BYTES)?;
        // Strict bytewise ascending; duplicates and disorder reject here
        // rather than relying on a tree container to deduplicate.
        if prev_group.is_some_and(|p| g <= p) {
            return Err(Bad.into());
        }
        charge(g.len())?;
        prev_group = Some(g);
        on_group(g)?;
    }
    let attrs = r.u32()?;
    if usize::try_from(attrs).map_err(|_| Bad)? > MAX_ATTRS {
        return Err(Bad.into());
    }
    let mut prev_name: Option<&str> = None;
    for _ in 0..attrs {
        let name = r.bounded_text(1, MAX_ATTR_NAME_BYTES)?;
        if prev_name.is_some_and(|p| name <= p) {
            return Err(Bad.into());
        }
        charge(name.len())?;
        prev_name = Some(name);
        let v = read_value(&mut r)?;
        charge(logical_bytes(&v)?)?;
        on_attr(name, &v)?;
    }
    let (issued_at, verified_at, token_expires_at, fingerprint) = tail(&mut r)?;
    Ok(Meta {
        issuer,
        subject,
        issued_at,
        verified_at,
        token_expires_at,
        fingerprint,
    })
}

/// Full validation scan: the same walk with no-op field sinks, so no owned
/// collection exists until every check has passed.
pub(crate) fn validate(data: &[u8]) -> Result<Meta<'_>, IdentitySnapshotError> {
    walk(data, |_| Ok(()), |_, _| Ok(()))
}

fn owned(s: &str) -> Result<String, IdentitySnapshotError> {
    let mut out = String::new();
    out.try_reserve(s.len())
        .map_err(|_| IdentitySnapshotError::ResourceUnavailable)?;
    out.push_str(s);
    Ok(out)
}

fn materialize_value(v: &ValueView<'_>) -> Result<AttrValue, IdentitySnapshotError> {
    match v {
        ValueView::Null => Ok(AttrValue::Null),
        ValueView::Str(s) => Ok(AttrValue::Scalar(Scalar::String(owned(s)?))),
        ValueView::Int(i) => Ok(AttrValue::Scalar(Scalar::Int(*i))),
        ValueView::Bool(b) => Ok(AttrValue::Scalar(Scalar::Bool(*b))),
        ValueView::EmptyList => Ok(AttrValue::List(Vec::new())),
        ValueView::StrList { count, items } => {
            let mut out = Vec::new();
            out.try_reserve(
                usize::try_from(*count).map_err(|_| IdentitySnapshotError::ResourceUnavailable)?,
            )
            .map_err(|_| IdentitySnapshotError::ResourceUnavailable)?;
            let mut items = Reader::new(items);
            while !items.is_done() {
                out.push(Scalar::String(owned(
                    items
                        .bounded_text(0, MAX_STRING_BYTES)
                        .map_err(|_| IdentitySnapshotError::ResourceUnavailable)?,
                )?));
            }
            Ok(AttrValue::List(out))
        }
        ValueView::IntList { count, items } => {
            let mut out = Vec::new();
            out.try_reserve(
                usize::try_from(*count).map_err(|_| IdentitySnapshotError::ResourceUnavailable)?,
            )
            .map_err(|_| IdentitySnapshotError::ResourceUnavailable)?;
            let mut items = Reader::new(items);
            while !items.is_done() {
                out.push(Scalar::Int(
                    items
                        .i64()
                        .map_err(|_| IdentitySnapshotError::ResourceUnavailable)?,
                ));
            }
            Ok(AttrValue::List(out))
        }
    }
}

/// Re-runs the same walk with building sinks to produce the owned
/// `Principal`. Format errors cannot recur after [`validate`]; any failure
/// is internal drift or a recoverable allocation failure and maps to
/// `ResourceUnavailable`.
pub(crate) fn materialize(data: &[u8]) -> Result<Principal, IdentitySnapshotError> {
    let ru = IdentitySnapshotError::ResourceUnavailable;
    let mut groups = std::collections::BTreeSet::new();
    let mut attrs = Attrs::new();
    let meta = walk(
        data,
        |g| {
            groups.insert(owned(g)?);
            Ok(())
        },
        |name, v| {
            attrs
                .insert(owned(name)?, materialize_value(v)?)
                .map_err(|_| ru)
        },
    )
    .map_err(|e| match e {
        IdentitySnapshotError::InvalidEvidence => ru,
        e => e,
    })?;
    Ok(Principal {
        id: PrincipalId::new(meta.issuer, meta.subject),
        issuer: owned(meta.issuer)?,
        subject: owned(meta.subject)?,
        groups,
        attrs,
    })
}
