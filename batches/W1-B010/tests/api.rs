//! Внешняя проверка публичного API так, как его использует движок:
//! результат `SV_CheckFeatures` проверяется через `&` с константой фичи.

use w1_b010::{
    EngineFeature, EngineFeatures, ENGINE_BUILD_SURFMESHES, ENGINE_FEATURES_ALL,
    ENGINE_WRITE_LARGE_COORD,
};

#[test]
fn c_style_bit_test() {
    let host_features = EngineFeatures::from_bits(ENGINE_WRITE_LARGE_COORD);
    assert!(host_features.contains(EngineFeatures::ENGINE_WRITE_LARGE_COORD));
    assert!(host_features.intersects(EngineFeatures::ENGINE_WRITE_LARGE_COORD));
    assert!(!host_features.contains(EngineFeatures::ENGINE_BUILD_SURFMESHES));
    assert_eq!(
        host_features & EngineFeatures::ENGINE_WRITE_LARGE_COORD,
        EngineFeatures::ENGINE_WRITE_LARGE_COORD
    );
    assert_eq!(
        host_features & EngineFeatures::ENGINE_BUILD_SURFMESHES,
        EngineFeatures::empty()
    );
    assert_eq!(ENGINE_BUILD_SURFMESHES, 1 << 1);
    assert_eq!(ENGINE_FEATURES_ALL, 511);
}

#[test]
fn enum_flag_round_trip() {
    for feature in EngineFeature::ALL {
        assert_eq!(EngineFeature::from_bits(feature.bits()), Some(feature));
        assert!(EngineFeatures::ALL.has_feature(feature));
        assert!(feature.flag().contains(EngineFeatures::from(feature)));
    }
}
