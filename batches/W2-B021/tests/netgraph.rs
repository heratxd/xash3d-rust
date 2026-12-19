use w2_b021::*;

#[derive(Default)]
struct Recorder {
    rects: Vec<(WRect, [u8; 4])>,
    texts: Vec<(i32, i32, String, [u8; 4])>,
    events: Vec<String>,
    fonts: Vec<i32>,
}

impl NetGraphDraw for Recorder {
    fn draw_rect(&mut self, rect: &WRect, color: [u8; 4]) {
        self.rects.push((*rect, color));
    }
    fn draw_string(&mut self, x: i32, y: i32, text: &str, color: [u8; 4]) {
        self.texts.push((x, y, text.to_string(), color));
    }
    fn set_font(&mut self, font: i32) {
        self.fonts.push(font);
        self.events.push("font".into());
    }
    fn restore_font(&mut self) {
        self.events.push("restore".into());
    }
    fn begin_quads(&mut self) {
        self.events.push("begin".into());
    }
    fn end_quads(&mut self) {
        self.events.push("end".into());
    }
}

fn valid_frame(latency: f64) -> FrameInput {
    FrameInput {
        receivedtime: 0.0,
        latency,
        valid: true,
        graphdata: NetBandwidthGraph::default(),
    }
}

#[test]
fn cvar_defaults_match_cl_initnetgraph() {
    let s = NetGraphSettings::defaults();
    assert_eq!(s.net_graph, 0.0);
    assert_eq!(s.net_graphpos, 1.0);
    assert_eq!(s.net_scale, 5.0);
    assert_eq!(s.net_graphwidth, 192.0);
    assert_eq!(s.net_graphheight, 64.0);
    assert_eq!(s.net_graphsolid, 1.0);
    assert!(s.solid());
    assert_eq!(NET_TIMINGS, 1024);
    assert_eq!(NET_TIMINGS_MASK, 1023);
    assert_eq!(MULTIPLAYER_BACKUP, 128);
    assert_eq!(SINGLEPLAYER_BACKUP, 16);
}

#[test]
fn init_colors_gradient() {
    let g = NetGraph::new();
    // fixed rows untouched
    assert_eq!(&g.colors[..5], &BASE_COLORS[..]);
    // i=0: f=0 -> mincolor[0]
    assert_eq!(g.colors[5], [63, 0, 100, 255]);
    // i=7: f=7/8 of segment 0: 63-55.125=7.875->7, 55.125->55, 235.625->235
    assert_eq!(g.colors[12], [7, 55, 235, 255]);
    // i=8: f=0 -> mincolor[1]
    assert_eq!(g.colors[13], [255, 127, 0, 255]);
    // i=23: f=15/16 of segment 1: 250.3125->250, 7.9375->7, 0
    assert_eq!(g.colors[28], [250, 7, 0, 255]);
    // +1 tail never written, stays zeroed like the C static array
    assert_eq!(g.colors[29], [0, 0, 0, 0]);
    for row in &g.colors[5..29] {
        assert_eq!(row[3], 255);
    }
}

#[test]
fn at_edge_cases() {
    assert!(NetGraph::at_edge(0, 192));
    assert!(NetGraph::at_edge(3, 192));
    assert!(!NetGraph::at_edge(4, 192));
    assert!(!NetGraph::at_edge(187, 192));
    assert!(NetGraph::at_edge(188, 192));
    assert!(NetGraph::at_edge(1000, 192));
}

#[test]
fn scaling_helpers() {
    // ((0.55+0.1)/1.1) * (64-24-2) = 22.45 -> 22
    assert_eq!(latency_to_height(0.55, 64.0), 22);
    assert_eq!(latency_to_height(0.0, 64.0), 3); // 0.1/1.1*38 = 3.45
    assert_eq!(latency_to_height(1.0, 64.0), 38);
    // capped at 1.0 before scaling
    assert_eq!(latency_to_height(2.5, 64.0), 38);
    assert_eq!(percent(1, 8), 12.5);
    assert_eq!(percent(0, 128), 0.0);
    assert_eq!(scaled_height(50, 5.0), 10);
    assert_eq!(scaled_height(51, 5.0), 10); // truncate
    assert_eq!(scaled_height(0, 5.0), 0);
}

#[test]
fn color_for_height_all_branches() {
    let colors = NetGraph::new().colors;
    let p = |latency, choked| PacketLatency { latency, choked };
    assert_eq!(color_for_height(&p(9999, false), &colors), ([255, 0, 0, 255], 0));
    assert_eq!(color_for_height(&p(9998, true), &colors), ([0, 0, 255, 255], 0));
    assert_eq!(color_for_height(&p(9997, false), &colors), ([240, 127, 63, 255], 0));
    assert_eq!(color_for_height(&p(42, true), &colors), ([255, 255, 0, 255], 1));
    assert_eq!(color_for_height(&p(42, false), &colors), ([63, 255, 63, 150], 1));
}

#[test]
fn get_frame_data_stats_and_ring() {
    let backup = 8;
    let mut frames: Vec<FrameInput> = (0..8).map(|_| valid_frame(0.55)).collect();
    // incoming 20: loop i=13..=20, frame idx = i&7
    // i=16 -> idx0 dropped; i=17 -> idx1 invalid; i=18 -> idx2 skipped;
    // i=19 -> idx3 choked (receivedtime -2, valid) with latency 0
    frames[0].receivedtime = -1.0;
    frames[1].valid = false;
    frames[2].receivedtime = -3.0;
    frames[3].receivedtime = -2.0;
    frames[3].latency = 0.0;
    frames[5].graphdata.msgbytes = 400; // i=13

    let mut commands = vec![
        CommandInput {
            frame_lerp: 0.25,
            heldback: false,
            sendsize: 100,
        };
        8
    ];
    for (k, c) in commands.iter_mut().enumerate() {
        c.sendsize = 100 + k as i32;
    }
    commands[2].heldback = true; // outgoing=10 -> i=10 -> idx2

    let mut g = NetGraph::new();
    let r = g.get_frame_data(20, 10, &frames, &commands, backup, 0.0, 64.0);

    // ring slots 13..=20 (NET_TIMINGS idx == i here)
    let lat: Vec<i32> = (13..=20).map(|i| g.packet_latency[i as usize].latency).collect();
    assert_eq!(lat, vec![22, 22, 22, 9999, 9998, 9997, 3, 22]);
    assert!(g.packet_latency[19].choked);
    assert!(!g.packet_latency[20].choked);
    // samples: 4 normal (0.55) + choked valid frame (0.0); dropped/invalid/skipped excluded
    assert_eq!(r.latency_count, 5);
    assert!((r.latency - 2200.0).abs() < 0.01, "{} ", r.latency);
    // loss/choke: 1 of 8 -> 12.5%; EMA 0.5 from 0 -> 6.25
    assert!((g.packet_loss - 6.25).abs() < 1e-6);
    assert!((g.packet_choke - 6.25).abs() < 1e-6);
    assert_eq!(g.maxmsgbytes, 400);
    assert_eq!(g.graph[13].msgbytes, 400);
    // outgoing copy: i=3..=10, cmd idx = i&7, ring idx = i
    assert_eq!(g.cmdinfo[3].size, 103);
    assert!(g.cmdinfo[3].sent);
    assert_eq!(g.cmdinfo[10].size, 102);
    assert!(!g.cmdinfo[10].sent);
    assert_eq!(g.cmdinfo[10].cmd_lerp, 0.25);

    // second call after nexttime (0.05): peak fades by 50, frames now carry 0 bytes
    for f in frames.iter_mut() {
        f.graphdata.msgbytes = 0;
    }
    let r2 = g.get_frame_data(20, 10, &frames, &commands, backup, 1.0, 64.0);
    assert_eq!(r2.latency_count, 5);
    assert_eq!(g.maxmsgbytes, 350);
    // EMA again: 0.5*6.25 + 0.5*12.5 = 9.375
    assert!((g.packet_loss - 9.375).abs() < 1e-6);
    assert!((g.packet_choke - 9.375).abs() < 1e-6);
}

#[test]
fn get_frame_data_clamps_peak_to_1000() {
    let mut frames = vec![valid_frame(0.1); 8];
    frames[0].graphdata.msgbytes = 1500;
    let commands = vec![CommandInput::default(); 8];
    let mut g = NetGraph::new();
    g.maxmsgbytes = 2000;
    // now=10 >= nexttime=0 -> fades to 1950, loop sees 1500 (no raise), clamp to 1000
    g.get_frame_data(7, 7, &frames, &commands, 8, 10.0, 64.0);
    assert_eq!(g.maxmsgbytes, 1000);
}

#[test]
fn get_frame_data_zero_backup_is_noop() {
    let mut g = NetGraph::new();
    let r = g.get_frame_data(10, 10, &[], &[], 0, 0.0, 64.0);
    assert_eq!(r.latency_count, 0);
    assert_eq!(r.latency, 0.0);
}

#[test]
fn screen_pos_positions_and_clamp() {
    let p = get_screen_pos(800, 600, 1.0, 192.0);
    assert_eq!(p.rect, WRect { left: 0, top: 0, right: 800, bottom: 600 });
    assert_eq!((p.width, p.x, p.y), (192, 603, 571)); // 800-5-192, 600-24-5

    let p = get_screen_pos(800, 600, 2.0, 192.0);
    assert_eq!(p.x, (800 - 10 - 192) >> 1); // 299

    let p = get_screen_pos(800, 600, 0.0, 192.0);
    assert_eq!(p.x, 5);
    let p = get_screen_pos(800, 600, 99.0, 192.0); // default branch
    assert_eq!(p.x, 5);

    // width clamped to NET_TIMINGS (on a wide enough screen)
    let p = get_screen_pos(2000, 600, 1.0, 5000.0);
    assert_eq!(p.width, 1024);
    // ...but on an 800px screen the narrow-screen rule then shrinks it
    let p = get_screen_pos(800, 600, 1.0, 5000.0);
    assert_eq!(p.width, 790);
    // too narrow screen: w = width - 10
    let p = get_screen_pos(100, 600, 1.0, 192.0);
    assert_eq!(p.width, 90);
}

#[test]
fn draw_data_segment_solid_and_nonsolid() {
    let mut rec = Recorder::default();
    let mut fill = WRect { left: 7, top: 100, right: 1, bottom: 1 };
    assert!(draw_data_segment(&mut rec, &mut fill, 50, [1, 2, 3, 4], 5.0, true));
    assert_eq!(fill.top, 90);
    assert_eq!(fill.bottom, 10);
    assert_eq!(rec.rects, vec![(fill, [1, 2, 3, 4])]);

    // non-solid: bottom collapses to 1, top still advances by full h
    assert!(draw_data_segment(&mut rec, &mut fill, 25, [5, 6, 7, 8], 5.0, false));
    assert_eq!((fill.top, fill.bottom), (85, 1));

    // top <= 1 after stacking: not drawn, returns false
    let mut fill2 = WRect { left: 0, top: 5, right: 1, bottom: 1 };
    assert!(!draw_data_segment(&mut rec, &mut fill2, 100, [9, 9, 9, 9], 5.0, true));
    assert_eq!(fill2.top, -15);
    assert_eq!(rec.rects.len(), 2);
}

#[test]
fn draw_times_solid_columns() {
    let mut g = NetGraph::new();
    g.cmdinfo[20] = CmdInfo { cmd_lerp: 1.5, size: 10, sent: true };
    g.cmdinfo[19] = CmdInfo { cmd_lerp: 0.75, size: 10, sent: false };
    let rect = WRect { left: 0, top: 0, right: 800, bottom: 100 };
    let mut rec = Recorder::default();
    g.draw_times(&mut rec, rect, 10, 2, 20, true);

    // a=0: h=(1.5/3)*24=12 >= 8 -> h=4 loop, tops 88,87,86,85 colors[13..17]
    //      extrap tick at 88 (a<=3), send tick at 96
    // a=1: h=(0.75/3)*24=6 < 8 -> oldh=6, 2 rects tops 90,89 colors[11,12]
    //      extrap tick at 88, hold tick at 96
    // a=0: 4 loop + extrap tick + send tick = 6; a=1: 2 loop + tick + hold = 4
    assert_eq!(rec.rects.len(), 10, "{:?}", rec.rects);
    let expect: [(i32, i32, [u8; 4]); 10] = [
        (11, 88, g.colors[13]),
        (11, 87, g.colors[14]),
        (11, 86, g.colors[15]),
        (11, 85, g.colors[16]),
        (11, 88, EXTRAP_BASE_COLOR),
        (11, 96, SEND_COLOR),
        (10, 90, g.colors[11]),
        (10, 89, g.colors[12]),
        (10, 88, EXTRAP_BASE_COLOR),
        (10, 96, HOLD_COLOR),
    ];
    for (i, (left, top, color)) in expect.iter().enumerate() {
        let (r, c) = rec.rects[i];
        assert_eq!((r.left, r.top, c), (*left, *top, *color), "rect {i}");
        assert_eq!((r.right, r.bottom), (1, 1));
    }
}

#[test]
fn draw_times_nonsolid_only_top_of_extrap() {
    let mut g = NetGraph::new();
    g.cmdinfo[20] = CmdInfo { cmd_lerp: 1.5, size: 1, sent: true };
    let rect = WRect { left: 0, top: 0, right: 800, bottom: 100 };
    let mut rec = Recorder::default();
    g.draw_times(&mut rec, rect, 10, 1, 20, false);
    // h=12-8=4; !solid: top = 96-8-(4-1)=85, start=3 -> one rect colors[16] at 85
    assert_eq!(rec.rects.len(), 3);
    assert_eq!(rec.rects[0], (WRect { left: 10, top: 85, right: 1, bottom: 1 }, g.colors[16]));
    assert_eq!(rec.rects[1].1, EXTRAP_BASE_COLOR);
    assert_eq!(rec.rects[2].1, SEND_COLOR);
}

#[test]
fn draw_hatches_major_only_reachable() {
    let mut g = NetGraph::new();
    g.maxmsgbytes = 120;
    let mut rec = Recorder::default();
    // scale 5 -> ystep 2; hatch top=4: scaled 0 (major), then top=2 scaled 10
    // (not %50, ystep !>5 -> nothing), then top=0 exits.
    g.draw_hatches(&mut rec, 10, 135, 5.0);
    assert_eq!(rec.rects.len(), 1);
    assert_eq!(
        rec.rects[0],
        (WRect { left: 10, top: 4, right: 135, bottom: 1 }, [0, 200, 0, 255])
    );
}

#[test]
fn draw_data_usage_ping_columns_netgraph1() {
    let mut g = NetGraph::new();
    g.packet_latency[20] = PacketLatency { latency: 9999, choked: false }; // dropped
    g.packet_latency[19] = PacketLatency { latency: 10, choked: false };
    g.packet_latency[18] = PacketLatency { latency: 20, choked: false };
    let settings = NetGraphSettings { net_graph: 1.0, ..Default::default() };
    let mut rec = Recorder::default();
    g.draw_data_usage(&mut rec, 10, 200, 3, 20, &settings);

    // net_graph<2: ping rect + green edge tick per column, no segments/hatches
    assert_eq!(rec.rects.len(), 6, "{:?}", rec.rects);
    // a=0 dropped: ping=0 -> h=lastvalidh=0, bottom=0<=3 single red draw at top=200
    assert_eq!(rec.rects[0], (WRect { left: 12, top: 200, right: 1, bottom: 0 }, BASE_COLORS[0]));
    assert_eq!(rec.rects[1], (WRect { left: 12, top: 200, right: 1, bottom: 1 }, [0, 255, 0, 160]));
    // a=1: h=10, colors[4]
    assert_eq!(rec.rects[2], (WRect { left: 11, top: 190, right: 1, bottom: 1 }, BASE_COLORS[4]));
    // a=2: h=20
    assert_eq!(rec.rects[4], (WRect { left: 10, top: 180, right: 1, bottom: 1 }, BASE_COLORS[4]));
}

#[test]
fn draw_data_usage_segments_netgraph2() {
    let mut g = NetGraph::new();
    g.packet_latency[30] = PacketLatency { latency: 5, choked: false };
    g.graph[30] = NetBandwidthGraph {
        client: 10,
        players: 10,
        entities: 10,
        tentities: 10,
        sound: 10,
        event: 10,
        usr: 10,
        msgbytes: 50,
    };
    let settings = NetGraphSettings { net_graph: 2.0, net_scale: 5.0, ..Default::default() };
    let mut rec = Recorder::default();
    g.draw_data_usage(&mut rec, 10, 200, 1, 30, &settings);

    let seg_colors: Vec<[u8; 4]> = rec.rects.iter().map(|r| r.1).collect();
    // ping, green tick, white tick, 7 stacked segments, msgbytes, hatch
    assert_eq!(rec.rects.len(), 12, "{:?}", rec.rects);
    assert_eq!(seg_colors[0], BASE_COLORS[4]);
    assert_eq!(seg_colors[1], [0, 255, 0, 160]);
    assert_eq!(seg_colors[2], [255, 255, 255, 255]);
    assert_eq!(
        &seg_colors[3..10],
        &[
            [255, 0, 0, 128],
            [255, 255, 0, 128],
            [255, 0, 255, 128],
            [0, 0, 255, 128],
            [0, 255, 0, 128],
            [0, 255, 255, 128],
            [200, 200, 200, 128],
        ]
    );
    assert_eq!(seg_colors[10], [240, 240, 240, 128]);
    assert_eq!(seg_colors[11], [0, 200, 0, 255]); // hatch major
    // stacking from graph_top-1 = 135-1=134, each 10/5=2px; msgbytes reset 135-2=133, 50/5=10
    let tops: Vec<i32> = rec.rects[3..11].iter().map(|r| r.0.top).collect();
    assert_eq!(tops, vec![132, 130, 128, 126, 124, 122, 120, 123]);
    assert_eq!(rec.rects[3].0.bottom, 2);
    assert_eq!(rec.rects[10].0.bottom, 10);
}

#[test]
fn draw_text_fields_layout() {
    let mut g = NetGraph::new();
    g.cmdinfo[20].size = 44; // outgoing-1
    g.graph[20].msgbytes = 123; // incoming
    let settings = NetGraphSettings { net_graph: 2.0, ..Default::default() };
    let rect = WRect { left: 0, top: 0, right: 800, bottom: 600 };
    let input = TextFieldInput {
        frametime: 0.016,
        updaterate: 20.0,
        cmdrate: 40.0,
        flow_in_kbps: 1.5,
        flow_out_kbps: 2.25,
    };
    let mut rec = Recorder::default();
    // count=2 avg=1000 -> 1000/(2-0.008)=502.0 - 1000/20=452 ms
    g.draw_text_fields(&mut rec, 10, 200, 100, rect, 2, 1000.0, 3, 4, 20, 21, &settings, &input);

    assert_eq!(rec.fonts, vec![0]);
    assert_eq!(rec.events, vec!["font".to_string(), "restore".to_string()]);
    let texts: Vec<(i32, i32, &str)> = rec
        .texts
        .iter()
        .map(|(x, y, t, _)| (*x, *y, t.as_str()))
        .collect();
    assert_eq!(
        texts,
        vec![
            (10, 136, "125.0 fps"),       // y=200-64, framerate 0.008
            (85, 136, "452 ms"),          // x+75
            (10, 151, "in :  123 1.50 k/s"),
            (10, 166, "out:  44 2.25 k/s"),
            (85, 573, "40/s"),            // ptx, pty=600-24-3; net_graph<3
            (85, 136, "20/s"),            // ptx, last_y
        ]
    );
    assert!(rec.texts.iter().all(|t| t.3 == TEXT_COLOR));
    assert!((g.framerate - 0.008).abs() < 1e-7);
}

#[test]
fn draw_text_fields_loss_line_only_above_2_and_lastout_fallback() {
    let mut g = NetGraph::new();
    g.graph[20].msgbytes = 7;
    // cmdinfo[20].size = 0 -> falls back to lastout (0 initially)
    let settings = NetGraphSettings { net_graph: 3.0, ..Default::default() };
    let rect = WRect { left: 0, top: 0, right: 800, bottom: 600 };
    let input = TextFieldInput {
        frametime: 0.016,
        updaterate: 20.0,
        cmdrate: 40.0,
        flow_in_kbps: 0.0,
        flow_out_kbps: 0.0,
    };
    let mut rec = Recorder::default();
    g.draw_text_fields(&mut rec, 10, 200, 100, rect, 0, 999.0, 3, 4, 20, 21, &settings, &input);
    let texts: Vec<&str> = rec.texts.iter().map(|t| t.2.as_str()).collect();
    // count=0 -> avg=0 (no ms); net_graph=3 -> loss line, no cmdrate line
    assert_eq!(
        texts,
        vec![
            "125.0 fps",
            "in :  7 0.00 k/s",
            "out:  0 0.00 k/s",
            "loss: 3 choke: 4", // (3+0.5-0.01) as int = 3
            "20/s",
        ]
    );
}

#[test]
fn draw_net_graph_gating_and_quad_bracket() {
    let frames = vec![valid_frame(0.1); 8];
    let commands = vec![CommandInput::default(); 8];
    let mut settings = NetGraphSettings { net_graph: 1.0, net_scale: 0.0, ..Default::default() };
    let input = DrawNetGraphInput {
        frames: &frames,
        commands: &commands,
        incoming_sequence: 20,
        outgoing_sequence: 20,
        update_backup: 8,
        now: 0.0,
        screen_width: 800,
        screen_height: 600,
        developer: false,
        text: TextFieldInput {
            frametime: 0.016,
            updaterate: 20.0,
            cmdrate: 40.0,
            flow_in_kbps: 0.0,
            flow_out_kbps: 0.0,
        },
    };

    let mut g = NetGraph::new();
    let mut rec = Recorder::default();
    assert!(!g.draw_net_graph(&mut rec, &mut settings, &input)); // developer off
    assert!(rec.rects.is_empty() && rec.events.is_empty());

    let input2 = DrawNetGraphInput { developer: true, ..input };
    assert!(g.draw_net_graph(&mut rec, &mut settings, &input2));
    assert_eq!(settings.net_scale, 0.1); // Cvar_SetFloat("net_scale", 0.1)
    // C order: text fields (font..restore) run before the quad bracket
    assert_eq!(rec.events, vec!["font", "restore", "begin", "end"]);
    assert!(!rec.rects.is_empty());
    assert!(!rec.texts.is_empty());

    // net_graph=0 gates everything
    settings.net_graph = 0.0;
    let mut rec2 = Recorder::default();
    assert!(!g.draw_net_graph(&mut rec2, &mut settings, &input2));
    assert!(rec2.rects.is_empty() && rec2.events.is_empty());
}
