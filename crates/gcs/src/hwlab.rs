//! HW LAB: a cart of hardware tests for a real Game.com (`hwlab.s`), run on a flash cart and
//! in the emulator, whose answers show where the emulator is wrong. See `docs/hwlab.md`.

pub const SOURCE: &str = include_str!("hwlab.s");
const ROWS: &str = include_str!("hwlab_rows.s");
const TEXT: &str = include_str!("hwlab_text.s");

/// Where the results are kept: three bytes a row, as the screen shows them.
pub const RESULTS: u16 = 0xF420;

fn assemble() -> gc_asm::Output {
    let files = |name: &str| match name {
        "hwlab_rows.s" => Ok(ROWS.as_bytes().to_vec()),
        "hwlab_text.s" => Ok(TEXT.as_bytes().to_vec()),
        "font.bin" => Ok(crate::font::engine_font()),
        _ => Err("not found".to_owned()),
    };
    gc_asm::assemble("hwlab.s", SOURCE, &files).unwrap_or_else(|e| panic!("hwlab.s: {e:?}"))
}

/// The finished 256 KiB cart image.
pub fn rom() -> Vec<u8> {
    crate::build::cart(&assemble()).expect("HW LAB packs")
}

/// The cart repeated through a 2 MiB flash chip, as the console sees a smaller ROM: its header
/// then answers at bank `$20`. For flashers that write a chip whole.
pub fn flash_image() -> Vec<u8> {
    let rom = rom();
    rom.repeat(FLASH_SIZE / rom.len())
}
const FLASH_SIZE: usize = 2 * 1024 * 1024;

#[cfg(test)]
mod tests {
    use super::*;
    use gc_core::{System, button};

    /// As `hwlab.s`: a row not run yet, and one the console hung in.
    const NOT_RUN: u32 = 0xF0F0F0;
    const HUNG: u32 = 0xEEEEEE;
    const MAX_ROWS: usize = 160;

    fn symbol(out: &gc_asm::Output, name: &str) -> u16 {
        out.symbols.iter().find(|(n, _)| n == name).unwrap_or_else(|| panic!("no {name}")).1.value as u16
    }

    struct Lab {
        rom: Vec<u8>,
        labels: Vec<String>,
        safe: usize,
        risky: usize,
        current: u16,
        magic: u16,
        row: u16,
        row_end: u16,
    }

    impl Lab {
        fn new() -> Lab {
            let out = assemble();
            let at = |name: &str| symbol(&out, name);
            let labels = ROWS
                .lines()
                .filter(|l| l.starts_with("        test "))
                .map(|l| l.split('"').nth(1).unwrap().trim().to_owned())
                .collect();
            Lab {
                rom: crate::build::cart(&out).unwrap(),
                labels,
                safe: at("ROWS_SAFE") as usize,
                risky: at("ROWS_RISKY") as usize,
                current: at("current"),
                magic: at("magic"),
                row: at("row"),
                row_end: at("row_end"),
            }
        }

        /// Launch with the results already ours: each row not run if `pending`, else zero.
        fn launch(&self, current: u8, pending: impl Fn(usize) -> bool) -> System {
            crate::test_boot::launch(&self.rom, |sys| {
                for (at, b) in (self.magic..).zip(*b"HWL1") {
                    sys.poke(at, b);
                }
                sys.poke(self.current, current);
                for row in 0..MAX_ROWS {
                    let v = if pending(row) { 0xF0 } else { 0 };
                    for at in RESULTS + 3 * row as u16..RESULTS + 3 * row as u16 + 3 {
                        sys.poke(at, v);
                    }
                }
            })
        }
    }

    fn result(sys: &System, row: usize) -> u32 {
        let at = RESULTS + 3 * row as u16;
        (0..3).fold(0, |v, i| v << 8 | u32::from(sys.peek(at + i)))
    }

    fn press(sys: &mut System, buttons: u16) {
        for held in [buttons, 0] {
            sys.input_mut().buttons = held;
            for _ in 0..8 {
                sys.run_frame();
            }
        }
    }

    #[test]
    fn flash_image_fills_the_chip_and_launches() {
        let image = flash_image();
        assert_eq!(image.len(), FLASH_SIZE);
        assert_eq!(image[0x40000..0x80000], rom());
        let lab = Lab { rom: image, ..Lab::new() };
        let mut sys = lab.launch(0xFF, |row| row == 0);
        for _ in 0..30 {
            sys.run_frame();
        }
        press(&mut sys, button::A);
        for _ in 0..240 {
            sys.run_frame();
        }
        assert!(result(&sys, 0).abs_diff(141_775) <= 20, "{}", result(&sys, 0));
    }

    #[test]
    fn packs_with_a_label_for_every_row() {
        let lab = Lab::new();
        let loc = gc_pack::verify(&lab.rom).unwrap();
        assert_eq!(loc.header.name_str(), "HW LAB");
        assert_eq!(lab.labels.len(), symbol(&assemble(), "ROWS_ALL") as usize);
        assert!(lab.labels.iter().all(|l| l.len() <= 24), "{:?}", lab.labels);
    }

    /// Every row the console can run by itself, in several machines at once: all finish, the
    /// ones that follow from the emulator's model give its numbers, and battery RAM outside the
    /// game's part (the BIOS's store, everyone's saves) is untouched.
    #[test]
    fn every_automatic_row_runs_and_battery_ram_is_kept() {
        const SHARDS: usize = 16;
        let lab = Lab::new();
        let shard = |n: usize| {
            let mut sys = lab.launch(0xFF, |row| row % SHARDS == n);
            let before = *sys.bus().ext_ram();
            for _ in 0..30 {
                sys.run_frame();
            }
            press(&mut sys, button::A);
            let mut run = |end: usize| {
                for _ in 0..120 * 60 {
                    sys.run_frame();
                    if sys.peek(lab.row) as usize >= end && sys.peek(lab.row_end) as usize == end {
                        break;
                    }
                }
                sys.run_frame();
            };
            run(lab.safe);
            for _ in 0..10 {
                sys.run_frame();
            }
            press(&mut sys, button::B);
            press(&mut sys, button::DOWN);
            press(&mut sys, button::A);
            press(&mut sys, button::A);
            for _ in 0..120 * 60 {
                sys.run_frame();
                if sys.peek(lab.row) as usize >= lab.risky {
                    break;
                }
            }
            let after = sys.bus().ext_ram();
            assert!(before[..0x1400] == after[..0x1400], "E000-F3FF, the BIOS's store");
            assert!(before[0x1800..] == after[0x1800..], "F800-FFFF, the save records");
            (0..lab.risky).filter(|r| r % SHARDS == n).map(|r| (r, result(&sys, r))).collect::<Vec<_>>()
        };
        let mut got: Vec<(usize, u32)> = std::thread::scope(|s| {
            let shard = &shard;
            let runs: Vec<_> = (0..SHARDS).map(|n| s.spawn(move || shard(n))).collect();
            runs.into_iter().flat_map(|r| r.join().unwrap()).collect()
        });
        got.sort_unstable();
        for &(row, v) in &got {
            println!("{row:02X} {:24} {v:06X}", lab.labels[row]);
            assert!(v != NOT_RUN && v != HUNG, "{row:02X} {} has no result", lab.labels[row]);
        }
        let value = |label: &str| got[lab.labels.iter().position(|l| l == label).unwrap()].1;
        let near = |label: &str, want: u32, by: u32| {
            assert!(value(label).abs_diff(want) <= by, "{label}: {} for {want}", value(label));
        };
        near("CPU LOOPS", 141_776, 20); // the BIOS's clock handler runs in it
        near("VBLANKS IN 4 S", 239, 2);
        near("T1 S1 D=01", 4_882, 3);
        // A bit is 32 Timer0 periods, or 64 in the cores before COMplete changed it: the row
        // is there to say which a console has.
        let uart = value("UART BYTES S0 D=10");
        assert!(uart.abs_diff(976) <= 10 || uart.abs_diff(488) <= 5, "UART {uart}");
        assert_eq!(value("ADC 80+80"), 0x0000C0);
        assert_eq!(value("DIV REM IN R4,R5"), 0x050700);
        assert_eq!(value("DMA TRANSP+PALETTE"), 0x646455);
        assert_eq!(value("DMA SOURCE Y DOWN"), 0xAA5500);
    }

    /// The row being run is noted in battery RAM: found set at launch, the console hung there.
    /// The row says so and isn't run again; the rest are.
    #[test]
    fn a_hang_is_recorded_and_skipped() {
        let lab = Lab::new();
        let row = lab.labels.iter().position(|l| l == "ADC 7F+01").unwrap();
        let mut sys = lab.launch(row as u8, |r| r == row || r == row + 1);
        for _ in 0..30 {
            sys.run_frame();
        }
        assert_eq!(result(&sys, row), HUNG);
        assert_eq!(sys.peek(lab.current), 0xFF);
        press(&mut sys, button::A);
        for _ in 0..200 {
            sys.run_frame();
        }
        assert_eq!(result(&sys, row), HUNG);
        assert_eq!(result(&sys, row + 1), 0x0000C0);
    }

    /// Battery RAM that isn't ours (a new console, another game's data) starts with no results.
    #[test]
    fn strange_battery_ram_starts_afresh() {
        let lab = Lab::new();
        let mut sys = crate::test_boot::launch(&lab.rom, |sys| (0xF400..0xF800).for_each(|a| sys.poke(a, 0x55)));
        for _ in 0..30 {
            sys.run_frame();
        }
        assert!((0..MAX_ROWS).all(|r| result(&sys, r) == NOT_RUN));
        assert_eq!(sys.peek(lab.current), 0xFF);
    }
}
