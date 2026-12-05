//! A whole bundle's dimensions (ADR 0023): each dimension's [`World`] opened the first time it's
//! asked for, and sessions over every dimension for one seed.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock, PoisonError};

use spyglass_data::bundle::Bundle;
use spyglass_data::pack::Pack;

use crate::{Dimension, DimensionType, Error, Result, Session, World, dimension_type};

/// The Default preset's dimensions of one version bundle. Opening it reads only the bundle's
/// manifest and dimension types; each dimension's data is loaded on first use and kept, so
/// every caller shares one load. `Send + Sync`, like [`World`].
pub struct Game {
    /// The version bundle.
    bundle: Bundle,
    /// Each dimension's `coordinate_scale`, if the preset has the dimension.
    scales: [Option<f64>; 3],
    /// Each dimension's `min_y` and `height`, if the preset has the dimension.
    builds: [Option<[i32; 2]>; 3],
    /// Each dimension's world, by [`Dimension::index`], once it's opened.
    worlds: [OnceLock<World>; 3],
    /// Held while a dimension's world loads, so threads asking at once load it once.
    loading: [Mutex<()>; 3],
    /// Why a dimension can't be answered for, when a save's report opened the game.
    blocked: [Option<String>; 3],
}

impl Game {
    /// The bundle in `dir` (e.g. `bundles/26.3`).
    pub fn open(dir: impl Into<PathBuf>) -> Result<Game> {
        Self::open_blocked(Bundle::open(dir)?, [None, None, None])
    }

    /// The bundle in `dir` with `packs` applied over it, lowest first, as
    /// [`World::open_with_packs`] applies them: each dimension's world loads everything the
    /// packs could change the first time it's asked for.
    pub fn open_with_packs(dir: impl Into<PathBuf>, packs: &[Pack]) -> Result<Game> {
        Self::open_blocked(Bundle::open(dir)?.with_packs(packs)?, [None, None, None])
    }

    /// `bundle`'s game, with any packs applied to it, refusing each dimension that has a reason
    /// in `blocked`.
    pub(crate) fn open_blocked(bundle: Bundle, blocked: [Option<String>; 3]) -> Result<Game> {
        let mut scales = [None; 3];
        let mut builds = [None; 3];
        for dimension in Dimension::ALL {
            let i = dimension.index();
            match dimension_type(&bundle, dimension.id()) {
                Ok(id) => {
                    let loaded = DimensionType::load(&bundle, &id)?;
                    scales[i] = Some(loaded.coordinate_scale);
                    builds[i] = Some(loaded.build);
                }
                Err(Error::Unknown { .. }) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(Game {
            bundle,
            scales,
            builds,
            worlds: Default::default(),
            loading: Default::default(),
            blocked,
        })
    }

    /// The game version, e.g. `26.3`.
    pub fn version(&self) -> &str {
        &self.bundle.manifest().version
    }

    /// The data packs applied over the bundle, lowest first: each one's name and content hash.
    pub fn packs(&self) -> impl Iterator<Item = (&str, &str)> {
        self.bundle
            .layers()
            .iter()
            .map(|layer| (layer.name.as_str(), layer.hash.as_str()))
    }

    /// Why this game's answers are unchecked, if they are (ADR 0039).
    pub fn unchecked_version(&self) -> Option<crate::UncheckedVersion> {
        let manifest = self.bundle.manifest();
        crate::UncheckedVersion::of(&manifest.version, manifest.data_version)
    }

    /// The version bundle, with its packs applied.
    pub(crate) fn bundle(&self) -> &Bundle {
        &self.bundle
    }

    /// `dimension`'s world, opened the first time it's asked for. Fails if the dimension can't
    /// be loaded, or if the save this game was opened for can't be answered for in it.
    pub fn world(&self, dimension: Dimension) -> Result<&World> {
        let i = dimension.index();
        if let Some(reason) = &self.blocked[i] {
            return Err(Error::Unsupported(reason.clone()));
        }
        if let Some(world) = self.worlds[i].get() {
            return Ok(world);
        }
        // Another thread may have loaded it while this one waited. A failed load leaves it
        // unloaded, to try again.
        let _loading = self.loading[i]
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(world) = self.worlds[i].get() {
            return Ok(world);
        }
        let world = World::from_bundle(self.bundle.clone(), dimension)?;
        Ok(self.worlds[i].get_or_init(|| world))
    }

    /// `dimension`'s coordinate scale: 8 for the Nether, 1 for the others.
    pub fn coordinate_scale(&self, dimension: Dimension) -> Result<f64> {
        self.scales[dimension.index()].ok_or_else(|| Error::Unknown {
            what: "dimension",
            id: dimension.id().to_string(),
        })
    }

    /// `dimension`'s build height: its lowest block's y and how many blocks high it is
    /// (`min_y` and `height`), from its dimension type.
    pub fn build_height(&self, dimension: Dimension) -> Result<[i32; 2]> {
        self.builds[dimension.index()].ok_or_else(|| Error::Unknown {
            what: "dimension",
            id: dimension.id().to_string(),
        })
    }

    /// Block column `(x, z)` in `from` converted to `to`'s coordinates, as the game scales a
    /// teleport (`DimensionType.getTeleportationScale`): each coordinate times `from`'s scale
    /// over `to`'s, in `double`, rounded down, and kept in `i32`. The End isn't linked to the
    /// other dimensions by coordinates, so converting between it and another is an error
    /// (`docs/specs/search.md#dimensions`).
    pub fn convert(&self, [x, z]: [i32; 2], from: Dimension, to: Dimension) -> Result<[i32; 2]> {
        if from == to {
            return Ok([x, z]);
        }
        if from == Dimension::End || to == Dimension::End {
            return Err(Error::NotLinked { from, to });
        }
        let scale = self.coordinate_scale(from)? / self.coordinate_scale(to)?;
        Ok([x, z].map(|v| (f64::from(v) * scale).floor() as i32))
    }

    /// Every dimension for `seed`, each bound the first time it's asked for.
    pub fn session(&self, seed: i64) -> GameSession<'_> {
        GameSession {
            game: self,
            seed,
            sessions: Default::default(),
            search: false,
        }
    }

    /// [`session`](Self::session) for a search's checks, binding each dimension as
    /// [`World::search_session`] does.
    pub(crate) fn search_session(&self, seed: i64) -> GameSession<'_> {
        GameSession {
            search: true,
            ..self.session(seed)
        }
    }
}

/// A [`Game`] bound to a seed: a [`Session`] per dimension, each bound on first use.
pub struct GameSession<'g> {
    /// The game it binds.
    game: &'g Game,
    /// The seed it's bound to.
    seed: i64,
    /// Each dimension's session, by [`Dimension::index`], once it's bound.
    sessions: [OnceLock<Session<'g>>; 3],
    /// Whether it's bound for a search's checks ([`World::search_session`]).
    search: bool,
}

impl<'g> GameSession<'g> {
    /// The game.
    pub fn game(&self) -> &'g Game {
        self.game
    }

    /// The seed.
    pub fn seed(&self) -> i64 {
        self.seed
    }

    /// `dimension`'s session, opening its world and binding it the first time it's asked for.
    pub fn dimension(&self, dimension: Dimension) -> Result<&Session<'g>> {
        let i = dimension.index();
        if let Some(session) = self.sessions[i].get() {
            return Ok(session);
        }
        let world = self.game.world(dimension)?;
        let session = if self.search {
            world.search_session(self.seed)?
        } else {
            world.session(self.seed)?
        };
        Ok(self.sessions[i].get_or_init(|| session))
    }
}
