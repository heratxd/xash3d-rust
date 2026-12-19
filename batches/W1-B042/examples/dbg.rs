use std::mem::offset_of;
use w1_b042::*;
fn main() {
    let script = b"clientdata_t none { DEFINE_DELTA( health, DT_FLOAT, 16, 1.0 ), DEFINE_DELTA( m_flNextAttack, DT_TIMEWINDOW_8, 16, 1.0 ) }";
    let mut st = DeltaState::new();
    st.Delta_Init(script, false).unwrap();
    let t = st.Delta_FindStruct("clientdata_t").unwrap();
    for f in &st.tables[t].pFields { println!("field {} off={} size={} flags={} bits={} mul={}", f.name, f.offset, f.size, f.flags, f.bits, f.multiplier); }
    let oh = offset_of!(Clientdata, health);
    let oa = offset_of!(Clientdata, m_flNextAttack);
    println!("health off={} attack off={}", oh, oa);
    let mut from = vec![0u8; CLIENTDATA_SIZE];
    let mut to = vec![0u8; CLIENTDATA_SIZE];
    from[oh..oh+4].copy_from_slice(&50.0f32.to_le_bytes());
    to[oh..oh+4].copy_from_slice(&75.5f32.to_le_bytes());
    from[oa..oa+4].copy_from_slice(&8.0f32.to_le_bytes());
    to[oa..oa+4].copy_from_slice(&9.0f32.to_le_bytes());
    for f in &st.tables[t].pFields { println!("cmp {} = {}", f.name, Delta_CompareField(f, &from, &to, 10.0)); }
    let mut data = vec![0u8; 256];
    let mut bf = Sizebuf::new(&mut data, None);
    st.MSG_WriteClientData(&mut bf, &from, &to, 10.0);
    println!("bits={} bytes={:02x?}", bf.i_cur_bit, &bf.BF_GetData()[..8]);
    bf.BF_SeekToBit(0);
    let mut out = vec![0xAAu8; CLIENTDATA_SIZE];
    st.MSG_ReadClientData(&mut bf, &from, &mut out, 10.0);
    println!("out health={} attack={}", f32::from_le_bytes([out[oh],out[oh+1],out[oh+2],out[oh+3]]), f32::from_le_bytes([out[oa],out[oa+1],out[oa+2],out[oa+3]]));
}
