//! Typeset labels originally painted into an installed panel. Coordinates use that
//! picture's native space so the inset stays registered at every window size.
use crate::{
    art::{Panel, PanelArt},
    lettering,
};
use eframe::egui::*;

pub fn glass(p: &Painter, r: Rect, text: &str, size: f32) {
    p.rect_filled(r, 1., Color32::from_rgb(13, 18, 24));
    lettering::header(p, r, text, size);
}
pub fn paint(ui: &Ui, panel: Panel, art: PanelArt) {
    use PanelArt::*;
    type Inscription = ([f32; 4], &'static str);
    let labels: &[Inscription] = match art {
        GalaxySetup => &[
            ([153., 38., 317., 30.], "New Game"),
            ([99., 78., 118., 22.], "Difficulty"),
            ([250., 78., 133., 22.], "Galaxy Size"),
            ([397., 78., 138., 22.], "Galaxy Age"),
            ([102., 225., 111., 21.], "Players"),
            ([249., 225., 123., 21.], "Tech Level"),
        ],
        FleetOperations => &[([149., 17., 342., 25.], "Fleet Operations")],
        Designer => &[([251., 17., 347., 27.], "Ship Design")],
        Relations => &[([175., 14., 284., 22.], "Race Relations")],
        GameSettings => &[([27., 12., 219., 16.], "Game Settings")],
        TurnSummary => &[([65., 11., 251., 23.], "Turn Summary")],
        RefitBay => &[([33., 7., 279., 24.], "Select Ship to Refit")],
        ResearchManual => &[([158., 9., 154., 16.], "Change Current Research")],
        ResearchMandatory => &[([158., 9., 154., 16.], "Select New Research")],
        Banner => &[([126., 12., 283., 24.], "Select Banner Color")],
        Hall | Score => &[([163., 45., 314., 28.], "Hall of Fame")],
        ColonySummary => &[
            ([13., 17., 81., 21.], "Name"),
            ([104., 17., 128., 21.], "Farmers"),
            ([238., 17., 134., 21.], "Workers"),
            ([378., 17., 128., 21.], "Scientists"),
            ([515., 17., 99., 21.], "Building"),
        ],
        PlanetSummary => &[
            ([20., 13., 83., 19.], "Planet"),
            ([109., 13., 63., 19.], "Climate"),
            ([178., 13., 79., 19.], "Gravity"),
            ([265., 13., 88., 19.], "Minerals"),
            ([362., 13., 50., 19.], "Size"),
            ([445., 176., 170., 21.], "Sort Priority"),
            ([445., 235., 170., 22.], "Display Restrictions"),
        ],
        Information => &[([25., 23., 86., 22.], "Star Date")],
        _ => &[],
    };
    for &([x, y, w, h], text) in labels {
        let r = panel.area(x, y, w, h);
        glass(ui.painter(), r, text, r.height() * 0.91);
    }
}
