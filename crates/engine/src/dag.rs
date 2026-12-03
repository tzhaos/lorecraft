//! Visual multi-lane DAG graph layout calculator for revision histories.

use lorecraft_backend::RevisionSummary;

/// Layout geometry for a single revision row in the visual DAG sidebar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DagRowLayout {
    /// Column lane occupied by this revision's commit node (`0` = primary trunk).
    pub lane: usize,
    /// Total active lanes passing through this row.
    pub lane_count: usize,
    /// Active vertical rails entering from the row above.
    pub incoming_lanes: Vec<usize>,
    /// Edges connecting this row's `lane` to parent lanes in the row below: `(parent_lane, is_merge)`.
    pub outgoing_edges: Vec<(usize, bool)>,
    /// Straight pass-through lanes continuing from above to below.
    pub passthrough_lanes: Vec<usize>,
}

/// Computes visual lane assignments and edges for an ordered (newest-first) slice of revisions.
#[must_use]
pub fn compute_dag_layout(revisions: &[RevisionSummary]) -> Vec<DagRowLayout> {
    // `active_lanes[i]` holds the expected next revision hash for lane `i`.
    let mut active_lanes: Vec<Option<String>> = Vec::new();
    let mut rows = Vec::with_capacity(revisions.len());

    for rev in revisions {
        let incoming_lanes: Vec<usize> = active_lanes.iter().enumerate().filter_map(|(idx, slot)| slot.as_ref().map(|_| idx)).collect();

        // Find existing lane waiting for this revision, or allocate first free lane.
        let lane = if let Some(pos) = active_lanes.iter().position(|slot| slot.as_deref() == Some(rev.revision.as_str())) {
            pos
        } else if let Some(free) = active_lanes.iter().position(Option::is_none) {
            active_lanes[free] = Some(rev.revision.clone());
            free
        } else {
            active_lanes.push(Some(rev.revision.clone()));
            active_lanes.len() - 1
        };

        // Collapse any duplicate lanes waiting for the same revision (converging branch).
        for (idx, slot) in active_lanes.iter_mut().enumerate() {
            if idx != lane && slot.as_deref() == Some(rev.revision.as_str()) {
                *slot = None;
            }
        }

        let mut outgoing_edges = Vec::new();
        if let Some(first_parent) = rev.parents.first() {
            active_lanes[lane] = Some(first_parent.clone());
            outgoing_edges.push((lane, false));
        } else {
            active_lanes[lane] = None;
        }

        for extra_parent in rev.parents.iter().skip(1) {
            let target_lane = if let Some(existing) = active_lanes.iter().position(|slot| slot.as_deref() == Some(extra_parent.as_str())) {
                existing
            } else if let Some(free) = active_lanes.iter().position(Option::is_none) {
                active_lanes[free] = Some(extra_parent.clone());
                free
            } else {
                active_lanes.push(Some(extra_parent.clone()));
                active_lanes.len() - 1
            };
            outgoing_edges.push((target_lane, true));
        }

        // Trim trailing empty slots so lane_count stays compact.
        while active_lanes.last().is_some_and(Option::is_none) {
            let _ = active_lanes.pop();
        }

        let passthrough_lanes: Vec<usize> =
            incoming_lanes.iter().copied().filter(|&l| l != lane && active_lanes.get(l).is_some_and(Option::is_some)).collect();

        let max_outgoing = outgoing_edges.iter().map(|(l, _)| *l).max().unwrap_or(0);
        let lane_count = (lane.max(max_outgoing) + 1).max(active_lanes.len()).max(1);

        rows.push(DagRowLayout { lane, lane_count, incoming_lanes, outgoing_edges, passthrough_lanes });
    }

    rows
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn mk(id: &str, num: u64, parents: &[&str]) -> RevisionSummary {
        RevisionSummary {
            revision: id.to_owned(),
            revision_number: num,
            parents: parents.iter().map(|s| (*s).to_owned()).collect(),
            message: format!("rev {num}"),
            author: "dev".to_owned(),
            timestamp_ms: None,
            branch_id: String::new(),
            custom_metadata: BTreeMap::new(),
        }
    }

    #[test]
    fn merge_commit_opens_second_lane_and_merges_back() {
        let revs = vec![mk("r4", 4, &["r3", "r2"]), mk("r3", 3, &["r1"]), mk("r2", 2, &["r1"]), mk("r1", 1, &[])];
        let layout = compute_dag_layout(&revs);
        assert_eq!(layout.len(), 4);
        assert_eq!(layout[0].lane, 0);
        assert_eq!(layout[0].outgoing_edges, vec![(0, false), (1, true)]);
        assert_eq!(layout[2].lane, 1);
    }
}
