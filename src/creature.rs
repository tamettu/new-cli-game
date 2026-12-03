use crate::config::{self};
use crate::creature::Gender::{Female, Male};
use crate::creature::TrophicLevel::Producer;
use crate::game_tools::CoorUsize;
use crate::game_tools::{self, CoorIsize};
use crate::gen_map::{self};
use crate::little_life_sim::Movement::{Atk, Eat, Mating, Walk};
use crate::little_life_sim::{ActorMovement, Movement};
use rand::random_range;
use rayon::iter::IntoParallelRefIterator;
use rayon::iter::ParallelIterator;
use std::cmp::min_by_key;
use std::collections::HashMap;
struct AmountCoor {
    amount: usize,
    coor: CoorUsize,
}
pub struct CoorCreature<'a> {
    pub coor: CoorUsize,
    pub creature: &'a Creature,
}
impl<'a> CoorCreature<'a> {
    pub fn new(coor: CoorUsize, creature: &'a Creature) -> Self {
        CoorCreature { coor, creature }
    }
}
#[derive(Clone, Copy, PartialEq, PartialOrd, Eq)]
pub enum DietaryCategories {
    Herbivorous,
    Carnivorous,
    Omnivorous,
    NotApplicable,
}
#[derive(Hash, PartialEq, PartialOrd, Eq, Ord, Clone, Copy)]
pub enum Gender {
    Male,
    Female,
    Nonbinary,
}
#[derive(PartialEq, PartialOrd, Clone, Copy)]
pub enum TrophicLevel {
    Producer,
    Primary,
    Secondary,
    Top,
}
impl TrophicLevel {
    pub fn get_die_rate(&self) -> u8 {
        match self {
            TrophicLevel::Producer => 45,
            TrophicLevel::Primary => 70,
            TrophicLevel::Secondary => 84,
            TrophicLevel::Top => 15,
        }
    }
}
#[derive(Clone, Copy)]
pub struct Specie {
    sid: u8,
    pub max_hp: usize,
    pub max_speed: usize,
    pub max_energy: usize,
    pub max_mating_cold_down: usize,
    pub detect_positive_range: usize,
    pub detect_negative_range: usize,
    pub neurotic_rate: usize,
    pub color_for_gui: u32,
    pub icon: char,
    pub trophic_level: TrophicLevel,
    pub dietarycategories: DietaryCategories,
}
impl Specie {
    pub fn new(
        max_hp: usize,
        max_speed: usize,
        max_energy: usize,
        max_mating_cold_down: usize,
        detect_positive_range: usize,
        detect_negative_range: usize,
        neurotic_rate: usize,
        color_for_gui: u32,
        icon: char,
        trophic_level: TrophicLevel,
        dietarycategories: DietaryCategories,
        id_generator: &mut game_tools::IdGenerator,
    ) -> Self {
        Specie {
            sid: id_generator.gen_id(),
            max_hp,
            max_speed,
            max_energy,
            max_mating_cold_down,
            detect_positive_range,
            detect_negative_range,
            neurotic_rate,
            color_for_gui,
            icon,
            trophic_level,
            dietarycategories,
        }
    }
    fn get_sid(&self) -> u8 {
        self.sid
    }
}
#[derive(Hash, PartialEq, PartialOrd, Eq, Ord, Clone, Copy)]
pub struct Creature {
    pub sid: u8,
    pub pos: CoorUsize,
    pub gender: Gender,
    pub mating_cold_down: usize,
    pub energy_left: usize,
    pub hp_left: usize,
    pub speed: usize,
    pub step_cd: usize,
}
impl Creature {
    pub fn new(specie: &Specie, pos: game_tools::CoorUsize, gender: Gender) -> Self {
        let random_debuff = |original_value: usize| -> usize {
            if original_value == 0 {
                return 0;
            }
            match rand::random_range(0..100) {
                a if a >= 60 => (original_value as f32 * rand::random_range(0.8..=1.0)) as usize,
                a if a >= 20 => (original_value as f32 * rand::random_range(0.5..=0.7)) as usize,
                _ => (original_value as f32 * rand::random_range(0.0..=0.4)).round() as usize,
            }
        };
        let (
            hp_left, //jump to next line you ass lsp
            speed,
            energy_left,
            mating_cold_down,
        ) = (
            random_debuff(specie.max_hp),
            if specie.max_speed == 0 {
                0
            } else {
                match rand::random_range(0..100) {
                    a if a >= 60 => {
                        (specie.max_speed as f32 * rand::random_range(0.8..=1.0)) as usize
                    }
                    a if a >= 20 => {
                        (specie.max_speed as f32 * rand::random_range(0.5..=0.7)) as usize
                    }
                    _ => (specie.max_speed as f32 * rand::random_range(0.0..=0.4)).round() as usize,
                }
            },
            random_debuff(specie.max_energy),
            if specie.trophic_level == Producer {
                specie.max_mating_cold_down + rand::random_range(0..10)
            } else {
                (specie.max_energy as f32 / 1.5
                    + (specie.max_mating_cold_down as f32 * rand::random_range(1.0..=2.0)))
                .round() as usize
            },
        );
        let sid = specie.get_sid();
        let step_cd = rand::random_range(0..3);
        Creature {
            sid,
            pos,
            gender,
            mating_cold_down,
            energy_left,
            hp_left,
            speed,
            step_cd,
        }
    }
    fn is_target_in_range(&self, target_coor: CoorUsize, range: usize) -> bool {
        let abs_diff_coor = self.pos.abs_usize(target_coor);
        abs_diff_coor.x <= range && abs_diff_coor.y <= range
    }
    fn scan_area_leader<'a>(
        &self,
        empty_list_for_all_target_place: &mut Vec<&'a Creature>,
        self_index: usize,
        map_width: usize,
        map_height: usize,
        whole_map: &'a [Option<Creature>],
        sort_creatures: &[CoorCreature<'a>],
        range: usize,
    ) -> bool {
        let half_range_1d = ((range * range) as f32 / 1.63).round() as usize;
        let is_left_too_tight = (self_index.checked_sub(half_range_1d))
            .and_then(|c| sort_creatures.get(c))
            .map(|c| c.coor.abs_usize(self.pos).y <= range)
            .unwrap_or(false);
        let is_right_too_tight = (self_index.checked_add(half_range_1d))
            .and_then(|c| sort_creatures.get(c))
            .map(|c| c.coor.abs_usize(self.pos).y <= range)
            .unwrap_or(false);

        if is_left_too_tight && is_right_too_tight {
            self.test_scan_area_when_dense(
                empty_list_for_all_target_place,
                map_width,
                map_height,
                whole_map,
                range,
            )
        } else {
            self.scan_area_when_sparse(
                empty_list_for_all_target_place,
                self_index,
                sort_creatures,
                range,
            )
        }
    }
    fn scan_area_when_sparse<'a>(
        &self,
        empty_list_for_all_target_place: &mut Vec<&'a Creature>,
        self_index: usize,
        sort_creatures: &[CoorCreature<'a>],
        range: usize,
    ) -> bool {
        let min_y = self.pos.y.saturating_sub(range);
        let max_y = self.pos.y.saturating_add(range);
        let top_ys = sort_creatures[0..self_index].partition_point(|c| c.coor.y < min_y);
        let bottom_ys = (self_index + 1)
            + sort_creatures[(self_index + 1)..sort_creatures.len()]
                .partition_point(|c| c.coor.y <= max_y);
        let all_left = sort_creatures[top_ys..self_index]
            .iter()
            .filter(|c| c.coor.x.abs_diff(self.pos.x) <= range)
            .map(|c| c.creature);
        let all_right = sort_creatures[(self_index + 1)..bottom_ys]
            .iter()
            .filter(|c| c.coor.x.abs_diff(self.pos.x) <= range)
            .map(|c| c.creature);
        empty_list_for_all_target_place.extend(all_left);
        empty_list_for_all_target_place.extend(all_right);
        !empty_list_for_all_target_place.is_empty()
    }
    fn scan_vertical_line<'a>(
        map_width: usize,
        curr_coor: &CoorUsize,
        detect_range: usize,
        whole_map: &'a [Option<Creature>],
        all_target_place: &mut Vec<&'a Creature>,
    ) {
        let curr_pos_1d = curr_coor.to_index(map_width);
        let curr_y_in_1d = curr_pos_1d - curr_coor.x;
        let left_x = curr_y_in_1d + curr_coor.x.saturating_sub(detect_range);
        let right_x = curr_y_in_1d + curr_coor.x.saturating_add(detect_range).min(map_width - 1);
        if let Some(left) = whole_map.get(left_x..curr_pos_1d) {
            all_target_place.extend(left.iter().flatten());
        }
        if let Some(right) = whole_map.get((curr_pos_1d + 1)..(right_x + 1)) {
            all_target_place.extend(right.iter().flatten());
        }
    }
    fn scan_area_when_dense<'a>(
        &self,
        all_target_place: &mut Vec<&'a Creature>,
        map_width: usize,
        map_height: usize,
        whole_map: &'a [Option<Creature>],
        range: usize,
    ) -> bool {
        if self.speed == 0 {
            return false;
        }
        Self::scan_vertical_line(map_width, &self.pos, range, &whole_map, all_target_place);
        let top_y = self.pos.y - self.pos.y.saturating_sub(range);
        let bottom_y = if self.pos.y.saturating_add(range) >= map_height - 1 {
            map_height - 1 - self.pos.y
        } else {
            range
        };
        for y in 1..(top_y + 1) {
            let new_top_y_coor = CoorUsize::new(self.pos.x, self.pos.y - y);
            if let Some(Some(k)) = whole_map.get(new_top_y_coor.to_index(map_width)) {
                all_target_place.push(k);
            };
            Self::scan_vertical_line(
                map_width,
                &new_top_y_coor,
                range,
                &whole_map,
                all_target_place,
            );
        }
        for y in 1..(bottom_y + 1) {
            let new_bottom_y_coor = CoorUsize::new(self.pos.x, self.pos.y + y);
            if let Some(Some(k)) = whole_map.get(new_bottom_y_coor.to_index(map_width)) {
                all_target_place.push(k);
            }
            Self::scan_vertical_line(
                map_width,
                &new_bottom_y_coor,
                range,
                &whole_map,
                all_target_place,
            );
        }
        !all_target_place.is_empty()
    }
    fn test_scan_area_when_dense<'a>(
        &self,
        all_target_place: &mut Vec<&'a Creature>,
        map_width: usize,
        map_height: usize,
        whole_map: &'a [Option<Creature>],
        range: usize,
    ) -> bool {
        let top_y = self.pos.y.saturating_sub(range);
        let bottom_y = self.pos.y.saturating_add(range).min(map_height - 1);
        let left = self.pos.x.saturating_sub(range);
        let right = self.pos.x.strict_add(range).min(map_width - 1);
        let self_index_1d = self.pos.to_index(map_width);
        let self_index_1d_no_x = self_index_1d - self.pos.x;
        let mut push_one_line = |curr_y: usize| {
            let curr_y_1d = curr_y * map_width;
            let xs = whole_map[(curr_y_1d + left)..=(curr_y_1d + right)]
                .iter()
                .flatten();
            all_target_place.extend(xs);
        };
        for y in top_y..self.pos.y {
            push_one_line(y);
        }
        for y in (self.pos.y + 1)..=bottom_y {
            push_one_line(y);
        }
        all_target_place.extend(
            whole_map[(self_index_1d_no_x + left)..self_index_1d]
                .iter()
                .flatten(),
        );
        all_target_place.extend(
            whole_map[(self_index_1d + 1)..=(self_index_1d_no_x + right)]
                .iter()
                .flatten(),
        );
        !all_target_place.is_empty()
    }
    fn get_eatable_animals_amount_n_closest_coor(
        &self,
        all_local_creatures: &[&Creature],
        all_species: &[&Specie],
    ) -> Option<AmountCoor> {
        if all_local_creatures.len() == 0 {
            return None;
        }
        let self_specie = &all_species[self.sid as usize];
        let mut amount: usize = 0;
        let mut min_range = 0;
        let mut min_coor = None;
        let mut add_amount_n_update_min = |target_pos| {
            amount += 1;
            let diff_coor = self.pos.abs_usize(target_pos);
            let range = diff_coor.x + diff_coor.y;
            let is_nearby = diff_coor.x < 2 && diff_coor.y < 2 && (range != 0);
            if is_nearby {
                min_range = 0;
                min_coor = Some(target_pos);
                return;
            }
            if min_coor.is_none() {
                min_range = range;
                min_coor = Some(target_pos);
            } else if range < min_range {
                min_range = range;
                min_coor = Some(target_pos);
            }
        };
        match self_specie.dietarycategories {
            DietaryCategories::Herbivorous => all_local_creatures.iter().for_each(|c| {
                let target_specie = &all_species[c.sid as usize];
                if c.hp_left != 0
                    && c.pos != self.pos
                    && target_specie.trophic_level == TrophicLevel::Producer
                    && self.is_target_in_range(c.pos, self_specie.detect_positive_range)
                {
                    add_amount_n_update_min(c.pos)
                }
            }),
            DietaryCategories::Carnivorous => all_local_creatures.iter().for_each(|c| {
                let target_specie = &all_species[c.sid as usize];
                if c.hp_left != 0
                    && target_specie.trophic_level != TrophicLevel::Producer
                    && self.sid != c.sid
                    && (self_specie.trophic_level == TrophicLevel::Top
                        || target_specie.trophic_level < self_specie.trophic_level)
                    && self.is_target_in_range(c.pos, self_specie.detect_positive_range)
                {
                    add_amount_n_update_min(c.pos)
                }
            }),
            DietaryCategories::Omnivorous => all_local_creatures.iter().for_each(|c| {
                let target_specie = &all_species[c.sid as usize];
                if c.hp_left != 0
                    && self.sid != c.sid
                    && (self_specie.trophic_level == TrophicLevel::Top
                        || target_specie.trophic_level < self_specie.trophic_level)
                    && self.is_target_in_range(c.pos, self_specie.detect_positive_range)
                {
                    add_amount_n_update_min(c.pos)
                }
            }),
            _ => return None,
        }
        min_coor.map(|coor| AmountCoor { amount, coor })
    }
    fn get_food_amount_n_closest_coor(
        &self,
        all_local_creatures: &[&Creature],
        all_species: &[&Specie],
    ) -> Option<AmountCoor> {
        if all_local_creatures.len() == 0 {
            return None;
        }
        let self_specie = &all_species[self.sid as usize];
        let mut amount: usize = 0;
        let mut min_range = 0;
        let mut min_coor = None;
        let mut add_amount_n_update_min = |target_pos| {
            amount += 1;
            let diff_coor = self.pos.abs_usize(target_pos);
            let range = diff_coor.x + diff_coor.y;
            let is_nearby = diff_coor.x < 2 && diff_coor.y < 2 && (range != 0);
            if is_nearby {
                min_range = 0;
                min_coor = Some(target_pos);
                return;
            }
            if min_coor.is_none() {
                min_range = range;
                min_coor = Some(target_pos);
            } else if range < min_range {
                min_range = range;
                min_coor = Some(target_pos);
            }
        };
        match self_specie.dietarycategories {
            DietaryCategories::Herbivorous => all_local_creatures.iter().for_each(|c| {
                let target_specie = &all_species[c.sid as usize];
                if c.hp_left == 0
                    && target_specie.trophic_level == TrophicLevel::Producer
                    && self.is_target_in_range(c.pos, self_specie.detect_positive_range)
                {
                    add_amount_n_update_min(c.pos);
                }
            }),
            DietaryCategories::Carnivorous => all_local_creatures.iter().for_each(|c| {
                let target_specie = &all_species[c.sid as usize];
                if c.hp_left == 0
                    && target_specie.trophic_level != TrophicLevel::Producer
                    && self.sid != c.sid
                    && (self_specie.trophic_level == TrophicLevel::Top
                        || target_specie.trophic_level < self_specie.trophic_level)
                    && self.is_target_in_range(c.pos, self_specie.detect_positive_range)
                {
                    add_amount_n_update_min(c.pos);
                }
            }),
            DietaryCategories::Omnivorous => all_local_creatures.iter().for_each(|c| {
                let target_specie = &all_species[c.sid as usize];
                if c.hp_left == 0
                    && self.sid != c.sid
                    && (self_specie.trophic_level == TrophicLevel::Top
                        || target_specie.trophic_level < self_specie.trophic_level)
                    && self.is_target_in_range(c.pos, self_specie.detect_positive_range)
                {
                    add_amount_n_update_min(c.pos);
                }
            }),

            _ => return None,
        }
        min_coor.map(|coor| AmountCoor { amount, coor })
    }
    fn get_kind_amount_n_closest_coor(
        &self,
        all_local_creatures: &[&Creature],
        all_species: &[&Specie],
    ) -> Option<AmountCoor> {
        if all_local_creatures.len() == 0 {
            return None;
        }
        let mut min_range = 0;
        let mut min_coor = None;
        let self_specie = &all_species[self.sid as usize];
        let mut amount: usize = 0;
        all_local_creatures.iter().for_each(|c| {
            if c.hp_left != 0
                && c.pos != self.pos
                && c.sid == self.sid
                && self.is_target_in_range(c.pos, self_specie.detect_positive_range)
            {
                amount += 1;
                let diff_coor = self.pos.abs_usize(c.pos);
                let range = diff_coor.x + diff_coor.y;
                let is_nearby = diff_coor.x < 2 && diff_coor.y < 2 && (range != 0);
                if is_nearby {
                    min_range = 0;
                    min_coor = Some(c.pos);
                    return;
                }
                if min_coor.is_none() {
                    min_range = range;
                    min_coor = Some(c.pos);
                } else if range < min_range {
                    min_range = range;
                    min_coor = Some(c.pos);
                }
            }
        });
        min_coor.map(|coor| AmountCoor { amount, coor })
    }
    fn scan_local_threaten(
        &self,
        all_local_creatures: &[&Creature],
        all_species: &[&Specie],
    ) -> Option<Vec<CoorUsize>> {
        let self_specie = &all_species[self.sid as usize];
        let all_food_coor: Vec<CoorUsize> = all_local_creatures
            .iter()
            .filter(|c| {
                let target_specie = &all_species[c.sid as usize];
                let is_greater_trophic_level = target_specie.trophic_level
                    > self_specie.trophic_level
                    || (target_specie.trophic_level == TrophicLevel::Top
                        && target_specie.trophic_level == self_specie.trophic_level);
                c.hp_left != 0
                    && c.pos != self.pos
                    && is_greater_trophic_level
                    && self.is_target_in_range(c.pos, self_specie.detect_negative_range)
            })
            .map(|c| c.pos)
            .collect();
        if all_food_coor.is_empty() {
            None
        } else {
            Some(all_food_coor)
        }
    }
    fn is_moveable(&self, map: &gen_map::GameMap) -> bool {
        const ALL_DIR: [CoorIsize; 8] = [
            CoorIsize { x: 0, y: 1 },
            CoorIsize { x: 0, y: -1 },
            CoorIsize { x: 1, y: 0 },
            CoorIsize { x: -1, y: 0 },
            CoorIsize { x: 1, y: 1 },
            CoorIsize { x: -1, y: -1 },
            CoorIsize { x: 1, y: -1 },
            CoorIsize { x: -1, y: 1 },
        ];
        for i in ALL_DIR.iter() {
            let Some(new_coor) = (self.pos.to_coor_isize())
                .and_then(|c| c + *i)
                .and_then(|c| c.to_coor_usize())
                .filter(|c| c.x < map.width && c.y < map.height)
            else {
                continue;
            };
            if map.get_str_map_val(&new_coor) == config::EMPTY_ICON {
                return true;
            }
        }
        false
    }
    pub fn update(&mut self, all_species: &[&Specie], map: &gen_map::GameMap) {
        self.energy_left = self.energy_left.saturating_sub(1);
        if all_species[self.sid as usize].trophic_level == Producer
            && self.step_cd == 0
            && self.hp_left != 0
        {
            self.energy_left = self.energy_left.saturating_add(4);
        } else if !self.is_moveable(map) {
            self.energy_left = self.energy_left.saturating_sub(2);
            self.hp_left = self.hp_left.saturating_sub(1);
        }
        if self.hp_left == 0 {
            return;
        }
        if self.energy_left <= all_species[self.sid as usize].max_energy / 2 {
            self.hp_left -= 1;
        } else if self.energy_left != 0 && self.hp_left < all_species[self.sid as usize].max_hp {
            self.energy_left -= 1;
            self.hp_left += 1;
        }
        if self.step_cd == 0 {
            self.step_cd = self.speed;
        } else {
            self.step_cd -= 1;
        }
        self.mating_cold_down = self.mating_cold_down.saturating_sub(1);
    }
    fn random_move(&self) -> ActorMovement {
        ActorMovement::new(
            self.pos,
            Walk,
            Some(CoorUsize::new(
                self.pos
                    .x
                    .saturating_add_signed(rand::random_range(-1..2_i8) as isize),
                self.pos
                    .y
                    .saturating_add_signed(rand::random_range(-1..2_i8) as isize),
            )),
        )
    }
    pub fn get_movement_leader<'a>(
        &self,
        empty_list_for_all_target_place: &mut Vec<&'a Creature>,
        self_index: usize,
        all_species: &[&Specie],
        map: &gen_map::GameMap,
        whole_map: &'a [Option<Creature>],
        sorted_creatures: &[CoorCreature<'a>],
    ) -> Option<ActorMovement> {
        if self.energy_left == 0 && self.hp_left == 0 {
            return Some(ActorMovement::new(
                self.pos,
                crate::little_life_sim::Movement::Gone,
                None,
            ));
        }
        if all_species[self.sid as usize].trophic_level == Producer {
            if self.mating_cold_down != 0
                || self.energy_left
                    < (all_species[self.sid as usize].max_energy as f32 / 2.5) as usize
            {
                return None;
            } else {
                return Some(ActorMovement::new(
                    self.pos,
                    crate::little_life_sim::Movement::Mating,
                    Some(CoorUsize::new(
                        rand::random_range(0..map.width),
                        rand::random_range(0..map.height),
                    )),
                ));
            }
        }
        if self.hp_left == 0 || self.step_cd != 0 || self.energy_left == 0 || !self.is_moveable(map)
        {
            return None;
        }
        if rand::random_range(0..=100) <= all_species[self.sid as usize].neurotic_rate {
            return Some(self.random_move());
        }
        let longer_range = if all_species[self.sid as usize].detect_positive_range
            > all_species[self.sid as usize].detect_negative_range
        {
            all_species[self.sid as usize].detect_positive_range
        } else {
            all_species[self.sid as usize].detect_negative_range
        };
        if !self.scan_area_leader(
            empty_list_for_all_target_place,
            self_index,
            map.width,
            map.height,
            whole_map,
            sorted_creatures,
            longer_range,
        ) {
            return Some(self.random_move());
        }
        let food = if self.energy_left
            <= (all_species[self.sid as usize].max_energy as f32 / 1.2).round() as usize
            && rand::random_range(0..100) >= all_species[self.sid as usize].neurotic_rate
        {
            self.get_food_amount_n_closest_coor(&empty_list_for_all_target_place, all_species)
        } else {
            None
        };
        let eatale_animals = if self.energy_left
            <= (all_species[self.sid as usize].max_energy as f32 / 1.5).round() as usize
            && rand::random_range(0..100) >= all_species[self.sid as usize].neurotic_rate
        {
            self.get_eatable_animals_amount_n_closest_coor(
                &empty_list_for_all_target_place,
                all_species,
            )
        } else {
            None
        };
        let kinds = if (self.energy_left
            < (all_species[self.sid as usize].max_energy as f32 / 2.5).round() as usize
            || self.mating_cold_down
                > (all_species[self.sid as usize].max_mating_cold_down as f32 / 1.5).round()
                    as usize)
            && rand::random_range(0..100) >= all_species[self.sid as usize].neurotic_rate
        {
            None
        } else {
            self.get_kind_amount_n_closest_coor(&empty_list_for_all_target_place, all_species)
        };
        let enemies = self.scan_local_threaten(&empty_list_for_all_target_place, all_species);
        let mut good_weight: usize = 0;
        let mut bad_weight: usize = 0;
        if let Some(have_food) = &food {
            good_weight += have_food.amount;
        }
        if let Some(have_eatable_animals) = &eatale_animals {
            good_weight += have_eatable_animals.amount;
        }
        if let Some(have_kind) = &kinds {
            good_weight += have_kind.amount;
        }
        if let Some(have_enemy) = &enemies {
            bad_weight = have_enemy.len();
        }
        good_weight *= all_species[self.sid as usize].detect_positive_range;
        bad_weight *= all_species[self.sid as usize].detect_negative_range;
        match rand::random_range(0..=(good_weight + bad_weight)) {
            a if a <= good_weight => {
                Some(self.get_movement_good_weight(&food, &kinds, &eatale_animals))
            }
            a if a > good_weight => Some(self.get_movement_bad_weight(enemies)),
            _ => Some(self.random_move()),
        }
    }
    fn get_movement_nearby_good_creature(
        &self,
        food: &Option<CoorUsize>,
        kinds: &Option<CoorUsize>,
        eatale_animals: &Option<CoorUsize>,
    ) -> Option<ActorMovement> {
        let go_eat = if food.is_some_and(|coor| {
            let diff_coor = self.pos.abs_usize(coor);
            diff_coor.x + diff_coor.y != 0 && diff_coor.x < 2 && diff_coor.y < 2
        }) {
            Some(ActorMovement::new(self.pos, Eat, *food))
        } else {
            None
        };

        let go_mating = if self.mating_cold_down == 0
            && self.gender == Female
            && kinds.is_some_and(|coor| {
                let diff_coor = self.pos.abs_usize(coor);
                diff_coor.x + diff_coor.y != 0 && diff_coor.x < 2 && diff_coor.y < 2
            }) {
            if let Some(new_coor) = self
                .pos
                .to_coor_isize()
                .and_then(|coor| {
                    coor + CoorIsize::new(
                        random_range(-1_i8..2) as isize,
                        random_range(-1_i8..2) as isize,
                    )
                })
                .and_then(|c| c.to_coor_usize())
            {
                Some(ActorMovement::new(self.pos, Mating, Some(new_coor)))
            } else {
                None
            }
        } else {
            None
        };
        let go_atk_food = if eatale_animals.is_some_and(|coor| {
            let diff_coor = self.pos.abs_usize(coor);
            diff_coor.x + diff_coor.y != 0 && diff_coor.x < 2 && diff_coor.y < 2
        }) {
            Some(ActorMovement::new(self.pos, Atk, *eatale_animals))
        } else {
            None
        };

        let mut all_nearby: [Option<ActorMovement>; 3] = [None; 3];
        let mut counter = 0;
        for a in [go_eat, go_mating, go_atk_food].into_iter().flatten() {
            all_nearby[counter] = Some(a);
            counter += 1;
        }
        if counter > 0 {
            all_nearby[random_range(0..counter)]
        } else {
            None
        }
    }
    fn get_movement_good_weight(
        &self,
        food: &Option<AmountCoor>,
        kinds: &Option<AmountCoor>,
        eatale_animals: &Option<AmountCoor>,
    ) -> ActorMovement {
        let Some(self_pos_isize) = self.pos.to_coor_isize() else {
            return self.random_move();
        };
        let mut all_creatures = [None; 3];
        let mut count = 0;
        if let Some(foods) = food.as_ref() {
            all_creatures[count] = Some(foods.coor);
            count += 1;
        }
        if let Some(kinds) = kinds.as_ref() {
            all_creatures[count] = Some(kinds.coor);
            count += 1;
        }
        if let Some(eatable) = eatale_animals.as_ref() {
            all_creatures[count] = Some(eatable.coor);
            count += 1;
        }
        if count == 0 {
            return self.random_move();
        }
        if let Some(nearby_movement) = self.get_movement_nearby_good_creature(
            &all_creatures[0],
            &all_creatures[1],
            &all_creatures[2],
        ) {
            return nearby_movement;
        }
        if let Some(new_coor) = all_creatures
            .iter()
            .flatten()
            .min_by_key(|&&coor| {
                let diff_coor = self.pos.abs_usize(coor);
                diff_coor.x + diff_coor.y
            })
            .and_then(|c| c.to_coor_isize())
            .and_then(|c| self.pos.vector_to(c))
            .and_then(|dir| self_pos_isize + dir)
            .and_then(|coor| coor.to_coor_usize())
        {
            return ActorMovement::new(self.pos, Walk, Some(new_coor));
        }
        return self.random_move();
    }
    fn get_movement_bad_weight(&self, all_enemies: Option<Vec<CoorUsize>>) -> ActorMovement {
        let Some(enemies) = all_enemies else {
            return self.random_move();
        };
        let mut all_vector = CoorIsize::new(0, 0);
        for i in enemies.iter() {
            if let Some(new_coor) = (self.pos.to_coor_isize())
                .and_then(|c| i.vector_to(c))
                .and_then(|c| c + all_vector)
            {
                all_vector = new_coor
            }
        }
        let final_move = CoorIsize::new(
            ((all_vector.x) > (0)) as isize - ((all_vector.x) < (0)) as isize,
            ((all_vector.y) > (0)) as isize - ((all_vector.y) < (0)) as isize,
        );
        if final_move == CoorIsize::new(0, 0) {
            return self.random_move();
        } else {
            return ActorMovement::new(
                self.pos,
                Walk,
                Some(CoorUsize::new(
                    self.pos.x.saturating_add_signed(final_move.x),
                    self.pos.y.saturating_add_signed(final_move.y),
                )),
            );
        }
    }
}
