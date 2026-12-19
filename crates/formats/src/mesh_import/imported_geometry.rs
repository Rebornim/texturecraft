use texturecraft_geom::Mesh;

/// A mesh read for a project that keeps its own cameras ([`super::import_mesh_geometry`])
#[derive(Clone, Debug, PartialEq)]
pub struct ImportedGeometry {
    pub mesh: Mesh,
    /// The length one unit of the file has in `mesh`: FBX, COLLADA and USD files are read in metres, the rest as they are
    pub unit_length: f32,
}
