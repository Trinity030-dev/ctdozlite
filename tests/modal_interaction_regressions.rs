use eframe::egui::{self, Event, Modifiers, MouseWheelUnit, Pos2, RawInput, Rect, Vec2};
use zalo_rust::chat::Thread;
use zalo_rust::gui::{map_viewer_wheel_zoom, schedule_editor_target};
use zalo_rust::scheduler::ScheduledMessage;

fn scheduled_for_group() -> ScheduledMessage {
    ScheduledMessage {
        id: 7,
        thread_id: "group-b".into(),
        thread_name: "Group B".into(),
        is_group: true,
        text: "Scheduled text".into(),
        deliver_at: 2_000,
        created_at: 1_000,
        status: "pending".into(),
        error_msg: String::new(),
    }
}

#[test]
fn schedule_editor_keeps_edited_recipient_when_another_thread_is_selected() {
    let selected = Thread {
        id: "person-a".into(),
        name: "Person A".into(),
        ..Default::default()
    };
    let items = vec![scheduled_for_group()];
    assert_eq!(
        schedule_editor_target(Some(7), &items, Some(&selected)),
        Some(("group-b".into(), "Group B".into(), true))
    );
    assert_eq!(
        schedule_editor_target(None, &items, Some(&selected)),
        Some(("person-a".into(), "Person A".into(), false))
    );
}

#[test]
fn schedule_editor_does_not_substitute_selected_thread_when_edited_item_disappears() {
    let selected = Thread {
        id: "person-a".into(),
        ..Default::default()
    };
    assert_eq!(schedule_editor_target(Some(7), &[], Some(&selected)), None);
    assert_eq!(
        schedule_editor_target(Some(7), &[scheduled_for_group()], None),
        Some(("group-b".into(), "Group B".into(), true))
    );
    assert_eq!(schedule_editor_target(None, &[], None), None);
}

fn wheel_frames(
    direction: f32,
    pointer: Pos2,
    initial_zoom: u8,
    notches: &[usize],
) -> (u8, usize, bool) {
    let ctx = egui::Context::default();
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1024.0, 768.0));
    let stage = Rect::from_min_max(Pos2::new(0.0, 78.0), screen.max);
    let mut zoom = initial_zoom;
    let mut changes = 0;
    let mut saw_smoothing_tail = false;
    for frame in 0..40 {
        let mut input = RawInput {
            screen_rect: Some(screen),
            time: Some(frame as f64 / 60.0),
            ..Default::default()
        };
        if frame == 0 {
            input.events.push(Event::PointerMoved(pointer));
        }
        if notches.contains(&frame) {
            input.events.push(Event::MouseWheel {
                unit: MouseWheelUnit::Line,
                delta: Vec2::new(0.0, direction),
                modifiers: Modifiers::NONE,
            });
        }
        let _ = ctx.run(input, |ctx| {
            ctx.input(|input| {
                saw_smoothing_tail |=
                    input.raw_scroll_delta.y == 0.0 && input.smooth_scroll_delta.y.abs() > 0.1;
                let next = map_viewer_wheel_zoom(zoom, input, stage);
                changes += usize::from(next != zoom);
                zoom = next;
            });
        });
    }
    (zoom, changes, saw_smoothing_tail)
}

#[test]
fn map_wheel_changes_zoom_once_when_egui_smooths_one_notch_across_frames() {
    for (direction, expected) in [(1.0, 17), (-1.0, 15)] {
        let (zoom, changes, saw_tail) = wheel_frames(direction, Pos2::new(512.0, 400.0), 16, &[1]);
        assert!(saw_tail, "the real egui smoothing tail must be exercised");
        assert_eq!(zoom, expected);
        assert_eq!(changes, 1);
    }
}

#[test]
fn map_wheel_handles_separate_notches_without_zooming_over_the_toolbar() {
    assert_eq!(
        wheel_frames(1.0, Pos2::new(512.0, 400.0), 10, &[1, 15]).0,
        12
    );
    assert_eq!(wheel_frames(-1.0, Pos2::new(512.0, 40.0), 16, &[1]).0, 16);
}

#[test]
fn map_wheel_stays_within_viewer_zoom_limits() {
    assert_eq!(wheel_frames(1.0, Pos2::new(512.0, 400.0), 18, &[1]).0, 18);
    assert_eq!(wheel_frames(-1.0, Pos2::new(512.0, 400.0), 3, &[1]).0, 3);
}
