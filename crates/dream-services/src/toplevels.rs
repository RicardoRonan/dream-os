use std::collections::HashMap;

use anyhow::{Context, Result};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::{
    Event as HandleEvent, ExtForeignToplevelHandleV1,
};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_list_v1;
use wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_list_v1::{
    Event as ListEvent, ExtForeignToplevelListV1,
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Toplevel {
    pub title: String,
    pub app_id: String,
}

#[derive(Default)]
struct State {
    toplevels: HashMap<u32, Toplevel>,
    order: Vec<u32>,
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ExtForeignToplevelListV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ExtForeignToplevelListV1,
        event: ListEvent,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let ListEvent::Toplevel { toplevel } = event {
            let id = toplevel.id().protocol_id();
            state.order.push(id);
            state.toplevels.insert(id, Toplevel::default());
        }
    }

    wayland_client::event_created_child!(State, ExtForeignToplevelListV1, [
        ext_foreign_toplevel_list_v1::EVT_TOPLEVEL_OPCODE => (ExtForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ExtForeignToplevelHandleV1, ()> for State {
    fn event(
        state: &mut Self,
        handle: &ExtForeignToplevelHandleV1,
        event: HandleEvent,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let id = handle.id().protocol_id();
        let entry = state.toplevels.entry(id).or_default();
        match event {
            HandleEvent::Title { title } => entry.title = title,
            HandleEvent::AppId { app_id } => entry.app_id = app_id,
            _ => {}
        }
    }
}

pub fn list() -> Result<Vec<Toplevel>> {
    let conn = Connection::connect_to_env().context("connecting to Wayland")?;
    let (globals, mut queue) =
        registry_queue_init::<State>(&conn).context("initialising Wayland registry")?;
    let qh = queue.handle();
    let has = globals
        .contents()
        .clone_list()
        .iter()
        .any(|global| global.interface.starts_with("ext_foreign_toplevel_list"));
    if !has {
        anyhow::bail!("ext_foreign_toplevel_list_v1 is not advertised by this compositor");
    }
    let list: ExtForeignToplevelListV1 = globals.bind(&qh, 1..=1, ())?;
    let mut state = State::default();
    for _ in 0..6 {
        queue.roundtrip(&mut state)?;
    }
    let output = state
        .order
        .iter()
        .filter_map(|id| state.toplevels.get(id))
        .filter(|toplevel| !toplevel.app_id.is_empty() || !toplevel.title.is_empty())
        .cloned()
        .collect();
    list.destroy();
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toplevel_defaults_are_empty() {
        let toplevel = Toplevel::default();
        assert!(toplevel.app_id.is_empty());
        assert!(toplevel.title.is_empty());
    }
}
