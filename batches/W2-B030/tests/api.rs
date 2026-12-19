//! Интеграционная проверка публичного API так, как видит интегратор.
use w2_b030::*;

#[derive(Default)]
struct Rec {
    keys: Vec<(i32, bool)>,
    cmds: Vec<String>,
}
impl InputSink for Rec {
    fn key_event(&mut self, k: i32, d: bool) {
        self.keys.push((k, d));
    }
    fn execute_string(&mut self, c: &str) {
        self.cmds.push(c.to_string());
    }
}

#[test]
fn public_map_key() {
    // сканкод 71 (HOME на основном блоке), не extended → KP_HOME
    assert_eq!(host_map_key(71 << 16), K_KP_HOME);
    assert_eq!(host_map_key((71 << 16) | (1 << 24)), K_HOME);
    assert_eq!(host_map_key(200 << 16), 0);
}

#[test]
fn public_mouse_edges_and_kbutton() {
    let edges = mouse_button_edges(0b011, 0b010, 8);
    assert_eq!(edges, vec![(K_MOUSE1, true)]);
    let mut b = KButton::new();
    b.key_down(edges[0].0);
    assert!(b.is_down());
    b.key_up(edges[0].0);
    assert!(!b.is_down());
}

#[test]
fn public_joy_append_move() {
    let mut s = InputSystem::new();
    let mut cmd = UserCmd::default();
    let mut rec = Rec::default();
    let out = s.joy_append_move(&mut cmd, 1.0, 0.0, &mut rec);
    assert_eq!(out.commands, vec!["+forward"]);
    assert_eq!(rec.cmds, vec!["+forward".to_string()]);
    assert_eq!(cmd.forwardmove, 400.0);
}

#[test]
fn public_queued_platform_replay() {
    let mut p = QueuedPlatformInput::with_events([
        QueuedPlatformEvent::MouseMotion { dx: 3, dy: 4 },
        QueuedPlatformEvent::MouseButton { index: 0, down: true },
    ]);
    assert_eq!(p.mouse_state(), (3, 4));
    assert_eq!(p.buttons, 1);
    assert_eq!(p.relative_mouse_state(), (3, 4));
    assert_eq!(p.relative_mouse_state(), (0, 0)); // SDL: дельта сброшена
    p.warp_mouse(9, 9);
    assert_eq!(p.mouse_state(), (9, 9));
    assert_eq!(p.wnd_proc(0, WM_MOUSEMOVE, 0, (2) | ((5i64) << 16)), 0);
    assert_eq!(p.mouse_state(), (2, 5));
}

#[test]
fn public_queued_evdev_and_providers() {
    let mut ev = QueuedEvdevPlatform::new();
    let fd = ev.open_device("/dev/input/event0").unwrap();
    ev.push_event(fd, EvdevRawEvent::RelX(7));
    assert_eq!(ev.read_events(fd), vec![EvdevRawEvent::RelX(7)]);
    assert!(ev.read_events(fd).is_empty());

    let mut providers = QueuedMoveProviders::new();
    providers.joy_init();
    providers.push_touch(0.25, 0.0, 1.0, 2.0);
    assert_eq!(providers.touch_get_move(), (0.25, 0.0, 1.0, 2.0));
    assert_eq!(providers.touch_get_move(), (0.0, 0.0, 0.0, 0.0));
}

#[test]
fn public_sdl_platform_no_window_is_safe() {
    let mut p = Sdl2PlatformInput::new();
    assert_eq!(p.window_ptr(), 0);
    p.warp_mouse(1, 2); // guard: без окна no-op
    p.set_window_grab(true);
    let mut null = UnsupportedPlatform;
    assert_eq!(null.mouse_state(), (0, 0));
}

#[test]
fn public_sensitivity_and_filter() {
    let cfg = MouseConfig::default();
    let (pitch, yaw) = mouse_look_delta(10.0, 10.0, &cfg, sensitivity_factor(90.0));
    assert!((pitch - 0.22).abs() < 1e-6);
    assert!((yaw + 0.22).abs() < 1e-6);
    let mut s = InputSystem::new();
    s.cfg.look_filter = true;
    let (p, _) = s.apply_look_filter(10.0, 0.0);
    assert_eq!(p, 5.0);
    assert_eq!(s.last_pitch, 5.0);
}
