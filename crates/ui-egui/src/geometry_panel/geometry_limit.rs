/// What the Geometry mask tool limits a layer without a mask by
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GeometryLimit {
    #[default]
    UvTiles,
    MeshParts,
}
