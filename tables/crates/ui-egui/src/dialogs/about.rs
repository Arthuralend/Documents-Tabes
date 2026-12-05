use super::Dialog;

/// Help ▸ About Table: the app, its suite and developer (as in Write's About), in the interface
/// language. The credits are compiled in (`crate::credits`, docs/contributors.md).
pub(super) fn about(ui: &mut egui::Ui, d: &mut Dialog) {
    // The licence texts, with their copyright notices, ship with the app.
    let _ = &d.tab;
    let lang = crate::i18n::current(ui.ctx());
    ui.heading("Table");
    // The suite's name, a brand: the same in every language.
    ui.label(egui::RichText::new("FS Office Table").weak());
    ui.label(lang.tr("Version {version}").replace("{version}", env!("CARGO_PKG_VERSION")));
    ui.add_space(4.0);
    ui.label(lang.tr("A free, open-source spreadsheet that opens and saves Excel workbooks."));
    ui.label(lang.tr("Developer: FantasticSoftware"));
    ui.label(egui::RichText::new(lang.tr("Free software under the MIT or Apache-2.0 licence.")).small().weak());
}
