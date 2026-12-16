use super::*;

fn frame(app: &mut App, ctx: &Context, events: Vec<Event>, size: Vec2) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        events,
        ..Default::default()
    };
    let output = ctx.run(input, |ctx| {
        app.shell(ctx);
        app.panels(ctx);
    });
    assert!(!output.shapes.is_empty());
}

fn click(app: &mut App, ctx: &Context, at: Pos2) {
    let size = vec2(1660., 960.);
    frame(app, ctx, vec![Event::PointerMoved(at)], size);
    for pressed in [true, false] {
        frame(
            app,
            ctx,
            vec![Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }],
            size,
        );
    }
}

#[test]
fn click_to_inspect_and_review() {
    let ctx = Context::default();
    fonts(&ctx);
    ctx.set_style(design::style(true));
    let mut app = App {
        prefs: Prefs::default(),
        ..Default::default()
    };
    app.prefs.mask = 63;
    app.tab = Tab::Layout;
    for _ in 0..3 {
        frame(&mut app, &ctx, vec![], vec2(1660., 960.));
    }
    click(&mut app, &ctx, pos2(750., 510.));
    assert_eq!(app.jump, Some(9));
    assert_eq!(app.detail, 1);
    app.detail = 0;
    frame(&mut app, &ctx, vec![], vec2(1660., 960.));
    click(&mut app, &ctx, pos2(1480., 240.));
    assert_eq!(app.jump, Some(12));
    assert_eq!(app.selected, Some(2));
}
#[test]
fn compact_workspaces() {
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = App {
        prefs: Prefs {
            mask: 63,
            dock: true,
            ..Prefs::default()
        },
        ..Default::default()
    };
    app.docs.push(Doc::sample());
    app.compare.refresh(&app.docs);
    for dark in [true, false] {
        app.prefs.dark = dark;
        ctx.set_style(design::style(dark));
        for tab in [
            Tab::Inbox,
            Tab::Clients,
            Tab::Source,
            Tab::Mime,
            Tab::Variants,
            Tab::Evidence,
            Tab::Overlay,
            Tab::Assets,
        ] {
            app.tab = tab;
            frame(&mut app, &ctx, vec![], vec2(1024., 700.));
        }
        app.tab = Tab::Clients;
        for i in 0..7 {
            app.settings = Some(i);
            app.dock_tab = i % 4;
            app.prefs.cols = i % 4;
            frame(&mut app, &ctx, vec![], vec2(1024., 700.));
        }
    }
}

#[test]
fn captures_only_skips_missing_simulations() {
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = App {
        prefs: Prefs::default(),
        tab: Tab::Clients,
        ..Default::default()
    };
    let size = vec2(1660., 960.);
    frame(&mut app, &ctx, vec![], size);
    assert!(app.docs[0].textures.is_none());
    app.tab = Tab::Layout;
    frame(&mut app, &ctx, vec![], size);
    assert!(app.docs[0].textures.is_some());
}

#[test]
fn toolbar_switches_remote_images_for_current_message() {
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = App {
        prefs: Prefs::default(),
        ..Default::default()
    };
    app.tab = Tab::Layout;
    let html = b"<img src='https://example.org/cover.jpg'>";
    app.docs[0] = Doc::new("Test".into(), import::parse(html.to_vec(), false).unwrap());
    // Use a cached image so the UI test never makes a network request.
    app.docs[0]
        .remote
        .seed_test_image(&ctx, "https://example.org/cover.jpg");
    for _ in 0..3 {
        frame(&mut app, &ctx, vec![], vec2(1660., 960.));
    }
    let toggle = pos2(1510., 48.);
    click(&mut app, &ctx, toggle);
    assert!(app.docs[0].remote.visible().is_some());
    click(&mut app, &ctx, toggle);
    assert!(app.docs[0].remote.visible().is_none());
}
