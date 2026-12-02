use std::sync::atomic::{AtomicI32, AtomicU8, Ordering};
use std::sync::{Arc, Weak};

use pumpkin_data::data_component_impl::EquipmentSlot;
use pumpkin_data::effect::StatusEffect;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_util::math::vector3::Vector3;
use crate::entity::EntityBase;
use crate::entity::ai::goal::{Controls, Goal, bow_attack::BowAttackGoal};
use crate::entity::mob::evoker::IllagerSpell;
use crate::entity::mob::equipment::RegionalDifficulty;
use crate::world::World;

use pumpkin_data::entity::EntityType;
use pumpkin_data::sound::Sound;
use pumpkin_nbt::compound::NbtCompound;

use crate::entity::ai::behavior::fleeing::{self, Flee};
use crate::entity::ai::behavior::hunting::{self, Hunt};
use crate::entity::ai::target_match::TargetMatch;
use crate::entity::{
    Entity,
    ai::goal::{
        look_around::RandomLookAroundGoal, look_at_entity::LookAtEntityGoal, swim::SwimGoal,
        wander_around::WanderAroundGoal,
    },
    mob::{
        Mob, MobEntity,
        patrol::{LongDistancePatrolGoal, PatrolData, PatrollingMonster},
        raider::{
            self, HoldGroundAttackGoal, ObtainRaidLeaderBannerGoal, PathfindToRaidGoal, Raider,
            RaiderCelebrationGoal, RaiderData, RaiderMoveThroughVillageGoal,
        },
    },
};

const ILLUSIONER_FLEES: &[Flee] = &[raider::flee_creaking(3, 1.0, 1.2)];

const ILLUSIONER_HUNTS: &[Hunt] = &[
    Hunt::new(2, TargetMatch::Type(&EntityType::PLAYER), true).forget_unseen_after(300),
    Hunt::new(3, TargetMatch::VILLAGER_LIKE, false).forget_unseen_after(300),
    Hunt::new(3, TargetMatch::Type(&EntityType::IRON_GOLEM), false).forget_unseen_after(300),
];

pub struct IllusionerEntity {
    pub mob_entity: MobEntity,
    pub raider_data: RaiderData,
    spell_casting_tick_count: AtomicI32,
    current_spell: AtomicU8,
}

impl IllusionerEntity {
    #[must_use]
    pub fn new(entity: Entity) -> Arc<Self> {
        let mob_entity = MobEntity::new(entity);
        let illusioner = Self {
            mob_entity,
            raider_data: RaiderData::default(),
            spell_casting_tick_count: AtomicI32::new(0),
            current_spell: AtomicU8::new(IllagerSpell::None as u8),
        };
        let mob_arc = Arc::new(illusioner);
        let illusioner_weak: Weak<Self> = Arc::downgrade(&mob_arc);
        let mob_weak: Weak<dyn Mob> = {
            let mob_arc: Arc<dyn Mob> = mob_arc.clone();
            Arc::downgrade(&mob_arc)
        };

        {
            let goal_selector = &mob_arc.mob_entity.goals_selector;

            goal_selector.add_goal(0, Box::new(SwimGoal::default()));
            goal_selector.add_goal(
                1,
                Box::new(IllusionerCastingSpellGoal {
                    illusioner: illusioner_weak.clone(),
                }),
            );
            goal_selector.add_goal(1, Box::new(ObtainRaidLeaderBannerGoal));
            goal_selector.add_goal(2, Box::new(HoldGroundAttackGoal::new(10.0)));
            fleeing::apply(goal_selector, ILLUSIONER_FLEES);
            goal_selector.add_goal(
                4,
                Box::new(IllusionerSpellGoal::new(
                    illusioner_weak.clone(),
                    IllusionerSpellKind::Mirror,
                )),
            );
            goal_selector.add_goal(
                5,
                Box::new(IllusionerSpellGoal::new(
                    illusioner_weak,
                    IllusionerSpellKind::Blindness,
                )),
            );
            goal_selector.add_goal(6, Box::new(BowAttackGoal::new(0.5, 20, 20, 15.0)));
            goal_selector.add_goal(4, Box::new(LongDistancePatrolGoal::new(0.7, 0.595)));
            goal_selector.add_goal(4, Box::new(RaiderMoveThroughVillageGoal::new(1.05)));
            goal_selector.add_goal(4, Box::new(PathfindToRaidGoal::default()));
            goal_selector.add_goal(5, Box::new(RaiderCelebrationGoal));
            goal_selector.add_goal(5, Box::new(WanderAroundGoal::new(1.0)));
            goal_selector.add_goal(
                6,
                LookAtEntityGoal::with_default(mob_weak, &EntityType::PLAYER, 8.0),
            );
            goal_selector.add_goal(7, Box::new(RandomLookAroundGoal::default()));

            let target_selector = &mob_arc.mob_entity.target_selector;
            target_selector.add_goal(1, raider::revenge_goal());
            hunting::apply(target_selector, &mob_arc.mob_entity, ILLUSIONER_HUNTS);
        };

        mob_arc
    }

    pub fn is_casting_spell(&self) -> bool {
        self.spell_casting_tick_count.load(Ordering::Relaxed) > 0
    }

    pub fn set_spell_casting_time(&self, ticks: i32) {
        self.spell_casting_tick_count
            .store(ticks, Ordering::Relaxed);
    }

    pub fn set_current_spell(&self, spell: IllagerSpell) {
        self.current_spell.store(spell as u8, Ordering::Relaxed);
        self.mob_entity.living_entity.entity.set_synced_data(
            pumpkin_data::tracked_data::illusioner::SPELL_CASTING_ID,
            spell as u8 as i8,
        );
    }
}

impl Mob for IllusionerEntity {
    fn get_mob_entity(&self) -> &MobEntity {
        &self.mob_entity
    }

    fn mob_tick(&self, _caller: &dyn EntityBase) {
        let ticks = self.spell_casting_tick_count.load(Ordering::Relaxed);
        if ticks > 0 {
            self.spell_casting_tick_count
                .store(ticks - 1, Ordering::Relaxed);
        }
    }

    fn populate_default_equipment_slots(
        &self,
        _world: &Arc<World>,
        _difficulty: &RegionalDifficulty,
    ) {
        self.mob_entity
            .living_entity
            .entity_equipment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .put(&EquipmentSlot::MAIN_HAND, ItemStack::new(1, &Item::BOW));
    }

    fn as_patrolling_monster(&self) -> Option<&dyn PatrollingMonster> {
        Some(self)
    }

    fn as_raider(&self) -> Option<&dyn Raider> {
        Some(self)
    }

    fn mob_write_nbt(&self, nbt: &mut NbtCompound) {
        self.write_raider_nbt(nbt);
    }

    fn mob_read_nbt(&self, nbt: &NbtCompound) {
        self.read_raider_nbt(nbt);
    }
}

impl PatrollingMonster for IllusionerEntity {
    fn get_patrol_data(&self) -> &PatrolData {
        &self.raider_data.patrol_data
    }
}

impl Raider for IllusionerEntity {
    fn get_raider_data(&self) -> &RaiderData {
        &self.raider_data
    }

    fn get_celebrate_sound(&self) -> Sound {
        Sound::EntityEvokerCelebrate
    }
}

#[derive(Clone, Copy)]
enum IllusionerSpellKind {
    Mirror,
    Blindness,
}

impl IllusionerSpellKind {
    const fn spell(self) -> IllagerSpell {
        match self {
            Self::Mirror => IllagerSpell::Disappear,
            Self::Blindness => IllagerSpell::Blindness,
        }
    }

    const fn casting_time(self) -> i32 {
        20
    }

    const fn cooldown(self) -> i32 {
        match self {
            Self::Mirror => 340,
            Self::Blindness => 180,
        }
    }

    const fn prepare_sound(self) -> Sound {
        match self {
            Self::Mirror => Sound::EntityIllusionerPrepareMirror,
            Self::Blindness => Sound::EntityIllusionerPrepareBlindness,
        }
    }
}

struct IllusionerSpellGoal {
    illusioner: Weak<IllusionerEntity>,
    kind: IllusionerSpellKind,
    warmup_delay: i32,
    next_attack_tick: i32,
    last_target_id: i32,
}

impl IllusionerSpellGoal {
    const fn new(illusioner: Weak<IllusionerEntity>, kind: IllusionerSpellKind) -> Self {
        Self {
            illusioner,
            kind,
            warmup_delay: 0,
            next_attack_tick: 0,
            last_target_id: -1,
        }
    }

    fn perform(&self, illusioner: &IllusionerEntity) {
        match self.kind {
            IllusionerSpellKind::Mirror => {
                illusioner
                    .mob_entity
                    .living_entity
                    .add_effect(pumpkin_data::potion::Effect {
                        effect_type: &StatusEffect::INVISIBILITY,
                        duration: 1200,
                        amplifier: 0,
                        ambient: false,
                        show_particles: true,
                        show_icon: true,
                        blend: false,
                    });
            }
            IllusionerSpellKind::Blindness => {
                if let Some(target) = illusioner.mob_entity.get_target()
                    && let Some(living) = target.get_living_entity()
                {
                    let source: &dyn EntityBase = illusioner;
                    living.add_effect_with_source(
                        pumpkin_data::potion::Effect {
                            effect_type: &StatusEffect::BLINDNESS,
                            duration: 400,
                            amplifier: 0,
                            ambient: false,
                            show_particles: true,
                            show_icon: true,
                            blend: false,
                        },
                        Some(source),
                    );
                }
            }
        }
    }
}

impl Goal for IllusionerSpellGoal {
    fn can_start(&mut self, _mob: &dyn Mob) -> bool {
        let Some(illusioner) = self.illusioner.upgrade() else {
            return false;
        };
        if illusioner.is_casting_spell() {
            return false;
        }
        let entity = &illusioner.mob_entity.living_entity.entity;
        if entity.tick_count.load(Ordering::Relaxed) < self.next_attack_tick {
            return false;
        }
        let Some(target) = illusioner.mob_entity.get_target() else {
            return false;
        };
        if !target.get_entity().is_alive() {
            return false;
        }
        match self.kind {
            IllusionerSpellKind::Mirror => !illusioner
                .mob_entity
                .living_entity
                .has_effect(&StatusEffect::INVISIBILITY),
            IllusionerSpellKind::Blindness => {
                target.get_entity().entity_id != self.last_target_id
                    && entity.world.load().level_info.load().difficulty as i32 >= 2
                    && target
                        .get_living_entity()
                        .is_some_and(|living| !living.has_effect(&StatusEffect::BLINDNESS))
            }
        }
    }

    fn should_continue(&mut self, _mob: &dyn Mob) -> bool {
        self.warmup_delay > 0
    }

    fn start(&mut self, _mob: &dyn Mob) {
        self.warmup_delay = 20;
        let Some(illusioner) = self.illusioner.upgrade() else {
            return;
        };
        illusioner.set_spell_casting_time(self.kind.casting_time());
        let entity = &illusioner.mob_entity.living_entity.entity;
        self.next_attack_tick = entity.tick_count.load(Ordering::Relaxed) + self.kind.cooldown();
        illusioner.set_current_spell(self.kind.spell());
        entity.play_sound(self.kind.prepare_sound());
        if matches!(self.kind, IllusionerSpellKind::Blindness)
            && let Some(target) = illusioner.mob_entity.get_target()
        {
            self.last_target_id = target.get_entity().entity_id;
        }
    }

    fn tick(&mut self, _mob: &dyn Mob) {
        self.warmup_delay -= 1;
        if self.warmup_delay == 0 {
            let Some(illusioner) = self.illusioner.upgrade() else {
                return;
            };
            self.perform(&illusioner);
            illusioner
                .mob_entity
                .living_entity
                .entity
                .play_sound(Sound::EntityIllusionerCastSpell);
        }
    }

    fn controls(&self) -> Controls {
        Controls::MOVE | Controls::LOOK
    }
}

struct IllusionerCastingSpellGoal {
    illusioner: Weak<IllusionerEntity>,
}

impl Goal for IllusionerCastingSpellGoal {
    fn can_start(&mut self, _mob: &dyn Mob) -> bool {
        self.illusioner
            .upgrade()
            .is_some_and(|illusioner| illusioner.is_casting_spell())
    }

    fn should_continue(&mut self, _mob: &dyn Mob) -> bool {
        self.can_start(_mob)
    }

    fn start(&mut self, _mob: &dyn Mob) {
        if let Some(illusioner) = self.illusioner.upgrade() {
            illusioner
                .mob_entity
                .living_entity
                .entity
                .velocity
                .store(Vector3::new(0.0, 0.0, 0.0));
        }
    }

    fn stop(&mut self, _mob: &dyn Mob) {
        if let Some(illusioner) = self.illusioner.upgrade() {
            illusioner.set_current_spell(IllagerSpell::None);
        }
    }

    fn tick(&mut self, _mob: &dyn Mob) {
        if let Some(illusioner) = self.illusioner.upgrade()
            && let Some(target) = illusioner.mob_entity.get_target()
        {
            illusioner
                .mob_entity
                .look_control
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .look_at_entity_with_range(&target, 30.0, 30.0);
        }
    }

    fn controls(&self) -> Controls {
        Controls::MOVE | Controls::LOOK
    }
}
