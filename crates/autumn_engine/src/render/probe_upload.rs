//! Ordered partial publication into the persistent transfer buffer.
use bevy::{
    prelude::*,
    render::{render_asset::RenderAssets, renderer::RenderQueue, storage::GpuShaderBuffer},
};
use std::{
    collections::BTreeMap,
    ops::Range,
    sync::{
        Mutex,
        atomic::{AtomicU32, AtomicU64, Ordering},
    },
};

#[derive(Default)]
pub struct ProbeUploads {
    pending: Mutex<(u32, BTreeMap<usize, Vec<u8>>)>,
    pub uploaded_generation: AtomicU32,
    pub active_probes: AtomicU32,
    pub bytes: AtomicU64,
}

/// Coalesce adjacent/overlapping word ranges before encoding; no full-pool clone.
fn coalesce(mut ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    ranges.sort_unstable_by_key(|r| r.start);
    let mut result: Vec<Range<usize>> = Vec::new();
    for range in ranges {
        if let Some(last) = result.last_mut()
            && range.start <= last.end
        {
            last.end = last.end.max(range.end);
        } else {
            result.push(range);
        }
    }
    result
}

impl ProbeUploads {
    #[cfg(test)]
    pub fn assert_pending_matches(&self, expected: &[Vec4]) {
        let pending = self.pending.lock().unwrap();
        let mut actual = crate::sky_visibility::empty_tiles();
        for (start, bytes) in &pending.1 {
            for (i, word) in bytes.as_chunks::<16>().0.iter().enumerate() {
                actual[start + i] = Vec4::from_array(std::array::from_fn(|axis| {
                    f32::from_le_bytes(word[axis * 4..axis * 4 + 4].try_into().unwrap())
                }));
            }
        }
        assert_eq!(
            actual, expected,
            "partial publication must match full pool after teleports and slot reuse"
        );
    }

    pub fn publish(&self, generation: u32, data: &[Vec4], ranges: Vec<Range<usize>>) {
        let mut pending = self.pending.lock().unwrap();
        pending.0 = generation;
        // Replace overlapping queued ranges, preserving their untouched tails.
        // This stays bounded by pool size even if rendering temporarily stalls.
        for range in coalesce(ranges) {
            let overlaps: Vec<_> = pending
                .1
                .iter()
                .filter(|(start, bytes)| {
                    **start < range.end && **start + bytes.len() / 16 > range.start
                })
                .map(|(start, _)| *start)
                .collect();
            for start in overlaps {
                let bytes = pending.1.remove(&start).unwrap();
                let end = start + bytes.len() / 16;
                if start < range.start {
                    pending
                        .1
                        .insert(start, bytes[..(range.start - start) * 16].to_vec());
                }
                if end > range.end {
                    pending
                        .1
                        .insert(range.end, bytes[(range.end - start) * 16..].to_vec());
                }
            }
            let mut bytes = Vec::with_capacity(range.len() * 16);
            for value in &data[range.clone()] {
                for component in value.to_array() {
                    bytes.extend_from_slice(&component.to_le_bytes());
                }
            }
            pending.1.insert(range.start, bytes);
        }
    }
}

pub fn upload(
    gpu: Res<crate::weather_render::WeatherGpu>,
    buffers: Res<RenderAssets<GpuShaderBuffer>>,
    queue: Res<RenderQueue>,
) {
    let Some(buffer) = buffers.get(&gpu.visibility) else {
        return;
    };
    let mut pending = gpu.uploads.pending.lock().unwrap();
    if pending.1.is_empty() {
        return;
    }
    if let Some(header) = pending.1.get(&0) {
        let slots = f32::from_le_bytes(header[4..8].try_into().unwrap()) as u32;
        gpu.uploads.active_probes.store(
            slots * crate::sky_visibility::PROBES as u32,
            Ordering::Release,
        );
    }
    let mut start = 0;
    let mut bytes = Vec::new();
    for (word, data) in std::mem::take(&mut pending.1) {
        if !bytes.is_empty() && word * 16 != start + bytes.len() {
            queue.write_buffer(&buffer.buffer, start as u64, &bytes);
            gpu.uploads
                .bytes
                .fetch_add(bytes.len() as u64, Ordering::Relaxed);
            bytes.clear();
        }
        if bytes.is_empty() {
            start = word * 16;
        }
        bytes.extend_from_slice(&data);
    }
    queue.write_buffer(&buffer.buffer, start as u64, &bytes);
    gpu.uploads
        .bytes
        .fetch_add(bytes.len() as u64, Ordering::Relaxed);
    gpu.uploads
        .uploaded_generation
        .store(pending.0, Ordering::Release);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overlapping_publications_keep_latest_words() {
        let uploads = ProbeUploads::default();
        uploads.publish(1, &[Vec4::ONE; 8], vec![0..4, 3..6]);
        uploads.publish(2, &[Vec4::ZERO; 8], vec![2..4, 7..8]);
        let pending = uploads.pending.lock().unwrap();
        assert_eq!(pending.0, 2);
        assert_eq!(pending.1.values().map(Vec::len).sum::<usize>(), 7 * 16);
        assert_eq!(pending.1[&2], vec![0; 32]);
        assert_eq!(pending.1[&4][..4], 1_f32.to_le_bytes());
        assert_eq!(coalesce(vec![4..6, 0..3, 2..4, 8..9]), vec![0..6, 8..9]);
    }
}
