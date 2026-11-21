use super::*;

fn sprite(flags: u16, local: &[u8], frame: &[u8]) -> Vec<u8> {
    let mut entry = Vec::new();
    for word in [4u16, 2, 0, 1, 0, flags] {
        entry.extend(word.to_le_bytes());
    }
    let start = (20 + local.len()) as u32;
    entry.extend(start.to_le_bytes());
    entry.extend((start + frame.len() as u32).to_le_bytes());
    entry.extend(local);
    entry.extend(frame);
    entry
}

#[test]
fn archive_checks_header_and_all_offsets() {
    let mut blob = vec![
        2, 0, 0xad, 0xfe, 0, 0, 0, 0, 20, 0, 0, 0, 21, 0, 0, 0, 24, 0, 0, 0, 3, 5, 7, 9,
    ];
    let archive = LbxArchive::parse(blob.clone()).unwrap();
    assert_eq!(archive.entry_count(), 2);
    assert_eq!(archive.entry(1).unwrap(), [5, 7, 9]);
    assert!(archive.entry(usize::MAX).is_err());
    for (pos, val) in [(0, 254), (2, 0), (8, 4), (12, 19), (16, 25)] {
        let old = blob[pos];
        blob[pos] = val;
        assert!(LbxArchive::parse(blob.clone()).is_err());
        blob[pos] = old;
    }
}

#[test]
fn raw_transparency_and_local_palette() {
    let mut bytes = vec![0; 1024];
    bytes[5] = 31;
    let base = read_palette(&bytes).unwrap();
    assert_eq!(base[1], [125, 0, 0, 255]);
    let entry = sprite(
        0x1100,
        &[1, 0, 1, 0, 0, 0, 63, 0],
        &[0, 1, 1, 1, 0, 0, 0, 0],
    );
    let image = decode_sprite(&entry, &base).unwrap();
    assert_eq!(&image.pixels[..8], &[0, 0, 0, 0, 0, 255, 0, 255]);
    assert_eq!(base[1], [125, 0, 0, 255]);
    assert!(read_palette(&bytes[..1023]).is_err());
}

#[test]
fn sparse_runs_cover_zero_and_skip_odd_padding() {
    let entry = sprite(
        0x0400,
        &[],
        &[
            1, 0, 0, 0, 1, 0, 1, 0, 0, 99, 0, 0, 1, 0, 2, 0, 2, 0, 1, 2, 0, 0, 232, 3,
        ],
    );
    let mut pal = [[0, 0, 0, 255]; 256];
    pal[1] = [1, 2, 3, 255];
    pal[2] = [4, 5, 6, 255];
    let img = decode_sprite(&entry, &pal).unwrap();
    assert_eq!(&img.pixels[4..8], &pal[0]);
    assert_eq!(&img.pixels[8..24], &[0; 16]);
    assert_eq!(&img.pixels[24..32], pal[1..3].concat());
}

#[test]
fn malformed_sprites_return_errors() {
    let pal = [[0; 4]; 256];
    for e in [
        vec![],
        sprite(0x100, &[], &[0]),
        sprite(0x1000, &[255, 0, 2, 0], &[]),
        sprite(0, &[], &[2, 0, 0, 0]),
        sprite(0, &[], &[1, 0, 0, 0, 5, 0, 0, 0]),
        sprite(0, &[], &[1, 0, 0, 0, 1, 0, 0, 0, 1]),
        sprite(0, &[], &[1, 0, 2, 0, 1, 0, 0, 0]),
    ] {
        assert!(decode_sprite(&e, &pal).is_err());
    }
}

fn valid(image: &RgbaImage) {
    assert_eq!(
        image.pixels.len(),
        (image.width * image.height * 4) as usize
    );
    assert!(image.pixels.as_chunks::<4>().0.iter().any(|p| p[3] != 0));
}

#[test]
fn all_procedural_lookups_produce_images() {
    let a = AssetAtlas::load(None, true);
    assert_eq!(a.source(), &AssetSource::ProceduralFallback);
    for i in 0..6 {
        valid(a.galaxy_star(i));
        valid(a.system_sun(i));
    }
    for i in 0..30 {
        valid(a.planet_thumb(i / 3, i % 3));
    }
    for kind in ShipIconKind::ALL {
        valid(a.ship_icon(kind));
    }
    valid(a.starfield_backdrop().unwrap());
    for i in 0..3 {
        valid(a.starfield_layer(i).unwrap());
    }
    for i in 0..48 {
        valid(a.nebula(i / 4, i % 4));
    }
}

#[test]
fn installed_archives_decode_when_available() {
    let Some(install) = Installation::discover(None) else {
        return;
    };
    for (name, range) in [
        ("BUFFER0.LBX", 0..1),
        ("BUFFER0.LBX", 92..142),
        ("BUFFER0.LBX", 148..184),
        ("BUFFER0.LBX", 205..237),
        ("STARBG.LBX", 0..3),
        ("STARBG.LBX", 6..54),
        ("BUFFER0.LBX", 83..89),
        ("PLANETS.LBX", 0..30),
        ("SHIPS.LBX", 0..4),
    ] {
        let archive = install.archive(name).unwrap();
        for i in range {
            let img = decode_sprite(archive.entry(i).unwrap(), &install.palette)
                .unwrap_or_else(|e| panic!("{name} entry {i}: {e}"));
            valid(&img);
        }
    }
}

#[test]
fn strategy_atlas_uses_main_map_and_orbital_art_when_installed() {
    let Some(i) = Installation::discover(None) else {
        return;
    };
    let buffer = i.archive("BUFFER0.LBX").unwrap();
    let picture = |n| decode_sprite(buffer.entry(n).unwrap(), &i.palette).unwrap();
    let a = AssetAtlas::from_install(Some(Installation::open(&i.dir).unwrap()));
    for class in 0..6 {
        assert_eq!(*a.galaxy_star(class), picture(148 + 6 * class));
    }
    assert_eq!(*a.orbital_planet(8, 3), picture(135));
    assert_eq!(*a.fleet_marker(4).unwrap(), picture(224));
    assert_eq!(*a.galaxy_console().unwrap(), picture(0));
}
