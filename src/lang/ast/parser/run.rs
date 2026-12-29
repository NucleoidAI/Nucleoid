use super::abbreviations::Abbreviations;
use super::argument_rows::ArgumentRows;
use super::assignment_values::AssignmentValues;
use super::axes::Axes;
use super::binder_groups::BinderGroups;
use super::consecutives::Consecutives;
use super::counted::Counts;
use super::descriptions::Descriptions;
use super::distincts::Distincts;
use super::double_stars::DoubleStars;
use super::equals::Equals;
use super::guards::Guards;
use super::indexed::Indexed;
use super::majorities::Majorities;
use super::members::Members;
use super::nones::Nones;
use super::operator_functions::OperatorFunctions;
use super::optimizes::Optimizes;
use super::ordinals::Ordinals;
use super::path_groups::PathGroups;
use super::paths::Paths;
use super::patterns::Patterns;
use super::percentages::Percentages;
use super::picks::Picks;
use super::plurals::Plurals;
use super::return_values::ReturnValues;
use super::rows::Rows;
use super::solves::Solves;
use super::source::Theorems;
use super::tallies::Tallies;
use super::throws::Throws;
use super::uniqueness::Uniqueness;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Run {
    pub(super) counts: Counts,
    pub(super) paths: Paths,
    pub(super) axes: Axes,
    pub(super) patterns: Patterns,
    pub(super) nones: Nones,
    pub(super) indexed: Indexed,
    pub(super) double_stars: DoubleStars,
    pub(super) descriptions: Descriptions,
    pub(super) rows: Rows,
    pub(super) picks: Picks,
    pub(super) majorities: Majorities,
    pub(super) throws: Throws,
    pub(super) guards: Guards,
    pub(super) binder_groups: BinderGroups,
    pub(super) return_values: ReturnValues,
    pub(super) distincts: Distincts,
    pub(super) percentages: Percentages,
    pub(super) members: Members,
    pub(super) path_groups: PathGroups,
    pub(super) plurals: Plurals,
    pub(super) argument_rows: ArgumentRows,
    pub(super) assignment_values: AssignmentValues,
    pub(super) ordinals: Ordinals,
    pub(super) tallies: Tallies,
    pub(super) abbreviations: Abbreviations,
    pub(super) operator_functions: OperatorFunctions,
    pub(super) uniqueness: Uniqueness,
    pub(super) equals: Equals,
    pub(super) solves: Solves,
    pub(super) consecutives: Consecutives,
    pub(super) optimizes: Optimizes,
    pub(super) theorems: Theorems,
}

impl Run {
    pub(super) const ACCEPTED: Self = Self {
        counts: Counts::Accepted,
        paths: Paths::Accepted,
        axes: Axes::Accepted,
        patterns: Patterns::Accepted,
        nones: Nones::Accepted,
        indexed: Indexed::Accepted,
        double_stars: DoubleStars::Accepted,
        descriptions: Descriptions::Accepted,
        rows: Rows::Accepted,
        picks: Picks::Accepted,
        majorities: Majorities::Accepted,
        throws: Throws::Accepted,
        guards: Guards::Accepted,
        binder_groups: BinderGroups::Accepted,
        return_values: ReturnValues::Accepted,
        distincts: Distincts::Accepted,
        percentages: Percentages::Accepted,
        members: Members::Accepted,
        path_groups: PathGroups::Accepted,
        plurals: Plurals::Accepted,
        argument_rows: ArgumentRows::Accepted,
        assignment_values: AssignmentValues::Accepted,
        ordinals: Ordinals::Accepted,
        tallies: Tallies::Accepted,
        abbreviations: Abbreviations::Accepted,
        operator_functions: OperatorFunctions::Accepted,
        uniqueness: Uniqueness::Accepted,
        equals: Equals::Accepted,
        solves: Solves::Accepted,
        consecutives: Consecutives::Accepted,
        optimizes: Optimizes::Accepted,
        theorems: Theorems::Accepted,
    };

    pub(super) const COUNTED: Self = Self {
        counts: Counts::Read,
        ..Self::ACCEPTED
    };

    pub(super) const PATHED: Self = Self {
        paths: Paths::Read,
        ..Self::COUNTED
    };

    pub(super) const SUBSCRIPTED: Self = Self {
        axes: Axes::Read,
        ..Self::PATHED
    };

    pub(super) const DESTRUCTURED: Self = Self {
        patterns: Patterns::Read,
        ..Self::SUBSCRIPTED
    };

    pub(super) const NEGATED: Self = Self {
        nones: Nones::Read,
        ..Self::DESTRUCTURED
    };

    pub(super) const INDEXED: Self = Self {
        indexed: Indexed::Read,
        ..Self::NEGATED
    };

    pub(super) const STARRED: Self = Self {
        double_stars: DoubleStars::Read,
        ..Self::INDEXED
    };

    pub(super) const DESCRIBED: Self = Self {
        descriptions: Descriptions::Read,
        ..Self::STARRED
    };

    pub(super) const ROWED: Self = Self {
        rows: Rows::Read,
        ..Self::DESCRIBED
    };

    pub(super) const PICKED: Self = Self {
        picks: Picks::Read,
        ..Self::ROWED
    };

    pub(super) const MAJORITY: Self = Self {
        majorities: Majorities::Read,
        ..Self::PICKED
    };

    pub(super) const THROWN: Self = Self {
        throws: Throws::Read,
        ..Self::MAJORITY
    };

    pub(super) const GUARDED: Self = Self {
        guards: Guards::Read,
        ..Self::THROWN
    };

    pub(super) const GROUPED: Self = Self {
        binder_groups: BinderGroups::Read,
        ..Self::GUARDED
    };

    pub(super) const RETURNED: Self = Self {
        return_values: ReturnValues::Read,
        ..Self::GROUPED
    };

    pub(super) const DISTINCT: Self = Self {
        distincts: Distincts::Read,
        ..Self::RETURNED
    };

    pub(super) const PERCENTAGE: Self = Self {
        percentages: Percentages::Read,
        ..Self::DISTINCT
    };

    pub(super) const CONDITIONED: Self = Self {
        members: Members::Read,
        ..Self::PERCENTAGE
    };

    pub(super) const PATH_GROUPED: Self = Self {
        path_groups: PathGroups::Read,
        ..Self::CONDITIONED
    };

    pub(super) const PLURAL: Self = Self {
        plurals: Plurals::Read,
        ..Self::PATH_GROUPED
    };

    pub(super) const ARGUMENT_ROWED: Self = Self {
        argument_rows: ArgumentRows::Read,
        ..Self::PATH_GROUPED
    };

    pub(super) const ASSIGNED: Self = Self {
        assignment_values: AssignmentValues::Read,
        ..Self::PLURAL
    };

    pub(super) const ORDINAL: Self = Self {
        ordinals: Ordinals::Read,
        ..Self::ASSIGNED
    };

    pub(super) const TALLIED: Self = Self {
        tallies: Tallies::Read,
        ..Self::ORDINAL
    };

    pub(super) const ABBREVIATED: Self = Self {
        abbreviations: Abbreviations::Read,
        ..Self::TALLIED
    };

    pub(super) const OPERATED: Self = Self {
        operator_functions: OperatorFunctions::Read,
        ..Self::ABBREVIATED
    };

    pub(super) const ROWED_OPERATED: Self = Self {
        operator_functions: OperatorFunctions::Read,
        ..Self::ARGUMENT_ROWED
    };

    pub(super) const UNIQUE: Self = Self {
        uniqueness: Uniqueness::Read,
        ..Self::OPERATED
    };

    pub(super) const ROWED_UNIQUE: Self = Self {
        uniqueness: Uniqueness::Read,
        ..Self::ROWED_OPERATED
    };

    pub(super) const EQUAL: Self = Self {
        equals: Equals::Read,
        ..Self::UNIQUE
    };

    pub(super) const ROWED_EQUAL: Self = Self {
        equals: Equals::Read,
        ..Self::ROWED_UNIQUE
    };

    pub(super) const SOLVED: Self = Self {
        solves: Solves::Read,
        ..Self::EQUAL
    };

    pub(super) const ROWED_SOLVED: Self = Self {
        solves: Solves::Read,
        ..Self::ROWED_EQUAL
    };

    pub(super) const CONSECUTIVE: Self = Self {
        consecutives: Consecutives::Read,
        ..Self::SOLVED
    };

    pub(super) const ROWED_CONSECUTIVE: Self = Self {
        consecutives: Consecutives::Read,
        ..Self::ROWED_SOLVED
    };

    pub(super) const OPTIMIZED: Self = Self {
        optimizes: Optimizes::Read,
        ..Self::CONSECUTIVE
    };

    pub(super) const ROWED_OPTIMIZED: Self = Self {
        optimizes: Optimizes::Read,
        ..Self::ROWED_CONSECUTIVE
    };

    pub(super) const ABBREVIATED_MEMBERSHIPS: Self = Self {
        abbreviations: Abbreviations::Memberships,
        ..Self::OPTIMIZED
    };

    pub(super) fn without_members(self) -> Self {
        Self {
            members: Members::Accepted,
            ..self
        }
    }

    pub(super) fn with_theorems(self, theorems: Theorems) -> Self {
        Self { theorems, ..self }
    }
}
