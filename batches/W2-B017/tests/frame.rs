//! Тесты порта cl_frame.c: чистая логика (тайминги, фильтры, интерполяция,
//! latched vars, секвенирование парсинга) на моках движковых трейтов.

use std::cell::RefCell;
use std::collections::VecDeque;

use w2_b017::*;

// ---------------------------------------------------------------------------
// Моки
// ---------------------------------------------------------------------------

#[derive(Default)]
struct MockHooks {
    log: RefCell<Vec<String>>,
    lights: RefCell<Vec<LightSpec>>,
    menu: bool,
    game_add: bool,
    r_add: bool,
    viewent: bool,
    random_ret: i32,
    model_handle: Option<ModelInfo>,
    model_type: Option<ModelType>,
    trace_fractions: RefCell<VecDeque<f32>>,
    trace_allsolid: bool,
    ground: Option<GroundPlatform>,
}

impl MockHooks {
    fn new() -> Self {
        MockHooks {
            game_add: true,
            r_add: true,
            random_ret: 215,
            ..Default::default()
        }
    }
    fn push(&self, s: String) {
        self.log.borrow_mut().push(s);
    }
    fn has(&self, needle: &str) -> bool {
        self.log.borrow().iter().any(|l| l.contains(needle))
    }
    fn idx(&self, needle: &str) -> Option<usize> {
        self.log.borrow().iter().position(|l| l.contains(needle))
    }
    fn count(&self, needle: &str) -> usize {
        self.log.borrow().iter().filter(|l| l.contains(needle)).count()
    }
}

impl FrameHooks for MockHooks {
    fn mod_handle(&self, modelindex: i32) -> Option<ModelInfo> {
        self.push(format!("mod_handle:{modelindex}"));
        self.model_handle.clone()
    }
    fn mod_for_name(&self, name: &str, precache: bool) -> Option<ModelInfo> {
        self.push(format!("mod_for_name:{name}:{precache}"));
        Some(ModelInfo {
            ty: ModelType::Studio,
            name: name.to_string(),
            ..Default::default()
        })
    }
    fn mod_get_type(&self, _modelindex: i32) -> ModelType {
        self.model_type.unwrap_or(ModelType::Bad)
    }
    fn is_in_menu(&self) -> bool {
        self.menu
    }
    fn is_viewent(&self, _ent: &ClientEntity) -> bool {
        self.viewent
    }
    fn game_add_entity(&self, entity_type: i32, ent: &ClientEntity, _model_name: &str) -> bool {
        self.push(format!("game_add:{entity_type}:{}", ent.index));
        self.game_add
    }
    fn r_add_entity(&self, entity_type: i32, ent: &ClientEntity) -> bool {
        self.push(format!("r_add:{entity_type}:{}", ent.index));
        self.r_add
    }
    fn add_custom_beam(&self, ent: &ClientEntity) {
        self.push(format!("beam:{}", ent.index));
    }
    fn entity_particles(&self, ent: &ClientEntity) {
        self.push(format!("particles:{}", ent.index));
    }
    fn spawn_light(&self, spec: &LightSpec) {
        self.push(format!("light:r={}:die={}:e={}", spec.radius, spec.die, spec.elight as i32));
        self.lights.borrow_mut().push(*spec);
    }
    fn rocket_flare(&self, origin: Vec3) {
        self.push(format!("flare:{origin:?}"));
    }
    fn update_flashlight(&self, ent: &ClientEntity) {
        self.push(format!("flashlight:{}", ent.index));
    }
    fn rocket_trail(&self, _from: Vec3, _to: Vec3, trail_type: i32) {
        self.push(format!("trail:{trail_type}"));
    }
    fn random_long(&self, _min: i32, _max: i32) -> i32 {
        self.random_ret
    }
    fn kill_dead_beams(&self, ent_index: i32) {
        self.push(format!("kill_beams:{ent_index}"));
    }
    fn trace_line(&self, _top: Vec3, _bottom: Vec3, _flags: i32) -> TraceResult {
        self.push("trace_line".to_string());
        TraceResult {
            allsolid: self.trace_allsolid,
            fraction: self.trace_fractions.borrow_mut().pop_front().unwrap_or(0.5),
        }
    }
    fn trace_ground_for_slerp(&self, _ent: &ClientEntity) -> Option<GroundPlatform> {
        self.push("trace_ground".to_string());
        self.ground
    }
    fn msg_dev(&self, level: DevLevel, msg: &str) {
        self.push(format!("msgdev:{level:?}:{msg}"));
    }
    fn con_nprintf(&self, _line: i32, msg: &str) {
        self.push(format!("con:{msg}"));
    }
    fn write_demo_jump_time(&self) {
        self.push("demo_jump".to_string());
    }
    fn txfer_local_overrides(&self, ent: &mut ClientEntity, _client: &mut ClientData) {
        self.push(format!("txfer:{}", ent.index));
    }
    fn process_player_state(&self, _ps: &mut EntityState, ent: &mut ClientEntity) {
        self.push(format!("process_player:{}", ent.index));
    }
    fn make_level_shot(&self) {
        self.push("level_shot".to_string());
    }
    fn set_cvar_float(&self, name: &str, value: f32) {
        self.push(format!("cvar:{name}={value}"));
    }
    fn netchan_report_flow(&self) {
        self.push("report_flow".to_string());
    }
    fn end_loading_plaque(&self) {
        self.push("end_loading".to_string());
    }
    fn check_prediction_error(&self) {
        self.push("check_pred_error".to_string());
    }
    fn cam_think(&self) {
        self.push("cam_think".to_string());
    }
    fn create_entities(&self) {
        self.push("create_entities".to_string());
    }
    fn fire_events(&self) {
        self.push("fire_events".to_string());
    }
    fn add_temp_ents(&self) {
        self.push("add_temp_ents".to_string());
    }
    fn test_lights(&self) {
        self.push("test_lights".to_string());
    }
    fn in_accumulate(&self) {
        self.push("in_accumulate".to_string());
    }
    fn s_extra_update(&self) {
        self.push("s_extra".to_string());
    }
}

struct MockSource {
    words: VecDeque<i32>,
    bytes: VecDeque<i32>,
    deltas: VecDeque<(bool, EntityState)>,
    overflow: bool,
    counter: usize,
    delta_calls: Vec<(i32, bool)>,
}

impl MockSource {
    fn new(words: &[i32]) -> Self {
        MockSource {
            words: words.iter().copied().collect(),
            bytes: VecDeque::new(),
            deltas: VecDeque::new(),
            overflow: false,
            counter: 0,
            delta_calls: Vec::new(),
        }
    }
}

impl PacketSource for MockSource {
    fn read_word(&mut self) -> i32 {
        self.counter += 1;
        self.words.pop_front().unwrap_or(0)
    }
    fn read_byte(&mut self) -> i32 {
        self.counter += 1;
        self.bytes.pop_front().unwrap_or(0)
    }
    fn check_overflow(&self) -> bool {
        self.overflow
    }
    fn bytes_read(&self) -> usize {
        self.counter
    }
    fn read_delta_entity(
        &mut self,
        _old: Option<&EntityState>,
        newnum: i32,
        is_player: bool,
        _mtime: f32,
    ) -> (bool, EntityState) {
        self.counter += 1;
        self.delta_calls.push((newnum, is_player));
        self.deltas
            .pop_front()
            .unwrap_or((true, EntityState { number: newnum, ..Default::default() }))
    }
}

// ---------------------------------------------------------------------------
// Хелперы
// ---------------------------------------------------------------------------

fn approx(a: f32, b: f32) {
    assert!((a - b).abs() < 1e-3, "{a} != {b}");
}

fn studio(flags: u32) -> ModelInfo {
    ModelInfo {
        ty: ModelType::Studio,
        name: "models/test.mdl".to_string(),
        flags,
        radius: 12.0,
        mins: [-16.0, -16.0, 0.0],
        maxs: [16.0, 16.0, 36.0],
    }
}

fn brush() -> ModelInfo {
    ModelInfo {
        ty: ModelType::Brush,
        name: "models/map.bsp".to_string(),
        ..Default::default()
    }
}

/// Сущность с двумя записями истории: t=1 (origin 0, yaw 350), t=2 (origin 10, yaw 10).
fn two_entry_ent(index: i32) -> ClientEntity {
    let mut e = ClientEntity::new(index);
    e.current_position = 2;
    e.ph[1] = PositionHistory { animtime: 1.0, origin: [0.0, 0.0, 0.0], angles: [0.0, 350.0, 0.0] };
    e.ph[2] = PositionHistory { animtime: 2.0, origin: [10.0, 0.0, 0.0], angles: [0.0, 10.0, 0.0] };
    e
}

fn base_cl() -> ClientState {
    ClientState::new(MULTIPLAYER_BACKUP, 32, 64, 1024)
}

// ---------------------------------------------------------------------------
// CL_IsPlayerIndex / CL_IsPredicted / CL_PushMoveFilter
// ---------------------------------------------------------------------------

#[test]
fn is_player_index_bounds() {
    assert!(!is_player_index(0, 32));
    assert!(is_player_index(1, 32));
    assert!(is_player_index(32, 32));
    assert!(!is_player_index(33, 32));
    assert!(!is_player_index(-1, 32));
}

#[test]
fn is_predicted_gate_matrix() {
    let mut cl = base_cl();
    cl.predict_enabled = true;
    cl.frame.valid = true;
    cl.outgoing_sequence = 200;
    cl.incoming_acknowledged = 100; // diff 100 < 127
    assert!(is_predicted(&cl.frame_view()));

    cl.incoming_acknowledged = 73; // diff 127 >= backup-1
    assert!(!is_predicted(&cl.frame_view()));
    cl.incoming_acknowledged = 74; // diff 126
    assert!(is_predicted(&cl.frame_view()));

    cl.background = true;
    assert!(!is_predicted(&cl.frame_view()));
    cl.background = false;
    cl.is_local_client = true;
    assert!(!is_predicted(&cl.frame_view()));
    cl.is_local_client = false;
    cl.frame.valid = false;
    assert!(!is_predicted(&cl.frame_view()));
    cl.frame.valid = true;
    cl.predict_enabled = false;
    assert!(!is_predicted(&cl.frame_view()));
}

#[test]
fn push_move_filter_matrix() {
    assert_eq!(push_move_filter(None), 1);
    let mut pe = PhysEnt { solid: SOLID_NOT, movetype: MOVETYPE_PUSH, info: 5 };
    assert_eq!(push_move_filter(Some(&pe)), 1);
    pe.solid = SOLID_BSP;
    pe.movetype = MOVETYPE_NONE;
    assert_eq!(push_move_filter(Some(&pe)), 1);
    pe.movetype = MOVETYPE_PUSH;
    pe.info = 0;
    assert_eq!(push_move_filter(Some(&pe)), 1);
    pe.info = 5;
    assert_eq!(push_move_filter(Some(&pe)), 0);
}

// ---------------------------------------------------------------------------
// История позиций
// ---------------------------------------------------------------------------

#[test]
fn update_positions_and_reset() {
    let mut e = ClientEntity::new(3);
    e.curstate.origin = [1.0, 2.0, 3.0];
    e.curstate.angles = [4.0, 5.0, 6.0];
    e.curstate.msg_time = 2.5;
    update_positions(&mut e);
    assert_eq!(e.current_position, 1);
    assert_eq!(e.ph[1].origin, [1.0, 2.0, 3.0]);
    assert_eq!(e.ph[1].angles, [4.0, 5.0, 6.0]);
    approx(e.ph[1].animtime, 2.5);

    e.curstate.msg_time = 3.5;
    update_positions(&mut e);
    assert_eq!(e.current_position, 2);
    approx(e.ph[2].animtime, 3.5);

    reset_positions(&mut e);
    assert_eq!(e.current_position, 0);
    assert!(e.ph.iter().all(|p| *p == PositionHistory::default()));
}

#[test]
fn find_interpolation_updates_cases() {
    let mut e = ClientEntity::new(2);
    for (t, x) in [(1.0f32, 10.0f32), (2.0, 20.0), (3.0, 30.0)] {
        e.curstate.msg_time = t;
        e.curstate.origin = [x, 0.0, 0.0];
        update_positions(&mut e);
    }
    // current=3: ph[3]=3.0, ph[2]=2.0, ph[1]=1.0
    assert_eq!(find_interpolation_updates(&e, 2.5), (false, 3, 2));
    // FIX (vs C cl_frame.c:124-138): новее всех записей — пара всё равно
    // (3,2) и extrapolate=false: цикл на i=1 находит at=ph[2]=2.0 < 4.0 и
    // сбрасывает флаг. true остаётся только если такой записи нет (пустой
    // слот раньше, см. 0.5 ниже); для t за последней записью frac потом
    // клампится в CL_InterpolateModel.
    assert_eq!(find_interpolation_updates(&e, 4.0), (false, 3, 2));
    // старше всех — цикл упирается в пустой слот, extrapolate остаётся true
    assert_eq!(find_interpolation_updates(&e, 0.5), (true, 3, 2));

    let empty = ClientEntity::new(1);
    assert_eq!(find_interpolation_updates(&empty, 1.0), (true, 0, 63));
}

#[test]
fn entity_teleported_threshold() {
    let mut e = ClientEntity::new(2);
    e.prevstate.origin = [0.0; 3];
    e.curstate.origin = [128.0, 0.0, 0.0];
    assert!(!entity_teleported(&e)); // ровно 128 — не телепорт (строго >)
    e.curstate.origin = [128.1, 0.0, 0.0];
    assert!(entity_teleported(&e));
    e.curstate.origin = [0.0, -129.0, 0.0];
    assert!(entity_teleported(&e));
}

#[test]
fn pure_origin_interpolation_and_extrapolation() {
    let e = two_entry_ent(2);
    let (origin, angles) = pure_origin(&e, 1.5);
    approx(origin[0], 5.0);
    // shortest path yaw 350 -> 10: d=20, out=350+20*0.5=360
    approx(angles[YAW], 360.0);

    // frac зажат в 1.2: (3-1)/(2-1)=2 -> 1.2 -> origin 12
    let (origin, _) = pure_origin(&e, 3.0);
    approx(origin[0], 12.0);

    let empty = ClientEntity::new(2);
    let (origin, angles) = pure_origin(&empty, 1.0);
    assert_eq!(origin, [0.0; 3]);
    assert_eq!(angles, [0.0; 3]);
}

// ---------------------------------------------------------------------------
// CL_ComputePlayerOrigin / CL_InterpolateModel
// ---------------------------------------------------------------------------

#[test]
fn compute_player_origin_local_remote_teleport() {
    let mut cl = base_cl();
    cl.time = 1.5;
    cl.interp = 0.0;
    cl.predicted_origin = [7.0, 8.0, 9.0];

    // локальный игрок: predicted origin, angles из curstate (playernum=0 -> index 1)
    let mut local = ClientEntity::new(1);
    local.curstate.angles = [1.0, 2.0, 3.0];
    compute_player_origin(&mut local, &cl.frame_view());
    assert_eq!(local.origin, [7.0, 8.0, 9.0]);
    assert_eq!(local.angles, [1.0, 2.0, 3.0]);

    // удалённый: интерполяция на time-interp = 1.5 -> середина 0..10
    let mut remote = two_entry_ent(2);
    remote.curstate.origin = [99.0, 0.0, 0.0];
    remote.prevstate.origin = remote.curstate.origin;
    compute_player_origin(&mut remote, &cl.frame_view());
    approx(remote.origin[0], 5.0);

    // телепорт: curstate + сброс истории
    let mut tp = two_entry_ent(3);
    tp.curstate.origin = [500.0, 0.0, 0.0];
    tp.prevstate.origin = [0.0; 3];
    compute_player_origin(&mut tp, &cl.frame_view());
    assert_eq!(tp.origin, [500.0, 0.0, 0.0]);
    assert_eq!(tp.current_position, 0);
    assert!(tp.ph.iter().all(|p| p.animtime == 0.0));
}

fn interp_setup() -> (ClientState, ClientEntity) {
    let mut cl = base_cl();
    cl.time = 1.5;
    cl.interp = 0.0;
    cl.delta_sequence = 5;
    let mut e = two_entry_ent(5);
    e.model = Some(studio(0));
    e.curstate.movetype = 6; // TOSS: custom lerp путь
    e.curstate.animtime = 1.0;
    e.curstate.origin = [100.0, 0.0, 0.0];
    (cl, e)
}

#[test]
fn interpolate_model_midpoint_and_too_early() {
    let (cl, mut e) = interp_setup();
    // FIX (vs C cl_frame.c:303): ph[1].origin=[0,0,0] из two_entry_ent —
    // VectorIsNull(ph1) && !VectorIsNull(ph0) => C копирует ph0 и возвращает
    // false ДО интерполяции, середина недостижима. Делаем ph1.origin
    // ненулевой: середина (2+10)/2=6.
    e.ph[1].origin = [2.0, 0.0, 0.0];
    assert!(interpolate_model(&mut e, &cl.frame_view()));
    approx(e.origin[0], 6.0);

    let (mut cl, mut e) = interp_setup();
    cl.time = 0.5; // раньше ph1.animtime=1.0
    assert!(!interpolate_model(&mut e, &cl.frame_view()));
    assert_eq!(e.origin, [100.0, 0.0, 0.0]); // осталась curstate-копия
}

#[test]
fn interpolate_model_early_returns() {
    // timedemo и local address
    let (mut cl, mut e) = interp_setup();
    cl.timedemo = true;
    cl.time = 0.5;
    assert!(interpolate_model(&mut e, &cl.frame_view()));

    let (mut cl, mut e) = interp_setup();
    cl.is_local_address = true;
    assert!(interpolate_model(&mut e, &cl.frame_view()));

    // MOVETYPE_NONE
    let (cl, mut e) = interp_setup();
    e.curstate.movetype = MOVETYPE_NONE;
    assert!(interpolate_model(&mut e, &cl.frame_view()));

    // нет модели
    let (cl, mut e) = interp_setup();
    e.model = None;
    assert!(interpolate_model(&mut e, &cl.frame_view()));

    // brush '*' без r_bmodelinterp
    let (cl, mut e) = interp_setup();
    e.model = Some(ModelInfo { ty: ModelType::Brush, name: "*5".to_string(), ..Default::default() });
    assert!(interpolate_model(&mut e, &cl.frame_view()));

    // едет на predicted ground
    let (mut cl, mut e) = interp_setup();
    cl.predicted_moving = true;
    cl.predicted_onground = e.index;
    assert!(interpolate_model(&mut e, &cl.frame_view()));

    // delta_sequence < 1
    let (mut cl, mut e) = interp_setup();
    cl.delta_sequence = 0;
    assert!(interpolate_model(&mut e, &cl.frame_view()));
}

#[test]
fn interpolate_model_extrapolate_branches() {
    // Одна запись (ph2 t=6, ph1 пустой): extrapolate=true, t1=0.
    let setup_one = |animtime: f32, ty: ModelType, name: &str| {
        let mut cl = base_cl();
        cl.time = 6.0;
        cl.delta_sequence = 5;
        cl.r_bmodelinterp = true;
        let mut e = ClientEntity::new(5);
        e.current_position = 2;
        e.ph[2] = PositionHistory { animtime: 6.0, origin: [60.0, 0.0, 0.0], angles: [0.0; 3] };
        e.model = Some(ModelInfo { ty, name: name.to_string(), ..Default::default() });
        e.curstate.movetype = 6;
        e.curstate.animtime = animtime;
        e.curstate.origin = [100.0, 0.0, 0.0];
        (cl, e)
    };

    // brush при экстраполяции: keep curstate -> true, origin не тронута
    let (cl, mut e) = setup_one(1.0, ModelType::Brush, "models/map.bsp");
    assert!(interpolate_model(&mut e, &cl.frame_view()));
    assert_eq!(e.origin, [100.0, 0.0, 0.0]);

    // studio с animtime==0: hide new entity -> false
    let (cl, mut e) = setup_one(0.0, ModelType::Studio, "models/test.mdl");
    assert!(!interpolate_model(&mut e, &cl.frame_view()));

    // studio с animtime!=0, t1==0: копируется ph0, false
    let (cl, mut e) = setup_one(1.0, ModelType::Studio, "models/test.mdl");
    assert!(!interpolate_model(&mut e, &cl.frame_view()));
    assert_eq!(e.origin, [60.0, 0.0, 0.0]);
}

#[test]
fn interpolate_model_equal_times_copies_newer() {
    let mut cl = base_cl();
    cl.time = 5.0;
    cl.delta_sequence = 5;
    let mut e = ClientEntity::new(5);
    e.current_position = 2;
    // FIX (vs C cl_frame.c:303 vs 310): origin ph[1]=[0,0,0] — null, поэтому
    // срабатывает null-ветка (copy ph0, false) раньше проверки t2==t1.
    // Ненулевой ph[1].origin доходит до t2==t1: copy ph0, true.
    e.ph[1] = PositionHistory { animtime: 5.0, origin: [4.0, 0.0, 0.0], angles: [0.0; 3] };
    e.ph[2] = PositionHistory { animtime: 5.0, origin: [10.0, 0.0, 0.0], angles: [0.0; 3] };
    e.model = Some(studio(0));
    e.curstate.movetype = 6;
    e.curstate.animtime = 1.0;
    assert!(interpolate_model(&mut e, &cl.frame_view())); // t2==t1
    assert_eq!(e.origin, [10.0, 0.0, 0.0]);
}

// ---------------------------------------------------------------------------
// Parametric / custom lerp
// ---------------------------------------------------------------------------

#[test]
fn parametric_move_lerp_and_angles() {
    let mut e = ClientEntity::new(7);
    assert!(!is_parametric_entity(&e));
    e.curstate.starttime = 1.0;
    e.curstate.impacttime = 3.0;
    e.curstate.startpos = [0.0; 3];
    e.curstate.endpos = [0.0, 20.0, 0.0];
    assert!(is_parametric_entity(&e));

    parametric_move(&mut e, 2.0);
    assert_eq!(e.curstate.origin, [0.0, 10.0, 0.0]);
    assert_eq!(e.curstate.angles, [0.0, 90.0, 0.0]); // dir +Y: pitch 0 yaw 90

    parametric_move(&mut e, 10.0); // clamp lerp=1
    assert_eq!(e.curstate.origin, [0.0, 20.0, 0.0]);

    parametric_move(&mut e, 0.0); // clamp lerp=0
    assert_eq!(e.curstate.origin, [0.0; 3]);
}

#[test]
fn entity_custom_lerp_matrix() {
    let mut e = ClientEntity::new(1);
    for (mt, expected) in [
        (MOVETYPE_NONE, false),
        (MOVETYPE_STEP, false),
        (MOVETYPE_WALK, false),
        (MOVETYPE_FLY, false),
        (MOVETYPE_COMPOUND, false),
        (6, true), // TOSS
        (MOVETYPE_PUSH, true),
    ] {
        e.curstate.movetype = mt;
        assert_eq!(entity_custom_lerp(&e), expected, "movetype {mt}");
    }
}

// ---------------------------------------------------------------------------
// Latched vars / weapon anim
// ---------------------------------------------------------------------------

#[test]
fn update_studio_vars_nointerp_and_seq_change() {
    let mut e = ClientEntity::new(2);
    e.latched.sequencetime = 123.0;
    let newstate = EntityState {
        effects: EF_NOINTERP,
        sequence: 7,
        animtime: 3.0,
        origin: [1.0, 2.0, 3.0],
        angles: [4.0, 5.0, 6.0],
        controller: [9, 8, 7, 6],
        blending: [5, 4, 3, 2],
        ..Default::default()
    };
    update_studio_vars(&mut e, &newstate, false, 32);
    approx(e.latched.sequencetime, 0.0);
    assert_eq!(e.latched.prevsequence, 7);
    approx(e.latched.prevanimtime, 3.0);
    assert_eq!(e.latched.prevorigin, [1.0, 2.0, 3.0]);
    assert_eq!(e.latched.prevcontroller, [9, 8, 7, 6]);
    assert_eq!(e.latched.prevblending, [5, 4]);

    // noInterp параметром (newent в CL_DeltaEntity)
    let mut e2 = ClientEntity::new(2);
    let ns2 = EntityState { sequence: 4, animtime: 9.0, ..Default::default() };
    update_studio_vars(&mut e2, &ns2, true, 32);
    assert_eq!(e2.latched.prevsequence, 4);

    // смена sequence: игрок (index в 1..=maxclients) -> +0.01, иначе +0.1
    let mut p = ClientEntity::new(2);
    p.curstate.sequence = 1;
    p.curstate.animtime = 10.0;
    p.curstate.blending = [9, 8, 0, 0];
    let ns3 = EntityState { sequence: 2, animtime: 10.0, ..Default::default() };
    update_studio_vars(&mut p, &ns3, false, 32);
    approx(p.latched.sequencetime, 10.01);
    assert_eq!(p.latched.prevsequence, 1);
    assert_eq!(p.latched.prevseqblending, [9, 8]);

    let mut npc = ClientEntity::new(100);
    npc.curstate.sequence = 1;
    npc.curstate.animtime = 10.0;
    update_studio_vars(&mut npc, &ns3, false, 32);
    approx(npc.latched.sequencetime, 10.1);
}

#[test]
fn update_studio_vars_animtime_shuffle_controller_quirk() {
    let mut e = ClientEntity::new(2);
    e.curstate.sequence = 1;
    e.curstate.animtime = 10.0;
    e.curstate.origin = [1.0, 0.0, 0.0];
    e.curstate.angles = [2.0, 0.0, 0.0];
    e.curstate.controller = [5, 0, 0, 0];
    e.curstate.blending = [11, 12, 0, 0];
    let ns = EntityState {
        sequence: 1,
        animtime: 20.0,
        origin: [9.0, 0.0, 0.0],
        controller: [7, 0, 0, 0],
        blending: [13, 14, 0, 0],
        ..Default::default()
    };
    update_studio_vars(&mut e, &ns, false, 32);
    approx(e.latched.prevanimtime, 10.0);
    assert_eq!(e.latched.prevorigin, [1.0, 0.0, 0.0]); // из curstate
    // shuffle пишет newstate.controller (7), затем финальный цикл при
    // curstate[0]=5 != newstate[0]=7 перезаписывает curstate (5)
    assert_eq!(e.latched.prevcontroller[0], 5);
    assert_eq!(e.latched.prevblending, [11, 12]); // из curstate безусловно
}

#[test]
fn update_bmodel_vars_paths() {
    let mut e = ClientEntity::new(9);
    let ns = EntityState { animtime: 4.0, origin: [8.0, 0.0, 0.0], ..Default::default() };
    update_bmodel_vars(&mut e, &ns, true);
    approx(e.latched.prevanimtime, 4.0);
    assert_eq!(e.latched.prevorigin, [8.0, 0.0, 0.0]);

    // animtime изменился, origin изменился: shuffle из newstate, затем
    // условная перезапись из curstate
    let mut e2 = ClientEntity::new(9);
    e2.curstate.animtime = 10.0;
    e2.curstate.origin = [1.0, 0.0, 0.0];
    e2.curstate.angles = [0.0; 3];
    let ns2 = EntityState { animtime: 20.0, origin: [9.0, 0.0, 0.0], angles: [3.0, 0.0, 0.0], ..Default::default() };
    update_bmodel_vars(&mut e2, &ns2, false);
    approx(e2.latched.prevanimtime, 10.0);
    assert_eq!(e2.latched.prevorigin, [1.0, 0.0, 0.0]);
    assert_eq!(e2.latched.prevangles, [0.0; 3]);
}

#[test]
fn weapon_anim_seq_change_and_same() {
    let mut v = ClientEntity::new(0);
    v.curstate.sequence = 1;
    v.curstate.animtime = 5.0;
    v.curstate.blending = [3, 4, 0, 0];
    v.latched.prevsequence = 99;
    let (mut start, mut seq) = (42.0f32, 7i32);
    weapon_anim(&mut v, 7.5, &mut start, &mut seq, 2, 4);
    approx(start, 0.0);
    assert_eq!(seq, 2);
    assert_eq!(v.latched.prevsequence, 1);
    approx(v.latched.prevanimtime, 5.0);
    assert_eq!(v.latched.prevseqblending, [3, 4]);
    approx(v.latched.sequencetime, 0.0);
    approx(v.curstate.animtime, 7.5);
    approx(v.curstate.framerate, 1.0);
    approx(v.curstate.scale, 1.0);
    approx(v.curstate.frame, 0.0);
    assert_eq!(v.curstate.sequence, 2);
    assert_eq!(v.curstate.body, 4);

    // та же анимация: latched не трогается
    v.latched.prevsequence = 99;
    v.latched.prevanimtime = 42.0;
    weapon_anim(&mut v, 8.0, &mut start, &mut seq, 2, 9);
    assert_eq!(v.latched.prevsequence, 99);
    approx(v.latched.prevanimtime, 42.0);
    assert_eq!(v.curstate.body, 9);
}

// ---------------------------------------------------------------------------
// CL_UpdateEntityFields
// ---------------------------------------------------------------------------

#[test]
fn update_entity_fields_parametric_branch() {
    let cl = base_cl();
    let hooks = MockHooks::new();
    let mut e = ClientEntity::new(7);
    e.curstate.starttime = 1.0;
    e.curstate.impacttime = 3.0;
    e.curstate.startpos = [0.0; 3];
    e.curstate.endpos = [0.0, 20.0, 0.0];
    let mut cl2 = cl;
    cl2.time = 2.0;
    assert!(update_entity_fields(&mut e, &cl2.frame_view(), &hooks));
    assert_eq!(e.origin, [0.0, 10.0, 0.0]);
}

#[test]
fn update_entity_fields_local_player_pitch_fix() {
    let mut cl = base_cl();
    cl.predicted_origin = [1.0, 1.0, 1.0];
    let hooks = MockHooks::new();
    let mut e = ClientEntity::new(1); // playernum 0 -> локальный
    e.player = true;
    e.curstate.entity_type = ET_PLAYER;
    e.curstate.angles = [30.0, 0.0, 0.0];
    assert!(update_entity_fields(&mut e, &cl.frame_view(), &hooks));
    approx(e.angles[PITCH], -10.0); // -30/3
    approx(e.origin[0], 1.0); // predicted
}

#[test]
fn update_entity_fields_custom_lerp_failure_skips() {
    let mut cl = base_cl();
    cl.time = 5.0;
    cl.delta_sequence = 5;
    let mut hooks = MockHooks::new();
    hooks.model_handle = Some(studio(0));
    let mut e = ClientEntity::new(5);
    e.curstate.movetype = 6; // TOSS -> custom lerp
    e.curstate.entity_type = ENTITY_NORMAL;
    e.curstate.animtime = 1.0;
    e.current_position = 2;
    e.ph[1] = PositionHistory { animtime: 10.0, origin: [0.0; 3], angles: [0.0; 3] };
    e.ph[2] = PositionHistory { animtime: 11.0, origin: [5.0, 0.0, 0.0], angles: [0.0; 3] };
    // interpolate_model: t=5 < t1=10 -> false, модель studio не brush -> skip
    assert!(!update_entity_fields(&mut e, &cl.frame_view(), &hooks));
}

#[test]
fn update_entity_fields_brush_lerp_math() {
    let mut cl = base_cl();
    cl.time = 1.5;
    let mut hooks = MockHooks::new();
    hooks.model_handle = Some(brush());
    let mut e = ClientEntity::new(5);
    e.curstate.movetype = MOVETYPE_NONE;
    e.curstate.animtime = 1.0;
    e.curstate.origin = [10.0, 0.0, 0.0];
    e.curstate.angles = [0.0, 20.0, 0.0];
    e.latched.prevanimtime = 0.0;
    e.latched.prevorigin = [0.0; 3];
    e.latched.prevangles = [0.0; 3];
    assert!(update_entity_fields(&mut e, &cl.frame_view(), &hooks));
    // f = (1.5-1)/(1-0) - 1 = -0.5; origin = 10 + (10-0)*(-0.5) = 5
    approx(e.origin[0], 5.0);
    // angles: interp(start=[0,20,0], end=prev=[0,0,0], -0.5): yaw = 20*(-0.5) = -10
    approx(e.angles[YAW], -10.0);
}

#[test]
fn update_entity_fields_slerp_fly_math() {
    let mut cl = base_cl();
    cl.time = 1.5;
    let mut hooks = MockHooks::new();
    hooks.model_handle = Some(ModelInfo { ty: ModelType::Alias, ..Default::default() });
    let mut e = ClientEntity::new(5);
    e.curstate.movetype = MOVETYPE_FLY;
    e.curstate.eflags = EFLAG_SLERP;
    e.curstate.animtime = 1.0;
    e.curstate.origin = [10.0, 0.0, 0.0];
    e.latched.prevanimtime = 0.0;
    e.latched.prevorigin = [0.0; 3];
    assert!(update_entity_fields(&mut e, &cl.frame_view(), &hooks));
    // f=-0.5; origin = 10 + (curstate.origin - prevorigin)*f = 10 - 5 = 5
    approx(e.origin[0], 5.0);
}

#[test]
fn update_entity_fields_slerp_step_ground_platform() {
    let mut cl = base_cl();
    cl.time = 1.5;
    // FIX (vs C cl_frame.c:279-280): без этого interpolate_model возвращает
    // true на гейте delta_sequence<1 ещё до extrapolate/animtime==0 проверки,
    // и первая сущность ниже не даёт ожидаемого false.
    cl.delta_sequence = 5;
    cl.is_local_address = false;
    let mut hooks = MockHooks::new();
    hooks.model_handle = Some(brush());
    // brush-блок идёт раньше SLERP, поэтому модель НЕ brush:
    hooks.model_handle = Some(ModelInfo { ty: ModelType::Alias, ..Default::default() });
    hooks.ground = Some(GroundPlatform {
        movetype: MOVETYPE_PUSH,
        cur_origin: [4.0, 6.0, 100.0],
        cur_angles: [0.0, 10.0, 0.0],
        prev_origin: [0.0; 3],
        prev_angles: [0.0; 3],
    });
    let mut e = ClientEntity::new(5);
    e.curstate.movetype = MOVETYPE_STEP;
    e.curstate.eflags = EFLAG_SLERP;
    e.curstate.animtime = 0.0; // interpolate_model: studio/alias при t1=0 -> false...
    e.curstate.origin = [10.0, 10.0, 10.0];
    e.curstate.angles = [0.0; 3];
    // STEP-ветка вызывает interpolate_model; чтобы не получить false,
    // нужна история, дающая true: movetype не NONE, dt>.. — ставим ph t=0?
    // Проще: model Alias, animtime=0, extrapolate -> false. Значит ожидаем
    // false из update_entity_fields раньше SLERP — проверяем именно путь
    // через отдельную сущность с валидной историей ниже.
    let view = cl.frame_view();
    assert!(!update_entity_fields(&mut e, &view, &hooks));

    // Валидная история: ph1 t=1 origin 0, ph2 t=2 origin cur (frac на t=1.5)
    let mut e2 = ClientEntity::new(5);
    e2.curstate.movetype = MOVETYPE_STEP;
    e2.curstate.eflags = EFLAG_SLERP;
    e2.curstate.animtime = 1.0;
    e2.curstate.origin = [10.0, 10.0, 10.0];
    e2.curstate.angles = [0.0; 3];
    e2.current_position = 2;
    // FIX (vs C cl_frame.c:303): ph[1].origin=[0,0,0] — null => interpolate_model
    // копирует ph0 и возвращает false, STEP-ветка скипает сущность. Ненулевой
    // origin даёт середину (2+10)/2=6 по каждой оси.
    e2.ph[1] = PositionHistory { animtime: 1.0, origin: [2.0; 3], angles: [0.0; 3] };
    e2.ph[2] = PositionHistory { animtime: 2.0, origin: [10.0, 10.0, 10.0], angles: [0.0; 3] };
    e2.latched.prevanimtime = 1.0; // animtime == prev -> f = -1
    assert!(update_entity_fields(&mut e2, &cl.frame_view(), &hooks));
    // interpolate на 1.5: origin = [6,6,6]
    // ground push двинулся: applyVel -> origin x/y -= delta платформы (4,6)
    approx(e2.origin[0], 2.0);
    approx(e2.origin[1], 0.0);
    approx(e2.origin[2], 6.0); // z платформы не применяется (как в C)
    assert!(hooks.has("trace_ground"));
}

// ---------------------------------------------------------------------------
// CL_AddVisibleEntity
// ---------------------------------------------------------------------------

fn visible_setup() -> (ClientState, MockHooks, ClientEntity) {
    let mut cl = base_cl();
    cl.time = 2.0;
    let hooks = MockHooks::new();
    let mut e = ClientEntity::new(5);
    e.model = Some(studio(0));
    e.curstate.entity_type = ENTITY_NORMAL;
    (cl, hooks, e)
}

#[test]
fn add_visible_no_model_and_game_reject() {
    let (cl, hooks, mut e) = visible_setup();
    e.model = None;
    assert!(!add_visible_entity(&mut e, ET_NORMAL, &cl.frame_view(), &hooks));

    let (cl, mut hooks, mut e) = visible_setup();
    hooks.game_add = false;
    assert!(!add_visible_entity(&mut e, ET_NORMAL, &cl.frame_view(), &hooks));
    assert_eq!(e.curstate.entity_type, ENTITY_NORMAL); // не присвоился
}

#[test]
fn add_visible_menu_path_and_tempentity_copy() {
    let (cl, mut hooks, mut e) = visible_setup();
    hooks.menu = true;
    // ui_renderworld=false, background=false -> меню-ветка, game DLL не зовётся
    e.origin = [1.0, 2.0, 3.0];
    e.angles = [4.0, 5.0, 6.0];
    assert!(add_visible_entity(&mut e, ET_TEMPENTITY, &cl.frame_view(), &hooks));
    assert_eq!(e.curstate.origin, [1.0, 2.0, 3.0]); // tempentity copy-back
    assert_eq!(e.curstate.angles, [4.0, 5.0, 6.0]);
    assert_eq!(e.curstate.entity_type, ET_TEMPENTITY);
    assert!(hooks.has("r_add:2:5"));
    assert!(!hooks.has("game_add"));

    hooks.r_add = false;
    let mut e2 = ClientEntity::new(5);
    e2.model = Some(studio(0));
    assert!(!add_visible_entity(&mut e2, ET_NORMAL, &cl.frame_view(), &hooks));
}

#[test]
fn add_visible_local_firstperson_skips_r_add() {
    let (mut cl, hooks, _) = visible_setup();
    cl.viewentity = cl.playernum + 1;
    let mut e = ClientEntity::new(1);
    e.player = true;
    e.curstate.entity_type = ET_PLAYER;
    e.model = Some(studio(0));
    assert!(add_visible_entity(&mut e, ET_PLAYER, &cl.frame_view(), &hooks));
    assert!(hooks.has("game_add:1:1"));
    assert!(!hooks.has("r_add")); // себя на firstperson не рисуем

    // thirdperson -> r_add зовётся
    let mut cl2 = cl;
    cl2.thirdperson = true;
    let hooks2 = MockHooks::new();
    let mut e2 = ClientEntity::new(1);
    e2.player = true;
    e2.curstate.entity_type = ET_PLAYER;
    e2.model = Some(studio(0));
    assert!(add_visible_entity(&mut e2, ET_PLAYER, &cl2.frame_view(), &hooks2));
    assert!(hooks2.has("r_add:1:1"));
}

#[test]
fn add_visible_beam_early_return_quirk() {
    let (cl, hooks, mut e) = visible_setup();
    e.curstate.effects = EF_BRIGHTFIELD;
    assert!(add_visible_entity(&mut e, ET_BEAM, &cl.frame_view(), &hooks));
    assert!(hooks.has("beam:5"));
    assert!(!hooks.has("particles:5")); // эффекты не обрабатываются
    assert_eq!(e.curstate.entity_type, ENTITY_NORMAL); // НЕ присвоился ET_BEAM
}

#[test]
fn add_visible_muzzleflash_light() {
    let (cl, mut hooks, mut e) = visible_setup();
    hooks.viewent = true;
    e.curstate.effects = EF_MUZZLEFLASH;
    e.attachment[0] = [1.0, 1.0, 1.0];
    assert!(add_visible_entity(&mut e, ET_NORMAL, &cl.frame_view(), &hooks));
    assert_eq!(e.curstate.effects & EF_MUZZLEFLASH, 0); // viewent сбросил флаг
    let lights = hooks.lights.borrow();
    assert_eq!(lights.len(), 1);
    assert!(lights[0].elight);
    assert_eq!(lights[0].origin, [1.0, 1.0, 1.0]);
    approx(lights[0].die, 2.05);
    assert_eq!(lights[0].color, [255, 180, 64]);
    assert_eq!(lights[0].radius, 100);
}

#[test]
fn add_visible_light_effects() {
    // EF_LIGHT: свет + flare, die == time
    let (cl, hooks, mut e) = visible_setup();
    e.curstate.effects = EF_LIGHT;
    e.curstate.number = 7;
    e.origin = [3.0, 0.0, 0.0];
    assert!(add_visible_entity(&mut e, ET_NORMAL, &cl.frame_view(), &hooks));
    let lights = hooks.lights.borrow();
    assert_eq!(lights.len(), 1);
    assert_eq!(lights[0].radius, 200);
    assert_eq!(lights[0].color, [100, 100, 100]);
    assert_eq!(lights[0].key, 7);
    approx(lights[0].die, 2.0);
    drop(lights);
    assert!(hooks.has("flare"));

    // EF_DIMLIGHT не-игрок: random radius
    let (cl, hooks, mut e) = visible_setup();
    e.curstate.effects = EF_DIMLIGHT;
    assert!(add_visible_entity(&mut e, ET_NORMAL, &cl.frame_view(), &hooks));
    assert_eq!(hooks.lights.borrow()[0].radius, 215);

    // EF_DIMLIGHT игрок: flashlight, света нет
    let (cl, hooks, mut e) = visible_setup();
    e.curstate.effects = EF_DIMLIGHT;
    assert!(add_visible_entity(&mut e, ET_PLAYER, &cl.frame_view(), &hooks));
    assert!(hooks.has("flashlight:5"));
    assert!(hooks.lights.borrow().is_empty());

    // EF_BRIGHTLIGHT игрок: radius 430, origin z+16, die time+0.001
    let (cl, hooks, mut e) = visible_setup();
    e.curstate.effects = EF_BRIGHTLIGHT;
    e.origin = [0.0, 0.0, 4.0];
    assert!(add_visible_entity(&mut e, ET_PLAYER, &cl.frame_view(), &hooks));
    let l = hooks.lights.borrow()[0];
    assert_eq!(l.radius, 430);
    approx(l.origin[2], 20.0);
    approx(l.die, 2.001);
}

#[test]
fn add_visible_studio_flags() {
    // ROTATE + ROCKET
    let (cl, hooks, mut e) = visible_setup();
    e.model = Some(studio(STUDIO_ROTATE | STUDIO_ROCKET));
    e.curstate.rendermode = RENDER_NORMAL;
    e.prevstate.origin = [0.0; 3];
    e.curstate.origin = [9.0, 0.0, 0.0];
    assert!(add_visible_entity(&mut e, ET_NORMAL, &cl.frame_view(), &hooks));
    approx(e.angles[YAW], anglemod(100.0 * 2.0));
    assert!(hooks.has("trail:0"));
    assert_eq!(hooks.lights.borrow()[0].radius, 200);

    // ROCKET с rendermode != normal: radius = renderamt-55
    let (cl, hooks, mut e) = visible_setup();
    e.model = Some(studio(STUDIO_ROCKET));
    e.curstate.rendermode = 2;
    e.curstate.renderamt = 85;
    assert!(add_visible_entity(&mut e, ET_NORMAL, &cl.frame_view(), &hooks));
    assert_eq!(hooks.lights.borrow()[0].radius, 30);

    // GIB
    let (cl, hooks, mut e) = visible_setup();
    e.model = Some(studio(STUDIO_GIB));
    assert!(add_visible_entity(&mut e, ET_NORMAL, &cl.frame_view(), &hooks));
    assert!(hooks.has("trail:2"));
}

// ---------------------------------------------------------------------------
// CL_SetIdealPitch
// ---------------------------------------------------------------------------

fn ideal_pitch_cl() -> ClientState {
    let mut cl = base_cl();
    cl.frame_client_flags = FL_ONGROUND as i32;
    cl.predicted_origin = [0.0; 3];
    cl.predicted_viewofs = [0.0, 0.0, 10.0];
    cl.local_player_yaw = 0.0;
    cl.idealpitch_scale = 2.0;
    cl.idealpitch = 99.0;
    cl
}

#[test]
fn set_ideal_pitch_flat_zeroes() {
    let mut cl = ideal_pitch_cl();
    let mut hooks = MockHooks::new();
    hooks.trace_fractions = RefCell::new([0.5f32; 6].into_iter().collect());
    set_ideal_pitch(&mut cl, &hooks);
    approx(cl.idealpitch, 0.0);
}

#[test]
fn set_ideal_pitch_slope_math() {
    let mut cl = ideal_pitch_cl();
    let mut hooks = MockHooks::new();
    // z шаг = -160 * 0.075 = -12 каждый; idealpitch = 12 * scale(2) = 24
    hooks.trace_fractions = RefCell::new([0.5f32, 0.575, 0.65, 0.725, 0.8, 0.875].into_iter().collect());
    set_ideal_pitch(&mut cl, &hooks);
    approx(cl.idealpitch, 24.0);
}

#[test]
fn set_ideal_pitch_early_returns_leave_value() {
    // не на земле
    let mut cl = ideal_pitch_cl();
    cl.frame_client_flags = 0;
    let hooks = MockHooks::new();
    set_ideal_pitch(&mut cl, &hooks);
    approx(cl.idealpitch, 99.0);
    assert_eq!(hooks.count("trace_line"), 0);

    // стена
    let mut cl = ideal_pitch_cl();
    let mut hooks = MockHooks::new();
    hooks.trace_allsolid = true;
    set_ideal_pitch(&mut cl, &hooks);
    approx(cl.idealpitch, 99.0);

    // обрыв (fraction == 1)
    let mut cl = ideal_pitch_cl();
    let mut hooks = MockHooks::new();
    hooks.trace_fractions = RefCell::new([1.0f32; 6].into_iter().collect());
    set_ideal_pitch(&mut cl, &hooks);
    approx(cl.idealpitch, 99.0);

    // один шаг < 2 -> не трогаем
    let mut cl = ideal_pitch_cl();
    let mut hooks = MockHooks::new();
    hooks.trace_fractions = RefCell::new([0.5f32, 0.6, 0.6, 0.6, 0.6, 0.6].into_iter().collect());
    set_ideal_pitch(&mut cl, &hooks);
    approx(cl.idealpitch, 99.0);
}

// ---------------------------------------------------------------------------
// CL_GetEntitySpatialization / CL_ExtraUpdate
// ---------------------------------------------------------------------------

#[test]
fn spatialization_cases() {
    let mut cl = base_cl();
    cl.parsecount = 5;
    cl.vieworg = [9.0, 9.0, 9.0];

    let mut ch = SoundChannel { entnum: 0, ..Default::default() };
    assert!(get_entity_spatialization(&cl, &mut ch));
    assert!(ch.staticsound);

    let mut ch = SoundChannel { entnum: 1, ..Default::default() }; // (1-1)==playernum
    assert!(get_entity_spatialization(&cl, &mut ch));
    assert_eq!(ch.origin, [9.0, 9.0, 9.0]);

    // отсутствующая сущность: fallback на существующий origin канала
    let mut ch = SoundChannel { entnum: 63, origin: [1.0, 0.0, 0.0], ..Default::default() };
    assert!(get_entity_spatialization(&cl, &mut ch));
    assert_eq!(ch.origin, [1.0, 0.0, 0.0]);
    let mut ch0 = SoundChannel { entnum: 63, ..Default::default() };
    assert!(!get_entity_spatialization(&cl, &mut ch0));

    // свежая сущность: average(mins,maxs)+origin, radius from bounds
    let ent = &mut cl.entities[5];
    ent.index = 5;
    ent.curstate.messagenum = 5;
    ent.curstate.mins = [-4.0, 0.0, -2.0];
    ent.curstate.maxs = [4.0, 2.0, 2.0];
    ent.curstate.origin = [10.0, 10.0, 10.0];
    let mut ch = SoundChannel::default();
    ch.entnum = 5;
    assert!(get_entity_spatialization(&cl, &mut ch));
    assert_eq!(ch.origin, [10.0, 11.0, 10.0]);
    approx(ch.radius, (24.0f32).sqrt()); // corner (4,2,2)

    // устаревшая messagenum -> valid_origin fallback
    cl.entities[5].curstate.messagenum = 3;
    let mut ch = SoundChannel { entnum: 5, origin: [2.0, 0.0, 0.0], ..Default::default() };
    assert!(get_entity_spatialization(&cl, &mut ch));
    assert_eq!(ch.origin, [2.0, 0.0, 0.0]);
}

#[test]
fn extra_update_gating() {
    let hooks = MockHooks::new();
    let mut cl = base_cl();
    extra_update(&cl, &hooks);
    assert!(hooks.log.borrow().is_empty()); // не initialized

    cl.initialized = true;
    extra_update(&cl, &hooks);
    assert!(hooks.idx("in_accumulate") < hooks.idx("s_extra"));

    let hooks2 = MockHooks::new();
    cl.ignore_input = true;
    extra_update(&cl, &hooks2);
    assert!(!hooks2.has("in_accumulate"));
    assert!(hooks2.has("s_extra"));
}

// ---------------------------------------------------------------------------
// CL_DeltaEntity / CL_FlushEntityPacket
// ---------------------------------------------------------------------------

fn delta_cl() -> ClientState {
    let mut cl = ClientState::new(SINGLEPLAYER_BACKUP, 32, 64, 1024);
    cl.parsecount = 42;
    cl.mtime0 = 3.5;
    cl.sync_parsecount_mod();
    cl
}

#[test]
fn delta_entity_unchanged_copy() {
    let mut cl = delta_cl();
    let hooks = MockHooks::new();
    let mut src = MockSource::new(&[]);
    let old = EntityState { number: 5, origin: [1.0, 0.0, 0.0], ..Default::default() };
    delta_entity(&mut cl, &mut src, &hooks, 5, Some(old), true);

    assert_eq!(src.delta_calls.len(), 0); // unchanged не читает сеть
    assert_eq!(cl.packet_entities[0].number, 5);
    assert_eq!(cl.packet_entities[0].messagenum, 42);
    approx(cl.packet_entities[0].msg_time, 3.5);
    // FIX (vs C cl_frame.c:890, parsecountmod=42&15=10): кадр-приёмник —
    // frames[parsecountmod], не frames[0].
    assert_eq!(cl.frames[cl.parsecountmod as usize].num_entities, 1);
    assert_eq!(cl.frames[0].num_entities, 0);
    assert_eq!(cl.next_client_entities, 1);
    assert_eq!(cl.entities[5].curstate.number, 5);
    assert!(cl.entities[5].player); // 5 <= maxclients
    assert_eq!(cl.entities[5].current_position, 1); // update_positions
    approx(cl.entities[5].ph[1].animtime, 3.5);
}

#[test]
fn delta_entity_newent_and_nointerp_prevstate() {
    let mut cl = delta_cl();
    let hooks = MockHooks::new();
    let mut src = MockSource::new(&[]);
    let st = EntityState { number: 6, origin: [2.0, 0.0, 0.0], ..Default::default() };
    src.deltas.push_back((true, st));
    delta_entity(&mut cl, &mut src, &hooks, 6, None, false);
    assert_eq!(src.delta_calls, vec![(6, true)]);
    // FIX (vs C cl_frame.c:886-898,922): C штампует state->messagenum=parsecount
    // и msg_time=mtime[0] ДО копирования в prevstate/curstate, поэтому
    // сравнение с исходным unstamped st неверно.
    let mut stamped = st;
    stamped.messagenum = 42;
    stamped.msg_time = 3.5;
    assert_eq!(cl.entities[6].prevstate, stamped); // newent: prevstate = state
    assert_eq!(cl.entities[6].curstate, stamped);
    // reset_positions при newent, затем update_positions -> pos 1
    assert_eq!(cl.entities[6].current_position, 1);
    assert_eq!(cl.entities[6].ph[0].animtime, 0.0);

    // EF_NOINTERP при существующей сущности: prevstate = state
    let mut cl2 = delta_cl();
    let mut src2 = MockSource::new(&[]);
    let st2 = EntityState { number: 6, effects: EF_NOINTERP, origin: [3.0, 0.0, 0.0], ..Default::default() };
    src2.deltas.push_back((true, st2));
    delta_entity(&mut cl2, &mut src2, &hooks, 6, Some(EntityState::default()), false);
    assert_eq!(cl2.entities[6].prevstate.origin, [3.0, 0.0, 0.0]);
}

#[test]
fn delta_entity_removed_paths() {
    // не-newent удаление number==-1: kill beams + чистка messagenum/baseline
    let mut cl = delta_cl();
    let hooks = MockHooks::new();
    cl.entities[5].curstate.messagenum = 77;
    cl.entities[5].baseline.number = 5;
    let mut src = MockSource::new(&[]);
    src.deltas.push_back((false, EntityState { number: -1, ..Default::default() }));
    delta_entity(&mut cl, &mut src, &hooks, 5, Some(EntityState::default()), false);
    assert!(hooks.has("kill_beams:5"));
    assert_eq!(cl.entities[5].curstate.messagenum, 0);
    assert_eq!(cl.entities[5].baseline.number, 0);
    assert_eq!(cl.frames[0].num_entities, 0);

    // newent удаление: warn, без kill_beams
    let mut cl2 = delta_cl();
    let mut src2 = MockSource::new(&[]);
    src2.deltas.push_back((false, EntityState { number: -1, ..Default::default() }));
    delta_entity(&mut cl2, &mut src2, &hooks, 6, None, false);
    assert!(hooks.has("tried to release new entity"));
    assert!(!hooks.has("kill_beams:6"));
    assert_eq!(cl2.frames[0].num_entities, 0);
}

#[test]
fn delta_entity_out_of_range_slot_only() {
    let mut cl = delta_cl();
    let hooks = MockHooks::new();
    let mut src = MockSource::new(&[]);
    src.deltas.push_back((true, EntityState { number: 64, ..Default::default() }));
    delta_entity(&mut cl, &mut src, &hooks, 64, None, false); // >= max_entities
    assert_eq!(cl.packet_entities[0].number, 64);
    assert_eq!(cl.next_client_entities, 0);
    assert_eq!(cl.frames[0].num_entities, 0);
}

#[test]
fn flush_entity_packet_discards_and_invalidates() {
    let mut cl = delta_cl();
    // FIX (vs C cl_frame.c:940): flush трогает frames[parsecountmod] (=10 при
    // parsecount=42, backup=16), а не frames[0].
    let fmod = cl.parsecountmod as usize;
    cl.frames[fmod].valid = true;
    cl.validsequence = 9;
    let hooks = MockHooks::new();
    let mut src = MockSource::new(&[5, 7, 0]);
    flush_entity_packet(&mut cl, &mut src, &hooks);
    assert!(!cl.frames[fmod].valid);
    assert_eq!(cl.validsequence, 0);
    assert_eq!(src.delta_calls, vec![(5, true), (7, true)]);
}

#[test]
#[should_panic(expected = "CL_FlushEntityPacket: read overflow")]
fn flush_entity_packet_overflow_is_fatal() {
    let mut cl = delta_cl();
    let hooks = MockHooks::new();
    let mut src = MockSource::new(&[5]);
    src.overflow = true;
    flush_entity_packet(&mut cl, &mut src, &hooks);
}

// ---------------------------------------------------------------------------
// CL_ParsePacketEntities
// ---------------------------------------------------------------------------

#[test]
fn delta_packet_age_math() {
    assert_eq!(delta_packet_age(10, 10), 0);
    assert_eq!(delta_packet_age(10, 9), 1);
    assert_eq!(delta_packet_age(300, 44), 0); // 300 & 0xFF == 44
    assert_eq!(delta_packet_age(10, 250), 16);
}

#[test]
fn parse_full_update_activates_client() {
    let mut cl = delta_cl();
    cl.incoming_sequence = 10;
    let hooks = MockHooks::new();
    // count=1, newnum=1, terminator
    let mut src = MockSource::new(&[1, 1, 0]);
    src.deltas.push_back((true, EntityState { number: 1, origin: [2.0, 0.0, 0.0], ..Default::default() }));

    let playerbytes = parse_packet_entities(&mut cl, &mut src, &hooks, false);
    assert_eq!(playerbytes, 1); // один delta-read игрока
    assert!(cl.frame.valid);
    assert_eq!(cl.frame.num_entities, 1);
    assert!(cl.force_send_usercmd);
    assert!(cl.active);
    assert!(cl.force_refdef);
    assert!(hooks.has("level_shot"));
    assert!(hooks.has("cvar:scr_loading=0"));
    assert!(hooks.has("report_flow"));
    assert!(hooks.has("txfer:1"));
    assert!(hooks.has("process_player"));
    assert!(!hooks.has("check_pred_error")); // только при уже активном

    cl.frame.playerstate[0].number = 0; // сброс проверки ниже не нужен; просто дым
    // второй (пустой) пакет уже активного клиента -> check_prediction_error
    let mut src2 = MockSource::new(&[0, 0]);
    let pb2 = parse_packet_entities(&mut cl, &mut src2, &hooks, false);
    assert_eq!(pb2, 0);
    assert!(hooks.has("check_pred_error"));
}

#[test]
fn parse_delta_too_old_flushes_and_returns_zero() {
    let mut cl = delta_cl();
    cl.incoming_sequence = 10;
    cl.validsequence = 123;
    let hooks = MockHooks::new();
    let mut src = MockSource::new(&[0, 0]); // count=0, затем flush-терминатор 0
    src.bytes.push_back(10); // subtracted == 0
    let r = parse_packet_entities(&mut cl, &mut src, &hooks, true);
    assert_eq!(r, 0);
    assert!(!cl.active);
    assert!(!cl.frames[0].valid); // flush пометил кадр невалидным
    assert_eq!(cl.validsequence, 0);
    assert!(hooks.has("update too old"));
}

#[test]
fn parse_delta_merge_unchanged_then_new() {
    let mut cl = delta_cl(); // backup 16 -> mask 15
    cl.incoming_sequence = 10;
    cl.parsecount = 1;
    cl.parsecountmod = 1; // новый кадр пишется в frames[1]
    cl.next_client_entities = 1;
    // старый кадр в frames[9] (oldpacket=9): first=0, одна сущность #5
    cl.frames[9].first_entity = 0;
    cl.frames[9].num_entities = 1;
    cl.frames[9].valid = true;
    cl.packet_entities[0] = EntityState { number: 5, origin: [1.0, 0.0, 0.0], ..Default::default() };

    let hooks = MockHooks::new();
    // count=2, newnum=7 (> старой 5: unchanged-копия #5), terminator
    let mut src = MockSource::new(&[2, 7, 0]);
    src.bytes.push_back(9); // subtracted = 1
    src.deltas.push_back((true, EntityState { number: 7, origin: [7.0, 0.0, 0.0], ..Default::default() }));

    let pb = parse_packet_entities(&mut cl, &mut src, &hooks, true);
    assert_eq!(pb, 1); // delta-read по #7 (counter+1), unchanged #5 байтов не ест
    assert_eq!(cl.frame.num_entities, 2);
    assert_eq!(cl.entities[5].curstate.origin, [1.0, 0.0, 0.0]);
    assert_eq!(cl.entities[7].curstate.number, 7);
    assert_eq!(src.delta_calls, vec![(7, true)]);
}

// ---------------------------------------------------------------------------
// CL_AddPacketEntities / CL_AddEntities sequencing
// ---------------------------------------------------------------------------

#[test]
fn add_entities_sequence_order_and_inactive_gate() {
    let mut cl = base_cl();
    cl.active = true;
    cl.frame_client_flags = FL_ONGROUND as i32;
    cl.frame.first_entity = 0;
    cl.frame.num_entities = 1;
    cl.frame.valid = true;
    cl.packet_entities[0].number = 5;
    let mut hooks = MockHooks::new();
    hooks.model_handle = Some(studio(0));
    hooks.trace_fractions = RefCell::new([0.5f32; 6].into_iter().collect());
    let ent = &mut cl.entities[5];
    ent.curstate.movetype = MOVETYPE_NONE;
    ent.curstate.origin = [3.0, 0.0, 0.0];

    add_entities(&mut cl, &hooks);
    let order = ["trace_line", "cam_think", "mod_handle", "game_add:0:5", "create_entities", "fire_events", "add_temp_ents", "test_lights"];
    let mut prev: Option<usize> = None;
    for needle in order {
        let at = hooks.idx(needle).unwrap_or_else(|| panic!("нет {needle} в логе: {:?}", hooks.log.borrow()));
        if let Some(p) = prev {
            assert!(at > p, "{needle} не после предыдущего");
        }
        prev = Some(at);
    }
    assert_eq!(cl.num_custombeams, 0);

    // неактивный клиент: ничего не делается
    let hooks2 = MockHooks::new();
    let mut cl2 = base_cl();
    add_entities(&mut cl2, &hooks2);
    assert!(hooks2.log.borrow().is_empty());
}

#[test]
fn add_packet_entities_skips_failed_interpolation() {
    let mut cl = base_cl();
    cl.time = 5.0;
    cl.delta_sequence = 5;
    cl.frame.first_entity = 0;
    cl.frame.num_entities = 1;
    cl.packet_entities[0].number = 5;
    let mut hooks = MockHooks::new();
    hooks.model_handle = Some(studio(0));
    let ent = &mut cl.entities[5];
    ent.curstate.movetype = 6; // custom lerp
    ent.curstate.entity_type = ENTITY_NORMAL;
    ent.curstate.animtime = 1.0;
    ent.current_position = 2;
    ent.ph[1] = PositionHistory { animtime: 10.0, origin: [0.0; 3], angles: [0.0; 3] };
    ent.ph[2] = PositionHistory { animtime: 11.0, origin: [5.0, 0.0, 0.0], angles: [0.0; 3] };
    add_packet_entities(&mut cl, &hooks);
    assert!(!hooks.has("game_add")); // update_entity_fields вернул false
}

// ---------------------------------------------------------------------------
// TodoHooks / TodoPacketSource: нейтральные дефолты трейтов
// ---------------------------------------------------------------------------

#[test]
fn neutral_hooks_defaults() {
    let hooks = TodoHooks;
    // Модели/меню/viewent: «не найдено» по C-семантике (NULL / false).
    assert!(hooks.mod_handle(1).is_none());
    assert!(hooks.mod_for_name("models/player.mdl", false).is_none());
    assert_eq!(hooks.mod_get_type(1), ModelType::Bad);
    assert!(!hooks.is_in_menu());
    let ent = ClientEntity::new(1);
    assert!(!hooks.is_viewent(&ent));
    // Add-хуки: «успешно добавлена» — вызывающий идёт по success-пути C.
    assert!(hooks.game_add_entity(ET_NORMAL, &ent, "models/test.mdl"));
    assert!(hooks.r_add_entity(ET_NORMAL, &ent));
    // RNG: детерминированная нижняя граница диапазона.
    assert_eq!(hooks.random_long(200, 230), 200);
    assert_eq!(hooks.random_long(430, 400), 400);
    // Трейсы: промах (fraction=1) / нет платформы — стейт вызывающего не трогается.
    let tr = hooks.trace_line([0.0; 3], [0.0; 3], 0);
    assert!(!tr.allsolid);
    assert_eq!(tr.fraction, 1.0);
    assert!(hooks.trace_ground_for_slerp(&ent).is_none());
    // Все void-хуки — no-op: не падают и не меняют вход.
    hooks.add_custom_beam(&ent);
    hooks.entity_particles(&ent);
    hooks.spawn_light(&LightSpec {
        origin: [0.0; 3],
        die: 0.0,
        color: [0; 3],
        radius: 0,
        elight: false,
        key: 0,
    });
    hooks.rocket_flare([0.0; 3]);
    hooks.update_flashlight(&ent);
    hooks.rocket_trail([0.0; 3], [0.0; 3], 0);
    hooks.kill_dead_beams(1);
    hooks.msg_dev(DevLevel::Note, "x");
    hooks.con_nprintf(0, "x");
    hooks.write_demo_jump_time();
    let mut ent2 = ClientEntity::new(2);
    let mut client = ClientData::default();
    hooks.txfer_local_overrides(&mut ent2, &mut client);
    let mut playerstate = EntityState::default();
    hooks.process_player_state(&mut playerstate, &mut ent2);
    hooks.make_level_shot();
    hooks.set_cvar_float("scr_loading", 0.0);
    hooks.netchan_report_flow();
    hooks.end_loading_plaque();
    hooks.check_prediction_error();
    hooks.cam_think();
    hooks.create_entities();
    hooks.fire_events();
    hooks.add_temp_ents();
    hooks.test_lights();
    hooks.in_accumulate();
    hooks.s_extra_update();

    // C-вызывающий на нейтральном трейсе: fraction==1 -> ранний выход, pitch цел.
    let mut cl = base_cl();
    cl.frame_client_flags = FL_ONGROUND as i32;
    cl.idealpitch = 5.0;
    set_ideal_pitch(&mut cl, &hooks);
    assert_eq!(cl.idealpitch, 5.0);
}

#[test]
fn neutral_packet_source_defaults_and_parse_smoke() {
    let mut s = TodoPacketSource;
    // Пустой поток: 0/0/false/0 во всех читателях.
    assert_eq!(s.read_word(), 0);
    assert_eq!(s.read_byte(), 0);
    assert!(!s.check_overflow());
    assert_eq!(s.bytes_read(), 0);
    // Дельта без remove-битов: копия old + number=newnum (C: *to=*from).
    let old = EntityState {
        number: 7,
        origin: [1.0, 2.0, 3.0],
        ..Default::default()
    };
    let (ok, st) = s.read_delta_entity(Some(&old), 9, false, 1.5);
    assert!(ok);
    assert_eq!(st.number, 9);
    assert_eq!(st.origin, [1.0, 2.0, 3.0]);
    let (ok, st) = s.read_delta_entity(None, 3, false, 0.0);
    assert!(ok);
    assert_eq!(st.number, 3);

    // End-to-end: пустой источник + нейтральные хуки — parse завершается
    // штатно (count=0 == num_entities) и клиент активируется.
    let mut cl = base_cl();
    let hooks: &dyn FrameHooks = &TodoHooks;
    let n = parse_packet_entities(&mut cl, &mut s, hooks, false);
    assert_eq!(n, 0);
    assert!(cl.active);
    assert!(cl.frame.valid);
}
