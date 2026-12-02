use super::*;

pub(crate) fn store_end_crystals(
    template: &mut Template,
    provider: &crate::world::DimensionTerrain,
    seed: i64,
) -> io::Result<()> {
    let mut groups = BTreeMap::<ColumnPos, Vec<Value>>::new();
    for spike in provider.spikes() {
        let [x, y, z] = spike.bedrock();
        use md5::{Digest, Md5};
        let digest = Md5::digest(format!("EnderCrystal/{seed}/{x}/{y}/{z}").as_bytes());
        let uuid = uuid::Builder::from_md5_bytes(digest.into())
            .into_uuid()
            .as_u128();
        let fields = [
            ("id", Value::String("EnderCrystal".into())),
            (
                "Pos",
                Value::List(spike.crystal().map(Value::Double).to_vec()),
            ),
            ("Motion", Value::List(vec![Value::Double(0.); 3])),
            (
                "Rotation",
                Value::List(vec![Value::Float(spike.crystal_yaw), Value::Float(0.)]),
            ),
            ("UUIDMost", Value::Long((uuid >> 64) as i64)),
            ("UUIDLeast", Value::Long(uuid as i64)),
            ("Air", Value::Short(300)),
            ("Dimension", Value::Int(1)),
            ("Fire", Value::Short(0)),
            ("FallDistance", Value::Float(0.)),
            ("OnGround", Value::Byte(0)),
            ("PortalCooldown", Value::Int(0)),
            ("Invulnerable", Value::Byte(0)),
        ];
        groups
            .entry((x >> 4, z >> 4))
            .or_default()
            .push(Value::Compound(
                fields.into_iter().map(|(k, v)| (k.into(), v)).collect(),
            ));
    }
    for (pos, entities) in groups {
        let col = template
            .columns
            .entry(pos)
            .or_insert_with(|| provider.column(pos.0, pos.1));
        col.nbt = encode_column(pos, col, None, entities)?;
    }
    Ok(())
}
