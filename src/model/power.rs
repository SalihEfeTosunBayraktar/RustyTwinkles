use std::collections::BTreeSet;

use crate::model::MonitorId;

// Güç anahtarı için arayüzün bilmesi gerekenler / What the UI needs to know about the power switch
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PowerView {
    // Kapatmayı desteklemediği anlaşılan monitörler; anahtar gösterilmez / Known not to support it; no switch
    pub unsupported: BTreeSet<MonitorId>,
    // Açık olan tek ekran; kapatılamaz / The only display that is on; it cannot be switched off
    pub blocked: BTreeSet<MonitorId>,
}
