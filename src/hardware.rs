use std::fs;
#[derive(Clone, Debug)]
pub struct RigModel {
    pub id: u32,
    pub name: String,
    pub status: String,
}
pub fn rig_models() -> Vec<RigModel> {
    include_str!("../assets/hamlib-models.tsv")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|line| {
            let mut fields = line.split('\t');
            Some(RigModel {
                id: fields.next()?.parse().ok()?,
                name: fields.next()?.into(),
                status: fields.next().unwrap_or("").into(),
            })
        })
        .collect()
}
pub fn serial_ports() -> Vec<String> {
    let mut ports: Vec<_> = fs::read_dir("/dev")
        .into_iter()
        .flatten()
        .flatten()
        .filter(|p| p.file_name().to_string_lossy().starts_with("cu."))
        .map(|p| p.path().to_string_lossy().into_owned())
        .collect();
    ports.sort_by_key(|p| (!p.contains("usb") && !p.contains("USB"), p.clone()));
    ports
}
