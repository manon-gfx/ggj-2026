pub mod background;
pub mod camera;
pub mod editor;
pub mod enemy;
pub mod level;
pub mod sprite;
pub mod tilemap;

use std::rc::Rc;

use crate::audio::Audio;
use crate::audio::sound::SoundTypes;
use crate::bitmap::{self, Bitmap, Font};
use crate::game::background::Background;
use crate::game::camera::{Camera, world_space_to_screen_space};
use crate::game::level::Level;
use crate::game::sprite::Sprite;
use editor::{EditorState, ObjectType};
use enemy::{Enemy, spawn_enemies};
use glam::*;

use serde::{Deserialize, Serialize};
use tilemap::{TileFlags, TileMap, TileSet};

const GRAVITY: f32 = 600.0;
const JUMP_IMPULSE: f32 = 150.0;
const JUMP_SUSTAIN: f32 = 350.0;
const MOVEMENT_ACCELERATION: f32 = 1500.0;
const MOVEMENT_SPEED_X: f32 = 100.0;
const FRICTION: f32 = 1500.0;
const PEAK_SCALE: f32 = 60.0;

const DEBUG_FREE_MASK_SWITCHING: bool = false;
const DEBUG_MASKS: bool = false;
const DEBUG_MODE: bool = false;
const ALLOW_EDITOR: bool = true;
const ALLOW_KEYBOAD_MODE: bool = true;
const ENABLE_AUDIO: bool = true;

#[derive(Debug)]
pub struct SaveState {
    pub player_position: Vec2,
    pub has_red_mask: bool,
    pub has_green_mask: bool,
    pub has_blue_mask: bool,
    pub color_mask: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(usize)]
pub enum Axis {
    LeftStickX,
    LeftStickY,
    // LeftZ,
    RightStickX,
    RightStickY,
    // RightZ,
    // DPadX,
    // DPadY,
    Count,
}

#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(usize)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    LeftCtrl,
    LeftShift,
    S,
    O,
    Space,
    LeftBracket,
    RightBracket,

    Key1,
    Key2,

    M,
    MusicC3,
    MusicCs3,
    MusicD3,
    MusicDs3,
    MusicE3,
    MusicF3,
    MusicFs3,
    MusicG3,
    MusicGs3,
    MusicA3,
    MusicAs3,
    MusicB3,
    MusicC4,
    MusicCs4,
    MusicD4,
    MusicDs4,
    MusicE4,

    MaskRed,
    MaskGreen,
    MaskBlue,
    Jump,

    EditorZoomIn,
    EditorZoomOut,

    Count,
}

#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(usize)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
    Count,
}

#[derive(Debug, Clone)]
struct InventoryMask {
    color: crate::bitmap::ColorChannel,
    sprite_inventory: Bitmap,
    sprite_inventory_activated: Bitmap,
    sprite_key_keyboard: Bitmap,
    sprite_key_controller: Bitmap,
}

#[derive(Debug, Clone)]
struct PlayerInventory {
    tile_size: i32,
    position_on_screen: Vec2,
    masks: Vec<InventoryMask>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Aabb {
    pub min: Vec2,
    pub max: Vec2,
}

impl Aabb {
    fn center(&self) -> Vec2 {
        (self.min + self.max) * 0.5
    }
    fn translate(&self, translation: Vec2) -> Self {
        Self {
            min: self.min + translation,
            max: self.max + translation,
        }
    }
    fn overlaps(&self, other: &Aabb) -> bool {
        self.min.x <= other.max.x
            && self.max.x > other.min.x
            && self.min.y <= other.max.y
            && self.max.y > other.min.y
    }
    fn point_intersects(&self, point: Vec2) -> bool {
        point.x >= self.min.x
            && point.x < self.max.x
            && point.y >= self.min.y
            && point.y < self.max.y
    }
}

fn draw_aabb_ws(screen: &mut Bitmap, aabb: &Aabb, camera: &Camera, color: u32) {
    let min = world_space_to_screen_space(aabb.min, camera);
    let max = world_space_to_screen_space(aabb.max, camera);

    screen.draw_rectangle(
        min.x as i32,
        min.y as i32,
        max.x as i32,
        max.y as i32,
        false,
        color,
    );
}
fn draw_aabb_ss(screen: &mut Bitmap, aabb: &Aabb, color: u32) {
    screen.draw_rectangle(
        aabb.min.x as i32,
        aabb.min.y as i32,
        aabb.max.x as i32,
        aabb.max.y as i32,
        false,
        color,
    );
}

#[derive(Debug, Clone)]
struct MaskObject {
    position: Vec2,
    aabb: Aabb,
    color: crate::bitmap::ColorChannel,
    sprite_scene: Rc<Bitmap>,
    visible: bool,
}
impl MaskObject {
    fn new(position: Vec2, color: crate::bitmap::ColorChannel, bitmap: Rc<Bitmap>) -> Self {
        const MASK_SPRITE_SIZE: f32 = 16.0;

        Self {
            position,
            aabb: Aabb {
                min: Vec2::ZERO,
                max: vec2(MASK_SPRITE_SIZE, MASK_SPRITE_SIZE) - 1.0,
            },
            color,
            sprite_scene: bitmap,
            visible: true,
        }
    }

    fn aabb_world_space(&self) -> Aabb {
        Aabb {
            min: self.aabb.min + self.position,
            max: self.aabb.max + self.position,
        }
    }
}

struct SaveGamePoint {
    position: Vec2,
    aabb: Aabb,
    sprite_save_off: Rc<Bitmap>,
    sprite_save_on: Rc<Bitmap>,
    activated: bool,
}
impl SaveGamePoint {
    fn new(position: Vec2, sprite_save_off: Rc<Bitmap>, sprite_save_on: Rc<Bitmap>) -> Self {
        Self {
            position,
            sprite_save_off,
            sprite_save_on,
            aabb: Aabb {
                min: Vec2::ZERO,
                max: vec2(7.0, 7.0),
            },
            activated: false,
        }
    }

    fn aabb_world_space(&self) -> Aabb {
        Aabb {
            min: self.aabb.min + self.position,
            max: self.aabb.max + self.position,
        }
    }
}

#[derive(Debug)]
struct Player {
    idle_sprite: Sprite,
    walk_sprite: Sprite,
    jump_sprite: Sprite,
    death_sprite: Sprite,
    win_sprite: Sprite,

    position: Vec2,
    velocity: Vec2,
    aabb: Aabb,
    on_ground: bool,
    is_jumping: bool,
    is_dead: bool,
    is_winner: bool,
}

impl Player {
    fn aabb_world_space(&self) -> Aabb {
        Aabb {
            min: self.aabb.min + self.position,
            max: self.aabb.max + self.position,
        }
    }

    fn tick(&mut self, delta_time: f32) {
        self.walk_sprite.tick(delta_time);

        if !self.on_ground {
            self.jump_sprite.tick(delta_time);
        } else {
            self.jump_sprite.t = 0.0;
        }

        if self.is_dead {
            self.death_sprite.tick(delta_time);
        }
        if self.is_winner {
            self.win_sprite.tick(delta_time);
        }
    }

    fn draw(&self, screen: &mut Bitmap, camera: &Camera, color_mask: u32) {
        let scale = vec2(if self.velocity.x < 0.0 { -1.0 } else { 1.0 }, 1.0) * camera.zoom;
        let screen_pos = world_space_to_screen_space(self.position, camera);

        if self.is_winner {
            self.win_sprite
                .draw_player(screen, screen_pos, scale, color_mask);
        } else if self.is_dead {
            self.death_sprite
                .draw_player(screen, screen_pos, scale, color_mask);
        } else if !self.on_ground {
            self.jump_sprite
                .draw_player(screen, screen_pos, scale, color_mask);
        } else if self.velocity.x.abs() < 0.001 {
            self.idle_sprite
                .draw_player(screen, screen_pos, scale, color_mask);
        } else {
            self.walk_sprite
                .draw_player(screen, screen_pos, scale, color_mask);
        }
    }
}

#[derive(Debug)]
pub struct InputState {
    pub mouse: Vec2,
    pub mouse_delta: Vec2,
    mouse_scroll_delta: Vec2,

    pub axis_state: [f32; Axis::Count as usize],

    pub key_state: [bool; Key::Count as usize],
    pub key_pressed: [bool; Key::Count as usize],
    pub key_released: [bool; Key::Count as usize],

    pub mouse_state: [bool; MouseButton::Count as usize], // is mouse currently pressed
    pub mouse_pressed: [bool; MouseButton::Count as usize], // was mouse just pressed
    pub mouse_released: [bool; MouseButton::Count as usize], // was mouse just release
}
impl Default for InputState {
    fn default() -> Self {
        Self {
            mouse: Vec2::default(),
            mouse_delta: Vec2::default(),
            mouse_scroll_delta: Vec2::default(),

            axis_state: [0.0; Axis::Count as usize],

            key_state: [false; Key::Count as usize],
            key_pressed: [false; Key::Count as usize],
            key_released: [false; Key::Count as usize],

            mouse_state: [false; MouseButton::Count as usize], // is mouse currently pressed
            mouse_pressed: [false; MouseButton::Count as usize], // was mouse just pressed
            mouse_released: [false; MouseButton::Count as usize], // was mouse just release
        }
    }
}
impl InputState {
    fn is_key_down(&self, key: Key) -> bool {
        self.key_state[key as usize]
    }
    fn is_key_pressed(&self, key: Key) -> bool {
        self.key_pressed[key as usize]
    }
    #[allow(dead_code)]
    fn is_key_released(&self, key: Key) -> bool {
        self.key_released[key as usize]
    }

    fn axis_state(&self, axis: Axis) -> f32 {
        self.axis_state[axis as usize]
    }

    fn is_mouse_down(&self, button: MouseButton) -> bool {
        self.mouse_state[button as usize]
    }
    fn is_mouse_pressed(&self, button: MouseButton) -> bool {
        self.mouse_pressed[button as usize]
    }
    #[allow(dead_code)]
    fn is_mouse_released(&self, button: MouseButton) -> bool {
        self.mouse_released[button as usize]
    }

    // Call at the end of every frame
    fn reset(&mut self) {
        self.mouse_delta = Vec2::ZERO;
        self.mouse_scroll_delta = Vec2::ZERO;

        self.key_pressed.fill(false);
        self.key_released.fill(false);

        self.mouse_pressed.fill(false);
        self.mouse_released.fill(false);
    }
}

pub struct Game {
    pub reset_game_bool_hack: bool,
    audio: Option<Audio>,
    music_mode: bool,

    font: Font,

    tile_set: TileSet,
    tile_map: TileMap,

    actual_camera: Vec2,
    camera: Camera,

    input_state: InputState,

    level: Level,
    editor_state: EditorState,

    background: Background,

    save_state: Option<SaveState>,

    mask_game_objects: Vec<MaskObject>,
    savepoint_objects: Vec<SaveGamePoint>,
    enemies: Vec<Enemy>,

    mask_red_bitmap: Rc<Bitmap>,
    mask_green_bitmap: Rc<Bitmap>,
    mask_blue_bitmap: Rc<Bitmap>,
    mask_golden_bitmap: Rc<Bitmap>,

    enemy_sprite_red: Sprite,
    enemy_sprite_green: Sprite,
    enemy_sprite_blue: Sprite,
    enemy_sprite_white: Sprite,

    sprite_save_off: Rc<Bitmap>,
    sprite_save_on: Rc<Bitmap>,

    died_position: Vec2,
    player: Player,
    player_inventory: PlayerInventory,
    is_player_walking: bool,
    was_player_walking: bool,
    time: f32,

    red_inventory_mask: InventoryMask,
    green_inventory_mask: InventoryMask,
    blue_inventory_mask: InventoryMask,

    player_uses_controller: bool,

    jump_key_hint_delay: f32,
    check_if_should_show_jump_key: bool,

    death_sequence_is_playing: bool,
    death_sequence_duration: f32,

    winning_sequence_is_playing: bool,
    winning_sequence_duration: f32,

    editor_mode: bool,

    color_mask: crate::bitmap::ColorChannel,
    lerp_color_mask: Vec3,
}

fn build_frame_list(
    sprite_sheet: &Bitmap,
    coords: &[(i32, i32)],
    size: (usize, usize),
) -> Vec<Bitmap> {
    coords
        .iter()
        .map(|(x, y)| {
            let mut bmp = Bitmap::new(size.0, size.1);
            sprite_sheet.draw_on(&mut bmp, -x, -y);
            bmp
        })
        .collect::<Vec<_>>()
}

impl Game {
    // consts
    const PLAYER_START_POS: Vec2 = vec2(2200.0, 2110.0);
    const START_COLOR_MASK: bitmap::ColorChannel = bitmap::BLACK;

    pub fn new() -> Self {
        let tile_sheet = Bitmap::load("assets/level_tiles_8x8.png");
        let coords = [
            // Terrain Blocks
            (32, 0),
            (32, 0),
            (32, 0),
            (32, 0),
            (32, 0),
            (32, 0),
            (32, 0),
            (32, 0),
            (32, 0),
            (32, 0),
            // Spikes
            (32, 16),
            (32, 16),
            (32, 16),
            (32, 16),
            (32, 16),
            (32, 16),
            (32, 16),
            (32, 16),
            (32, 16),
            (32, 16),
        ];
        let tile_colors = vec![
            bitmap::BLACK,
            bitmap::RED,
            bitmap::BLUE,
            bitmap::GREEN,
            bitmap::YELLOW,
            bitmap::CYAN,
            bitmap::MAGENTA,
            bitmap::GREY,
            bitmap::ORANGE,
            bitmap::PURPLE,
            bitmap::BLACK,
            bitmap::RED,
            bitmap::BLUE,
            bitmap::GREEN,
            bitmap::YELLOW,
            bitmap::CYAN,
            bitmap::MAGENTA,
            bitmap::GREY,
            bitmap::ORANGE,
            bitmap::PURPLE,
        ];
        let tile_types = vec![
            TileFlags::COLLISION,
            TileFlags::COLLISION | TileFlags::RED,
            TileFlags::COLLISION | TileFlags::BLUE,
            TileFlags::COLLISION | TileFlags::GREEN,
            TileFlags::COLLISION | TileFlags::RED | TileFlags::GREEN,
            TileFlags::COLLISION | TileFlags::GREEN | TileFlags::BLUE,
            TileFlags::COLLISION | TileFlags::RED | TileFlags::BLUE,
            TileFlags::COLLISION,
            TileFlags::COLLISION,
            TileFlags::COLLISION,
            TileFlags::SPIKE,
            TileFlags::SPIKE | TileFlags::RED,
            TileFlags::SPIKE | TileFlags::BLUE,
            TileFlags::SPIKE | TileFlags::GREEN,
            TileFlags::SPIKE | TileFlags::RED | TileFlags::GREEN,
            TileFlags::SPIKE | TileFlags::GREEN | TileFlags::BLUE,
            TileFlags::SPIKE | TileFlags::RED | TileFlags::BLUE,
            TileFlags::SPIKE,
            TileFlags::SPIKE,
            TileFlags::SPIKE,
        ];

        let mut tiles = build_frame_list(&tile_sheet, &coords, (8, 8));

        for (tile, flags) in tiles.iter_mut().zip(tile_types.iter()) {
            let mut mask = 0xff000000;
            if flags.contains(TileFlags::RED) {
                mask |= 0xff0000;
            }
            if flags.contains(TileFlags::GREEN) {
                mask |= 0x00ff00;
            }
            if flags.contains(TileFlags::BLUE) {
                mask |= 0x0000ff;
            }
            if !flags.intersects(TileFlags::WHITE) {
                mask |= 0xffffff;
            }
            for p in tile.pixels_mut() {
                *p &= mask;
            }
        }

        let mut aura_low = Bitmap::new(16, 16);
        for y in 0..aura_low.height {
            let v = y as f32 / aura_low.height as f32;
            for x in 0..aura_low.width {
                let u = x as f32 / aura_low.height as f32;
                let uv = vec2(u, v);
                let p = uv * 2.0 - 1.0;
                let brightness = (1.0 - (p.length_squared() * 1.2)).clamp(0.0, 1.0);
                // let brightness = (brightness * 8.0) as u32;
                aura_low.plot(x as i32, y as i32, (brightness * 384.0) as u32 | 0xff000000);
            }
        }
        let mut aura = Bitmap::new(256, 256);
        aura_low.draw_on_scaled(&mut aura, 0, 0, 16.0, 16.0);

        let mut aura_low = Bitmap::new(16, 16);
        for y in 0..aura_low.height {
            let v = y as f32 / aura_low.height as f32;
            for x in 0..aura_low.width {
                let u = x as f32 / aura_low.height as f32;
                let uv = vec2(u, v);
                let p = uv * 2.0 - 1.0;
                let brightness = (1.0 - (p.length_squared() * 5.0)).clamp(0.0, 1.0);
                aura_low.plot(x as i32, y as i32, (brightness * 150.0) as u32 | 0xff000000);
            }
        }

        let mut aura2 = Bitmap::new(256, 256);
        aura_low.draw_on_scaled(&mut aura2, 0, 0, 16.0, 16.0);

        let tile_set = TileSet {
            tiles,
            tile_types,
            tile_colors,
            aura,
            aura_low: aura2,
        };

        let level = Level::from_file(std::path::Path::new("assets/levels/level0.zip"));
        let tile_map = level.tile_map.clone();

        let mask_red_bitmap = Rc::new(Bitmap::load("assets/sprites/red_mask_in_scene.png"));
        let mask_green_bitmap = Rc::new(Bitmap::load("assets/sprites/green_mask_in_scene.png"));
        let mask_blue_bitmap = Rc::new(Bitmap::load("assets/sprites/blue_mask_in_scene.png"));
        let mask_golden_bitmap = Rc::new(Bitmap::load("assets/sprites/king_mask_in_scene.png"));

        // Game objects for masks
        let red_mask = MaskObject::new(
            vec2(2652.0, 2168.0),
            crate::bitmap::RED,
            mask_red_bitmap.clone(),
        );
        let green_mask = MaskObject::new(
            vec2(2037.0, 1872.0),
            crate::bitmap::GREEN,
            mask_green_bitmap.clone(),
        );
        let blue_mask = MaskObject::new(
            vec2(2503.0, 1872.0),
            crate::bitmap::BLUE,
            mask_blue_bitmap.clone(),
        );
        let golden_mask = MaskObject::new(
            vec2(2618.0, 2112.0),
            crate::bitmap::YELLOW,
            mask_golden_bitmap.clone(),
        );

        let sprite_save_off = Rc::new(Bitmap::load("assets/sprites/savepoint_off.png"));
        let sprite_save_on = Rc::new(Bitmap::load("assets/sprites/savepoint_on.png"));
        let save_point_icon = Bitmap::load("assets/sprites/savepoint_on.png");

        let savepoint_1 = SaveGamePoint::new(
            vec2(1809.0, 2176.0),
            sprite_save_off.clone(),
            sprite_save_on.clone(),
        );
        let savepoint_2 = SaveGamePoint::new(
            vec2(2105.0, 2013.0),
            sprite_save_off.clone(),
            sprite_save_on.clone(),
        );

        let player_sprite_sheet = Bitmap::load("assets/sprite/spritesheet_animation.png");

        let walk_frames = [
            (0, 16),
            (16, 16),
            (32, 16),
            (48, 16),
            (64, 16),
            (80, 16),
            (96, 16),
            (112, 16),
        ];
        let jump_frames = [(0, 80), (16, 80)];
        let win_frames = [
            (0, 100),
            (16, 100),
            (32, 100),
            (48, 100),
            (64, 100),
            (80, 100),
        ];

        let idle_sprite = Sprite {
            frames: build_frame_list(&player_sprite_sheet, &[(0, 0)], (16, 16)),
            frame_index: 0,
            t: 0.0,
            seconds_per_frame: 1.0 / 24.0,
        };
        let walk_sprite = Sprite {
            frames: build_frame_list(&player_sprite_sheet, &walk_frames, (16, 16)),
            frame_index: 0,
            t: 0.0,
            seconds_per_frame: 1.0 / 24.0,
        };
        let jump_sprite = Sprite {
            frames: build_frame_list(&player_sprite_sheet, &jump_frames, (16, 16)),
            frame_index: 0,
            t: 0.0,
            seconds_per_frame: 1.0 / 4.0,
        };
        let death_sprite = Sprite {
            frames: build_frame_list(&player_sprite_sheet, &[(0, 32)], (16, 16)), // TODO: Add anim
            frame_index: 0,
            t: 0.0,
            seconds_per_frame: 1.0 / 4.0,
        };
        let win_sprite = Sprite {
            frames: build_frame_list(&player_sprite_sheet, &win_frames, (16, 16)), // TODO: Own frames
            frame_index: 0,
            t: 0.0,
            seconds_per_frame: 1.0 / 12.0,
        };

        let enemy_sprite_sheet = Bitmap::load("assets/sprite/enemy_sprite.png");
        let enemy_sprite_white = Sprite {
            frames: build_frame_list(
                &enemy_sprite_sheet,
                &(0..8).map(|i| (i * 16, 0)).collect::<Vec<_>>(),
                (16, 8),
            ),
            frame_index: 0,
            t: 0.0,
            seconds_per_frame: 1.0 / 24.0,
        };
        let enemy_sprite_red = Sprite {
            frames: build_frame_list(
                &enemy_sprite_sheet,
                &(0..8).map(|i| (i * 16, 8)).collect::<Vec<_>>(),
                (16, 8),
            ),
            frame_index: 0,
            t: 0.0,
            seconds_per_frame: 1.0 / 24.0,
        };
        let enemy_sprite_green = Sprite {
            frames: build_frame_list(
                &enemy_sprite_sheet,
                &(0..8).map(|i| (i * 16, 16)).collect::<Vec<_>>(),
                (16, 8),
            ),
            frame_index: 0,
            t: 0.0,
            seconds_per_frame: 1.0 / 24.0,
        };
        let enemy_sprite_blue = Sprite {
            frames: build_frame_list(
                &enemy_sprite_sheet,
                &(0..8).map(|i| (i * 16, 24)).collect::<Vec<_>>(),
                (16, 8),
            ),
            frame_index: 0,
            t: 0.0,
            seconds_per_frame: 1.0 / 24.0,
        };

        let red_inventory_mask = InventoryMask {
            color: bitmap::RED,
            sprite_inventory: Bitmap::load("assets/sprites/red_mask_in_bag.png"),
            sprite_inventory_activated: Bitmap::load(
                "assets/sprites/red_mask_in_bag_activated.png",
            ),
            sprite_key_keyboard: Bitmap::load("assets/sprites/red-r.png"),
            sprite_key_controller: Bitmap::load("assets/sprites/red-b.png"),
        };
        let green_inventory_mask = InventoryMask {
            color: bitmap::GREEN,
            sprite_inventory: Bitmap::load("assets/sprites/green_mask_in_bag.png"),
            sprite_inventory_activated: Bitmap::load(
                "assets/sprites/green_mask_in_bag_activated.png",
            ),
            sprite_key_keyboard: Bitmap::load("assets/sprites/green-g.png"),
            sprite_key_controller: Bitmap::load("assets/sprites/green-a.png"),
        };
        let blue_inventory_mask = InventoryMask {
            color: bitmap::BLUE,
            sprite_inventory: Bitmap::load("assets/sprites/blue_mask_in_bag.png"),
            sprite_inventory_activated: Bitmap::load(
                "assets/sprites/blue_mask_in_bag_activated.png",
            ),
            sprite_key_keyboard: Bitmap::load("assets/sprites/blue-b.png"),
            sprite_key_controller: Bitmap::load("assets/sprites/blue-x.png"),
        };

        let mut game = Self {
            reset_game_bool_hack: false,
            audio: if ENABLE_AUDIO {
                Some(Audio::new())
            } else {
                None
            },
            music_mode: false,
            font: Font::new_default(),

            actual_camera: vec2(2000.0, 2000.0),
            camera: Camera {
                position: vec2(2000.0, 2000.0),
                zoom: 1.0,
            },

            input_state: InputState::default(),

            save_state: None,

            level,
            editor_state: EditorState::new(
                &enemy_sprite_sheet,
                save_point_icon,
                Bitmap::load("assets/sprites/red_mask_in_scene.png"),
                Bitmap::load("assets/sprites/green_mask_in_scene.png"),
                Bitmap::load("assets/sprites/blue_mask_in_scene.png"),
                Bitmap::load("assets/sprites/king_mask_in_scene.png"),
            ),

            background: Background::new(),
            tile_set,
            tile_map,

            // Add game objects
            mask_game_objects: vec![red_mask, green_mask, blue_mask, golden_mask],
            savepoint_objects: vec![savepoint_1, savepoint_2],
            enemies: vec![],

            mask_red_bitmap,
            mask_green_bitmap,
            mask_blue_bitmap,
            mask_golden_bitmap,

            enemy_sprite_white,
            enemy_sprite_red,
            enemy_sprite_green,
            enemy_sprite_blue,

            sprite_save_off,
            sprite_save_on,

            died_position: Vec2::ZERO,
            player: Player {
                idle_sprite,
                walk_sprite,
                jump_sprite,
                death_sprite,
                win_sprite,
                position: Self::PLAYER_START_POS,
                velocity: Vec2::ZERO,
                aabb: Aabb {
                    min: vec2(3.0, 5.0),
                    max: vec2(12.0, 15.0),
                },
                on_ground: false,
                is_jumping: false,
                is_dead: false,
                is_winner: false,
            },
            player_inventory: PlayerInventory {
                tile_size: 16,
                position_on_screen: vec2(0.0, 180.0),
                masks: Vec::new(),
            },
            is_player_walking: false,
            was_player_walking: false,
            time: 0.0,

            red_inventory_mask,
            green_inventory_mask,
            blue_inventory_mask,

            jump_key_hint_delay: 4.0,
            check_if_should_show_jump_key: true,

            player_uses_controller: true,

            death_sequence_duration: 1.5,
            death_sequence_is_playing: false,

            winning_sequence_duration: 5.0,
            winning_sequence_is_playing: false,

            color_mask: Self::START_COLOR_MASK,
            editor_mode: false,
            lerp_color_mask: Vec3::ZERO,
        };

        game.reset_game();
        game
    }

    pub fn reset_game(&mut self) {
        // Reset player
        self.player.position = Self::PLAYER_START_POS;
        self.player.on_ground = false;
        self.player.is_jumping = false;
        self.player.is_dead = false;
        self.player.is_winner = false;

        self.enemies = spawn_enemies(
            &self.enemy_sprite_white,
            &self.enemy_sprite_red,
            &self.enemy_sprite_green,
            &self.enemy_sprite_blue,
        );

        // Reset inventory
        self.player_inventory.masks.clear();

        // Reset game objects
        for mask in self.mask_game_objects.iter_mut() {
            mask.visible = true;
        }
        self.color_mask = Self::START_COLOR_MASK;

        // Reset death sequence
        self.death_sequence_duration = 1.5;
        self.death_sequence_is_playing = false;

        self.winning_sequence_duration = 5.0;
        self.winning_sequence_is_playing = false;

        self.restore_save_game();
    }

    pub fn restore_save_game(&mut self) {
        if let Some(save_state) = &self.save_state {
            self.player.position = save_state.player_position;
            if save_state.has_red_mask {
                self.player_inventory
                    .masks
                    .push(self.red_inventory_mask.clone());
                for mask in self.mask_game_objects.iter_mut() {
                    if mask.color == bitmap::RED {
                        mask.visible = false;
                    }
                }
            }
            if save_state.has_blue_mask {
                self.player_inventory
                    .masks
                    .push(self.blue_inventory_mask.clone());
                for mask in self.mask_game_objects.iter_mut() {
                    if mask.color == bitmap::BLUE {
                        mask.visible = false;
                    }
                }
            }
            if save_state.has_green_mask {
                self.player_inventory
                    .masks
                    .push(self.green_inventory_mask.clone());
                for mask in self.mask_game_objects.iter_mut() {
                    if mask.color == bitmap::GREEN {
                        mask.visible = false;
                    }
                }
            }
            self.color_mask = save_state.color_mask;
        }
    }

    pub(crate) fn on_mouse_moved(&mut self, x: f32, y: f32) {
        let new_mouse_pos = vec2(x, y);
        self.input_state.mouse_delta = new_mouse_pos - self.input_state.mouse;
        self.input_state.mouse = new_mouse_pos;
    }
    pub(crate) fn on_mouse_scrolled(&mut self, scroll_x: f32, scroll_y: f32) {
        self.input_state.mouse_scroll_delta = vec2(scroll_x, scroll_y);
    }
    pub(crate) fn on_mouse_button_down(&mut self, button: MouseButton, _x: f32, _y: f32) {
        self.input_state.mouse_state[button as usize] = true;
        self.input_state.mouse_pressed[button as usize] = true;
    }
    pub(crate) fn on_mouse_button_up(&mut self, button: MouseButton, _x: f32, _y: f32) {
        self.input_state.mouse_state[button as usize] = false;
        self.input_state.mouse_released[button as usize] = true;
    }
    pub(crate) fn on_key_down(&mut self, key: Key) {
        self.input_state.key_state[key as usize] = true;
        self.input_state.key_pressed[key as usize] = true;

        if self.music_mode
            && let Some(audio) = &self.audio
        {
            audio.key_sender.send((key, true)).unwrap();
        }

        match key {
            Key::Space => {
                self.editor_mode = (!self.editor_mode) && ALLOW_EDITOR;
                if !self.editor_mode {
                    self.camera.zoom = 1.0;

                    self.enemies.clear();
                    self.savepoint_objects.clear();

                    self.tile_map = self.level.tile_map.clone();
                    for spawn in self.level.object_spawns.iter() {
                        match spawn.object_type {
                            ObjectType::HedgehogWhite => {
                                self.enemies.push(Enemy::new(
                                    spawn.position,
                                    false,
                                    &self.enemy_sprite_white,
                                    0xffffff,
                                ));
                            }
                            ObjectType::HedgehogRed => {
                                self.enemies.push(Enemy::new(
                                    spawn.position,
                                    false,
                                    &self.enemy_sprite_red,
                                    bitmap::RED,
                                ));
                            }
                            ObjectType::HedgehogGreen => {
                                self.enemies.push(Enemy::new(
                                    spawn.position,
                                    false,
                                    &self.enemy_sprite_green,
                                    bitmap::GREEN,
                                ));
                            }
                            ObjectType::HedgehogBlue => {
                                self.enemies.push(Enemy::new(
                                    spawn.position,
                                    false,
                                    &self.enemy_sprite_blue,
                                    bitmap::BLUE,
                                ));
                            }
                            ObjectType::Savepoint => {
                                self.savepoint_objects.push(SaveGamePoint::new(
                                    spawn.position,
                                    self.sprite_save_off.clone(),
                                    self.sprite_save_on.clone(),
                                ));
                            }
                            ObjectType::MaskRed => self.mask_game_objects.push(MaskObject::new(
                                spawn.position,
                                bitmap::RED,
                                self.mask_red_bitmap.clone(),
                            )),
                            ObjectType::MaskGreen => self.mask_game_objects.push(MaskObject::new(
                                spawn.position,
                                bitmap::GREEN,
                                self.mask_green_bitmap.clone(),
                            )),
                            ObjectType::MaskBlue => self.mask_game_objects.push(MaskObject::new(
                                spawn.position,
                                bitmap::BLUE,
                                self.mask_blue_bitmap.clone(),
                            )),
                            ObjectType::MaskGold => self.mask_game_objects.push(MaskObject::new(
                                spawn.position,
                                bitmap::YELLOW,
                                self.mask_golden_bitmap.clone(),
                            )),
                        }
                    }
                }
            }
            Key::M => self.music_mode = (!self.music_mode) && ALLOW_KEYBOAD_MODE,
            _ => {}
        }
    }
    pub(crate) fn on_key_up(&mut self, key: Key) {
        self.input_state.key_state[key as usize] = false;
        self.input_state.key_released[key as usize] = true;

        if self.music_mode
            && let Some(audio) = &self.audio
        {
            audio.key_sender.send((key, false)).unwrap();
        }
    }

    pub(crate) fn on_axis_change(&mut self, axis: Axis, value: f32) {
        self.input_state.axis_state[axis as usize] = value;
    }

    pub fn set_color_mask(&mut self, color_channel: crate::bitmap::ColorChannel) {
        self.color_mask = color_channel;
    }

    pub fn toggle_color_mask(&mut self, color_channel: crate::bitmap::ColorChannel) {
        if self.color_mask & color_channel != 0 {
            self.remove_color_mask(color_channel);
        } else {
            self.add_color_mask(color_channel);
        }
    }

    pub fn add_color_mask(&mut self, color_channel: crate::bitmap::ColorChannel) {
        self.color_mask |= color_channel;
    }

    pub fn remove_color_mask(&mut self, color_channel: crate::bitmap::ColorChannel) {
        self.color_mask ^= color_channel;
    }

    pub fn build_save_state(&self) -> SaveState {
        SaveState {
            player_position: self.player.position,
            has_red_mask: self
                .player_inventory
                .masks
                .iter()
                .any(|mask| mask.color == bitmap::RED),
            has_green_mask: self
                .player_inventory
                .masks
                .iter()
                .any(|mask| mask.color == bitmap::GREEN),
            has_blue_mask: self
                .player_inventory
                .masks
                .iter()
                .any(|mask| mask.color == bitmap::BLUE),
            color_mask: self.color_mask,
        }
    }

    pub fn tick(&mut self, delta_time: f32, screen: &mut Bitmap) {
        let delta_time = delta_time.min(1.0 / 30.0);
        self.time += delta_time;

        screen.clear(0);

        let screen_offset = vec2(128.0, 104.0 + 32.0);
        let target = if self.player.is_dead {
            Aabb {
                min: self.player.aabb.min + self.died_position,
                max: self.player.aabb.max + self.died_position,
            }
            .center()
                - screen_offset
        } else {
            let target = self.player.aabb_world_space().center() - screen_offset;
            let target = target + self.player.velocity * vec2(0.35, 0.1);
            let peak = vec2(
                self.input_state.axis_state(Axis::RightStickX),
                -self.input_state.axis_state(Axis::RightStickY),
            );
            target + peak * PEAK_SCALE
        };
        self.actual_camera = self.actual_camera.lerp(target, delta_time * 4.0);

        if !self.editor_mode {
            self.camera.position = self.actual_camera.round()
        }

        {
            let r = ((self.color_mask >> 16) & 0xff) as f32 / 255.0;
            let g = ((self.color_mask >> 8) & 0xff) as f32 / 255.0;
            let b = ((self.color_mask) & 0xff) as f32 / 255.0;
            self.lerp_color_mask = self.lerp_color_mask.lerp(vec3(r, g, b), delta_time * 5.0);
        }

        let color_mask_uvec3 = (self.lerp_color_mask * 8.0).as_uvec3() * 32;

        if let Some(audio) = &self.audio {
            audio.color_mask_sender.send(color_mask_uvec3).unwrap();
        }

        let lerped_color_mask =
            color_mask_uvec3.x << 16 | color_mask_uvec3.y << 8 | color_mask_uvec3.z | 0xff000000;

        let aura_translation =
            world_space_to_screen_space(self.player.position, &self.camera) - vec2(128.0, 128.0);
        let aura_translation = aura_translation.as_ivec2();

        self.background.draw(
            screen,
            self.camera.position,
            lerped_color_mask,
            &self.tile_set.aura_low,
            &self.tile_set.aura,
            aura_translation,
        );

        if self.editor_mode {
            self.level
                .tile_map
                .editor_draw(&self.tile_set, screen, &self.camera);
        } else {
            self.tile_map.draw(
                &self.tile_set,
                screen,
                self.camera.position,
                lerped_color_mask,
                aura_translation,
            );
        }

        // draw inventory on top
        // TODO: Could make inventory-overlay its own bitmap and draw items on that and then draw the inventory on the screen
        if self.editor_mode {
            screen.draw_str(&self.font, "editor_mode", 191, 10, 0xffff00);
            screen.draw_str(
                &self.font,
                &format!("{:?}", &self.editor_state.editor_mode),
                191,
                30,
                0xffff00,
            );
            screen.draw_str(
                &self.font,
                &format!("zoom: {}", self.camera.zoom),
                191,
                20,
                0xffff00,
            );
            self.editor_state.tick(
                delta_time,
                screen,
                &mut self.level,
                &self.tile_set,
                &mut self.camera,
                &self.input_state,
            );
        } else {
            for i in 0..self.player_inventory.masks.len() {
                if self.player_inventory.masks[i].color == self.color_mask {
                    self.player_inventory.masks[i]
                        .sprite_inventory_activated
                        .draw_on(
                            screen,
                            self.player_inventory.position_on_screen.x as i32
                                + (i as i32 + 1) * self.player_inventory.tile_size,
                            self.player_inventory.position_on_screen.y as i32,
                        );
                } else {
                    self.player_inventory.masks[i].sprite_inventory.draw_on(
                        screen,
                        self.player_inventory.position_on_screen.x as i32
                            + (i as i32 + 1) * self.player_inventory.tile_size,
                        self.player_inventory.position_on_screen.y as i32,
                    );
                }

                // Draw key hint
                if self.player_uses_controller {
                    self.player_inventory.masks[i]
                        .sprite_key_controller
                        .draw_on(
                            screen,
                            self.player_inventory.position_on_screen.x as i32
                                + (i as i32 + 1) * self.player_inventory.tile_size,
                            self.player_inventory.position_on_screen.y as i32 + 12,
                        )
                } else {
                    self.player_inventory.masks[i].sprite_key_keyboard.draw_on(
                        screen,
                        self.player_inventory.position_on_screen.x as i32
                            + (i as i32 + 1) * self.player_inventory.tile_size,
                        self.player_inventory.position_on_screen.y as i32 + 12,
                    )
                }
            }
        }

        for enemy in self.enemies.iter_mut() {
            enemy.tick(delta_time, &self.tile_map, &self.tile_set);

            if (!enemy.is_colored() || (self.color_mask & enemy.color_mask) & 0xffffff != 0)
                && self
                    .player
                    .aabb_world_space()
                    .overlaps(&enemy.hitbox_aabb_world_space())
            {
                self.player.is_dead = true;
            }

            enemy.draw(
                screen,
                &self.camera,
                lerped_color_mask & 0xffffff,
                &self.tile_set.aura_low,
                &self.tile_set.aura,
                aura_translation,
            );
        }

        // If we won, play winning sequence
        if self.player.is_winner {
            // Just won
            self.winning_sequence_duration -= delta_time;
            screen.draw_str(&self.font, "U WON :)", 100, 50, bitmap::GREEN);

            if self.winning_sequence_duration < 0.0 {
                self.reset_game_bool_hack = true;
                // self.reset_game();
            } else {
                self.player.tick(delta_time);
                self.player.draw(screen, &self.camera, self.color_mask); // draw with golden mask

                // TODO: I was thinking we could lerp to bigger scale & higher position but it needs fixing with aligning with pixels --> looks jerky now
                // Lerp to pos
                // let start_pos = self.player.position;
                // let player_pos = desired_position.lerp(start_pos, self.winning_sequence_duration / (2.5 * 2.0)); // lerping the wrong way

                // // Draw
                // let scale = vec2(if self.player.velocity.x < 0.0 { -1.0 } else { 1.0 }, 1.0);
                // let start_scale = 1.0;
                // let scale_scalar = desired_scale_scalar.lerp(start_scale, self.winning_sequence_duration / (2.5 * 2.0)); // lerping the wrong way

                // let screen_pos = world_space_to_screen_space(player_pos, self.camera);
                // // self.player.tick(delta_time);
                // self.player.win_sprite
                //     .draw_player(screen, screen_pos, scale * scale_scalar, 0xffff00); // draw with golden mask
            }
            return;
        }

        if !DEBUG_MODE {
            // If we are death, play fixed death sequence and restart the game
            if self.player.is_dead {
                // just died
                if !self.death_sequence_is_playing {
                    self.died_position = self.player.position;
                    self.player.velocity.y = -2.0 * JUMP_IMPULSE;
                    self.death_sequence_is_playing = true;

                    if let Some(audio) = &self.audio {
                        audio
                            .sfx_sender
                            .send((SoundTypes::DeathSound, true))
                            .unwrap();
                    }
                }
                self.death_sequence_duration -= delta_time;
                screen.draw_str(&self.font, "U DIED :(", 100, 50, bitmap::RED);

                if self.death_sequence_duration < 0.0 {
                    self.reset_game();
                } else {
                    self.player.velocity.y += GRAVITY * delta_time;
                    self.player.position.y += self.player.velocity.y * delta_time;
                    self.player.tick(delta_time);
                    self.player.draw(screen, &self.camera, self.color_mask);
                }
                return;
            }
        }

        // Some things we only need to do if we aren't dead
        if !self.editor_mode {
            // Draw key hint if we didnt jump yet
            if self.check_if_should_show_jump_key {
                self.jump_key_hint_delay -= delta_time;

                // after x seconds of no jumping, show key
                if self.jump_key_hint_delay < 0.0 {
                    if self.player_uses_controller {
                        screen.draw_str(&self.font, "Press (Y) to jump", 80, 60, 0xdcaf00);
                    } else {
                        screen.draw_str(&self.font, "Press (Z) to jump", 80, 60, 0xdcaf00);
                    }
                }
            }

            self.is_player_walking = false;

            let mut movement_axis = self.input_state.axis_state(Axis::LeftStickX);
            if movement_axis.abs() < 0.2 {
                // keyboard input
                if self.input_state.is_key_down(Key::Left) {
                    movement_axis -= 1.0;
                }
                if self.input_state.is_key_down(Key::Right) {
                    movement_axis += 1.0;
                }
            }

            // do game things here
            if movement_axis < 0.0 {
                self.player.velocity.x = self.player.velocity.x.min(0.0);
                self.player.velocity.x += MOVEMENT_ACCELERATION * delta_time * movement_axis;

                if self.player.on_ground {
                    self.is_player_walking = true;
                }
            }
            if movement_axis > 0.0 {
                self.player.velocity.x = self.player.velocity.x.max(0.0);
                self.player.velocity.x += MOVEMENT_ACCELERATION * delta_time * movement_axis;

                if self.player.on_ground {
                    self.is_player_walking = true;
                }
            }

            if movement_axis == 0.0 {
                if self.player.velocity.x > 0.0 {
                    self.player.velocity.x -= self.player.velocity.x.min(FRICTION * delta_time);
                }
                if self.player.velocity.x < 0.0 {
                    self.player.velocity.x -= (-self.player.velocity.x).min(-FRICTION * delta_time);
                }
            }

            self.player.velocity.x = self
                .player
                .velocity
                .x
                .clamp(-MOVEMENT_SPEED_X, MOVEMENT_SPEED_X);

            if self.input_state.is_key_pressed(Key::Jump) && self.player.on_ground {
                // If you jump, don't show keyhint
                self.check_if_should_show_jump_key = false;

                self.player.velocity.y = -JUMP_IMPULSE;
                self.player.is_jumping = true;

                if let Some(audio) = &self.audio {
                    audio
                        .sfx_sender
                        .send((SoundTypes::JumpSound, true))
                        .unwrap();
                }
            }
            if self.input_state.is_key_down(Key::Jump) {
                // If you jump, don't show keyhint
                self.check_if_should_show_jump_key = false;
                if self.player.is_jumping {
                    self.player.velocity.y -= JUMP_SUSTAIN * delta_time;
                }
            } else {
                self.player.is_jumping = false;
            }

            if DEBUG_MASKS {
                if self.input_state.is_key_pressed(Key::MaskRed) {
                    self.toggle_color_mask(0xff0000);
                }
                if self.input_state.is_key_pressed(Key::MaskGreen) {
                    self.toggle_color_mask(0x00ff00);
                }
                if self.input_state.is_key_pressed(Key::MaskBlue) {
                    self.toggle_color_mask(0x0000ff);
                }
            } else if DEBUG_FREE_MASK_SWITCHING {
                if self.input_state.is_key_pressed(Key::MaskRed) {
                    self.set_color_mask(0xff0000);
                }
                if self.input_state.is_key_pressed(Key::MaskGreen) {
                    self.set_color_mask(0x00ff00);
                }
                if self.input_state.is_key_pressed(Key::MaskBlue) {
                    self.set_color_mask(0x0000ff);
                }
                if self.input_state.is_key_pressed(Key::Down) {
                    self.set_color_mask(0x0);
                }
            } else {
                // Current situ: activating a new mask disables old mask (can't wear two masks)
                if self.input_state.is_key_pressed(Key::MaskRed)
                    && let Some(red_mask) = self
                        .player_inventory
                        .masks
                        .iter()
                        .find(|&x| x.color == bitmap::RED)
                {
                    // self.toggle_color_mask(red_mask.color);
                    self.set_color_mask(red_mask.color);
                }
                if self.input_state.is_key_pressed(Key::MaskGreen)
                    && let Some(green_mask) = self
                        .player_inventory
                        .masks
                        .iter()
                        .find(|&x| x.color == bitmap::GREEN)
                {
                    // self.toggle_color_mask(green_mask.color);
                    self.set_color_mask(green_mask.color);
                }
                if self.input_state.is_key_pressed(Key::MaskBlue)
                    && let Some(blue_mask) = self
                        .player_inventory
                        .masks
                        .iter()
                        .find(|&x| x.color == bitmap::BLUE)
                {
                    // self.toggle_color_mask(blue_mask.color);
                    self.set_color_mask(blue_mask.color);
                }
            }

            self.player.velocity.y += GRAVITY * delta_time;

            // Speed limit!
            self.player.velocity = self
                .player
                .velocity
                .clamp(vec2(-242.0, -242.0), vec2(242.0, 242.0));

            // self.player.position += self.player.velocity * delta_time;

            self.player.position.x += self.player.velocity.x * delta_time;
            {
                let aabb_ws = self.player.aabb_world_space();
                let samples_positions_left = [
                    vec2(aabb_ws.min.x, aabb_ws.min.y),
                    vec2(aabb_ws.min.x, aabb_ws.center().y),
                    vec2(aabb_ws.min.x, aabb_ws.max.y - 1.0),
                ];
                let tiles_left = [
                    self.tile_map.sample_tile_type_ws(
                        samples_positions_left[0],
                        &self.tile_set.tile_types,
                        &self.tile_set.tile_colors,
                        self.color_mask,
                    ),
                    self.tile_map.sample_tile_type_ws(
                        samples_positions_left[1],
                        &self.tile_set.tile_types,
                        &self.tile_set.tile_colors,
                        self.color_mask,
                    ),
                    self.tile_map.sample_tile_type_ws(
                        samples_positions_left[2],
                        &self.tile_set.tile_types,
                        &self.tile_set.tile_colors,
                        self.color_mask,
                    ),
                ];

                let samples_positions_right = [
                    vec2(aabb_ws.max.x, aabb_ws.min.y),
                    vec2(aabb_ws.max.x, aabb_ws.center().y),
                    vec2(aabb_ws.max.x, aabb_ws.max.y - 1.0),
                ];
                let tiles_right = [
                    self.tile_map.sample_tile_type_ws(
                        samples_positions_right[0],
                        &self.tile_set.tile_types,
                        &self.tile_set.tile_colors,
                        self.color_mask,
                    ),
                    self.tile_map.sample_tile_type_ws(
                        samples_positions_right[1],
                        &self.tile_set.tile_types,
                        &self.tile_set.tile_colors,
                        self.color_mask,
                    ),
                    self.tile_map.sample_tile_type_ws(
                        samples_positions_right[2],
                        &self.tile_set.tile_types,
                        &self.tile_set.tile_colors,
                        self.color_mask,
                    ),
                ];
                let tile_collision_left =
                    tiles_left.iter().any(|a| a.contains(TileFlags::COLLISION));
                let tile_collision_right =
                    tiles_right.iter().any(|a| a.contains(TileFlags::COLLISION));

                if tiles_left
                    .iter()
                    .chain(tiles_right.iter())
                    .any(|a| a.contains(TileFlags::SPIKE))
                {
                    self.player.is_dead = true;
                }

                if tile_collision_left {
                    self.player.velocity.x = self.player.velocity.x.max(0.0);
                    let tile_size = self.tile_map.tile_size as f32;
                    let limit =
                        (self.player.aabb_world_space().min.x / tile_size).ceil() * tile_size;
                    let offset = -self.player.aabb.min.x;
                    self.player.position.x = self.player.position.x.max(offset + limit);
                }
                if tile_collision_right {
                    self.player.velocity.x = self.player.velocity.x.min(0.0);

                    let tile_size = self.tile_map.tile_size as f32;
                    let limit =
                        (self.player.aabb_world_space().max.x / tile_size).floor() * tile_size;
                    let offset = -self.player.aabb.max.x - 1.0;
                    self.player.position.x = self.player.position.x.min(offset + limit);
                }
            }

            // Move player out of tile map
            self.player.position.y += self.player.velocity.y * delta_time;
            {
                let aabb_ws = self.player.aabb_world_space();

                let samples_positions_below = [
                    vec2(aabb_ws.min.x, aabb_ws.max.y + 0.99999),
                    vec2(aabb_ws.center().x, aabb_ws.max.y + 0.99999),
                    vec2(aabb_ws.max.x - 1.0, aabb_ws.max.y + 0.99999),
                ];

                let tiles_below = [
                    self.tile_map.sample_tile_type_ws(
                        samples_positions_below[0],
                        &self.tile_set.tile_types,
                        &self.tile_set.tile_colors,
                        self.color_mask,
                    ),
                    self.tile_map.sample_tile_type_ws(
                        samples_positions_below[1],
                        &self.tile_set.tile_types,
                        &self.tile_set.tile_colors,
                        self.color_mask,
                    ),
                    self.tile_map.sample_tile_type_ws(
                        samples_positions_below[2],
                        &self.tile_set.tile_types,
                        &self.tile_set.tile_colors,
                        self.color_mask,
                    ),
                ];

                let samples_positions_above = [
                    vec2(aabb_ws.min.x, aabb_ws.min.y),
                    vec2(aabb_ws.center().x, aabb_ws.min.y),
                    vec2(aabb_ws.max.x - 1.0, aabb_ws.min.y),
                ];
                let tiles_above = [
                    self.tile_map.sample_tile_type_ws(
                        samples_positions_above[0],
                        &self.tile_set.tile_types,
                        &self.tile_set.tile_colors,
                        self.color_mask,
                    ),
                    self.tile_map.sample_tile_type_ws(
                        samples_positions_above[1],
                        &self.tile_set.tile_types,
                        &self.tile_set.tile_colors,
                        self.color_mask,
                    ),
                    self.tile_map.sample_tile_type_ws(
                        samples_positions_above[2],
                        &self.tile_set.tile_types,
                        &self.tile_set.tile_colors,
                        self.color_mask,
                    ),
                ];

                let tile_collision_below =
                    tiles_below.iter().any(|a| a.contains(TileFlags::COLLISION));
                let tile_collision_above =
                    tiles_above.iter().any(|a| a.contains(TileFlags::COLLISION));

                if tiles_above
                    .iter()
                    .chain(tiles_below.iter())
                    .any(|a| a.contains(TileFlags::SPIKE))
                {
                    self.player.is_dead = true;
                }

                if tile_collision_above {
                    self.player.velocity.y = self.player.velocity.y.max(0.0);

                    let tile_size = self.tile_map.tile_size as f32;
                    let limit =
                        (self.player.aabb_world_space().min.y / tile_size).ceil() * tile_size;
                    let offset = -self.player.aabb.min.y;
                    self.player.position.y = self.player.position.y.max(offset + limit);

                    self.player.is_jumping = false;
                }
                if tile_collision_below {
                    self.player.velocity.y = self.player.velocity.y.min(0.0);

                    let tile_size = self.tile_map.tile_size as f32;
                    let limit = ((self.player.aabb_world_space().max.y + 0.99999) / tile_size)
                        .floor()
                        * tile_size;
                    let offset = -self.player.aabb.max.y - 1.0;

                    self.player.position.y = self.player.position.y.min(offset + limit);

                    self.player.is_jumping = false;
                }
                self.player.on_ground = tile_collision_below;
            }
            self.player.tick(delta_time);

            if self.is_player_walking && !self.was_player_walking {
                // send signal to start playing walking sound
                if let Some(audio) = &self.audio {
                    audio
                        .sfx_sender
                        .send((SoundTypes::FootstepSound, true))
                        .unwrap();
                }
            } else if self.was_player_walking && !self.is_player_walking {
                // send signal to stop playing walking sound
                if let Some(audio) = &self.audio {
                    audio
                        .sfx_sender
                        .send((SoundTypes::FootstepSound, false))
                        .unwrap();
                }
            }

            self.was_player_walking = self.is_player_walking;
        }

        self.player.draw(screen, &self.camera, self.color_mask);

        // Loop over savepoints
        let mut should_save = false;
        for savepoint in self.savepoint_objects.iter_mut() {
            let pos: Vec2 = world_space_to_screen_space(savepoint.position, &self.camera);
            if savepoint.activated {
                savepoint
                    .sprite_save_on
                    .draw_on(screen, pos.x as i32, pos.y as i32);
            } else {
                savepoint
                    .sprite_save_off
                    .draw_on(screen, pos.x as i32, pos.y as i32);
            }
            // Save and turn on if position overlaps with player
            if savepoint
                .aabb_world_space()
                .overlaps(&self.player.aabb_world_space())
            {
                if !savepoint.activated {
                    savepoint.activated = true;
                    savepoint
                        .sprite_save_on
                        .draw_on(screen, pos.x as i32, pos.y as i32);

                    if let Some(audio) = &self.audio {
                        audio
                            .sfx_sender
                            .send((SoundTypes::PickupSound, true))
                            .unwrap();
                    }
                };

                should_save = true;
            }
        }

        // Loop over masks
        for mask in self.mask_game_objects.iter_mut() {
            if mask.visible {
                let pos = world_space_to_screen_space(mask.position, &self.camera);
                mask.sprite_scene.draw_on_scaled(
                    screen,
                    pos.x as i32,
                    pos.y as i32,
                    self.camera.zoom,
                    self.camera.zoom,
                );

                // Add to collection
                if mask
                    .aabb_world_space()
                    .overlaps(&self.player.aabb_world_space())
                {
                    self.color_mask = mask.color;
                    mask.visible = false;

                    // Special case for the golden mask
                    if mask.color == bitmap::YELLOW {
                        self.player.is_winner = true;
                        return;
                    }

                    self.player_inventory.masks.push(match mask.color {
                        bitmap::RED => self.red_inventory_mask.clone(),
                        bitmap::GREEN => self.green_inventory_mask.clone(),
                        bitmap::BLUE => self.blue_inventory_mask.clone(),
                        _ => panic!("No matching inventory mask for mask object color"),
                    });

                    if let Some(audio) = &self.audio {
                        audio
                            .sfx_sender
                            .send((SoundTypes::PickupSound, true))
                            .unwrap();
                    }
                }
            }
        }

        if should_save {
            self.save_state = Some(self.build_save_state());
        }

        if DEBUG_MODE {
            screen.draw_str(
                &self.font,
                &format!("delta time: {:.5} s", delta_time),
                10,
                10,
                0xffff00,
            );

            screen.draw_str(
                &self.font,
                &format!("player position: {}", self.player.position),
                10,
                20,
                0xffff00,
            );
        }
        // reset state
        self.input_state.reset();
    }
}
