use cxx_qt_lib::QString;
use std::pin::Pin;

use mitsuki_core::i18n::Phrase;
use mitsuki_core::process::{self, ErrorAction, ErrorNotification};
use mitsuki_core::{install_sizes, notifications};

use crate::i18n::translate;

impl super::qobject::GameModel {
    pub fn drain_notifications(mut self: Pin<&mut Self>) {
        for n in notifications::take_pending() {
            self.as_mut().notification(
                &QString::from(n.level.as_str()),
                &translate(&n.title),
                &translate(&n.message),
            );
        }
    }

    pub fn drain_launch_requests(mut self: Pin<&mut Self>) {
        for request in process::take_launch_requests() {
            let index = self.library.index_of(&request.game_id).map(|i| i as i32);

            match index {
                Some(i) if self.as_mut().launch_game(i, &QString::default()) => continue,
                Some(_) => {}
                None => process::notify_error(ErrorNotification {
                    game_id: request.game_id.clone(),
                    title: Phrase::LaunchFailed.into(),
                    message: Phrase::GameMissing.into(),
                    action: ErrorAction::None,
                }),
            }
            request.release();
        }
    }

    pub fn drain_update_notifications(mut self: Pin<&mut Self>) {
        for n in process::take_update_notifications() {
            let display_name = self
                .library
                .game(&n.game_id)
                .map(|g| g.metadata.name.clone())
                .unwrap_or_default();
            self.as_mut().update_required(
                &QString::from(&n.game_id),
                &QString::from(&n.app_id),
                &QString::from(&display_name),
                &QString::from(&n.from_version),
                &QString::from(&n.to_version),
                &QString::from(&n.download_size.to_string()),
                n.can_diff,
                n.delta_supported,
                &QString::from(n.kind.as_str()),
            );
        }
    }

    pub fn drain_errors(mut self: Pin<&mut Self>) {
        for n in process::take_errors() {
            let display_name = self
                .library
                .game(&n.game_id)
                .map(|g| g.metadata.name.clone())
                .unwrap_or_default();
            self.as_mut().error_required(
                &QString::from(&n.game_id),
                &QString::from(&display_name),
                &translate(&n.title),
                &translate(&n.message),
                &QString::from(n.action.as_str()),
            );
        }
    }

    pub fn drain_save_conflicts(mut self: Pin<&mut Self>) {
        for conflict in process::take_save_conflicts() {
            self.as_mut().save_conflict(
                &QString::from(&conflict.game_id),
                &QString::from(&conflict.store_option),
                conflict.local as f64,
                conflict.cloud as f64,
            );
        }
    }

    pub fn drain_install_sizes(mut self: Pin<&mut Self>) {
        for r in install_sizes::take_pending() {
            let payload = serde_json::json!({
                "download": r.download_bytes.to_string(),
                "install": r.install_bytes.to_string(),
                "launchExe": r.launch_exe,
                "dlcs": r.dlcs,
                "error": r.error,
            })
            .to_string();
            self.as_mut()
                .install_size_result(&QString::from(&r.request_id), &QString::from(&payload));
        }
    }

    pub fn drain_game_details(mut self: Pin<&mut Self>) {
        for r in install_sizes::take_details_pending() {
            self.as_mut()
                .game_details_result(&QString::from(&r.request_id), &QString::from(&r.payload));
        }
    }
}
