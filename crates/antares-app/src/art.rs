pub use antares_assets::PanelArt;
use antares_assets::{AssetAtlas, RgbaImage};
use antares_sim::{BuildItem, ContentRegistry, Hull};
use eframe::egui::*;
use std::collections::BTreeMap;

pub const ACCENT: Color32 = Color32::from_rgb(112, 215, 202);
pub const AMBER: Color32 = Color32::from_rgb(244, 191, 112);
pub const MUTED: Color32 = Color32::from_rgb(150, 170, 193);
pub const UV: Rect = Rect::from_min_max(pos2(0., 0.), pos2(1., 1.));

pub use antares_sim::BANNER_COLORS as LIVERIES;

/// Each vertical strip holds equal-sized transparent paintings in game index order.
fn celestial_strip<const N: usize>(ctx: &Context, name: &str, png: &[u8]) -> [TextureHandle; N] {
    let image = image::load_from_memory(png)
        .expect("built-in celestial art")
        .into_rgba8();
    let (width, height) = (image.width() as usize, image.height() as usize);
    assert!(height.is_multiple_of(N), "invalid built-in celestial strip");
    let size = [width, height / N];
    let stride = size[0] * size[1] * 4;
    std::array::from_fn(|i| {
        let pixels = &image.as_raw()[i * stride..(i + 1) * stride];
        ctx.load_texture(
            format!("{name} {i}"),
            ColorImage::from_rgba_unmultiplied(size, pixels),
            TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear)),
        )
    })
}

pub struct StellarArt {
    pub map: TextureHandle,
    pub map_diameters: Vec<f32>,
    pub sun: TextureHandle,
    pub sun_size: Vec2,
}

fn visible_bounds(image: &RgbaImage) -> Rect {
    let mut bounds = Rect::NOTHING;
    for (i, pixel) in image.pixels.as_chunks::<4>().0.iter().enumerate() {
        if pixel[3] != 0 {
            let corner = pos2(
                (i % image.width as usize) as f32,
                (i / image.width as usize) as f32,
            );
            bounds.extend_with(corner);
            bounds.extend_with(corner + Vec2::splat(1.));
        }
    }
    bounds
}

// Engine glow can change the visible rectangle between phases. Crop all four
// phases of a heading to the same rectangle so the hull keeps its anchor.
fn hull_textures(ctx: &Context, name: &str, frames: &[RgbaImage]) -> Vec<TextureHandle> {
    let mut textures = Vec::with_capacity(frames.len());
    for heading in frames.chunks(4) {
        let bounds = heading
            .iter()
            .map(visible_bounds)
            .fold(Rect::NOTHING, Rect::union);
        for frame in heading {
            let image = ColorImage::from_rgba_unmultiplied(
                [frame.width as usize, frame.height as usize],
                &frame.pixels,
            );
            let image = if bounds.is_positive() {
                image.region(&bounds, Some(1.))
            } else {
                image
            };
            textures.push(ctx.load_texture(
                format!("{name}/{}", textures.len()),
                image,
                TextureOptions::NEAREST,
            ));
        }
    }
    textures
}

pub struct Art {
    pub chrome: crate::chrome::Chrome,
    context: Context,
    captured_hulls: std::cell::RefCell<BTreeMap<(usize, usize, usize), Vec<TextureHandle>>>,
    pub surface: std::sync::Arc<antares_assets::SurfaceLibrary>,
    pub data_dir: std::path::PathBuf,
    pub mod_portraits: BTreeMap<String, TextureHandle>,
    pub race_portraits: Vec<TextureHandle>,
    pub colony_officers: Vec<TextureHandle>,
    pub officer_portraits: Vec<TextureHandle>,
    pub officer_names: Vec<(String, String)>,
    pub officer_keys: Vec<[TextureHandle; 2]>,
    pub offer_keys: Vec<[TextureHandle; 2]>,
    pub skill_icons: Vec<TextureHandle>,
    pub officer_labels: Vec<String>,
    pub relations_keys: Vec<[TextureHandle; 2]>,
    pub relations_pictures: BTreeMap<usize, TextureHandle>,
    pub ambassadors: Vec<TextureHandle>,
    pub greetings: BTreeMap<usize, (bool, Vec<String>)>,
    pub treaty_labels: Vec<String>,
    pub counteroffer_labels: [String; 4],
    pub command_labels: Vec<String>,
    pub hull_plurals: BTreeMap<String, String>,
    pub ruler_prompt: String,
    pub ruler_names: Vec<String>,
    pub system_labels: Vec<String>,
    pub combat_labels: Vec<String>,
    pub trait_names: Vec<String>,
    pub trait_conjunction: String,
    pub relations_labels: Vec<String>,
    pub site_labels: Vec<String>,
    pub economy_labels: Vec<String>,
    pub freight_labels: Vec<String>,
    fleet_hulls: BTreeMap<(usize, usize), Vec<TextureHandle>>,
    pub council_room: Vec<TextureHandle>,
    pub council_messages: Vec<String>,
    pub score_portraits: Vec<TextureHandle>,
    pub captive_icons: Vec<TextureHandle>,
    pub council_tributes: Vec<String>,
    pub council_delegates: Vec<TextureHandle>,
    pub newsroom: Vec<TextureHandle>,
    pub news_pictures: Vec<TextureHandle>,
    pub news_scripts: Vec<String>,
    pub news_title: String,
    pub antaran_threats: Vec<String>,
    pub textbox: Vec<TextureHandle>,
    pub textbox_pressed: TextureHandle,
    pub antaran_room: Vec<TextureHandle>,
    pub antares_planet: TextureHandle,
    pub monster_hulls: std::collections::BTreeMap<usize, Vec<TextureHandle>>,
    pub occupation_panel: TextureHandle,
    pub occupation_keys: BTreeMap<usize, [TextureHandle; 2]>,
    pub combat_planets: Vec<TextureHandle>,
    pub ground_panel: TextureHandle,
    pub ground_troops: Vec<Vec<TextureHandle>>,
    pub bomb_effects: Vec<Vec<TextureHandle>>,
    pub battle_panel: TextureHandle,
    pub battle_space: [TextureHandle; 2],
    pub battle_stars: Vec<TextureHandle>,
    pub weapon_names: BTreeMap<String, [String; 2]>,
    pub battle_options: TextureHandle,
    pub battle_light: [TextureHandle; 2],
    pub battle_detail: TextureHandle,
    pub battle_keys: Vec<[TextureHandle; 2]>,
    pub ordnance: Vec<Vec<TextureHandle>>,
    pub combat_effects: BTreeMap<String, Vec<TextureHandle>>,
    pub fire_points: Vec<[[i16; 2]; 4]>,
    pub combat_hulls: Vec<Vec<TextureHandle>>,
    pub design_keys: BTreeMap<usize, [TextureHandle; 2]>,
    pub station_panels: BTreeMap<usize, TextureHandle>,
    pub refit_keys: Vec<[TextureHandle; 2]>,
    pub research_keys: BTreeMap<usize, [TextureHandle; 2]>,
    pub discovery_caption: String,
    pub science_machine: antares_assets::ScienceSequence<TextureHandle>,
    pub science_cover: antares_assets::ScienceSequence<(TextureHandle, Rect)>,
    pub scientists: Vec<TextureHandle>,
    pub panels: BTreeMap<PanelArt, TextureHandle>,
    pub landscapes: Vec<TextureHandle>,
    pub nebulae: Vec<[TextureHandle; 4]>,
    pub help_titles: Vec<String>,
    pub reference_index: Vec<Vec<(String, usize)>>,
    pub info_chart: Vec<TextureHandle>,
    pub info_keys: BTreeMap<usize, [TextureHandle; 2]>,
    pub review_pictures: Vec<TextureHandle>,
    pub review_headings: Vec<String>,
    pub help_topics: Vec<String>,
    pub garrison_icons: Vec<TextureHandle>,
    pub help_frame: Vec<TextureHandle>,
    pub colony_icons: Vec<TextureHandle>,
    pub planet_keys: Vec<[TextureHandle; 2]>,
    pub roster_keys: Vec<[TextureHandle; 2]>,
    pub roster_marks: Vec<TextureHandle>,
    pub prospect_bodies: Vec<TextureHandle>,
    pub order_markers: Vec<TextureHandle>,
    pub summary_keys: Vec<[TextureHandle; 2]>,
    pub yard_key_sizes: Vec<Vec2>,
    pub name_key: [TextureHandle; 2],
    pub surface_keys: Vec<[TextureHandle; 2]>,
    pub freighter_keys: Vec<[TextureHandle; 2]>,
    pub tax_keys: Vec<[TextureHandle; 2]>,
    pub answer_keys: Vec<[TextureHandle; 2]>,
    pub citizens: Vec<TextureHandle>,
    pub housing: Vec<TextureHandle>,
    pub structures: BTreeMap<usize, TextureHandle>,
    pub stars: [StellarArt; 7],
    pub colony_planets: Vec<TextureHandle>,
    pub planets: Vec<TextureHandle>,
    fields: Vec<TextureHandle>,
    markers: Vec<TextureHandle>,
    pub console: TextureHandle,
    pub fonts: Vec<super::lettering::Lettering>,
    pub stock_fonts: super::lettering::StockFonts,
    pub cursor: TextureHandle,
    pub belts: [TextureHandle; 5],
    pub system_flags: Vec<TextureHandle>,
    pub fleet_keys: BTreeMap<usize, [TextureHandle; 2]>,
    pub gas_giant: TextureHandle,
    pub gas_giant_size: Vec2,
    pub race_buttons: Vec<[TextureHandle; 2]>,
    pub custom_keys: Vec<[TextureHandle; 2]>,
    pub banner_faces: Vec<TextureHandle>,
    pub trait_labels: Vec<String>,
    pub credits: Vec<(String, String)>,
    pub report_keys: Vec<[TextureHandle; 2]>,
    pub session_keys: Vec<[TextureHandle; 2]>,
    pub title_faces: Vec<TextureHandle>,
    pub setup_icons: Vec<TextureHandle>,
    pub setup_keys: Vec<[TextureHandle; 2]>,
    pub game_menu: TextureHandle,
    pub volume_bar: TextureHandle,
    pub game_keys: Vec<[TextureHandle; 2]>,
}
impl Art {
    pub fn set_portraits(&mut self, ctx: &Context, images: BTreeMap<String, RgbaImage>) {
        self.mod_portraits = images
            .into_iter()
            .map(|(id, p)| {
                let image = ColorImage::from_rgba_unmultiplied(
                    [p.width as usize, p.height as usize],
                    &p.pixels,
                );
                let tex = ctx.load_texture(format!("Portrait {id}"), image, TextureOptions::LINEAR);
                (id, tex)
            })
            .collect();
    }
    /// OFFICER entries 88..115 in installed enhanced ESTRINGS label order.
    pub fn skill_icon(&self, enhanced_label: usize) -> Option<&TextureHandle> {
        const LABELS: [usize; 27] = [
            725, 727, 728, 730, 732, 734, 736, 738, 740, 742, 744, 746, 748, 750, 752, 754, 756,
            758, 760, 762, 763, 765, 767, 769, 771, 773, 775,
        ];
        self.skill_icons
            .get(LABELS.binary_search(&enhanced_label).ok()?)
    }
    pub fn portrait(&self, r: &antares_sim::Race) -> Option<&TextureHandle> {
        self.mod_portraits
            .get(&r.id)
            .or_else(|| r.original_index.and_then(|i| self.race_portraits.get(i)))
    }

    pub fn ambassador(&self, race: &antares_sim::Race) -> Option<&TextureHandle> {
        self.mod_portraits
            .get(&race.id)
            .or_else(|| race.original_index.and_then(|i| self.ambassadors.get(i)))
    }

    pub fn citizen<'a>(
        citizens: &'a [TextureHandle],
        portraits: &'a BTreeMap<String, TextureHandle>,
        c: &ContentRegistry,
        species: &antares_sim::Species,
        job: usize,
    ) -> Option<&'a TextureHandle> {
        use antares_sim::Species;
        match species {
            Species::Stock(id) => c
                .races()
                .get(id)?
                .original_index
                .and_then(|i| citizens.get(i * 3 + job))
                .or_else(|| portraits.get(id)),
            Species::Native => citizens.get(40),
            Species::Android => citizens.get(39),
        }
    }

    pub fn new(ctx: &Context, a: &AssetAtlas, hull_plurals: BTreeMap<String, String>) -> Self {
        super::lettering::install_fallback(ctx);
        let buffer = |i: &RgbaImage| {
            ColorImage::from_rgba_unmultiplied([i.width as usize, i.height as usize], &i.pixels)
        };
        let upload =
            |name: String, i: &RgbaImage| ctx.load_texture(name, buffer(i), TextureOptions::LINEAR);
        let pixel_art =
            |name, i: &RgbaImage| ctx.load_texture(name, buffer(i), TextureOptions::NEAREST);
        let cropped = |name: String, image: &RgbaImage| {
            let bounds = visible_bounds(image);
            let full = buffer(image);
            let image = if bounds.is_positive() {
                full.region(&bounds, Some(1.))
            } else {
                full
            };
            ctx.load_texture(name, image, TextureOptions::NEAREST)
        };
        let button_textures = |name: &str, keys: &[[RgbaImage; 2]]| {
            keys.iter()
                .enumerate()
                .map(|(i, pair)| {
                    std::array::from_fn(|j| pixel_art(format!("{name} {i}/{j}"), &pair[j]))
                })
                .collect()
        };
        let textures = |name: &str, images: &[RgbaImage]| {
            images
                .iter()
                .enumerate()
                .map(|(i, im)| pixel_art(format!("{name} {i}"), im))
                .collect()
        };
        let map_stars =
            celestial_strip::<7>(ctx, "Map star", include_bytes!("../assets/map-stars.png"));
        // Six spectral suns followed by the gas giant.
        let bodies = celestial_strip::<7>(
            ctx,
            "System body",
            include_bytes!("../assets/system-bodies.png"),
        );
        let stars = std::array::from_fn(|i| {
            let stock = a.galaxy_star_frames(i);
            let (sun, logical) = if i == antares_sim::StarClass::BlackHole as usize {
                (&map_stars[i], &stock[0])
            } else {
                (&bodies[i], a.system_sun(i))
            };
            StellarArt {
                map: map_stars[i].clone(),
                map_diameters: stock.iter().map(|frame| frame.width as f32).collect(),
                sun: sun.clone(),
                sun_size: vec2(logical.width as f32, logical.height as f32),
            }
        });
        Self {
            chrome: crate::chrome::Chrome::new(ctx),
            context: ctx.clone(),
            captured_hulls: Default::default(),
            surface: a.surface.clone(),
            help_titles: a.help_titles.clone(),
            reference_index: a.reference_index.clone(),
            info_chart: a
                .info_chart
                .iter()
                .enumerate()
                .map(|(i, img)| upload(format!("Info chart {i}"), img))
                .collect(),
            info_keys: a
                .info_keys
                .iter()
                .map(|(&i, faces)| {
                    (
                        i,
                        [
                            upload(format!("Info {i}"), &faces[0]),
                            upload(format!("Info held {i}"), &faces[1]),
                        ],
                    )
                })
                .collect(),
            review_headings: a.review_headings.clone(),
            review_pictures: a
                .review_pictures
                .iter()
                .enumerate()
                .map(|(i, img)| upload(format!("Technology review {i}"), img))
                .collect(),
            help_topics: a.help_topics.clone(),
            garrison_icons: a
                .garrison_icons
                .iter()
                .enumerate()
                .map(|(i, image)| pixel_art(format!("Garrison {i}"), image))
                .collect(),
            help_frame: a
                .help_frame
                .iter()
                .enumerate()
                .map(|(i, v)| pixel_art(format!("Help frame {i}"), v))
                .collect(),
            colony_icons: a
                .colony_icons
                .iter()
                .enumerate()
                .map(|(i, v)| pixel_art(format!("Colony icon {i}"), v))
                .collect(),
            planet_keys: button_textures("Prospect key", &a.planet_keys),
            roster_keys: button_textures("Fleet operations key", &a.roster_keys),
            roster_marks: a
                .roster_marks
                .iter()
                .enumerate()
                .map(|(i, t)| pixel_art(format!("Fleet operations {i}"), t))
                .collect(),
            order_markers: a
                .order_markers
                .iter()
                .enumerate()
                .map(|(i, img)| upload(format!("Order marker {i}"), img))
                .collect(),
            prospect_bodies: a
                .prospect_bodies
                .iter()
                .enumerate()
                .map(|(i, t)| pixel_art(format!("Planet survey {i}"), t))
                .collect(),
            summary_keys: button_textures("Colony summary", &a.summary_keys),
            yard_key_sizes: a
                .yard_keys
                .iter()
                .map(|k| vec2(k[0].width as f32, k[0].height as f32))
                .collect(),
            name_key: std::array::from_fn(|i| {
                pixel_art(format!("System name accept {i}"), &a.name_key[i])
            }),
            surface_keys: button_textures("Colony key", &a.surface_keys),
            freighter_keys: button_textures("Freighter quantity", &a.freighter_keys),
            tax_keys: button_textures("Tax", &a.tax_keys),
            answer_keys: button_textures("Answer", &a.answer_keys),
            data_dir: a.data_dir().to_owned(),
            mod_portraits: Default::default(),
            race_portraits: a
                .race_portraits
                .iter()
                .enumerate()
                .map(|(i, p)| pixel_art(format!("Race {i}"), p))
                .collect(),
            officer_keys: button_textures("Officer control", &a.officer_keys),
            offer_keys: button_textures("Applicant decision", &a.offer_keys),
            skill_icons: a
                .skill_icons
                .iter()
                .enumerate()
                .map(|(i, img)| pixel_art(format!("Officer skill {i}"), img))
                .collect(),
            officer_names: a.officer_names.clone(),
            officer_labels: a.officer_labels.clone(),
            colony_officers: a
                .colony_officers
                .iter()
                .enumerate()
                .map(|(i, image)| pixel_art(format!("Colony officer {i}"), image))
                .collect(),
            officer_portraits: a
                .officer_portraits
                .iter()
                .enumerate()
                .map(|(i, p)| pixel_art(format!("Officer {i}"), p))
                .collect(),
            relations_keys: button_textures("Relations", &a.relations_keys),
            relations_pictures: a
                .relations_pictures
                .iter()
                .map(|(&i, img)| (i, pixel_art(format!("Relations {i}"), img)))
                .collect(),
            ambassadors: a
                .ambassadors
                .iter()
                .enumerate()
                .map(|(i, im)| upload(format!("Ambassador {i}"), im))
                .collect(),
            greetings: a.greetings.clone(),
            treaty_labels: a.treaty_labels.clone(),
            counteroffer_labels: a.counteroffer_labels.clone(),
            command_labels: a.command_labels.clone(),
            hull_plurals,
            ruler_prompt: a.ruler_prompt.clone(),
            ruler_names: a.ruler_names.clone(),
            system_labels: a.system_labels.clone(),
            combat_labels: a.combat_labels.clone(),
            trait_names: a.trait_names.clone(),
            trait_conjunction: a.trait_conjunction.clone(),
            relations_labels: a.relations_labels.clone(),
            site_labels: a.site_labels.clone(),
            economy_labels: a.economy_labels.clone(),
            freight_labels: a.freight_labels.clone(),
            council_room: textures("Council chamber", &a.council_room),
            council_messages: a.council_messages.clone(),
            score_portraits: textures("Eliminated ruler", &a.score_portraits),
            captive_icons: textures("Captured population", &a.captive_icons),
            council_tributes: a.council_tributes.clone(),
            council_delegates: a
                .council_delegates
                .iter()
                .enumerate()
                .map(|(i, f)| upload(format!("Council delegate {i}"), f))
                .collect(),
            newsroom: textures("GNN studio", &a.newsroom),
            news_pictures: textures("GNN story", &a.news_pictures),
            news_scripts: a.news_scripts.clone(),
            news_title: a.news_title.clone(),
            antaran_threats: a.antaran_threats.clone(),
            textbox: textures("News message box", &a.textbox),
            textbox_pressed: pixel_art("News message OK".into(), &a.textbox_pressed),
            antaran_room: a
                .antaran_room
                .iter()
                .enumerate()
                .map(|(i, f)| upload(format!("Antaran room {i}"), f))
                .collect(),
            antares_planet: cropped("Antares".into(), &a.antares_planet),
            monster_hulls: a
                .monster_hulls
                .iter()
                .map(|(&id, frames)| (id, hull_textures(ctx, &format!("monster {id}"), frames)))
                .collect(),
            occupation_panel: pixel_art("Orbital command".into(), &a.occupation_panel),
            occupation_keys: a
                .occupation_keys
                .iter()
                .map(|(&i, pair)| {
                    (
                        i,
                        std::array::from_fn(|j| {
                            pixel_art(format!("Orbital order {i}/{j}"), &pair[j])
                        }),
                    )
                })
                .collect(),
            combat_planets: a
                .combat_planets
                .iter()
                .enumerate()
                .map(|(i, im)| cropped(format!("Combat planet {i}"), im))
                .collect(),
            ground_panel: pixel_art("Ground forces".into(), &a.ground_panel),
            bomb_effects: a
                .bomb_effects
                .iter()
                .enumerate()
                .map(|(i, frames)| textures(&format!("Bombardment {i}"), frames))
                .collect(),
            ground_troops: LIVERIES
                .iter()
                .enumerate()
                .map(|(banner, color)| {
                    a.ground_troops
                        .iter()
                        .enumerate()
                        .map(|(i, (image, mask))| {
                            let mut tinted = image.clone();
                            for (pixel, ink) in tinted
                                .pixels
                                .as_chunks_mut::<4>()
                                .0
                                .iter_mut()
                                .zip(mask.pixels.as_chunks::<4>().0.iter())
                            {
                                if ink[3] > 0 {
                                    for channel in 0..3 {
                                        pixel[channel] =
                                            (u16::from(color[channel]) * u16::from(ink[0]) / 255)
                                                as u8;
                                    }
                                }
                            }
                            cropped(format!("Ground troop {banner}/{i}"), &tinted)
                        })
                        .collect()
                })
                .collect(),
            weapon_names: Default::default(),
            battle_space: [
                (
                    include_bytes!("../art/tactical-deep-space.png").as_slice(),
                    0,
                ),
                (include_bytes!("../art/tactical-nebula.png").as_slice(), 3),
            ]
            .map(|(bytes, fallback)| {
                let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
                    .map(|image| {
                        let image = image.into_rgba8();
                        ColorImage::from_rgba_unmultiplied(
                            [image.width() as usize, image.height() as usize],
                            &image,
                        )
                    })
                    .unwrap_or_else(|_| buffer(&a.battle_space[fallback]));
                ctx.load_texture(
                    format!("Tactical backdrop {fallback}"),
                    image,
                    TextureOptions::LINEAR,
                )
            }),
            battle_stars: a.battle_space[1..=2]
                .iter()
                .map(|im| {
                    ctx.load_texture(
                        "Tactical star layer",
                        buffer(im),
                        TextureOptions::NEAREST_REPEAT,
                    )
                })
                .collect(),
            battle_panel: pixel_art("Battle console".into(), &a.battle_panel),
            battle_options: pixel_art("Combat options".into(), &a.battle_options),
            battle_light: std::array::from_fn(|i| {
                pixel_art(format!("Combat option {i}"), &a.battle_light[i])
            }),
            battle_detail: pixel_art("Ship scan".into(), &a.battle_detail),
            battle_keys: button_textures("Battle", &a.battle_keys),
            fire_points: a.fire_points.clone(),
            ordnance: a
                .ordnance
                .iter()
                .enumerate()
                .map(|(i, frames)| {
                    frames
                        .iter()
                        .enumerate()
                        .map(|(f, im)| pixel_art(format!("Projectile {i}/{f}"), im))
                        .collect()
                })
                .collect(),
            combat_effects: a
                .combat_effects
                .iter()
                .map(|(k, frames)| {
                    (
                        k.clone(),
                        frames
                            .iter()
                            .enumerate()
                            .map(|(f, im)| pixel_art(format!("Combat {k}/{f}"), im))
                            .collect(),
                    )
                })
                .collect(),
            combat_hulls: a
                .combat_hulls
                .iter()
                .enumerate()
                .map(|(h, frames)| hull_textures(ctx, &format!("battle hull {h}"), frames))
                .collect(),
            fleet_hulls: a
                .fleet_hulls
                .iter()
                .map(|(&(builder, owner), hulls)| {
                    (
                        (builder, owner),
                        hulls
                            .iter()
                            .enumerate()
                            .map(|(i, h)| pixel_art(format!("Fleet hull {builder}/{owner}/{i}"), h))
                            .collect(),
                    )
                })
                .collect(),
            design_keys: a
                .design_keys
                .iter()
                .map(|(&i, pair)| {
                    (
                        i,
                        std::array::from_fn(|j| pixel_art(format!("Design {i}/{j}"), &pair[j])),
                    )
                })
                .collect(),
            station_panels: a
                .station_panels
                .iter()
                .map(|(&i, img)| (i, pixel_art(format!("Equipment {i}"), img)))
                .collect(),
            refit_keys: button_textures("Refit", &a.refit_keys),
            research_keys: a
                .research_keys
                .iter()
                .map(|(&i, pair)| {
                    (
                        i,
                        std::array::from_fn(|j| pixel_art(format!("Research {i}/{j}"), &pair[j])),
                    )
                })
                .collect(),
            science_machine: a
                .science_machine
                .map(|f| pixel_art("Science machine".into(), f)),
            discovery_caption: a.discovery_caption.clone(),
            science_cover: a
                .science_cover
                .map(|f| (pixel_art("Science cover".into(), f), visible_bounds(f))),
            scientists: a
                .scientists
                .iter()
                .enumerate()
                .map(|(i, img)| upload(format!("Scientist {i}"), img))
                .collect(),
            panels: a
                .panels
                .iter()
                .map(|(&id, i)| (id, upload(format!("{id:?}"), i)))
                .collect(),
            landscapes: (0..30)
                .map(|i| upload(format!("landscape {i}"), a.planet_thumb(i / 3, i % 3)))
                .collect(),
            nebulae: (0..12)
                .map(|i| {
                    std::array::from_fn(|zoom| {
                        upload(format!("nebula {i} at zoom {zoom}"), a.nebula(i, zoom))
                    })
                })
                .collect(),
            citizens: a
                .workers
                .iter()
                .enumerate()
                .map(|(i, w)| upload(format!("citizen {i}"), w))
                .collect(),
            housing: a
                .housing
                .iter()
                .enumerate()
                .map(|(i, b)| cropped(format!("habitat {i}"), b))
                .collect(),
            structures: a
                .structures
                .iter()
                .map(|(&i, b)| (i, cropped(format!("structure {i}"), b)))
                .collect(),
            stars,
            colony_planets: a
                .colony_planets
                .iter()
                .enumerate()
                .map(|(i, p)| pixel_art(format!("colony planet {i}"), p))
                .collect(),
            planets: (0..50)
                .map(|i| cropped(format!("planet {i}"), a.orbital_planet(i / 5, i % 5)))
                .collect(),
            markers: a
                .fleet_markers()
                .iter()
                .enumerate()
                .map(|(i, s)| pixel_art(format!("fleet marker {i}"), s))
                .collect(),
            fonts: a
                .fonts
                .iter()
                .enumerate()
                .map(|(i, f)| {
                    super::lettering::Lettering::new(
                        f,
                        pixel_art(format!("Installed lettering {i}"), &f.sheet),
                    )
                })
                .collect(),
            stock_fonts: super::lettering::StockFonts::new(ctx, a),
            belts: celestial_strip(
                ctx,
                "Asteroid belt",
                include_bytes!("../assets/asteroid-belts.png"),
            ),
            system_flags: a
                .system_flags
                .iter()
                .enumerate()
                .map(|(i, v)| pixel_art(format!("Settlement marker {i}"), v))
                .collect(),
            fleet_keys: a
                .fleet_keys
                .iter()
                .map(|(&id, frames)| {
                    (
                        id,
                        std::array::from_fn(|i| {
                            pixel_art(format!("Fleet key {id} {i}"), &frames[i])
                        }),
                    )
                })
                .collect(),
            gas_giant: bodies[6].clone(),
            gas_giant_size: visible_bounds(&a.gas_giant).size(),
            cursor: pixel_art("Strategic pointer".into(), &a.cursor),
            volume_bar: pixel_art("Volume level".into(), &a.volume_bar),
            race_buttons: button_textures("Race template", &a.race_buttons),
            custom_keys: button_textures("Race editor", &a.custom_keys),
            banner_faces: a
                .banner_faces
                .iter()
                .enumerate()
                .map(|(i, img)| pixel_art(format!("Banner {i}"), img))
                .collect(),
            trait_labels: a.trait_labels.clone(),
            credits: a.credits.clone(),
            report_keys: button_textures("Turn summary", &a.report_keys),
            session_keys: button_textures("Game session", &a.session_keys),
            title_faces: a
                .title_faces
                .iter()
                .enumerate()
                .map(|(i, t)| pixel_art(format!("Title choice {i}"), t))
                .collect(),
            setup_icons: a
                .setup_icons
                .iter()
                .enumerate()
                .map(|(i, t)| pixel_art(format!("Setup option {i}"), t))
                .collect(),
            setup_keys: button_textures("Setup key", &a.setup_keys),
            game_menu: pixel_art("Game menu".into(), &a.game_menu),
            game_keys: a
                .game_keys
                .iter()
                .enumerate()
                .map(|(i, pair)| {
                    std::array::from_fn(|j| pixel_art(format!("Game {i}/{j}"), &pair[j]))
                })
                .collect(),
            console: pixel_art("galaxy console".into(), a.galaxy_console()),
            fields: a
                .starfield_layers()
                .iter()
                .enumerate()
                .map(|(n, i)| {
                    ctx.load_texture(
                        format!("starfield {n}"),
                        buffer(i),
                        TextureOptions::LINEAR_REPEAT,
                    )
                })
                .collect(),
        }
    }
    pub fn backdrop(&self, p: &Painter, rect: Rect, scroll: Vec2) {
        p.rect_filled(rect, 0., Color32::from_rgb(5, 9, 18));
        self.starfield(p, rect, scroll);
    }
    pub fn starfield(&self, p: &Painter, rect: Rect, scroll: Vec2) {
        for (depth, t) in self.fields.iter().enumerate() {
            let size = t.size_vec2() * 1.5;
            let offset = scroll * (0.05 + 0.09 * depth as f32) / size;
            let uv = Rect::from_min_size(offset.to_pos2(), rect.size() / size);
            p.image(t.id(), rect, uv, Color32::from_gray(195));
        }
    }
    pub fn weapon_name<'a>(&'a self, id: &'a str, count: u16) -> &'a str {
        self.weapon_names
            .get(id)
            .map_or(id, |pair| pair[usize::from(count != 1)].as_str())
    }
    pub fn tactical_hull(
        &self,
        builder: usize,
        owner: usize,
        picture: usize,
        frame: usize,
    ) -> TextureHandle {
        let default = &self.combat_hulls[builder * 44 + picture];
        if builder != owner {
            let mut cache = self.captured_hulls.borrow_mut();
            let frames = cache.entry((builder, owner, picture)).or_insert_with(|| {
                let images = AssetAtlas::captured_hull(&self.data_dir, builder, owner, picture)
                    .unwrap_or_default();
                hull_textures(
                    &self.context,
                    &format!("Prize hull {builder}/{owner}/{picture}"),
                    &images,
                )
            });
            if !frames.is_empty() {
                return frames[frame % frames.len()].clone();
            }
        }
        default[frame % default.len()].clone()
    }
    pub fn ship(&self, hull: &Hull) -> &TextureHandle {
        self.fleet_ship(hull, 4, 4)
    }
    pub fn fleet_ship(&self, hull: &Hull, builder: usize, owner: usize) -> &TextureHandle {
        self.ship_variant(hull, builder, owner, 0)
    }
    pub fn ship_variant(
        &self,
        hull: &Hull,
        builder: usize,
        owner: usize,
        variant: u8,
    ) -> &TextureHandle {
        let variant = usize::from(variant % 8);
        let shape = match hull.hull_class.as_str() {
            "Destroyer" => 8 + variant,
            "Cruiser" => 16 + variant,
            "Battleship" => 24 + variant,
            "Titan" => 32 + variant,
            "Doom Star" => 43,
            "Colony" => 45,
            "Outpost" => 46,
            "Transport" => 47,
            _ => variant,
        };
        &self.fleet_hulls[&(builder, owner)][shape]
    }
    pub fn project(
        &self,
        content: &ContentRegistry,
        item: &BuildItem,
        empire: &antares_sim::Empire,
    ) -> Option<&TextureHandle> {
        let color = Self::livery(empire.color_rgb);
        match item {
            BuildItem::Project(id) => match content.projects().get(id)?.kind {
                antares_sim::ProjectKind::Spy => {
                    self.citizens.get(41 + empire.race(content).original_index?)
                }
                antares_sim::ProjectKind::Android(_) => self.citizens.get(39),
                antares_sim::ProjectKind::Freight => self.fleet_hulls.get(&(color, color))?.get(48),
                antares_sim::ProjectKind::Housing => self.housing.get(1),
                antares_sim::ProjectKind::TradeGoods => self.colony_icons.get(7),
            },
            BuildItem::Building(id) | BuildItem::Site(id, _) => self
                .structures
                .get(&content.buildings().get(id)?.original_product?),
            BuildItem::Design(o) => Some(self.ship_variant(
                content.hulls().get(&o.hull)?,
                color,
                color,
                empire.library.get(&o.id)?.current.fit.picture_variant,
            )),
            BuildItem::Reserved(r) => Some(self.ship_variant(
                content.hulls().get(&r.hull)?,
                color,
                color,
                r.fitted.as_ref().map_or(0, |f| f.fit.picture_variant),
            )),
            BuildItem::Ship(id) => Some(self.ship(content.hulls().get(id)?)),
        }
    }
    // Keep the riveted corners and stretch the undecorated rails. All four
    // sides use the original bezel without painting any inactive DOS buttons.
    pub fn bezel(&self, p: &Painter, rect: Rect) {
        let t = &self.console;
        let edge = 14.;
        let corner = 22.;
        let src_corner = console_uv([0., 0., 26., 26.]);
        let src_rail = console_uv([72., 0., 170., 19.]);
        let src_side = console_uv([0., 140., 18., 245.]);
        for right in [false, true] {
            for bottom in [false, true] {
                let origin = pos2(
                    if right {
                        rect.right() - corner
                    } else {
                        rect.left()
                    },
                    if bottom {
                        rect.bottom() - corner
                    } else {
                        rect.top()
                    },
                );
                let mut uv = src_corner;
                if right {
                    std::mem::swap(&mut uv.min.x, &mut uv.max.x);
                }
                if bottom {
                    std::mem::swap(&mut uv.min.y, &mut uv.max.y);
                }
                p.image(
                    t.id(),
                    Rect::from_min_size(origin, Vec2::splat(corner)),
                    uv,
                    Color32::WHITE,
                );
            }
        }
        for far in [false, true] {
            let mut h = src_rail;
            let mut v = src_side;
            if far {
                std::mem::swap(&mut h.min.y, &mut h.max.y);
                std::mem::swap(&mut v.min.x, &mut v.max.x);
            }
            let x = if far {
                rect.right() - edge
            } else {
                rect.left()
            };
            let y = if far {
                rect.bottom() - edge
            } else {
                rect.top()
            };
            p.image(
                t.id(),
                Rect::from_min_size(
                    pos2(rect.left() + corner, y),
                    vec2(rect.width() - 2. * corner, edge),
                ),
                h,
                Color32::WHITE,
            );
            p.image(
                t.id(),
                Rect::from_min_size(
                    pos2(x, rect.top() + corner),
                    vec2(edge, rect.height() - 2. * corner),
                ),
                v,
                Color32::WHITE,
            );
        }
    }
    pub fn fleet_icon(&self, rgb: [u8; 3]) -> TextureId {
        self.fleet_marker(rgb, 3).id()
    }
    pub fn fleet_marker(&self, rgb: [u8; 3], zoom: usize) -> &TextureHandle {
        &self.markers[Self::livery(rgb) * 4 + zoom.min(3)]
    }
    pub fn monster_marker(&self, kind: &str, zoom: usize) -> Option<&TextureHandle> {
        // BUFFER0 237–240 are Antaran banners. The monster zoom order is reversed.
        let family = match kind {
            "antaran_raid" => return self.markers.get(32 + 3 - zoom),
            "guardian" => 0,
            "space_amoeba" => 1,
            "space_crystal" => 2,
            "space_dragon" => 3,
            "space_eel" => 4,
            "space_hydra" => 5,
            _ => return None,
        };
        self.markers.get(36 + family * 4 + zoom)
    }
    pub fn livery(rgb: [u8; 3]) -> usize {
        // Pick the closest installed livery to the campaign RGB, including modded colors.
        let (index, _) = LIVERIES
            .iter()
            .enumerate()
            .min_by_key(|(_, color)| antares_sim::banner_distance(rgb, **color))
            .expect("eight fleet liveries");
        index
    }
}

pub fn console_uv([x, y, right, bottom]: [f32; 4]) -> Rect {
    Rect::from_min_max(pos2(x / 640., y / 480.), pos2(right / 640., bottom / 480.))
}

// Place controls in the same coordinate space as the original illustrated panel.
#[derive(Clone, Copy)]
pub struct Panel {
    pub rect: Rect,
    native: Vec2,
}
impl Panel {
    pub fn new(rect: Rect, native: Vec2) -> Self {
        Self { rect, native }
    }
    pub fn scene(ui: &Ui) -> Self {
        Self::scene_rect(ui.max_rect())
    }
    pub fn scene_rect(space: Rect) -> Self {
        let size = vec2(640., 480.) * (space.width() / 640.).min(space.height() / 480.);
        Self::new(
            Rect::from_center_size(space.center(), size),
            vec2(640., 480.),
        )
    }
    pub fn area(self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        let scale = self.rect.size() / self.native;
        Rect::from_min_size(self.rect.min + vec2(x, y) * scale, vec2(w, h) * scale)
    }
    pub fn text(self, ui: &Ui, rect: Rect, text: impl ToString, size: f32, color: Color32) {
        let font = FontId::proportional(
            (size * (self.rect.height() / self.native.y).min(self.rect.width() / self.native.x))
                .clamp(12., 32.),
        );
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        painter.text(
            rect.center() + vec2(1., 1.),
            Align2::CENTER_CENTER,
            text.to_string(),
            font.clone(),
            Color32::BLACK,
        );
        painter.text(rect.center(), Align2::CENTER_CENTER, text, font, color);
    }
}
/// Short palette transitions use the scene's elapsed time and never consume input.
#[derive(Default)]
pub struct SceneFade {
    entered: Option<f64>,
    leaving: Option<f64>,
}
impl SceneFade {
    pub fn leaving(&self) -> bool {
        self.leaving.is_some()
    }
    pub fn paint(&mut self, ui: &Ui, rect: Rect, exit: bool, animations: bool) -> bool {
        if !animations {
            return exit || self.leaving();
        }
        let now = ui.input(|i| i.time);
        let entry = *self.entered.get_or_insert(now);
        if exit {
            self.leaving.get_or_insert(now);
        }
        let darkness = match self.leaving {
            Some(start) => ((now - start) / 0.18).clamp(0., 1.),
            None => (1. - (now - entry) / 0.18).clamp(0., 1.),
        };
        if darkness > 0. {
            ui.painter()
                .rect_filled(rect, 0., Color32::from_black_alpha((255. * darkness) as u8));
        }
        if self.leaving() || darkness > 0. {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(16));
        }
        self.leaving() && darkness >= 1.
    }
}

pub fn picture(ui: &Ui, texture: &TextureHandle, rect: Rect) {
    ui.painter().image(texture.id(), rect, UV, Color32::WHITE);
}
pub fn fitted(ui: &Ui, texture: &TextureHandle, rect: Rect) {
    let ratio = rect.size() / texture.size_vec2();
    picture(
        ui,
        texture,
        Rect::from_center_size(rect.center(), texture.size_vec2() * ratio.min_elem()),
    );
}
pub fn plate(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash, label: &str) -> Response {
    let response = ui
        .interact(rect, ui.id().with(id), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    crate::feedback::hover(&response, label);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
    if !ui.is_enabled() || response.is_pointer_button_down_on() {
        ui.painter()
            .rect_filled(rect, 1., Color32::from_black_alpha(85));
    }
    if response.has_focus() {
        ui.painter()
            .rect_stroke(rect, 2., Stroke::new(1_f32, AMBER), StrokeKind::Inside);
    }
    response
}
