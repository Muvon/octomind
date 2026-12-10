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

//! A session's state is cleared when the session ends, and nothing guarantees
//! the session services were ever started before such a call arrives: a session
//! that failed on its way in is still freed. Every reader and clearer therefore
//! has to hold up in a process where no registry exists yet. The unit tests
//! all run in one process whose registries are initialized long before most of
//! them execute, so those paths can only run here, in a binary of its own that
//! touches the registries first thing.

use octomind::session::context as session;

#[test]
fn session_state_reads_empty_and_clears_before_any_registry_exists() {
	let sid = "never-started-session".to_string();

	// Readers answer with their empty value.
	assert!(!session::has_hints_for_session(&sid));
	assert!(session::get_env_skills(&sid).is_empty());
	assert!(session::get_dynamic_servers_for_session(&sid).is_empty());
	assert!(!session::has_dynamic_server(&sid, "server"));
	assert!(!session::disable_dynamic_server_for_session(&sid, "server"));
	assert_eq!(session::remove_dynamic_server_for_session(&sid, "server"), None);
	assert_eq!(session::decrement_capability_refcount(&sid, "server"), 0);
	assert!(session::take_skill_capability_servers(&sid, "skill").is_empty());
	assert_eq!(session::get_current_workdir(&sid), None);

	// Clearing never panics, whether or not anything is stored.
	session::clear_notification_sender_for_session(&sid);
	session::clear_session_workdir(&sid);
	session::clear_session_role(&sid);
	session::clear_session_mode(&sid);
	session::clear_session_config(&sid);
	session::clear_plan_storage(&sid);
	session::clear_task_start_index(&sid);
	session::clear_context_epoch(&sid);
	session::clear_schedule_notify(&sid);
	session::clear_schedule_storage(&sid);
	session::clear_hints_for_session(&sid);
	session::clear_shown_tool_help(&sid);
	session::clear_dynamic_servers_for_session(&sid);
	session::remove_active_skill(&sid, "skill");
	session::clear_active_skills(&sid);
	session::clear_env_skills(&sid);
	session::clear_capability_refcounts(&sid);
	session::clear_skill_capability_servers(&sid);

	// The notification registry is the one a caller may initialize itself;
	// clearing still holds up once it exists.
	session::init_notification_registry();
	session::clear_notification_sender_for_session(&sid);
	assert!(session::get_dynamic_servers_for_session(&sid).is_empty());
}
