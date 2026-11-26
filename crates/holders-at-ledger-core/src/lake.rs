// SPDX-License-Identifier: Apache-2.0
//! Layout of the public Galexie ledger lake (SPEC section 5.1). Pure functions.
//!
//! Verified read-only on 2026-10-31 against the AWS Open Data bucket
//! (SOURCES.md S-LAKE-1). Note the reversed numbering: keys are
//! `0xFFFFFFFF - n` in upper-case hex so that S3 listings return the newest
//! partition and ledger first.

/// Anonymous HTTPS endpoint of the bucket.
pub const BUCKET_URL: &str = "https://aws-public-blockchain.s3.amazonaws.com";
/// Key prefix of pubnet ledger files.
pub const PUBNET_PREFIX: &str = "v1.1/stellar/ledgers/pubnet";
/// From `.config.json`: `ledgersPerBatch` 1, `batchesPerPartition` 64000.
pub const LEDGERS_PER_PARTITION: u32 = 64_000;
/// Ledger 1 is absent from the lake (HTTP 404 on 2026-10-31); ledger 2 is the first object.
pub const FIRST_PUBNET_LEDGER: u32 = 2;
/// Response header carrying the ledger close time (unix seconds) on HEAD.
pub const CLOSE_TIME_HEADER: &str = "x-amz-meta-start-ledger-close-time";

fn rev(n: u32) -> u32 {
    u32::MAX - n
}

/// `FC642BFF--60544000-60607999` for ledger 60559443.
pub fn partition_dir(seq: u32) -> String {
    let start = (seq / LEDGERS_PER_PARTITION) * LEDGERS_PER_PARTITION;
    let end = start + LEDGERS_PER_PARTITION - 1;
    format!("{:08X}--{start}-{end}", rev(start))
}

/// Object key relative to the bucket root.
pub fn object_key(seq: u32) -> String {
    format!("{PUBNET_PREFIX}/{}/{:08X}--{seq}.xdr.zst", partition_dir(seq), rev(seq))
}

pub fn object_url(seq: u32) -> String {
    format!("{BUCKET_URL}/{}", object_key(seq))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_keys_observed_in_the_bucket() {
        // Each expectation was listed or HEAD-ed on 2026-10-31.
        assert_eq!(object_key(2), "v1.1/stellar/ledgers/pubnet/FFFFFFFF--0-63999/FFFFFFFD--2.xdr.zst");
        assert_eq!(object_key(63_999), "v1.1/stellar/ledgers/pubnet/FFFFFFFF--0-63999/FFFF0600--63999.xdr.zst");
        assert_eq!(object_key(60_559_443), "v1.1/stellar/ledgers/pubnet/FC642BFF--60544000-60607999/FC63EFAC--60559443.xdr.zst");
        assert_eq!(object_key(65_234_881), "v1.1/stellar/ledgers/pubnet/FC1CE1FF--65216000-65279999/FC1C983E--65234881.xdr.zst");
    }

    #[test]
    fn partition_boundaries() {
        assert_eq!(partition_dir(64_000), "FFFF05FF--64000-127999");
        assert_eq!(partition_dir(63_999), "FFFFFFFF--0-63999");
    }
}
