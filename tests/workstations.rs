use syrust_engine::net::{
    input::{Action, decode},
    packets::slot,
};

#[test]
fn legacy_profiles_load_without_workstation_fields() {
    use syrust_engine::infra::profiles::Profile;
    let legacy: Profile =
        serde_json::from_str(r#"{"cursor":{"id":340,"count":1,"damage":0},"xp":7}"#).unwrap();
    assert!(legacy.cursor.as_ref().unwrap().tag.is_empty());
    assert!(legacy.enchantment_seed.is_none());
    let saved = serde_json::to_string(&legacy).unwrap();
    assert_eq!(
        serde_json::from_str::<Profile>(&saved).unwrap().cursor,
        legacy.cursor
    );
}
#[test]
fn creative_item_keeps_its_named_nbt_on_the_wire() {
    // Protocol 47 Set Creative Slot, followed by the same slot in Set Slot.
    let packet = [
        0x10, 0, 36, 1, 20, 1, 0, 0, 10, 0, 0, 10, 0, 7, b'd', b'i', b's', b'p', b'l', b'a', b'y',
        8, 0, 4, b'N', b'a', b'm', b'e', 0, 1, b'X', 0, 0,
    ];
    let Action::Creative(index, item) = decode(&packet).unwrap() else {
        panic!("creative slot")
    };
    let profile = syrust_engine::infra::profiles::Profile {
        cursor: item.clone(),
        enchantment_seed: Some(-1234),
        ..Default::default()
    };
    let restored: syrust_engine::infra::profiles::Profile =
        serde_json::from_slice(&serde_json::to_vec(&profile).unwrap()).unwrap();
    assert_eq!(restored.cursor, item);
    assert_eq!(restored.enchantment_seed, Some(-1234));
    assert_eq!(&slot(0, index, restored.cursor).body()[4..], &packet[3..]);
}
