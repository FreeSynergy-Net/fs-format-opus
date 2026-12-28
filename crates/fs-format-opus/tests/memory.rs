//! The memory of a read, measured by a counting allocator: a packet that never ends must not be collected.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use fs_format_opus::{Limits, read};

struct Counting;

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let live = LIVE.fetch_add(layout.size(), Ordering::SeqCst) + layout.size();
        PEAK.fetch_max(live, Ordering::SeqCst);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Ordering::SeqCst);
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn crc(bytes: &[u8]) -> u32 {
    let mut crc = 0_u32;
    for &b in bytes {
        crc ^= u32::from(b) << 24;
        for _ in 0..8 {
            crc = if crc & 0x8000_0000 != 0 {
                (crc << 1) ^ 0x04C1_1DB7
            } else {
                crc << 1
            };
        }
    }
    crc
}

fn page(serial: u32, seq: u32, kind: u8, granule: u64, lacing: &[u8], body: &[u8]) -> Vec<u8> {
    let mut out = b"OggS".to_vec();
    out.push(0);
    out.push(kind);
    out.extend_from_slice(&granule.to_le_bytes());
    out.extend_from_slice(&serial.to_le_bytes());
    out.extend_from_slice(&seq.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.push(u8::try_from(lacing.len()).unwrap());
    out.extend_from_slice(lacing);
    out.extend_from_slice(body);
    let sum = crc(&out);
    out[22..26].copy_from_slice(&sum.to_le_bytes());
    out
}

fn small_page(seq: u32, kind: u8, body: &[u8]) -> Vec<u8> {
    page(7, seq, kind, 0, &[u8::try_from(body.len()).unwrap()], body)
}

#[test]
fn a_packet_that_never_ends_costs_no_more_than_a_page() {
    let mut head = b"OpusHead".to_vec();
    head.extend_from_slice(&[1, 2, 0, 0, 0x44, 0xAC, 0, 0, 0, 0, 0]);
    let mut tags = b"OpusTags".to_vec();
    tags.extend_from_slice(&0_u32.to_le_bytes());
    tags.extend_from_slice(&0_u32.to_le_bytes());
    let mut file = small_page(0, 2, &head);
    file.extend(small_page(1, 0, &tags));
    let lacing = [255_u8; 255];
    let body = vec![0_u8; 255 * 255];
    for seq in 2_u32..400 {
        file.extend(page(7, seq, 1, u64::MAX, &lacing, &body));
    }
    // 398 pages of 65 KiB: 25 MB that a collecting reader would hold; one page is 65 KiB
    let before = LIVE.load(Ordering::SeqCst);
    PEAK.store(before, Ordering::SeqCst);
    let reading = read(&file[..], &Limits::DEFAULT, &|| false).expect("the headers are whole");
    let peak = PEAK.load(Ordering::SeqCst) - before;
    assert_eq!(reading.channels, 2);
    assert!(
        peak < 1024 * 1024,
        "peak {peak} bytes: the endless packet was collected"
    );
}
