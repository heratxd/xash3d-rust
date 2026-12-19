//! Интеграционные тесты публичного API w2_b008 (Sequence.h + Sequence.c).

use w2_b008::*;

#[test]
fn public_constants_match_c_header() {
    assert_eq!(MAX_STRING, 256);
    assert_eq!(SEQUENCE_COMMAND_MAPPING_TABLE.len(), 23);
    assert_eq!(SEQUENCE_MODIFIER_EFFECT_BIT, 1 << 1);
    assert_eq!(SEQUENCE_MODIFIER_TEXTCHANNEL_BIT, 1 << 11);
    assert_eq!(
        sequence_get_command_enum_for_name("firetargets", SequenceCommandType::Command),
        SequenceCommandEnum::FireTargets
    );
}

#[test]
fn parse_sample_seq_end_to_end() {
    let seq = "$fadein=0.25\n\
               %intro\n\
               {\n\
               #pause=0.5\n\
               #text=\"hello world\"\n\
               #sound=weapons/test.wav\n\
               }\n\
               !Sentences\n\
               {\n\
               CT_ALERT10 first alert\n\
               }\n";
    let mut store = SequenceStore::new();
    store.parse_buffer("test", false, seq).unwrap();

    let entry = store.get(Some("test"), "intro").expect("entry");
    assert_eq!(entry.commands.len(), 4);
    assert_eq!(entry.commands[1].delay, 0.5);
    assert_eq!(
        entry.commands[2].client_message.p_message.as_deref(),
        Some("hello world")
    );
    assert_eq!(entry.commands[2].client_message.fadein, 0.25);
    assert_eq!(
        entry.commands[3].sound_file_name.as_deref(),
        Some("weapons/test.wav")
    );

    let group = store.find_sentence_group("CT_ALERT").expect("group");
    assert_eq!(group.num_sentences, 1);
    assert_eq!(group.sentences[0].data, "first alert");
}

#[test]
fn pick_sentence_with_seeded_rng() {
    let mut store = SequenceStore::new();
    store
        .parse_buffer(
            "g",
            true,
            "!Sentences\n{\nA_B1 one\nA_B2 two\nA_B3 three\n}\n",
            // индексы: суффикс срезается по последней alpha => группа A_B
        )
        .unwrap();
    assert!(store.find_sentence_group("A_B").is_some());
    let mut rng = SimpleRng::new(123);
    let mut picked = -1;
    let s = store
        .pick_sentence("A_B", 0, Some(&mut picked), &mut |min, max| rng.random_long(min, max))
        .expect("picked sentence");
    assert!((0..=2).contains(&picked));
    assert_eq!(s.index as i32, picked);
}
