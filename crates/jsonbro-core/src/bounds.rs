//! Checked counts and fallible allocation shared by every processing module.

use crate::{CoreError, JsString, Resource, ResourceLimit};

pub(crate) fn check_limit(
    resource: Resource,
    limit: usize,
    requested: usize,
) -> Result<(), CoreError> {
    check_count(resource, limit, Some(requested))
}
pub(crate) fn check_count(
    resource: Resource,
    limit: usize,
    requested: Option<usize>,
) -> Result<(), CoreError> {
    if requested.is_none_or(|n| n > limit) {
        Err(CoreError::Limit(ResourceLimit {
            resource,
            limit,
            requested,
        }))
    } else {
        Ok(())
    }
}
pub(crate) fn push<T>(out: &mut Vec<T>, value: T) -> Result<(), CoreError> {
    out.try_reserve(1).map_err(|_| CoreError::Allocation)?;
    out.push(value);
    Ok(())
}
pub(crate) fn copy_units(units: &[u16]) -> Result<JsString, CoreError> {
    let mut out = Vec::new();
    out.try_reserve_exact(units.len())
        .map_err(|_| CoreError::Allocation)?;
    out.extend_from_slice(units);
    Ok(JsString::from_units(out))
}
pub(crate) fn encode(text: &str) -> Result<Vec<u16>, CoreError> {
    message(&[text])
}
pub(crate) fn message(parts: &[&str]) -> Result<Vec<u16>, CoreError> {
    let length = parts
        .iter()
        .try_fold(0usize, |n, s| n.checked_add(s.encode_utf16().count()))
        .ok_or(CoreError::Allocation)?;
    let mut out = Vec::new();
    out.try_reserve_exact(length)
        .map_err(|_| CoreError::Allocation)?;
    for part in parts {
        out.extend(part.encode_utf16());
    }
    Ok(out)
}
