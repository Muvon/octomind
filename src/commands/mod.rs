// Copyright 2026 Muvon Un Limited
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

pub mod acp;
#[cfg(feature = "server")]
pub mod common;
pub mod compact;
pub mod complete;
pub mod config;
pub mod configure;
pub mod login;
pub mod run;
pub mod send;
#[cfg(feature = "server")]
pub mod server;
pub mod tap;
#[cfg(test)]
#[path = "../../tests/fixtures/template_with_assistant_role.rs"]
pub(crate) mod template_with_assistant_role;
#[cfg(test)]
pub(crate) mod test_support;
pub mod untap;
pub mod vars;
pub mod workflow;

pub use acp::AcpArgs;
pub use compact::CompactArgs;
pub use complete::CompleteArgs;
pub use config::ConfigArgs;
pub use login::LoginArgs;
pub use run::RunArgs;
pub use send::SendArgs;
#[cfg(feature = "server")]
pub use server::ServerArgs;
pub use tap::TapArgs;
pub use untap::UntapArgs;
pub use vars::VarsArgs;
pub use workflow::WorkflowArgs;
