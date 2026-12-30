mod atomic_file;
pub mod autostart;
mod autostart_command;
pub mod brightness_coordinator;
mod coordinator_memory;
mod coordinator_overrides;
mod coordinator_power;
mod coordinator_presets;
mod coordinator_profiles;
mod coordinator_ramp;
mod coordinator_settings;
mod coordinator_stepping;
pub mod idle_dimmer;
pub mod idle_logic;
pub mod level_store;
pub mod override_stack;
pub mod ramp;
pub mod scheduler;
pub mod settings_store;
pub mod solar;
pub mod solar_entry;

#[cfg(test)]
mod coordinator_memory_tests;
#[cfg(test)]
mod coordinator_power_tests;
#[cfg(test)]
mod coordinator_presets_tests;
#[cfg(test)]
mod coordinator_profiles_tests;
#[cfg(test)]
mod coordinator_startup_tests;
#[cfg(test)]
mod coordinator_tests;
#[cfg(test)]
mod coordinator_zero_tests;
#[cfg(test)]
mod idle_tests;
#[cfg(test)]
mod ramp_tests;
#[cfg(test)]
mod scheduler_ramp_tests;
#[cfg(test)]
mod scheduler_master_tests;
#[cfg(test)]
mod scheduler_manual_tests;
#[cfg(test)]
mod scheduler_tests;
#[cfg(test)]
mod solar_tests;
#[cfg(test)]
mod settings_store_tests;
#[cfg(test)]
pub(crate) mod test_mocks;
#[cfg(test)]
mod test_mocks_ports;
#[cfg(test)]
mod test_false_zero;

pub use autostart::WindowsAutostartGateway;
pub use brightness_coordinator::BrightnessCoordinator;
pub use idle_dimmer::IdleDimmer;
pub use level_store::FileLevelMemory;
pub use scheduler::{SystemClock, TimeOfDayScheduler};
pub use settings_store::FileSettingsRepository;
