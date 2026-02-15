use super::{TileMap, editor::ObjectSpawn};

pub struct Level {
    pub(crate) tile_map: TileMap,
    pub(crate) object_spawns: Vec<ObjectSpawn>,
}

impl Level {
    pub fn from_file(path: &std::path::Path) -> Self {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();

        let mut zip_reader = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
        let tiles_file = zip_reader.by_path("tiles.csv").unwrap();
        let tile_map = TileMap::deserialize(tiles_file);

        let objects_file = zip_reader.by_path("objects.json").unwrap();
        let object_spawns = serde_json::from_reader(objects_file).unwrap();

        Self {
            tile_map,
            object_spawns,
        }
    }
}

impl Default for Level {
    fn default() -> Self {
        Self {
            tile_map: TileMap {
                tile_size: 8,
                width: 512,
                height: 512,
                tiles: vec![0; 256 * 256],
            },
            object_spawns: Default::default(),
        }
    }
}
