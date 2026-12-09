pub mod app;
pub mod browser;
pub mod export_modal;
pub mod icons;
pub mod inspector;
pub mod state;
pub mod theme;
pub mod timeline_ui;
pub mod top_bar;
pub mod viewport;
pub mod widgets;

pub use app::RustCutApp;
pub use state::{BrowserTab, EditorState, Selection};

#[cfg(test)]
mod tests {
    use super::*;
    use rustcut_core::{TransitionCategory, TransitionKind};

    #[test]
    fn test_ui_state_transitions_search_and_category_filter() {
        let mut state = EditorState::new();
        assert_eq!(state.filtered_transitions().len(), 60);

        state.transition_category = Some(TransitionCategory::GlitchAndDigital);
        assert_eq!(state.filtered_transitions().len(), 8);

        state.transition_category = Some(TransitionCategory::LiquidAndOrganic);
        assert_eq!(state.filtered_transitions().len(), 4);

        state.transition_category = None;
        state.transition_search = "whip".to_string();
        assert_eq!(state.filtered_transitions().len(), 9); // matches "Camera & Whip" category

        state.transition_search = "whip pan".to_string();
        let hits = state.filtered_transitions();
        assert_eq!(hits, vec![TransitionKind::WhipPan]);

        // Applying a transition updates the nearest junction and records Undo history
        state.apply_transition_to_nearest_junction(TransitionKind::LiquidMelt);
        assert!(state.history.can_undo());
    }

    #[test]
    fn test_ui_blade_split_freeze_duplicate_and_markers() {
        let mut state = EditorState::new();
        let main_id = state.project.timeline.main_video_track_id().unwrap();
        let before_count = state.project.timeline.track(main_id).unwrap().clips.len();

        state.playhead_us = 1_500_000;
        state.split_at_playhead();
        let after_count = state.project.timeline.track(main_id).unwrap().clips.len();
        assert_eq!(after_count, before_count + 1);

        state.duplicate_selected_clip();
        assert_eq!(
            state.project.timeline.track(main_id).unwrap().clips.len(),
            before_count + 2
        );

        state.delete_selected(true);
        assert_eq!(
            state.project.timeline.track(main_id).unwrap().clips.len(),
            before_count + 1
        );

        state.toggle_marker_at_playhead();
        assert_eq!(state.project.timeline.markers.len(), 1);
    }
}
