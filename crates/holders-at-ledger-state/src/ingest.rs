// SPDX-License-Identifier: Apache-2.0
//! Build or extend an index from the lake (HAL-040, HAL-043 measurements).
//! `workers` threads fetch and decode in parallel; one writer appends in
//! ledger order, so the result does not depend on the worker count.

use crate::index::StateIndex;
use hal_core::error::{ErrorCode, HalError, Result};
use hal_sources::decode::{self, DecodedLedger};
use hal_sources::HttpLake;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Instant;

#[derive(Debug, Clone, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IngestReport {
    pub from: u32,
    pub to: u32,
    pub ledgers: u32,
    pub workers: usize,
    pub compressed_bytes: u64,
    pub decompressed_changes: u64,
    pub transactions: u64,
    /// Sum over ledgers of fetch time (network or cache), milliseconds.
    pub fetch_ms_total: u64,
    /// Sum over ledgers of zstd + XDR decode + change extraction, milliseconds.
    pub decode_ms_total: u64,
    /// Per-ledger decode times, sorted, for percentiles.
    #[serde(skip)]
    pub decode_us: Vec<u64>,
    pub decode_ms_p50: f64,
    pub decode_ms_p95: f64,
    pub write_ms_total: u64,
    pub wall_ms: u64,
}

struct Done {
    seq: u32,
    ledgers: Vec<DecodedLedger>,
    bytes: u64,
    fetch_us: u64,
    decode_us: u64,
}

/// Index ledgers `from..=to` (must continue the index if it is not empty).
pub fn ingest(
    index: &StateIndex,
    lake: &HttpLake,
    from: u32,
    to: u32,
    workers: usize,
    batch: usize,
    progress: bool,
) -> Result<IngestReport> {
    if from > to {
        return Err(HalError::new(ErrorCode::InvalidArgument, "empty range"));
    }
    if let Some((_, last)) = index.range()? {
        if from != last + 1 {
            return Err(HalError::new(
                ErrorCode::InvalidArgument,
                format!("index ends at {last}; the next range must start at {}", last + 1),
            ));
        }
    }
    index.set_network(lake.network)?;
    let t0 = Instant::now();
    let workers = workers.max(1);
    let next = Arc::new(AtomicU32::new(from));
    let (tx, rx) = mpsc::sync_channel::<Result<Done>>(workers * 4);
    let mut handles = Vec::new();
    for _ in 0..workers {
        let (next, tx, lake) = (next.clone(), tx.clone(), lake.clone());
        handles.push(std::thread::spawn(move || loop {
            let seq = next.fetch_add(1, Ordering::SeqCst);
            if seq > to {
                break;
            }
            let r = (|| {
                let a = Instant::now();
                let bytes = lake.fetch(seq)?;
                let b = Instant::now();
                let ledgers = decode::decode_ledgers(&bytes)?;
                let c = Instant::now();
                Ok(Done {
                    seq,
                    ledgers,
                    bytes: bytes.len() as u64,
                    fetch_us: (b - a).as_micros() as u64,
                    decode_us: (c - b).as_micros() as u64,
                })
            })();
            let stop = r.is_err();
            if tx.send(r).is_err() || stop {
                break;
            }
        }));
    }
    drop(tx);
    let mut rep = IngestReport { from, to, workers, ..Default::default() };
    let mut pending: BTreeMap<u32, Done> = BTreeMap::new();
    let mut want = from;
    let mut buf: Vec<DecodedLedger> = Vec::new();
    let mut write_us = 0u64;
    let flush = |buf: &mut Vec<DecodedLedger>, write_us: &mut u64, durable: bool| -> Result<()> {
        let a = Instant::now();
        index.append_with(buf, durable)?;
        *write_us += a.elapsed().as_micros() as u64;
        buf.clear();
        Ok(())
    };
    for r in rx {
        let d = r?;
        pending.insert(d.seq, d);
        while let Some(d) = pending.remove(&want) {
            rep.compressed_bytes += d.bytes;
            rep.fetch_ms_total += d.fetch_us / 1000;
            rep.decode_us.push(d.decode_us);
            for l in d.ledgers.into_iter().filter(|l| l.info.sequence == want) {
                rep.decompressed_changes += l.changes.len() as u64;
                rep.transactions += l.info.tx_count as u64;
                buf.push(l);
            }
            want += 1;
            rep.ledgers += 1;
            if buf.len() >= batch.max(1) {
                flush(&mut buf, &mut write_us, false)?;
                if progress {
                    eprintln!("indexed through {} ({}/{})", want - 1, want - from, to - from + 1);
                }
            }
        }
    }
    for h in handles {
        let _ = h.join();
    }
    if want != to + 1 {
        return Err(HalError::new(ErrorCode::LakeGap, format!("stopped at ledger {want} of {to}")));
    }
    flush(&mut buf, &mut write_us, true)?;
    rep.decode_ms_total = rep.decode_us.iter().sum::<u64>() / 1000;
    rep.decode_us.sort_unstable();
    let pct = |p: f64| -> f64 {
        if rep.decode_us.is_empty() {
            return 0.0;
        }
        let i = ((rep.decode_us.len() as f64 - 1.0) * p).round() as usize;
        rep.decode_us[i] as f64 / 1000.0
    };
    rep.decode_ms_p50 = pct(0.5);
    rep.decode_ms_p95 = pct(0.95);
    rep.write_ms_total = write_us / 1000;
    rep.wall_ms = t0.elapsed().as_millis() as u64;
    Ok(rep)
}
