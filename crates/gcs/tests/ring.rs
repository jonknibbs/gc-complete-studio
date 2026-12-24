//! The ring demo (`examples/asm/ring`): two to four consoles in one lockstep game over a
//! ring of link cables. Here, one console: it assembles, passes both security checks, runs
//! under the console's BIOS when its dumps are found (otherwise the open BIOS, as
//! boot::launch), drives the UART itself, and once A is pressed sends HELLOs that carry its
//! id. The rings of two, three and four consoles are tested in COMplete, whose
//! `demo/carts/ring.tgc` is this cart (gc-host `tests/link_ring.rs`).

#[path = "../../gc-studio/tests/boot/mod.rs"]
mod boot;

use std::collections::HashMap;
use std::path::PathBuf;

use gc_core::bus::button;

struct Built {
    rom: Vec<u8>,
    sym: HashMap<String, u16>,
}

fn build() -> Built {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/asm/ring");
    let src = std::fs::read_to_string(dir.join("ring.s")).unwrap();
    let load = |name: &str| std::fs::read(dir.join(name)).map_err(|e| e.to_string());
    let out = gc_asm::assemble("ring.s", &src, &load).unwrap_or_else(|e| panic!("{e:?}"));
    let rom = gcs::build::cart(&out).unwrap();
    let sym = out.symbols.iter().map(|(n, s)| (n.clone(), s.value as u16)).collect();
    Built { rom, sym }
}

#[test]
fn assembles_and_passes_both_security_checks() {
    let b = build();
    let loc = gc_pack::verify(&b.rom).unwrap();
    assert_eq!(loc.header.name_str(), "RING DEMO");
    assert_eq!(loc.header.program_id, 0);
    assert_eq!(b.rom.len(), 256 * 1024);
}

/// COMplete's ring tests read the status block at fixed addresses.
#[test]
fn the_status_block_stays_where_the_emulator_s_tests_read_it() {
    let b = build();
    let expected = [
        ("state", 0xF400),
        ("seat", 0xF401),
        ("players", 0xF402),
        ("frame", 0xF403),
        ("waits", 0xF405),
        ("bad", 0xF407),
        ("desyncs", 0xF409),
        ("objects", 0xF40B),
    ];
    for (name, addr) in expected {
        assert_eq!(b.sym[name], addr, "{name}");
    }
}

#[test]
fn a_console_joins_and_says_hello_with_its_id() {
    let b = build();
    let mut sys = boot::launch(&b.rom, |_| {});
    let peek_word = |sys: &gc_core::System, name: &str| {
        let at = b.sym[name];
        u16::from_be_bytes([sys.peek(at), sys.peek(at + 1)])
    };
    for _ in 0..30 {
        sys.run_frame();
    }
    assert_eq!(sys.peek(b.sym["state"]), 0, "waiting for A");
    assert!(sys.link_mut().take_sent().is_empty(), "nothing sent before joining");
    sys.input_mut().buttons = button::A;
    for _ in 0..4 {
        sys.run_frame();
    }
    sys.input_mut().buttons = 0;
    for _ in 0..70 {
        sys.run_frame();
    }
    assert_eq!(sys.peek(b.sym["state"]), 1, "looking for the others");
    let id = peek_word(&sys, "my_id").to_be_bytes();
    assert_ne!(id, [0, 0]);
    // With no cable nothing comes back, so a HELLO goes out every 30 ticks: F0, the id, no
    // hops, and the checksum (bytes 0-3 added up, XOR 5A).
    let sum = 0xF0u8.wrapping_add(id[0]).wrapping_add(id[1]) ^ 0x5A;
    let hello = [0xF0, id[0], id[1], 0, sum];
    let sent = sys.link_mut().take_sent();
    assert!(sent.len() >= 10, "{sent:02X?}");
    // The run can end part way through a HELLO.
    for packet in sent.chunks(5) {
        assert_eq!(packet, &hello[..packet.len()]);
    }
    assert_eq!(sys.peek(b.sym["players"]), 0, "the ring's size is unknown");
}
