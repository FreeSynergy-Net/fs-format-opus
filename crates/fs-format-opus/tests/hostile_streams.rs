//! Memory and mapping-table rows of the reader: endless packets, stray serials, the mapping table.

mod common;

use common::{good, head, page, run, tags};
use fs_format_opus::{Limits, Refusal};

#[test]
fn an_endless_packet_and_a_stray_serial_stay_within_a_page_of_memory() {
    // after the headers, pages whose lacing is all 255 (a packet that never ends) are skipped, not collected
    let mut f = page(7, 0, 2, 0, &head(2, 0, 0));
    f.extend(page(7, 1, 0, 0, &tags("v", &[])));
    for seq in 2_u32..200 {
        let mut p = b"OggS".to_vec();
        p.extend_from_slice(&[0, 1]);
        p.extend_from_slice(&u64::MAX.to_le_bytes());
        p.extend_from_slice(&7_u32.to_le_bytes());
        p.extend_from_slice(&seq.to_le_bytes());
        p.extend_from_slice(&[0; 4]);
        p.push(255);
        p.extend_from_slice(&[255; 255]);
        p.extend(std::iter::repeat_n(0_u8, 255 * 255));
        f.extend(p);
    }
    let r = run(&f, &Limits::DEFAULT).expect("the headers are whole");
    assert_eq!(r.duration_micros, None, "no page had a granule position");
    // a page of another logical stream, even one that never finishes a packet, is refused at its header
    let mut g = good();
    let mut stray = b"OggS".to_vec();
    stray.extend_from_slice(&[0, 0]);
    stray.extend_from_slice(&u64::MAX.to_le_bytes());
    stray.extend_from_slice(&99_u32.to_le_bytes());
    stray.extend_from_slice(&0_u32.to_le_bytes());
    stray.extend_from_slice(&[0; 4]);
    stray.push(1);
    stray.push(255);
    stray.extend(std::iter::repeat_n(0_u8, 255));
    g.extend(stray);
    assert_eq!(run(&g, &Limits::DEFAULT).unwrap_err(), Refusal::Chained);
}

#[test]
fn a_mapping_table_is_checked_in_full() {
    let table = |channels: u8, family: u8, streams: u8, coupled: u8, map: &[u8]| {
        let mut p = head(channels, 0, family);
        p.push(streams);
        p.push(coupled);
        p.extend_from_slice(map);
        [page(7, 0, 2, 0, &p), page(7, 1, 0, 0, &tags("v", &[]))].concat()
    };
    // 6 channels, family 1: 4 streams, 2 coupled: every mapping byte below 6, or 255
    assert!(run(&table(6, 1, 4, 2, &[0, 4, 1, 2, 3, 5]), &Limits::DEFAULT).is_ok());
    assert!(run(&table(6, 1, 4, 2, &[0, 4, 1, 2, 3, 255]), &Limits::DEFAULT).is_ok());
    assert_eq!(
        run(&table(6, 1, 4, 2, &[0, 4, 1, 2, 3, 6]), &Limits::DEFAULT).unwrap_err(),
        Refusal::Damaged
    );
    assert_eq!(
        run(&table(9, 1, 9, 0, &[0; 9]), &Limits::DEFAULT).unwrap_err(),
        Refusal::Damaged,
        "family 1 has at most 8 channels"
    );
    assert_eq!(
        run(&table(2, 1, 1, 2, &[0, 1]), &Limits::DEFAULT).unwrap_err(),
        Refusal::Damaged,
        "more coupled than streams"
    );
}
