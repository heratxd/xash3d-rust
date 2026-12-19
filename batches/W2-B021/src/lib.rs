//! Port of `xash3d/engine/client/cl_netgraph.c` (671 lines): network
//! statistics graph data/logic.
//!
//! Pure data and math (packet-latency / command-info / bandwidth ring
//! buffers sized `NET_TIMINGS`, loss/choke/framerate averaging, latency
//! scaling, lerp-height colors, hatch/segment scaling, screen placement)
//! is ported faithfully. Engine/OpenGL effects go through the local
//! [`NetGraphDraw`] trait (`draw_rect` / `draw_string` / font / quad
//! bracketing); the C `GL_SetRenderMode`/`pgl*` texture toggles in
//! `SCR_DrawNetGraph` are the trait's default no-op hooks — see
//! `SUMMARY.md`.

/// `BIT(10)`: ring-buffer size for packet/cmd/graph samples.
pub const NET_TIMINGS: usize = 1 << 10;
/// `NET_TIMINGS - 1`
pub const NET_TIMINGS_MASK: i32 = NET_TIMINGS as i32 - 1;
pub const LATENCY_AVG_FRAC: f32 = 0.5;
pub const FRAMERATE_AVG_FRAC: f32 = 0.5;
pub const PACKETLOSS_AVG_FRAC: f32 = 0.5;
pub const PACKETCHOKE_AVG_FRAC: f32 = 0.5;
/// Height (px) of the lerp/extrapolation strip.
pub const NETGRAPH_LERP_HEIGHT: i32 = 24;
/// Number of fixed base colors before the generated lerp gradient.
pub const NETGRAPH_NET_COLORS: usize = 5;
/// `colors` array length in C: `NETGRAPH_NET_COLORS + NETGRAPH_LERP_HEIGHT + 1`.
pub const NETCOLORS_LEN: usize = NETGRAPH_NET_COLORS + NETGRAPH_LERP_HEIGHT as usize + 1;
/// Latency samples averaged into the ping readout.
pub const NUM_LATENCY_SAMPLES: i32 = 8;
/// `MULTIPLAYER_BACKUP` (netchan.h): default `CL_UPDATE_BACKUP` (power of 2).
pub const MULTIPLAYER_BACKUP: i32 = 128;
/// `SINGLEPLAYER_BACKUP` (netchan.h).
pub const SINGLEPLAYER_BACKUP: i32 = 16;

/// Sentinel `packet_latency_t.latency` values from `NetGraph_GetFrameData`.
pub const LATENCY_DROPPED: i32 = 9999;
pub const LATENCY_INVALID: i32 = 9998;
pub const LATENCY_SKIPPED: i32 = 9997;

/// `netcolors[0..5]` from the C static initializer (RGBA).
pub const BASE_COLORS: [[u8; 4]; NETGRAPH_NET_COLORS] = [
    [255, 0, 0, 255],    // dropped
    [0, 0, 255, 255],    // invalid
    [240, 127, 63, 255], // skipped
    [255, 255, 0, 255],  // choked
    [63, 255, 63, 150],  // normal ping
];
pub const SEND_COLOR: [u8; 4] = [88, 29, 130, 255];
pub const HOLD_COLOR: [u8; 4] = [255, 0, 0, 200];
pub const EXTRAP_BASE_COLOR: [u8; 4] = [255, 255, 255, 255];
/// `{ 0.9*255, 0.9*255, 0.7*255, 255 }` truncated like the C `byte` cast.
pub const TEXT_COLOR: [u8; 4] = [
    (0.9 * 255.0) as u8,
    (0.9 * 255.0) as u8,
    (0.7 * 255.0) as u8,
    255,
];

/// `wrect_t`: note C semantics — `right`/`bottom` are width/height
/// extents from `left`/`top`, not absolute coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// `struct packet_latency_t`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PacketLatency {
    pub latency: i32,
    pub choked: bool,
}

/// `struct cmdinfo_t`
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CmdInfo {
    pub cmd_lerp: f32,
    pub size: i32,
    pub sent: bool,
}

/// `netbandwidthgraph_t` (client.h)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NetBandwidthGraph {
    pub client: u16,
    pub players: u16,
    pub entities: u16, // entities bytes, except for players
    pub tentities: u16,
    pub sound: u16,
    pub event: u16,
    pub usr: u16,
    pub msgbytes: u16,
}

/// View of one `frame_t` slot used by `NetGraph_GetFrameData`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FrameInput {
    pub receivedtime: f64,
    pub latency: f64,
    pub valid: bool,
    pub graphdata: NetBandwidthGraph,
}

/// View of one `runcmd_t` slot (`cl.commands`) used by `NetGraph_GetFrameData`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CommandInput {
    pub frame_lerp: f32,
    pub heldback: bool,
    pub sendsize: i32,
}

/// Convars registered by `CL_InitNetgraph` (values are the C defaults).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NetGraphSettings {
    pub net_graph: f32,
    pub net_graphpos: f32,
    pub net_graphwidth: f32,
    pub net_graphheight: f32,
    pub net_graphsolid: f32,
    pub net_scale: f32,
}

impl NetGraphSettings {
    /// `Cvar_Get` defaults: net_graph=0, net_graphpos=1, net_scale=5,
    /// net_graphwidth=192, net_graphheight=64, net_graphsolid=1.
    pub fn defaults() -> Self {
        Self {
            net_graph: 0.0,
            net_graphpos: 1.0,
            net_graphwidth: 192.0,
            net_graphheight: 64.0,
            net_graphsolid: 1.0,
            net_scale: 5.0,
        }
    }

    pub fn solid(&self) -> bool {
        self.net_graphsolid != 0.0
    }
}

impl Default for NetGraphSettings {
    fn default() -> Self {
        Self::defaults()
    }
}

/// Drawing backend replacing `pgl*` quads and `Con_DrawString`.
/// The GL state toggles around the quads in `SCR_DrawNetGraph`
/// (`GL_SetRenderMode`, texture enable/disable, white reset) map to the
/// default no-op hooks; a real engine binding overrides them.
pub trait NetGraphDraw {
    /// `NetGraph_DrawRect`: one colored quad.
    fn draw_rect(&mut self, rect: &WRect, color: [u8; 4]);
    /// `Con_DrawString`.
    fn draw_string(&mut self, x: i32, y: i32, text: &str, color: [u8; 4]);

    /// `Con_SetFont(0)`.
    fn set_font(&mut self, _font: i32) {}
    /// `Con_RestoreFont()`.
    fn restore_font(&mut self) {}
    /// `pglBegin(GL_QUADS)` bracket.
    fn begin_quads(&mut self) {}
    /// `pglEnd()` bracket.
    fn end_quads(&mut self) {}
}

/// Result of `NetGraph_GetFrameData` (`*latency`, `*latency_count` outs).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FrameDataResult {
    pub latency: f32,
    pub latency_count: i32,
}

/// Inputs for `NetGraph_DrawTextFields` that come from `host`/`cls` in C.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TextFieldInput {
    pub frametime: f32,
    pub updaterate: f32,
    pub cmdrate: f32,
    /// `cls.netchan.flow[FLOW_INCOMING].avgkbytespersec`
    pub flow_in_kbps: f32,
    /// `cls.netchan.flow[FLOW_OUTGOING].avgkbytespersec`
    pub flow_out_kbps: f32,
}

/// Inputs for the `SCR_DrawNetGraph` orchestration.
#[derive(Debug, Clone, Copy)]
pub struct DrawNetGraphInput<'a> {
    pub frames: &'a [FrameInput],
    pub commands: &'a [CommandInput],
    pub incoming_sequence: i32,
    pub outgoing_sequence: i32,
    /// `CL_UPDATE_BACKUP`: power of two, `frames`/`commands` length.
    pub update_backup: i32,
    /// `Sys_DoubleTime()` result.
    pub now: f64,
    pub screen_width: i32,
    pub screen_height: i32,
    /// `host.developer`
    pub developer: bool,
    pub text: TextFieldInput,
}

/// `NetGraph_GetScreenPos` result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenPos {
    pub rect: WRect,
    pub width: i32,
    pub x: i32,
    pub y: i32,
}

/// All static state of `cl_netgraph.c`.
#[derive(Debug, Clone)]
pub struct NetGraph {
    pub packet_latency: [PacketLatency; NET_TIMINGS],
    pub cmdinfo: [CmdInfo; NET_TIMINGS],
    pub graph: [NetBandwidthGraph; NET_TIMINGS],
    pub colors: [[u8; 4]; NETCOLORS_LEN],
    pub packet_loss: f32,
    pub packet_choke: f32,
    pub framerate: f32,
    pub maxmsgbytes: i32,
    /// `static double nexttime` inside `NetGraph_GetFrameData`.
    nexttime: f64,
    /// `static int lastout` inside `NetGraph_DrawTextFields`.
    lastout: i32,
}

impl Default for NetGraph {
    fn default() -> Self {
        Self::new()
    }
}

impl NetGraph {
    /// Zeroed state + `NetGraph_InitColors()` (as in `CL_InitNetgraph`,
    /// which also zeroes `packet_loss`/`packet_choke`).
    pub fn new() -> Self {
        let mut g = Self {
            packet_latency: [PacketLatency::default(); NET_TIMINGS],
            cmdinfo: [CmdInfo::default(); NET_TIMINGS],
            graph: [NetBandwidthGraph::default(); NET_TIMINGS],
            colors: [[0; 4]; NETCOLORS_LEN],
            packet_loss: 0.0,
            packet_choke: 0.0,
            framerate: 0.0,
            maxmsgbytes: 0,
            nexttime: 0.0,
            lastout: 0,
        };
        g.colors[..NETGRAPH_NET_COLORS].copy_from_slice(&BASE_COLORS);
        g.init_colors();
        g
    }

    /// `CL_InitNetgraph` convar registration (as data) + color init.
    pub fn init(settings: &mut NetGraphSettings) {
        *settings = NetGraphSettings::defaults();
    }

    /// Color-table lookup tolerating the out-of-range indices the C code
    /// would read out of bounds for extreme `cmd_lerp` values (returns
    /// zeroed `[0,0,0,0]`, the static tail of `netcolors`).
    pub fn color(&self, idx: i32) -> [u8; 4] {
        if idx >= 0 && (idx as usize) < self.colors.len() {
            self.colors[idx as usize]
        } else {
            [0, 0, 0, 0]
        }
    }

    /// `NetGraph_AtEdge`
    pub fn at_edge(x: i32, width: i32) -> bool {
        if x > 3 {
            x >= width - 4
        } else {
            true
        }
    }

    /// `NetGraph_InitColors`: generated gradient rows
    /// `colors[NETGRAPH_NET_COLORS .. +NETGRAPH_LERP_HEIGHT]`.
    /// Row 29 (the `+1` tail) is never written and stays zeroed, as in C.
    pub fn init_colors(&mut self) {
        let mincolor = [[63i32, 0, 100], [255, 127, 0]];
        let maxcolor = [[0i32, 63, 255], [250, 0, 0]];
        let mut dc = [[0f32; 3]; 2];
        for i in 0..3 {
            dc[0][i] = (maxcolor[0][i] - mincolor[0][i]) as f32;
            dc[1][i] = (maxcolor[1][i] - mincolor[1][i]) as f32;
        }
        let hfrac = NETGRAPH_LERP_HEIGHT / 3;
        for i in 0..NETGRAPH_LERP_HEIGHT {
            let (seg, f) = if i < hfrac {
                (0usize, i as f32 / hfrac as f32)
            } else {
                (
                    1usize,
                    (i - hfrac) as f32 / (NETGRAPH_LERP_HEIGHT - hfrac) as f32,
                )
            };
            let row = NETGRAPH_NET_COLORS + i as usize;
            for c in 0..3 {
                // VectorMA(mincolor[seg], f, dc[seg], ...) truncated to byte.
                self.colors[row][c] = (mincolor[seg][c] as f32 + f * dc[seg][c]) as u8;
            }
            self.colors[row][3] = 255;
        }
    }

    /// `packet_loss = frac*packet_loss + (1-frac)*loss_percent(count, backup)`
    fn update_percent(current: f32, count: i32, backup: i32, frac: f32) -> f32 {
        let percent = 100.0 * count as f32 / backup as f32;
        frac * current + (1.0 - frac) * percent
    }

    /// `NetGraph_GetFrameData`.
    ///
    /// `frames`/`commands` are indexed by `i & CL_UPDATE_MASK` (mask =
    /// `update_backup - 1`, so `update_backup` must be the power-of-two
    /// slice length: 16 singleplayer / 128 multiplayer), results land in
    /// the `i & NET_TIMINGS_MASK` ring slots. `update_backup <= 0`
    /// returns zeros (the C loop/division would be undefined there).
    pub fn get_frame_data(
        &mut self,
        incoming_sequence: i32,
        outgoing_sequence: i32,
        frames: &[FrameInput],
        commands: &[CommandInput],
        update_backup: i32,
        now: f64,
        graph_height: f32,
    ) -> FrameDataResult {
        let mut result = FrameDataResult::default();
        if update_backup <= 0 {
            return result;
        }
        let mask = update_backup - 1;
        let mut choke_count = 0i32;
        let mut loss_count = 0i32;

        // soft fading of net peak usage
        if now >= self.nexttime {
            // C: maxmsgbytes = max(0, maxmsgbytes - 50)
            self.maxmsgbytes = self.maxmsgbytes.saturating_sub(50).max(0);
            self.nexttime = now + 0.05;
        }

        for i in (incoming_sequence - update_backup + 1)..=incoming_sequence {
            let f = &frames[(i & mask) as usize];
            let pidx = (i & NET_TIMINGS_MASK) as usize;
            let p = &mut self.packet_latency[pidx];

            p.choked = f.receivedtime == -2.0;
            if p.choked {
                choke_count += 1;
            }

            if !f.valid {
                p.latency = LATENCY_INVALID; // broken delta
            } else if f.receivedtime == -1.0 {
                p.latency = LATENCY_DROPPED; // dropped
                loss_count += 1;
            } else if f.receivedtime == -3.0 {
                p.latency = LATENCY_SKIPPED; // skipped
            } else {
                p.latency = latency_to_height(f.latency as f32, graph_height);
                if i > incoming_sequence - NUM_LATENCY_SAMPLES {
                    result.latency += 1000.0 * f.latency as f32;
                    result.latency_count += 1;
                }
            }

            let g = f.graphdata;
            self.graph[pidx] = g;
            if g.msgbytes as i32 > self.maxmsgbytes {
                self.maxmsgbytes = g.msgbytes as i32;
            }
        }

        if self.maxmsgbytes > 1000 {
            self.maxmsgbytes = 1000;
        }

        for i in (outgoing_sequence - update_backup + 1)..=outgoing_sequence {
            let c = &commands[(i & mask) as usize];
            let slot = &mut self.cmdinfo[(i & NET_TIMINGS_MASK) as usize];
            slot.cmd_lerp = c.frame_lerp;
            slot.sent = !c.heldback;
            slot.size = c.sendsize;
        }

        self.packet_loss =
            Self::update_percent(self.packet_loss, loss_count, update_backup, PACKETLOSS_AVG_FRAC);
        self.packet_choke = Self::update_percent(
            self.packet_choke,
            choke_count,
            update_backup,
            PACKETCHOKE_AVG_FRAC,
        );
        result
    }

    /// `NetGraph_DrawTimes`
    pub fn draw_times(
        &self,
        drawer: &mut dyn NetGraphDraw,
        rect: WRect,
        x: i32,
        w: i32,
        outgoing_sequence: i32,
        solid: bool,
    ) {
        let extrap_point = NETGRAPH_LERP_HEIGHT / 3;
        for a in 0..w {
            let idx = ((outgoing_sequence - a) & NET_TIMINGS_MASK) as usize;
            let mut h = ((self.cmdinfo[idx].cmd_lerp / 3.0) * NETGRAPH_LERP_HEIGHT as f32) as i32;

            let mut fill = WRect {
                left: x + w - a - 1,
                top: rect.top + rect.bottom - 4,
                right: 1,
                bottom: 1,
            };

            if h >= extrap_point {
                let mut start = 0;
                h -= extrap_point;
                fill.top -= extrap_point;
                if !solid {
                    fill.top -= h - 1;
                    start = h - 1;
                }
                let mut j = start;
                while j < h {
                    let c = self.color(NETGRAPH_NET_COLORS as i32 + j + extrap_point);
                    drawer.draw_rect(&fill, c);
                    fill.top -= 1;
                    j += 1;
                }
            } else {
                let oldh = h;
                fill.top -= h;
                let mut hh = extrap_point - h;
                if !solid {
                    hh = 1;
                }
                let mut j = 0;
                while j < hh {
                    let c = self.color(NETGRAPH_NET_COLORS as i32 + j + oldh);
                    drawer.draw_rect(&fill, c);
                    fill.top -= 1;
                    j += 1;
                }
            }

            fill.top = rect.top + rect.bottom - 4 - extrap_point;
            if Self::at_edge(a, w) {
                drawer.draw_rect(&fill, EXTRAP_BASE_COLOR);
            }

            fill.top = rect.top + rect.bottom - 4;
            if self.cmdinfo[idx].sent {
                drawer.draw_rect(&fill, SEND_COLOR);
            } else {
                drawer.draw_rect(&fill, HOLD_COLOR);
            }
        }
    }

    /// `NetGraph_DrawHatches` rect/color AND loop logic; drawing goes to
    /// `drawer`. A non-positive/non-finite `scale` is a C-UB case
    /// (`SCR_DrawNetGraph` resets it to 0.1 first); like that reset,
    /// fall back to 0.1 here instead of dividing by zero.
    pub fn draw_hatches(&self, drawer: &mut dyn NetGraphDraw, x: i32, y: i32, scale: f32) {
        const COLOR_MINOR: [u8; 4] = [0, 63, 63, 200];
        const COLOR_MAJOR: [u8; 4] = [0, 200, 0, 255];
        let scale = if scale > 0.0 && scale.is_finite() {
            scale
        } else {
            0.1
        };
        let mut ystep = (10.0f32 / scale) as i32;
        ystep = ystep.max(1);

        // C: wrect_t hatch = { x, 4, y, 1 }
        let mut hatch = WRect {
            left: x,
            top: 4,
            right: y,
            bottom: 1,
        };
        let starty = hatch.top;
        while hatch.top > 0
            && ((starty - hatch.top) as f32 * scale) < (self.maxmsgbytes + 50) as f32
        {
            let scaled = ((starty - hatch.top) as f32 * scale) as i32;
            if scaled % 50 == 0 {
                drawer.draw_rect(&hatch, COLOR_MAJOR);
            } else if ystep > 5 {
                drawer.draw_rect(&hatch, COLOR_MINOR);
            }
            hatch.top -= ystep;
        }
    }

    /// `NetGraph_DrawDataUsage`
    pub fn draw_data_usage(
        &self,
        drawer: &mut dyn NetGraphDraw,
        x: i32,
        y: i32,
        w: i32,
        incoming_sequence: i32,
        settings: &NetGraphSettings,
    ) {
        let pingheight =
            (settings.net_graphheight - NETGRAPH_LERP_HEIGHT as f32 - 2.0) as i32;
        let graph_top = (y as f32 - settings.net_graphheight - 1.0) as i32;
        let mut lastvalidh = 0i32;

        for a in 0..w {
            let idx = ((incoming_sequence - a) & NET_TIMINGS_MASK) as usize;
            let packet = self.packet_latency[idx];
            let mut h = packet.latency;
            let (mut color, ping) = color_for_height(&packet, &self.colors);

            if ping == 0 {
                h = lastvalidh;
            } else {
                lastvalidh = h;
            }
            if h > pingheight {
                h = pingheight;
            }

            let mut fill = WRect {
                left: x + w - a - 1,
                top: y - h,
                right: 1,
                bottom: if ping != 0 { 1 } else { h },
            };

            if ping == 0 {
                if fill.bottom > 3 {
                    fill.bottom = 2;
                    drawer.draw_rect(&fill, color);
                    fill.top += fill.bottom - 2; // C quirk: adds 0, redraws same rect
                    drawer.draw_rect(&fill, color);
                } else {
                    drawer.draw_rect(&fill, color);
                }
            } else {
                drawer.draw_rect(&fill, color);
            }

            fill.top = y;
            fill.bottom = 1;
            color = [0, 255, 0, 160];
            if Self::at_edge(a, w) {
                drawer.draw_rect(&fill, color);
            }

            if settings.net_graph < 2.0 {
                continue;
            }

            color = [255, 255, 255, 255];
            fill.top = graph_top;
            fill.bottom = 1;
            if Self::at_edge(a, w) {
                drawer.draw_rect(&fill, color);
            }

            fill.top -= 1;

            if packet.latency > 9995 {
                continue; // skip invalid
            }

            let g = self.graph[idx];
            if !draw_data_segment(drawer, &mut fill, g.client as i32, [255, 0, 0, 128], settings.net_scale, settings.solid()) {
                continue;
            }
            if !draw_data_segment(drawer, &mut fill, g.players as i32, [255, 255, 0, 128], settings.net_scale, settings.solid()) {
                continue;
            }
            if !draw_data_segment(drawer, &mut fill, g.entities as i32, [255, 0, 255, 128], settings.net_scale, settings.solid()) {
                continue;
            }
            if !draw_data_segment(drawer, &mut fill, g.tentities as i32, [0, 0, 255, 128], settings.net_scale, settings.solid()) {
                continue;
            }
            if !draw_data_segment(drawer, &mut fill, g.sound as i32, [0, 255, 0, 128], settings.net_scale, settings.solid()) {
                continue;
            }
            if !draw_data_segment(drawer, &mut fill, g.event as i32, [0, 255, 255, 128], settings.net_scale, settings.solid()) {
                continue;
            }
            if !draw_data_segment(drawer, &mut fill, g.usr as i32, [200, 200, 200, 128], settings.net_scale, settings.solid()) {
                continue;
            }
            // voicebytes segment is commented out in the C source.

            fill.top = graph_top;
            fill.bottom = 1;
            fill.top -= 2;

            if !draw_data_segment(drawer, &mut fill, g.msgbytes as i32, [240, 240, 240, 128], settings.net_scale, settings.solid()) {
                continue;
            }
        }

        if settings.net_graph >= 2.0 {
            self.draw_hatches(drawer, x, graph_top, settings.net_scale);
        }
    }

    /// `NetGraph_DrawTextFields`. `packet_loss`/`packet_choke` are the
    /// C `int` parameters shadowing the globals.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_text_fields(
        &mut self,
        drawer: &mut dyn NetGraphDraw,
        x: i32,
        y: i32,
        w: i32,
        rect: WRect,
        count: i32,
        mut avg: f32,
        packet_loss: i32,
        packet_choke: i32,
        incoming_sequence: i32,
        outgoing_sequence: i32,
        settings: &NetGraphSettings,
        input: &TextFieldInput,
    ) {
        let ptx = (x + w - NETGRAPH_LERP_HEIGHT - 1).max(1);
        let pty = (rect.top + rect.bottom - NETGRAPH_LERP_HEIGHT - 3).max(1);
        let i = ((outgoing_sequence - 1) & NET_TIMINGS_MASK) as usize;
        let j = (incoming_sequence & NET_TIMINGS_MASK) as usize;
        let last_y = (y as f32 - settings.net_graphheight) as i32;
        let mut y = y;

        if count > 0 {
            avg /= count as f32 - input.frametime * FRAMERATE_AVG_FRAC;
            if input.updaterate > 0.0 {
                avg -= 1000.0 / input.updaterate;
            }
            // can't be below zero
            avg = avg.max(0.0);
        } else {
            avg = 0.0;
        }

        // move rolling average
        self.framerate = FRAMERATE_AVG_FRAC * input.frametime
            + (1.0 - FRAMERATE_AVG_FRAC) * self.framerate;
        drawer.set_font(0);

        if self.framerate > 0.0 {
            y = (y as f32 - settings.net_graphheight) as i32;

            drawer.draw_string(x, y, &format!("{:.1} fps", 1.0 / self.framerate), TEXT_COLOR);

            if avg > 1.0 {
                drawer.draw_string(x + 75, y, &format!("{} ms", avg as i32), TEXT_COLOR);
            }

            y += 15;
            let mut out = self.cmdinfo[i].size;
            if out == 0 {
                out = self.lastout;
            } else {
                self.lastout = out;
            }

            drawer.draw_string(
                x,
                y,
                &format!(
                    "in :  {} {:.2} k/s",
                    self.graph[j].msgbytes, input.flow_in_kbps
                ),
                TEXT_COLOR,
            );
            y += 15;

            drawer.draw_string(
                x,
                y,
                &format!("out:  {} {:.2} k/s", out, input.flow_out_kbps),
                TEXT_COLOR,
            );
            y += 15;

            if settings.net_graph > 2.0 {
                let loss = (packet_loss as f32 + PACKETLOSS_AVG_FRAC - 0.01) as i32;
                let choke = (packet_choke as f32 + PACKETCHOKE_AVG_FRAC - 0.01) as i32;
                drawer.draw_string(x, y, &format!("loss: {} choke: {}", loss, choke), TEXT_COLOR);
            }
        }

        if settings.net_graph < 3.0 {
            drawer.draw_string(ptx, pty, &format!("{}/s", input.cmdrate as i32), TEXT_COLOR);
        }

        drawer.draw_string(ptx, last_y, &format!("{}/s", input.updaterate as i32), TEXT_COLOR);

        drawer.restore_font();
    }

    /// `SCR_DrawNetGraph`. Returns whether anything was drawn.
    /// `settings.net_scale <= 0` is reset to 0.1 (`Cvar_SetFloat`) as in C.
    pub fn draw_net_graph(
        &mut self,
        drawer: &mut dyn NetGraphDraw,
        settings: &mut NetGraphSettings,
        input: &DrawNetGraphInput<'_>,
    ) -> bool {
        if !input.developer || settings.net_graph == 0.0 {
            return false;
        }
        if settings.net_scale <= 0.0 {
            settings.net_scale = 0.1;
        }

        let pos = get_screen_pos(
            input.screen_width,
            input.screen_height,
            settings.net_graphpos,
            settings.net_graphwidth,
        );
        let data = self.get_frame_data(
            input.incoming_sequence,
            input.outgoing_sequence,
            input.frames,
            input.commands,
            input.update_backup,
            input.now,
            settings.net_graphheight,
        );

        self.draw_text_fields(
            drawer,
            pos.x,
            pos.y,
            pos.width,
            pos.rect,
            data.latency_count,
            data.latency,
            self.packet_loss as i32,
            self.packet_choke as i32,
            input.incoming_sequence,
            input.outgoing_sequence,
            settings,
            &input.text,
        );

        if settings.net_graph < 3.0 {
            // C: GL_SetRenderMode(kRenderTransColor), texture off, quads.
            drawer.begin_quads();
            self.draw_data_usage(
                drawer,
                pos.x,
                pos.y,
                pos.width,
                input.incoming_sequence,
                settings,
            );
            self.draw_times(
                drawer,
                pos.rect,
                pos.x,
                pos.width,
                input.outgoing_sequence,
                settings.solid(),
            );
            drawer.end_quads();
            // C: white reset + texture on (default no-op hooks).
        }
        true
    }
}

/// `((min(1.0, latency) + 0.1) / 1.1) * (graphheight - LERP_HEIGHT - 2)`
/// truncated to `int`, from `NetGraph_GetFrameData`.
pub fn latency_to_height(latency: f32, graph_height: f32) -> i32 {
    let frame_latency = latency.min(1.0f32);
    (((frame_latency + 0.1) / 1.1)
        * (graph_height - NETGRAPH_LERP_HEIGHT as f32 - 2.0)) as i32
}

/// `100.0 * count / backup`, the instantaneous loss/choke percent.
pub fn percent(count: i32, backup: i32) -> f32 {
    100.0 * count as f32 / backup as f32
}

/// `(int)(bytes / net_scale)` from `NetGraph_DrawDataSegment`.
pub fn scaled_height(bytes: i32, scale: f32) -> i32 {
    (bytes as f32 / scale) as i32
}

/// `NetGraph_ColorForHeight`: returns `(color, ping)` where `ping` is
/// 0 for dropped/invalid/skipped and 1 otherwise.
pub fn color_for_height(packet: &PacketLatency, colors: &[[u8; 4]; NETCOLORS_LEN]) -> ([u8; 4], i32) {
    match packet.latency {
        LATENCY_DROPPED => (colors[0], 0),
        LATENCY_INVALID => (colors[1], 0),
        LATENCY_SKIPPED => (colors[2], 0),
        _ => {
            if packet.choked {
                (colors[3], 1)
            } else {
                (colors[4], 1)
            }
        }
    }
}

/// `NetGraph_DrawDataSegment`: stacks one segment onto `fill`.
/// Returns 1 if the rect was drawn (`fill->top > 1`), else 0.
/// Non-positive `scale` falls back to 0.1 (C-UB case, see `draw_hatches`).
pub fn draw_data_segment(
    drawer: &mut dyn NetGraphDraw,
    fill: &mut WRect,
    bytes: i32,
    color: [u8; 4],
    scale: f32,
    solid: bool,
) -> bool {
    let scale = if scale > 0.0 && scale.is_finite() { scale } else { 0.1 };
    let h = scaled_height(bytes, scale);
    fill.top -= h;
    fill.bottom = if solid { h } else { 1 };
    if fill.top > 1 {
        drawer.draw_rect(fill, color);
        true
    } else {
        false
    }
}

/// `NetGraph_GetScreenPos` (rect is the full screen: 0,0,w,h).
pub fn get_screen_pos(
    screen_width: i32,
    screen_height: i32,
    graph_pos: f32,
    graph_width: f32,
) -> ScreenPos {
    let rect = WRect {
        left: 0,
        top: 0,
        right: screen_width,
        bottom: screen_height,
    };
    let mut w = (NET_TIMINGS as i32).min(graph_width as i32);
    if rect.right < w + 10 {
        w = rect.right - 10;
    }

    let x = match graph_pos as i32 {
        1 => rect.left + rect.right - 5 - w, // right sided
        2 => (rect.left + (rect.right - 10 - w)) >> 1, // center
        _ => rect.left + 5,                   // left sided
    };
    let y = rect.bottom + rect.top - NETGRAPH_LERP_HEIGHT - 5;
    ScreenPos { rect, width: w, x, y }
}
