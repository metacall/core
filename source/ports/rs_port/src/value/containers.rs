//! zero-allocation borrowed array and map views over MetaCall container values.

use crate::{
    error::ConversionError,
    value::{ValueRef, ValueView},
};
use metacall_sys::metacall_value_t;
use std::{
    fmt::{self, Debug, Formatter},
    iter::FusedIterator,
};

/// zero-copy borrowed view over a `METACALL_ARRAY`.
#[derive(Clone, Copy)]
pub struct ArrayRef<'a> {
    items: &'a [*mut metacall_value_t],
}

impl<'a> ArrayRef<'a> {
    pub(crate) fn from_raw_slice(items: &'a [*mut metacall_value_t]) -> Self {
        Self { items }
    }

    pub fn len(self) -> usize {
        self.items.len()
    }

    pub fn is_empty(self) -> bool {
        self.items.is_empty()
    }

    /// returns the element at `index`, or `None` if out of bounds or null.
    pub fn get(self, index: usize) -> Option<ValueRef<'a>> {
        let &ptr = self.items.get(index)?;
        // SAFETY: elements live for the lifetime `'a` of the parent array.
        unsafe { ValueRef::from_raw(ptr) }
    }

    /// returns the first element, or `None` if empty or null.
    pub fn first(self) -> Option<ValueRef<'a>> {
        self.get(0)
    }

    /// returns the last element, or `None` if empty or null.
    pub fn last(self) -> Option<ValueRef<'a>> {
        self.items.len().checked_sub(1).and_then(|i| self.get(i))
    }

    /// iterates over elements of the array.
    ///
    /// # Panics
    /// panics if an element slot inside the C array contains a raw `NULL` pointer (distinct from
    /// `METACALL_NULL`, which is a valid non-null value). use [`ArrayRef::get`] to tolerate null
    /// slots without panicking.
    pub fn iter(self) -> ArrayIter<'a> {
        ArrayIter {
            iter: self.items.iter(),
        }
    }
}

impl<'a> IntoIterator for ArrayRef<'a> {
    type Item = ValueRef<'a>;
    type IntoIter = ArrayIter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl Debug for ArrayRef<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

/// double-ended, exact-size iterator over elements of an [`ArrayRef`].
#[derive(Clone)]
pub struct ArrayIter<'a> {
    iter: std::slice::Iter<'a, *mut metacall_value_t>,
}

impl Debug for ArrayIter<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("ArrayIter")
            .field("remaining", &self.iter.len())
            .finish()
    }
}

impl<'a> Iterator for ArrayIter<'a> {
    type Item = ValueRef<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        let &ptr = self.iter.next()?;
        // SAFETY: valid MetaCall arrays hold non-null element pointers (null values use
        // METACALL_NULL). panic loudly rather than trigger UB if C memory is corrupted.
        Some(unsafe { ValueRef::from_raw(ptr) }.expect("metacall array element pointer was null"))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.iter.size_hint()
    }
}

impl DoubleEndedIterator for ArrayIter<'_> {
    fn next_back(&mut self) -> Option<Self::Item> {
        let &ptr = self.iter.next_back()?;
        Some(unsafe { ValueRef::from_raw(ptr) }.expect("metacall array element pointer was null"))
    }
}

impl ExactSizeIterator for ArrayIter<'_> {
    fn len(&self) -> usize {
        self.iter.len()
    }
}

impl FusedIterator for ArrayIter<'_> {}

/// zero-copy borrowed view over a `METACALL_MAP`.
///
/// in MetaCall C, a map is stored as an array of 2-element `[key, value]` arrays.
#[derive(Clone, Copy)]
pub struct MapRef<'a> {
    entries: &'a [*mut metacall_value_t],
}

impl<'a> MapRef<'a> {
    pub(crate) fn from_raw_slice(entries: &'a [*mut metacall_value_t]) -> Self {
        Self { entries }
    }

    /// number of raw entries in the map.
    pub fn len(self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(self) -> bool {
        self.entries.is_empty()
    }

    /// linear lookup by string key without allocating.
    pub fn get(self, key: &str) -> Option<ValueRef<'a>> {
        let target = key.as_bytes();
        for (k, v) in self.iter() {
            if let ValueView::String(s) = k.view() {
                if s.as_bytes() == target {
                    return Some(v);
                }
            }
        }
        None
    }

    /// returns `true` if a string key matching `key` is present.
    pub fn contains_key(self, key: &str) -> bool {
        self.get(key).is_some()
    }

    /// strict iterator that reports malformed entries (not a 2-element array) as errors.
    pub fn try_iter(self) -> MapTryIter<'a> {
        MapTryIter {
            iter: self.entries.iter(),
        }
    }

    /// convenience iterator yielding valid `(key, value)` pairs and skipping malformed slots.
    pub fn iter(self) -> MapIter<'a> {
        MapIter {
            inner: self.try_iter(),
        }
    }
}

impl<'a> IntoIterator for MapRef<'a> {
    type Item = (ValueRef<'a>, ValueRef<'a>);
    type IntoIter = MapIter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl Debug for MapRef<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let mut map = f.debug_map();
        for (k, v) in self.iter() {
            map.entry(&k, &v);
        }
        map.finish()
    }
}

fn decode_map_entry<'a>(
    ptr: *mut metacall_value_t,
) -> Result<(ValueRef<'a>, ValueRef<'a>), ConversionError> {
    // SAFETY: entry lives for `'a` of the parent map.
    let entry = unsafe { ValueRef::from_raw(ptr) }.ok_or(ConversionError::MalformedMapEntry)?;
    match entry.view() {
        ValueView::Array(pair) if pair.len() == 2 => {
            let k = pair.get(0).ok_or(ConversionError::MalformedMapEntry)?;
            let v = pair.get(1).ok_or(ConversionError::MalformedMapEntry)?;
            Ok((k, v))
        }
        _ => Err(ConversionError::MalformedMapEntry),
    }
}

/// strict fallible iterator over entries of a [`MapRef`].
#[derive(Clone)]
pub struct MapTryIter<'a> {
    iter: std::slice::Iter<'a, *mut metacall_value_t>,
}

impl Debug for MapTryIter<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("MapTryIter")
            .field("remaining", &self.iter.len())
            .finish()
    }
}

impl<'a> Iterator for MapTryIter<'a> {
    type Item = Result<(ValueRef<'a>, ValueRef<'a>), ConversionError>;

    fn next(&mut self) -> Option<Self::Item> {
        let &ptr = self.iter.next()?;
        Some(decode_map_entry(ptr))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.iter.size_hint()
    }
}

impl DoubleEndedIterator for MapTryIter<'_> {
    fn next_back(&mut self) -> Option<Self::Item> {
        let &ptr = self.iter.next_back()?;
        Some(decode_map_entry(ptr))
    }
}

impl ExactSizeIterator for MapTryIter<'_> {
    fn len(&self) -> usize {
        self.iter.len()
    }
}

impl FusedIterator for MapTryIter<'_> {}

/// iterator over valid `(key, value)` pairs of a [`MapRef`].
#[derive(Clone)]
pub struct MapIter<'a> {
    inner: MapTryIter<'a>,
}

impl Debug for MapIter<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("MapIter")
            .field("remaining_raw", &self.inner.iter.len())
            .finish()
    }
}

impl<'a> Iterator for MapIter<'a> {
    type Item = (ValueRef<'a>, ValueRef<'a>);

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            match self.inner.next()? {
                Ok(pair) => return Some(pair),
                Err(_) => continue,
            }
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, self.inner.size_hint().1)
    }
}

impl DoubleEndedIterator for MapIter<'_> {
    fn next_back(&mut self) -> Option<Self::Item> {
        loop {
            match self.inner.next_back()? {
                Ok(pair) => return Some(pair),
                Err(_) => continue,
            }
        }
    }
}

impl FusedIterator for MapIter<'_> {}
