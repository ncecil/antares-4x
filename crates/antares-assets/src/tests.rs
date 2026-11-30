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
fn mac_steam_discovery_accepts_the_library_layout_and_explicit_bundle() {
    let home = tempfile::tempdir().unwrap();
    let root = home
        .path()
        .join("Library/Application Support/Steam/steamapps/common/Master of Orion 2");
    let bundle = root.join("Master Of Orion 2.app");
    let disk = bundle.join("Contents/Resources/Master Of Orion 2.boxer/C.harddisk");
    fs::create_dir_all(&disk).unwrap();
    assert_eq!(Installation::discover_steam(home.path()).unwrap().dir, disk);
    for path in [&root, &bundle, &disk] {
        assert_eq!(Installation::open(path).unwrap().dir, disk);
    }
}

#[test]
fn truncated_ambassador_speech_preserves_complete_entries() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("DIPLOMAT.LBX");
    let mut bytes = vec![
        2, 0, 0xad, 0xfe, 0, 0, 0, 0, 20, 0, 0, 0, 21, 0, 0, 0, 24, 0, 0, 0, 3, 5,
    ];
    fs::write(&path, &bytes).unwrap();
    let install = Installation::open(root.path()).unwrap();
    let archive = install.archive("DIPLOMAT.LBX").unwrap();
    assert_eq!(archive.archive.entry(0).unwrap(), [3]);
    assert_eq!(
        archive.archive.entry(1),
        Err(DecodeError("truncated archive entry"))
    );
    assert!(LbxArchive::parse(bytes.clone()).is_err());
    bytes[12] = 23; // Even the first entry would extend past EOF.
    fs::write(path, bytes).unwrap();
    assert!(install.archive("DIPLOMAT.LBX").is_err());
}

#[test]
fn nebula_collision_reads_the_original_pixel_offset_and_threshold() {
    let mut bytes = vec![0; 24];
    bytes[..4].copy_from_slice(&[2, 0, 2, 0]);
    bytes[16..20].copy_from_slice(&[0, 5, 6, 255]);
    assert_eq!(
        lbx::nebula_mask(&bytes).unwrap(),
        (2, vec![false, false, true, true])
    );
    assert!(lbx::nebula_mask(&bytes[..19]).is_err());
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
fn selected_install_must_supply_valid_archives_and_palette() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join("data");
    fs::create_dir(&data).unwrap();
    let load = || AssetAtlas::load(Some(root.path())).err().unwrap();
    assert!(matches!(load(), AssetError::Read { path, .. } if path == data.join("FONTS.LBX")));
    fs::write(data.join("fonts.lbx"), [0; 8]).unwrap();
    assert!(matches!(load(), AssetError::Archive { path, .. } if path == data.join("fonts.lbx")));
    fs::write(
        data.join("fonts.lbx"),
        [0, 0, 0xad, 0xfe, 0, 0, 0, 0, 12, 0, 0, 0],
    )
    .unwrap();
    assert!(matches!(load(), AssetError::Entry { index: 1, .. }));
}

#[test]
fn installed_archives_decode_when_available() {
    let install = match Installation::discover(None) {
        Ok(install) => install,
        Err(AssetError::InstallNotFound) => return,
        Err(e) => panic!("{e}"),
    };
    let atlas = AssetAtlas::load(Some(&install.dir)).unwrap();
    for (id, image) in &atlas.structures {
        assert!(
            image.pixels.as_chunks::<4>().0.iter().any(|p| p[3] != 0),
            "invisible product {id}"
        );
        valid(image);
    }
    assert_eq!(atlas.structures.len(), 48);
    let near = atlas.surface.building(6, 0, 0).unwrap();
    let far = atlas.surface.building(6, 35, 29).unwrap();
    assert!(near.y + near.image.height > far.y + far.image.height);
    assert!(near.image.width > far.image.width);
    for corners in atlas.surface.plots {
        let [x, y] = corners[0];
        assert!(corners.iter().flatten().all(|v| v.is_finite()));
        let area =
            (corners[1][0] - x) * (corners[3][1] - y) - (corners[1][1] - y) * (corners[3][0] - x);
        assert!(area.abs() > 30.);
    }
    valid(atlas.ship_icon(ShipIconKind::Freighter));
    let palette = install
        .archive("FONTS.LBX")
        .unwrap()
        .decode(1, read_palette)
        .unwrap();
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
            let img = archive.decode(i, |e| decode_sprite(e, &palette)).unwrap();
            valid(&img);
        }
    }
    let buffer = install.archive("BUFFER0.LBX").unwrap();
    let map_palette = buffer
        .decode(0, |e| lbx::sprite_palette(e, &palette))
        .unwrap();
    let picture = |n| {
        buffer
            .decode(n, |e| decode_sprite(e, &map_palette))
            .unwrap()
    };
    for class in 0..6 {
        assert_eq!(*atlas.galaxy_star(class), picture(148 + 6 * class));
    }
    assert_eq!(*atlas.orbital_planet(8, 3), picture(135));
    assert_eq!(atlas.fleet_markers()[19], picture(224));
    assert_eq!(*atlas.galaxy_console(), picture(0));
}

#[test]
fn name_records_ignore_padding_and_check_lengths() {
    let names = b"\x02\0\x05\0One\0xTwo \0";
    assert_eq!(lbx::read_names(names).unwrap(), ["One", "Two"]);
    assert!(lbx::read_names(&names[..13]).is_err());
}

#[test]
fn technology_labels_require_the_complete_installed_table() {
    let fixture = b"Example\0".repeat(560);
    assert_eq!(lbx::technology_names(&fixture).unwrap().len(), 560);
    assert!(lbx::technology_names(&fixture[8..]).is_err());
}

#[test]
fn combat_animation_keeps_engine_deltas_only_within_one_heading() {
    let mut entry = Vec::new();
    for word in [2u16, 1, 0, 5, 0, 0] {
        entry.extend(word.to_le_bytes());
    }
    // Paint the hull, add the engine, erase the engine, skip both,
    // then start another facing with only its right-hand pixel.
    let runs = [(1, 0, 1), (1, 1, 2), (1, 1, 0), (0, 0, 0), (1, 1, 2)];
    let mut payload = Vec::new();
    for (len, skip, ink) in runs {
        entry.extend((36 + payload.len() as u32).to_le_bytes());
        payload.extend([1, 0, 0, 0]);
        if len != 0 {
            payload.extend([len, 0, skip, 0, ink, 0]);
        }
        payload.extend([0, 0, 232, 3]);
    }
    entry.extend((36 + payload.len() as u32).to_le_bytes());
    entry.extend(payload);
    let mut palette = [[0; 4]; 256];
    palette[1] = [255, 0, 0, 255];
    palette[2] = [0, 255, 0, 255];
    palette[0] = [0, 0, 0, 255];
    let frames = lbx::combat_frames(&entry, &palette).unwrap();
    assert_eq!(frames[1].pixels, [palette[1], palette[2]].concat());
    assert_eq!(frames[3].pixels, [palette[1], [0; 4]].concat());
    assert_eq!(frames[4].pixels, [[0; 4], palette[2]].concat());
    entry.pop();
    assert!(lbx::combat_frames(&entry, &palette).is_err());
}

#[test]
fn separate_hull_headings_decode_their_own_keyframe() {
    let mut entry = Vec::new();
    for w in [1u16, 1, 0, 2, 0, 0x100] {
        entry.extend(w.to_le_bytes())
    }
    for offset in [24u32, 25, 26] {
        entry.extend(offset.to_le_bytes())
    }
    entry.extend([1, 2]);
    let mut palette = [[0; 4]; 256];
    palette[1] = [255, 0, 0, 255];
    palette[2] = [0, 255, 0, 255];
    assert_eq!(
        lbx::decode_keyframe(&entry, &palette, 0).unwrap().pixels,
        palette[1]
    );
    assert_eq!(
        lbx::decode_keyframe(&entry, &palette, 1).unwrap().pixels,
        palette[2]
    );
    assert!(lbx::decode_keyframe(&entry, &palette, 2).is_err());
}

#[test]
fn ambassador_intro_accumulates_sparse_deltas() {
    let mut pal = [[0; 4]; 256];
    pal[1] = [20, 50, 80, 255];
    pal[2] = [90, 30, 40, 255];
    let mut entry = vec![];
    for w in [2u16, 1, 0, 2, 0, 0x400] {
        entry.extend(w.to_le_bytes());
    }
    for offset in [24u32, 38, 52] {
        entry.extend(offset.to_le_bytes());
    }
    for (skip, color) in [(0, 1), (1, 2)] {
        entry.extend([1, 0, 0, 0, 1, 0, skip, 0, color, 0, 0, 0, 232, 3]);
    }
    assert_eq!(
        lbx::animation_still(&entry, &pal).unwrap().pixels,
        pal[1..3].concat()
    );
    entry.pop();
    assert!(lbx::animation_still(&entry, &pal).is_err());
}

#[test]
fn scientist_preserves_deltas_while_projector_replaces_frames() {
    let mut entry = Vec::new();
    for word in [2u16, 1, 0, 3, 2, 0x2100] {
        entry.extend(word.to_le_bytes());
    }
    for offset in [28u32, 30, 32, 34] {
        entry.extend(offset.to_le_bytes());
    }
    entry.extend([1, 0, 0, 1, 0, 2]);
    let mut palette = [[0; 4]; 256];
    palette[1] = [40, 80, 120, 255];
    palette[2] = [10, 20, 30, 255];
    let actor = science_sequence(&entry, &palette, ScienceLayer::Scientist).unwrap();
    let projector = science_sequence(&entry, &palette, ScienceLayer::Projector).unwrap();
    assert_eq!(&actor.frame(1).pixels[..4], &palette[1]);
    assert_eq!(&projector.frame(1).pixels[..4], &[0; 4]);
    assert_eq!(actor.frame(3), actor.frame(0));
    assert_eq!(projector.frame(3), projector.frame(2));
    entry[8] = 1;
    let actor = science_sequence(&entry, &palette, ScienceLayer::Scientist).unwrap();
    assert_eq!(actor.frame(3), actor.frame(1));
    entry[8] = 3;
    assert!(science_sequence(&entry, &palette, ScienceLayer::Scientist).is_err());
}
