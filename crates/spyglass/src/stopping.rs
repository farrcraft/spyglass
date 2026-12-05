//! Map calls a caller can stop from another thread (ADR 0078): [`Session::stopping`] gives a
//! view of the session whose map calls check a [`Stop`] as they go, and return
//! [`Error::Stopped`] soon after it's raised. Calls made on the session itself never stop.

use crate::{
    AreaRequest, AreaStatistics, BiomeLocate, BiomeMap, BiomeQuery, CarvingMap, ContainerLocate,
    Error, FeatureLocate, FeatureOptions, FeatureQuery, FlowerMap, FlowerShare, FoundContainer,
    FoundFeature, HeightMap, ItemQuery, Known, Layers, LocateOptions, MapArea, MapFeatures, Result,
    Session, Stop, StructureLocate, StructureQuery, StructureStart, UndergroundMap,
};

/// Whether a map call should give up: the stop it was made with, if any. Checked between
/// units of work (a chunk placed or carved, a band of rows), never inside one, so the answers
/// a call gives don't depend on it.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Halt<'s>(Option<&'s Stop>);

impl Halt<'_> {
    /// For calls that never stop.
    pub(crate) const NEVER: Halt<'static> = Halt(None);

    /// For calls that stop when `stop` is raised.
    pub(crate) fn from_stop(stop: &Stop) -> Halt<'_> {
        Halt(Some(stop))
    }

    /// Whether the stop has been raised: for the searches in lower crates, which ask a
    /// callback.
    pub(crate) fn raised(self) -> bool {
        self.0.is_some_and(Stop::is_stopped)
    }

    /// `Err(Error::Stopped)` once the stop has been raised.
    pub(crate) fn check(self) -> Result<()> {
        match self.0 {
            Some(stop) if stop.is_stopped() => Err(Error::Stopped),
            _ => Ok(()),
        }
    }
}

/// A [`Session`] whose map calls stop when `stop` is raised, made by [`Session::stopping`].
/// Each call gives the same answer as the session's call of the same name, or
/// [`Error::Stopped`].
#[derive(Clone, Copy)]
pub struct Stopping<'s, 'w> {
    session: &'s Session<'w>,
    halt: Halt<'s>,
}

impl<'w> Session<'w> {
    /// This session's map calls, stopped when `stop` is raised from another thread: they then
    /// return [`Error::Stopped`] within a fraction of a second (ADR 0078). For a front end that
    /// computes the map in the background and stops what it no longer needs.
    pub fn stopping<'s>(&'s self, stop: &'s Stop) -> Stopping<'s, 'w> {
        Stopping {
            session: self,
            halt: Halt(Some(stop)),
        }
    }
}

impl<'w> Stopping<'_, 'w> {
    /// The session the calls are made on.
    pub fn session(&self) -> &Session<'w> {
        self.session
    }

    /// [`Session::area_statistics`], stopped when the stop is raised.
    pub fn area_statistics(&self, request: &AreaRequest) -> Result<AreaStatistics> {
        self.session.area_statistics_halting(request, self.halt)
    }

    /// [`Session::locate_structure`], stopped when the stop is raised.
    pub fn locate_structure(
        &self,
        query: &StructureQuery,
        from: [i32; 3],
        options: &LocateOptions,
    ) -> Result<StructureLocate> {
        self.session
            .structure_search_halting(query, from, options, false, self.halt)
    }

    /// [`Session::nearest_structure`], stopped when the stop is raised.
    pub fn nearest_structure(
        &self,
        query: &StructureQuery,
        from: [i32; 3],
        options: &LocateOptions,
    ) -> Result<StructureLocate> {
        self.session
            .structure_search_halting(query, from, options, true, self.halt)
    }

    /// [`Session::locate_biome`], stopped when the stop is raised.
    pub fn locate_biome(
        &self,
        query: &BiomeQuery,
        from: [i32; 3],
        radius: i32,
    ) -> Result<BiomeLocate> {
        self.session
            .locate_biome_halting(query, from, radius, self.halt)
    }

    /// [`Session::nearest_feature`], stopped when the stop is raised.
    pub fn nearest_feature(
        &self,
        query: &FeatureQuery,
        from: [i32; 3],
        radius: i32,
        options: FeatureOptions,
    ) -> Result<FeatureLocate> {
        self.session
            .nearest_feature_halting(query, from, radius, options, self.halt)
    }

    /// [`Session::nearest_container`], stopped when the stop is raised.
    pub fn nearest_container(
        &self,
        query: &ItemQuery,
        from: [i32; 3],
        radius: i32,
    ) -> Result<ContainerLocate> {
        self.session
            .nearest_container_halting(query, from, radius, self.halt)
    }

    /// [`Session::biome_map`], stopped when the stop is raised.
    pub fn biome_map(&self, area: &MapArea) -> Result<BiomeMap> {
        self.session.biome_map_halting(area, None, self.halt)
    }

    /// [`Session::biome_map_with`], stopped when the stop is raised.
    pub fn biome_map_with(&self, area: &MapArea, known: &Known<BiomeMap>) -> Result<BiomeMap> {
        self.session.biome_map_halting(area, Some(known), self.halt)
    }

    /// [`Session::height_map`], stopped when the stop is raised.
    pub fn height_map(&self, area: &MapArea) -> Result<HeightMap> {
        self.session.height_map_halting(area, None, self.halt)
    }

    /// [`Session::height_map_with`], stopped when the stop is raised.
    pub fn height_map_with(&self, area: &MapArea, known: &Known<HeightMap>) -> Result<HeightMap> {
        self.session
            .height_map_halting(area, Some(known), self.halt)
    }

    /// [`Session::surface_biome_map`], stopped when the stop is raised.
    pub fn surface_biome_map(&self, heights: &HeightMap) -> Result<BiomeMap> {
        self.session
            .surface_biome_map_halting(heights, None, self.halt)
    }

    /// [`Session::surface_biome_map_with`], stopped when the stop is raised.
    pub fn surface_biome_map_with(
        &self,
        heights: &HeightMap,
        known: &Known<BiomeMap>,
    ) -> Result<BiomeMap> {
        self.session
            .surface_biome_map_halting(heights, Some(known), self.halt)
    }

    /// [`Session::carving_map`], stopped when the stop is raised.
    pub fn carving_map(&self, area: &MapArea) -> Result<CarvingMap> {
        self.session.carving_map_halting(area, None, self.halt)
    }

    /// [`Session::carving_map_with`], stopped when the stop is raised.
    pub fn carving_map_with(
        &self,
        area: &MapArea,
        known: &Known<CarvingMap>,
    ) -> Result<CarvingMap> {
        self.session
            .carving_map_halting(area, Some(known), self.halt)
    }

    /// [`Session::underground_map`], stopped when the stop is raised.
    pub fn underground_map(
        &self,
        area: &MapArea,
        layers: &Layers,
        carvings: Option<&CarvingMap>,
    ) -> Result<UndergroundMap> {
        self.session
            .underground_map_halting(area, layers, carvings, None, self.halt)
    }

    /// [`Session::underground_map_with`], stopped when the stop is raised.
    pub fn underground_map_with(
        &self,
        area: &MapArea,
        layers: &Layers,
        carvings: Option<&CarvingMap>,
        known: &Known<UndergroundMap>,
    ) -> Result<UndergroundMap> {
        self.session
            .underground_map_halting(area, layers, carvings, Some(known), self.halt)
    }

    /// [`Session::flower_map`], stopped when the stop is raised.
    pub fn flower_map(&self, area: &MapArea) -> Result<FlowerMap> {
        self.session.flower_map_halting(area, None, self.halt)
    }

    /// [`Session::flower_heights`], stopped when the stop is raised.
    pub fn flower_heights(
        &self,
        area: &MapArea,
        flower: &str,
        range: [i32; 2],
        step: u32,
    ) -> Result<Vec<FlowerShare>> {
        self.session
            .flower_heights_halting(area, flower, range, step, self.halt)
    }

    /// [`Session::flower_map_with`], stopped when the stop is raised.
    pub fn flower_map_with(&self, area: &MapArea, known: &Known<FlowerMap>) -> Result<FlowerMap> {
        self.session
            .flower_map_halting(area, Some(known), self.halt)
    }

    /// [`Session::map_features`], stopped when the stop is raised.
    pub fn map_features(&self, area: &MapArea, layers: &Layers) -> Result<MapFeatures> {
        self.session.map_features_halting(area, layers, self.halt)
    }

    /// [`Session::structures_in`], stopped when the stop is raised.
    pub fn structures_in(
        &self,
        query: &StructureQuery,
        min: [i32; 2],
        max: [i32; 2],
        confirm: bool,
    ) -> Result<Vec<StructureStart>> {
        self.session
            .structures_in_halting(query, min, max, confirm, self.halt)
    }

    /// [`Session::features_in`], stopped when the stop is raised.
    pub fn features_in(
        &self,
        query: &FeatureQuery,
        min: [i32; 2],
        max: [i32; 2],
        options: FeatureOptions,
    ) -> Result<Vec<FoundFeature>> {
        self.session
            .features_in_halting(query, min, max, options, self.halt)
    }

    /// [`Session::containers_in`], stopped when the stop is raised.
    pub fn containers_in(&self, min: [i32; 2], max: [i32; 2]) -> Result<Vec<FoundContainer>> {
        self.session.containers_where(min, max, None, self.halt)
    }

    /// [`Session::containers_holding`], stopped when the stop is raised.
    pub fn containers_holding(
        &self,
        query: &ItemQuery,
        min: [i32; 2],
        max: [i32; 2],
    ) -> Result<Vec<FoundContainer>> {
        self.session
            .containers_holding_halting(query, min, max, self.halt)
    }
}
