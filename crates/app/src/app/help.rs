// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <http://www.gnu.org/licenses/>.

//! Help opening the Apertrust Guide ([`crate::help`]; decision 97): the page's URL built,
//! asked first unless its address was agreed to, and opened in the system's browser.

use apertrust_tools::help::Topic;
use eframe::egui;

use crate::{App, alerts, dialog_host, help};

impl App {
    /// Help for `topic`, or the Guide's start page for none: opens its page at once where
    /// the person agreed to open `help.url`, and otherwise asks first, naming the address,
    /// the page opened on Open ([`App::help_answered`]). Nothing opens while another alert
    /// is up, or where the platform shows none, which keeps asking first.
    pub(crate) fn help(&mut self, topic: Option<&Topic>, ctx: &egui::Context) {
        let kept = &self.shell.help;
        let version = apertrust_base::program!().version;
        let url = help::Guide::new(&kept.url, version, self.shell.locale).url(topic);
        if !help::asks(kept.allowed.as_deref(), &kept.url) {
            self.platform.open_url(&url, ctx);
            return;
        }
        let address = kept.url.clone();
        let request = help::request(ctx, &address);
        let purpose = alerts::Purpose::Help;
        match self.alerts.ask(&mut self.dialogs, purpose, &request, ctx) {
            dialog_host::Ask::Shown => self.help_asked = Some(help::Asked { url, address }),
            asked @ (dialog_host::Ask::Busy
            | dialog_host::Ask::NoAlerts
            | dialog_host::Ask::Failed) => {
                tracing::warn!(target: "control", "help not opened: {asked:?}, nothing asked");
            }
        }
    }

    /// Open pressed on Help's question: opens the page asked about, and keeps its address
    /// as `help.allowed`, so Help opens at once from then on while `help.url` stays it.
    pub(crate) fn help_answered(&mut self, ctx: &egui::Context) {
        let Some(asked) = self.help_asked.take() else {
            return;
        };
        self.shell.help.allowed = Some(asked.address);
        self.platform.open_url(&asked.url, ctx);
    }
}
