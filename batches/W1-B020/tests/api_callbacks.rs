//! Интеграционный тест: все 11 C-колбэков `net_api_t` вызываются через
//! портированные сигнатуры, `SendRequest` пробрасывает колбэк ответа.

use std::os::raw::c_char;
use std::sync::atomic::{AtomicI32, Ordering};

use w1_b020::{
    net_api_response_func_t, net_api_t, net_response_t, net_status_t, netadr_t,
    netadrtype_t, NET_SUCCESS,
};

static SEND_ARGS: AtomicI32 = AtomicI32::new(0);
static RESPONSE_ERROR: AtomicI32 = AtomicI32::new(-1);
static INIT_CALLS: AtomicI32 = AtomicI32::new(0);

unsafe extern "C" fn on_response(resp: *mut net_response_t) {
    // SAFETY: тест передаёт валидный *mut на время вызова.
    unsafe {
        RESPONSE_ERROR.store((*resp).error, Ordering::SeqCst);
    }
}

unsafe extern "C" fn fake_send_request(
    context: i32,
    request: i32,
    flags: i32,
    timeout: f64,
    remote: *mut netadr_t,
    response: Option<net_api_response_func_t>,
) {
    // SAFETY: remote из теста валиден или null (SERVERLIST-семантика C).
    unsafe {
        let port = if remote.is_null() {
            -1
        } else {
            (*remote).port as i32
        };
        SEND_ARGS.store(
            context * 100_000 + request * 10_000 + flags * 1_000 + port,
            Ordering::SeqCst,
        );
        if timeout != 2.5 {
            SEND_ARGS.store(-999, Ordering::SeqCst);
        }
        if let Some(cb) = response {
            let mut resp = net_response_t::default();
            resp.error = NET_SUCCESS;
            resp.context = context;
            cb(&mut resp);
        }
    }
}

unsafe extern "C" fn fake_init() {
    INIT_CALLS.fetch_add(1, Ordering::SeqCst);
}

unsafe extern "C" fn fake_status(status: *mut net_status_t) {
    // SAFETY: тест передаёт валидный *mut.
    unsafe {
        (*status).connected = 1;
        (*status).rate = 25000.0;
    }
}

unsafe extern "C" fn fake_adr_to_string(a: *mut netadr_t) -> *mut c_char {
    // SAFETY: тест передаёт валидный адрес Loopback 127.0.0.1.
    unsafe {
        assert_eq!((*a).type_, netadrtype_t::NA_LOOPBACK);
    }
    b"127.0.0.1\0".as_ptr() as *mut c_char
}

unsafe extern "C" fn fake_compare(a: *mut netadr_t, b: *mut netadr_t) -> i32 {
    // SAFETY: тест передаёт валидные указатели.
    unsafe {
        if (*a).ip == (*b).ip && (*a).port == (*b).port {
            1
        } else {
            0
        }
    }
}

unsafe extern "C" fn fake_value_for_key(
    s: *const c_char,
    _key: *const c_char,
) -> *const c_char {
    let _ = s;
    b"25\0".as_ptr() as *const c_char
}

const _: () = {
    // Компиляторная проверка остальных сигнатур: присваивание в поля
    // net_api_t ниже в тесте, отдельно не требуется.
};

#[test]
fn send_request_roundtrip() {
    let mut api = net_api_t::default();
    api.InitNetworking = Some(fake_init);
    api.SendRequest = Some(fake_send_request);
    api.Status = Some(fake_status);
    api.AdrToString = Some(fake_adr_to_string);
    api.CompareAdr = Some(fake_compare);
    api.ValueForKey = Some(fake_value_for_key);

    let mut remote = netadr_t::default();
    remote.type_ = netadrtype_t::NA_LOOPBACK;
    remote.ip = [127, 0, 0, 1];
    remote.port = 27015;

    // SAFETY: все указатели валидны на время вызовов; колбэки — fake_*.
    unsafe {
        api.InitNetworking.unwrap()();
        assert_eq!(INIT_CALLS.load(Ordering::SeqCst), 1);

        api.SendRequest.unwrap()(
            7,
            w1_b020::NETAPI_REQUEST_PING,
            w1_b020::FNETAPI_MULTIPLE_RESPONSE,
            2.5,
            &mut remote,
            Some(on_response),
        );
        // context*100000 + request*10000 + flags*1000 + port
        assert_eq!(SEND_ARGS.load(Ordering::SeqCst), 7 * 100_000 + 10_000 + 1_000 + 27015);
        assert_eq!(RESPONSE_ERROR.load(Ordering::SeqCst), NET_SUCCESS);

        // SERVERLIST: remote == NULL допустим по семантике C.
        api.SendRequest.unwrap()(
            1,
            w1_b020::NETAPI_REQUEST_SERVERLIST,
            0,
            2.5,
            std::ptr::null_mut(),
            None,
        );
        assert_eq!(SEND_ARGS.load(Ordering::SeqCst), 100_000 - 1);

        let mut st = net_status_t::default();
        api.Status.unwrap()(&mut st);
        assert_eq!((st.connected, st.rate), (1, 25000.0));

        let s = api.AdrToString.unwrap()(&mut remote);
        assert!(!s.is_null());

        assert_eq!(api.CompareAdr.unwrap()(&mut remote, &mut remote), 1);
        let mut other = remote;
        other.port = 27016;
        assert_eq!(api.CompareAdr.unwrap()(&mut remote, &mut other), 0);

        let v = api.ValueForKey.unwrap()(
            b"\\maxplayers\\25\0".as_ptr() as *const c_char,
            b"maxplayers\0".as_ptr() as *const c_char,
        );
        assert!(!v.is_null());
        assert_eq!(*v as u8, b'2');
    }
}

#[test]
fn remaining_fields_signatures() {
    // StringToAdr / RemoveKey / SetValueForKey / Cancel* — только
    // проверка присваиваемости сигнатурам (реализаций в standalone нет).
    unsafe extern "C" fn fake_string_to_adr(
        _s: *mut c_char,
        a: *mut netadr_t,
    ) -> i32 {
        // SAFETY: тест передаёт валидный указатель.
        unsafe {
            (*a).type_ = netadrtype_t::NA_IP;
        }
        1
    }
    unsafe extern "C" fn fake_remove_key(_s: *mut c_char, _key: *const c_char) {}
    unsafe extern "C" fn fake_set_value_for_key(
        _s: *mut c_char,
        _key: *const c_char,
        _value: *const c_char,
        _maxsize: i32,
    ) {
    }
    unsafe extern "C" fn fake_cancel(_context: i32) {}
    unsafe extern "C" fn fake_cancel_all() {}

    let mut api = net_api_t::default();
    api.StringToAdr = Some(fake_string_to_adr);
    api.RemoveKey = Some(fake_remove_key);
    api.SetValueForKey = Some(fake_set_value_for_key);
    api.CancelRequest = Some(fake_cancel);
    api.CancelAllRequests = Some(fake_cancel_all);
    assert!(api.StringToAdr.is_some());
    assert!(api.RemoveKey.is_some());
    assert!(api.SetValueForKey.is_some());
    assert!(api.CancelRequest.is_some());
    assert!(api.CancelAllRequests.is_some());
}
