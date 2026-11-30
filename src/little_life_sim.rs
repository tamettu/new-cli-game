use minifb::Icon::Buffer;
use minifb::Window;
use minifb::WindowOptions;
use rayon::iter::IndexedParallelIterator;
use rayon::iter::IntoParallelRefIterator;
use rayon::iter::IntoParallelRefMutIterator;
use rayon::iter::ParallelIterator;
use std::thread;
use std::time::Duration;

use crate::config;
use crate::creature::CoorCreature;
use crate::creature::Creature;
use crate::creature::Gender;
use crate::creature::Gender::Nonbinary;
use crate::creature::Specie;
use crate::creature::TrophicLevel;
use crate::creature::TrophicLevel::Producer;
use crate::creature::TrophicLevel::Top;
use crate::game_tools;
use crate::game_tools::CoorUsize;
use crate::game_tools::debug_tamettu;
use crate::game_tools::log_tamettu;
use crate::game_tools::logln_tamettu;
use crate::game_tools::logln_tamettu_clean;
use crate::gen_map;
#[derive(Copy, Clone, Debug)]
pub enum Movement {
    Eat,
    Atk,
    Walk,
    Mating,
    Gone,
}
#[derive(Copy, Clone)]
pub struct ActorMovement {
    pub actor_pos: CoorUsize,
    pub action: Movement,
    pub target_pos: Option<CoorUsize>,
}
impl ActorMovement {
    pub fn new(actor_pos: CoorUsize, action: Movement, target_pos: Option<CoorUsize>) -> Self {
        ActorMovement {
            actor_pos,
            action,
            target_pos,
        }
    }
}
pub struct SimulationMap {
    pub sim_map: gen_map::GameMap,
    creatures: Vec<Option<Creature>>,
    species: Vec<Specie>,
    pub buffer: Vec<u32>,
}
impl SimulationMap {
    pub fn new(width: usize, height: usize, species: Vec<Specie>) -> Self {
        let sim_map = gen_map::GameMap::new(width, height);
        let creatures = vec![None; width * height];
        let buffer = vec![0; width * height];
        SimulationMap {
            sim_map,
            creatures,
            species,
            buffer,
        }
    }
    pub fn show_gui(&self, window: &mut Window) {
        window
            .update_with_buffer(&self.buffer, self.sim_map.width, self.sim_map.height)
            .unwrap();
    }
    fn is_target_out_of_map(&self, target_pos: CoorUsize) -> bool {
        target_pos.x >= self.sim_map.width || target_pos.y >= self.sim_map.height
    }
    fn is_target_empty(&self, target_pos: CoorUsize) -> bool {
        let target = self.creatures[target_pos.to_index(self.sim_map.width)];
        target.is_none()
        // || target.is_some_and(|t| self.species[t.sid as usize].trophic_level == Producer)
    }

    pub fn new_creature(&mut self, target: Creature) -> Result<(), ()> {
        if self.is_target_out_of_map(target.pos) || !self.is_target_empty(target.pos) {
            return Err(());
        }
        self.creatures[target.pos.to_index(self.sim_map.width)] = Some(target);
        self.sim_map.change_str_map_val(
            &target.pos,
            &self.species[target.sid as usize].icon.to_string(),
        );
        self.buffer[target.pos.to_index(self.sim_map.width)] =
            self.species[target.sid as usize].color_for_gui;
        Ok(())
    }
    fn change_coor(&mut self, actor: Creature, target_pos: CoorUsize) {
        if self.is_target_out_of_map(target_pos) {
            return;
        }
        self.del_creature(actor.pos);
        let mut new_creature = actor;
        new_creature.pos = target_pos;
        let _ = self.new_creature(new_creature);
    }
    fn del_creature(&mut self, target_pos: CoorUsize) {
        if self.is_target_out_of_map(target_pos) {
            return;
        }
        self.sim_map
            .change_str_map_val(&target_pos, config::EMPTY_ICON);
        self.creatures[target_pos.to_index(self.sim_map.width)] = None;
        self.buffer[target_pos.to_index(self.sim_map.width)] = 0;
    }
    fn get_creatures_only(&self) -> Vec<&Creature> {
        self.creatures.par_iter().flatten().collect()
    }
    fn atk(&mut self, actor_pos: CoorUsize, target_pos: CoorUsize) {
        let Some(target) = self.creatures[target_pos.to_index(self.sim_map.width)].as_ref() else {
            return;
        };
        let Some(actor) = self.creatures[actor_pos.to_index(self.sim_map.width)].as_ref() else {
            return;
        };
        if actor.energy_left == 0 || target.hp_left == 0 {
            return;
        }
        let damage = (self.species[target.sid as usize].max_hp as f32 * 0.4) as usize + 1;
        if let Some(actor) = self.creatures[actor_pos.to_index(self.sim_map.width)].as_mut() {
            actor.energy_left -= 1;
        }
        if let Some(target) = self.creatures[target_pos.to_index(self.sim_map.width)].as_mut() {
            target.hp_left = target.hp_left.saturating_sub(damage);
        }
    }
    fn walk(&mut self, actor_pos: CoorUsize, new_pos: CoorUsize) {
        if self.is_target_out_of_map(new_pos) || !self.is_target_empty(new_pos) {
            return;
        }
        let Some(actor) = self.creatures[actor_pos.to_index(self.sim_map.width)] else {
            return;
        };
        if actor.energy_left == 0 {
            return;
        }
        self.change_coor(actor, new_pos);
    }
    fn eat(&mut self, actor_pos: CoorUsize, target_coor: CoorUsize) {
        let Some(target) = self.creatures[target_coor.to_index(self.sim_map.width)] else {
            return;
        };
        let Some(actor) = self.creatures[actor_pos.to_index(self.sim_map.width)].as_ref() else {
            return;
        };
        let target_trophic_level = self.species[target.sid as usize].trophic_level;
        let actor_trophic_level = self.species[actor.sid as usize].trophic_level;
        if (target_trophic_level as u8) > (actor_trophic_level as u8)
            || ((target_trophic_level as u8) == (actor_trophic_level as u8)
                && actor_trophic_level != Top)
        {
            return;
        }
        if actor.energy_left == 0 {
            return;
        }
        let total_energy_get = (target.energy_left as f32
            * (0.1_f32.powf((actor_trophic_level as u8 - target_trophic_level as u8) as f32)))
        .round() as usize;
        if let Some(actor) = self.creatures[actor_pos.to_index(self.sim_map.width)].as_mut() {
            actor.energy_left += total_energy_get;
            if actor.energy_left > self.species[actor.sid as usize].max_energy {
                actor.energy_left = self.species[actor.sid as usize].max_energy;
            }
        }
        if let Some(target) = self.creatures[target_coor.to_index(self.sim_map.width)].as_mut() {
            target.energy_left = target
                .energy_left
                .saturating_sub(self.species[target.sid as usize].max_energy / 10);
        }
    }
    fn mating(&mut self, actor_pos: CoorUsize, target_pos: CoorUsize) {
        let Some(actor) = self.creatures[actor_pos.to_index(self.sim_map.width)] else {
            return;
        };
        if self.is_target_out_of_map(target_pos) {
            return;
        }
        if self.species[actor.sid as usize].trophic_level != Producer
            && !self.is_target_empty(target_pos)
        {
            return;
        }
        if self.species[actor.sid as usize].trophic_level == Producer
            && self.creatures[target_pos.to_index(self.sim_map.width)]
                .is_some_and(|c| c.hp_left != 0)
        {
            return;
        }

        if let Some(actor) = self.creatures[actor_pos.to_index(self.sim_map.width)].as_mut() {
            actor.energy_left = actor
                .energy_left
                .saturating_sub((actor.energy_left as f32 / 2.219).round() as usize);
            actor.mating_cold_down = self.species[actor.sid as usize].max_mating_cold_down;
        }
        let _ = self.new_creature(Creature::new(
            &self.species[actor.sid as usize],
            target_pos,
            if actor.gender == Nonbinary {
                Nonbinary
            } else {
                match rand::random_range(0_u8..2) {
                    0 => Gender::Female,
                    1 => Gender::Male,
                    _ => Gender::Female,
                }
            },
        ));
    }
    fn update(&mut self, ref_species: &Vec<&Specie>) {
        self.creatures
            .par_iter_mut()
            .flatten()
            .for_each(|c| c.update(&ref_species, &self.sim_map));
        let mut creatures = self.get_creatures_only();
        creatures.sort_unstable_by_key(|&c| (c.pos.y, c.pos.x));
        let coor_creatures = creatures
            .iter()
            .map(|c| CoorCreature {
                coor: CoorUsize::new(c.pos.x, c.pos.y),
                creature: c,
            })
            .collect::<Vec<_>>();
        let actions: Vec<ActorMovement> = creatures
            .par_iter()
            .enumerate()
            .map_init(
                || Vec::with_capacity(512),
                |scan_buf, (index, creature)| {
                    scan_buf.clear();
                    creature.get_movement_leader(
                        scan_buf,
                        index,
                        &ref_species,
                        &self.sim_map,
                        &self.creatures,
                        &coor_creatures,
                    )
                },
            )
            .flatten()
            .collect();

        // ======================================= //
        let _ = actions.iter().for_each(|c| match c.action {
            Movement::Eat => {
                if let Some(target_coor) = c.target_pos {
                    self.eat(c.actor_pos, target_coor);
                }
            }
            Movement::Atk => {
                if let Some(target_coor) = c.target_pos {
                    self.atk(c.actor_pos, target_coor);
                }
            }
            Movement::Walk => {
                if let Some(target_coor) = c.target_pos {
                    self.walk(c.actor_pos, target_coor);
                }
            }
            Movement::Mating => {
                if let Some(target_coor) = c.target_pos {
                    self.mating(c.actor_pos, target_coor);
                }
            }
            Movement::Gone => {
                self.del_creature(c.actor_pos);
            }
            _ => (),
        });
    }
}

pub fn main(
    map_size: CoorUsize,
    species: &Vec<Specie>,
    init_animals_amount: &[usize],
    rest_time: Duration,
    how_long_log_once: usize,
) {
    game_tools::debug_override_tamettu("");
    let ref_species: Vec<&Specie> = species.iter().collect();
    let mut sim_map = SimulationMap::new(map_size.x, map_size.y, species.clone());
    let mut window = Window::new(
        "Little life sim",
        sim_map.sim_map.width,
        sim_map.sim_map.height,
        {
            let mut opts = WindowOptions::default();
            opts.scale_mode = minifb::ScaleMode::AspectRatioStretch;
            opts.scale = minifb::Scale::X2;
            opts.resize = true;
            opts
        },
    )
    .unwrap();
    for i in 0..species.len() {
        for _ in 0..init_animals_amount[i] {
            loop {
                if sim_map
                    .new_creature(Creature::new(
                        &species[i],
                        CoorUsize::new(
                            rand::random_range(0..sim_map.sim_map.width - 1),
                            rand::random_range(0..sim_map.sim_map.height - 1),
                        ),
                        if species[i].trophic_level == TrophicLevel::Producer {
                            Gender::Nonbinary
                        } else {
                            match rand::random_range(0..2) {
                                0 => Gender::Female,
                                1 => Gender::Male,
                                _ => Gender::Nonbinary,
                            }
                        },
                    ))
                    .is_err()
                {
                    continue;
                } else {
                    break;
                }
            }
        }
    }
    let mut log_counter = 0;
    logln_tamettu_clean("log.txt");
    loop {
        log_counter += 1;
        if log_counter == how_long_log_once {
            log_counter = 0;
            let mut species_amount: Vec<usize> = vec![0; species.len()];
            let mut species_amount_dead: Vec<usize> = vec![0; species.len()];
            sim_map.get_creatures_only().iter().for_each(|cs| {
                species_amount[cs.sid as usize] += 1;
                if cs.hp_left == 0 {
                    species_amount_dead[cs.sid as usize] += 1
                }
            });
            species_amount
                .iter()
                .enumerate()
                .for_each(|(index, amount)| {
                    log_tamettu(
                        "log.txt",
                        &format!(
                            "{} {}{}|",
                            species[index].trophic_level as usize,
                            amount,
                            if species_amount_dead[index] == 0 {
                                "".to_string()
                            } else {
                                format!("({})", species_amount_dead[index])
                            }
                        ),
                    )
                });
            logln_tamettu("log.txt", "");
        }
        // sim_map.sim_map.show_map_without_case();
        sim_map.show_gui(&mut window);
        // thread::sleep(rest_time);
        sim_map.update(&ref_species);
    }
}
