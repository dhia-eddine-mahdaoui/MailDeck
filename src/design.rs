use eframe::egui::*;
pub const ACCENT: Color32 = Color32::from_rgb(184, 82, 32);
pub const ORANGE: Color32 = Color32::from_rgb(235, 142, 76);
pub const GREEN: Color32 = Color32::from_rgb(103, 176, 124);
pub const RED: Color32 = Color32::from_rgb(225, 94, 77);
pub const GOLD: Color32 = Color32::from_rgb(226, 158, 51);
pub const PAPER: Color32 = Color32::from_rgb(248, 247, 245);
pub const INK: Color32 = Color32::from_rgb(32, 33, 36);
pub const MUTED: Color32 = Color32::from_rgb(102, 105, 109);
pub fn family(s: &str) -> FontFamily {
    FontFamily::Name(s.into())
}
pub fn strong(s: impl Into<String>) -> RichText {
    RichText::new(s).font(FontId::new(13., family("semibold")))
}
pub fn icon(s: &str) -> RichText {
    RichText::new(s).font(FontId::new(15., family("icons")))
}
pub fn fonts(ctx: &Context) {
    let mut f = FontDefinitions::default();
    for (family, files) in [
        (FontFamily::Proportional, &["SegUIVar", "segoeui"][..]),
        (FontFamily::Monospace, &["CascadiaMono", "consola"]),
        (family("serif"), &["georgia"]),
        (family("semibold"), &["seguisb"]),
        (family("icons"), &["SegoeIcons", "segmdl2"]),
    ] {
        let mut fall = f
            .families
            .get(&family)
            .unwrap_or(&f.families[&FontFamily::Proportional])
            .clone();
        for file in files {
            if let Ok(data) = std::fs::read(format!(r"C:\Windows\Fonts\{file}.ttf")) {
                f.font_data
                    .insert(file.to_string(), FontData::from_owned(data).into());
                fall.insert(0, file.to_string());
                break;
            }
        }
        f.families.insert(family, fall);
    }
    for name in ["tahoma", "arial", "segoeui", "seguisym", "Nirmala"] {
        if let Ok(bytes) = std::fs::read(format!(r"C:\Windows\Fonts\{name}.ttf")) {
            f.font_data
                .insert(name.into(), FontData::from_owned(bytes).into());
            for fonts in f.families.values_mut() {
                if !fonts.iter().any(|n| n == name) {
                    fonts.push(name.into());
                }
            }
        }
    }
    ctx.set_fonts(f);
}
pub fn style(dark: bool) -> Style {
    let mut s = Style::default();
    let mut v = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    let c = |a, b| Color32::from_gray(if dark { a } else { b });
    v.panel_fill = if dark {
        Color32::from_rgb(36, 38, 40)
    } else {
        Color32::from_rgb(243, 243, 241)
    };
    v.window_fill = v.panel_fill;
    v.extreme_bg_color = c(29, 255);
    v.faint_bg_color = c(44, 234);
    v.selection.bg_fill = if dark {
        Color32::from_rgb(101, 65, 47)
    } else {
        Color32::from_rgb(248, 218, 197)
    };
    v.selection.stroke = Stroke::new(1., if dark { ORANGE } else { ACCENT });
    v.hyperlink_color = if dark { ORANGE } else { ACCENT };
    v.widgets.noninteractive.bg_stroke = Stroke::new(1., c(67, 205));
    v.widgets.noninteractive.fg_stroke.color = c(234, 33);
    v.weak_text_color = Some(c(176, 97));
    for (w, fill, outline) in [
        (&mut v.widgets.inactive, c(53, 248), c(75, 200)),
        (&mut v.widgets.hovered, c(71, 235), c(118, 145)),
        (&mut v.widgets.active, c(78, 222), ORANGE),
        (&mut v.widgets.open, c(69, 230), ORANGE),
    ] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.bg_stroke = Stroke::new(1., outline);
        w.fg_stroke.color = c(240, 29);
        w.corner_radius = 3.into();
        w.expansion = 0.;
    }
    v.window_corner_radius = 4.into();
    v.menu_corner_radius = 3.into();
    s.visuals = v;
    s.animation_time = 0.;
    s.spacing.item_spacing = vec2(6., 5.);
    s.spacing.button_padding = vec2(8., 4.);
    s.spacing.interact_size = vec2(26., 25.);
    s.spacing.indent = 14.;
    s.spacing.scroll = style::ScrollStyle::thin();
    for t in [TextStyle::Body, TextStyle::Button] {
        s.text_styles.insert(t, FontId::proportional(13.));
    }
    s.text_styles
        .insert(TextStyle::Heading, FontId::new(15., family("semibold")));
    s.text_styles
        .insert(TextStyle::Monospace, FontId::monospace(12.));
    s.text_styles
        .insert(TextStyle::Small, FontId::proportional(12.));
    s
}
pub fn small(ui: &mut Ui, s: impl Into<String>) {
    ui.label(RichText::new(s).small().weak());
}
pub fn tool(ui: &mut Ui, glyph: &str, hint: &str) -> bool {
    ui.add(Button::new(icon(glyph)).min_size(vec2(28., 28.)))
        .on_hover_text(hint)
        .clicked()
}
pub fn row(ui: &mut Ui, glyph: &str, title: &str, active: bool) -> bool {
    let r = ui.add_sized(
        [ui.available_width(), 29.],
        Button::new("").frame(false).sense(Sense::click()),
    );
    let rect = r.rect;
    let p = ui.painter();
    if active || r.hovered() || r.has_focus() {
        p.rect_filled(
            rect,
            3,
            if active {
                ui.visuals().selection.bg_fill
            } else {
                ui.visuals().widgets.hovered.bg_fill
            },
        );
    }
    if active {
        p.rect_filled(
            Rect::from_min_size(rect.min, vec2(3., rect.height())),
            1,
            ORANGE,
        );
    }
    let color = ui.visuals().text_color();
    p.text(
        rect.left_center() + vec2(10., 0.),
        Align2::LEFT_CENTER,
        glyph,
        FontId::new(15., family("icons")),
        color,
    );
    let mut job =
        text::LayoutJob::simple_singleline(title.to_owned(), FontId::proportional(13.), color);
    job.wrap.max_width = (rect.width() - 38.).max(1.);
    job.wrap.max_rows = 1;
    let galley = p.layout_job(job);
    p.galley(
        rect.left_center() + vec2(36., -galley.size().y * 0.5),
        galley,
        color,
    );
    r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, title));
    r.on_hover_text(title).clicked()
}
pub fn confirm(title: &str, msg: &str) -> bool {
    rfd::MessageDialog::new()
        .set_title(title)
        .set_description(msg)
        .set_buttons(rfd::MessageButtons::YesNo)
        .show()
        == rfd::MessageDialogResult::Yes
}
pub fn logo(ui: &mut Ui, i: usize) {
    let (r, _) = ui.allocate_exact_size(vec2(22., 22.), Sense::hover());
    let p = ui.painter();
    let c = r.center();
    if matches!(i, 2..=4) {
        for (a, b, color) in [
            ((-8., 6.), (-8., -6.), Color32::from_rgb(66, 133, 244)),
            ((8., 6.), (8., -6.), Color32::from_rgb(52, 168, 83)),
            ((-9., -6.), (0., 1.), Color32::from_rgb(210, 48, 40)),
            ((0., 1.), (9., -6.), Color32::from_rgb(237, 65, 53)),
        ] {
            p.line_segment(
                [c + vec2(a.0, a.1), c + vec2(b.0, b.1)],
                Stroke::new(4., color),
            );
        }
    } else if i < 2 {
        p.rect_filled(
            Rect::from_center_size(c + vec2(3., 0.), vec2(16., 18.)),
            2,
            Color32::from_rgb(28, 145, 222),
        );
        p.rect_filled(
            Rect::from_center_size(c - vec2(4., 0.), vec2(14., 14.)),
            1,
            Color32::from_rgb(15, 89, 166),
        );
        p.text(
            c - vec2(4., 0.),
            Align2::CENTER_CENTER,
            "O",
            FontId::new(12., family("semibold")),
            Color32::WHITE,
        );
    } else {
        p.rect_filled(r.shrink(1.), 4, Color32::from_rgb(33, 149, 228));
        p.text(
            c,
            Align2::CENTER_CENTER,
            "\u{e715}",
            FontId::new(15., family("icons")),
            Color32::WHITE,
        );
    }
}
