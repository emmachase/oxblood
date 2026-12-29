//! The protocols that libwayland doesn't bring itself, as text that [`interfaces`](super::wire::interfaces) turns into its
//! tables. Checked against the tables inside GTK 4 with `tools/linux/protocols.py`.

// An interface and its version, then the requests after `>` and the events after `<`, each with its signature:
// i int, u uint, f fixed, s string, o object, n new object, a array, h file, ? may be null. The order is the opcode.
const PROTOCOLS: &str = r#"xdg_wm_base 6
>destroy,create_positioner n,get_xdg_surface no,pong u
<ping u
xdg_surface 6
>destroy,get_toplevel n,get_popup n?oo,set_window_geometry iiii,ack_configure u
<configure u
xdg_toplevel 6
>destroy,set_parent ?o,set_title s,set_app_id s,show_window_menu ouii,move ou,resize ouu,set_max_size ii,set_min_size ii,set_maximized,unset_maximized,set_fullscreen ?o,unset_fullscreen,set_minimized
<configure iia,close,configure_bounds ii,wm_capabilities a
zxdg_decoration_manager_v1 1
>destroy,get_toplevel_decoration no
<
zxdg_toplevel_decoration_v1 1
>destroy,set_mode u,unset_mode
<configure u
wp_viewporter 1
>destroy,get_viewport no
<
wp_viewport 1
>destroy,set_source ffff,set_destination ii
<
wp_fractional_scale_manager_v1 1
>destroy,get_fractional_scale no
<
wp_fractional_scale_v1 1
>destroy
<preferred_scale u
wp_cursor_shape_manager_v1 1
>destroy,get_pointer no,get_tablet_tool_v2 no
<
wp_cursor_shape_device_v1 1
>destroy,set_shape uu
<
zwp_pointer_gestures_v1 1
>get_swipe_gesture no,get_pinch_gesture no
<
zwp_pointer_gesture_pinch_v1 1
>destroy
<begin uuou,update uffff,end uui
zxdg_exporter_v2 1
>destroy,export_toplevel no
<
zxdg_exported_v2 1
>destroy
<handle s
xdg_activation_v1 1
>destroy,get_activation_token n,activate so
<
zwp_text_input_manager_v3 1
>destroy,get_text_input no
<
zwp_text_input_v3 1
>destroy,enable,disable,set_surrounding_text sii,set_text_change_cause u,set_content_type uu,set_cursor_rectangle iiii,commit
<enter o,leave o,preedit_string ?sii,commit_string ?s,delete_surrounding_text uu,done u
"#;

pub(super) struct Message {
    pub(super) name: &'static str,
    pub(super) signature: &'static str,
}

pub(super) struct Protocol {
    pub(super) name: &'static str,
    pub(super) version: u32,
    pub(super) requests: Vec<Message>,
    pub(super) events: Vec<Message>,
}

pub(super) fn protocols() -> Vec<Protocol> {
    let mut out: Vec<Protocol> = Vec::new();
    for line in PROTOCOLS.lines() {
        if let Some((name, version)) = line.split_once(' ').filter(|_| !line.starts_with(['>', '<'])) {
            let version = version.parse().expect("a protocol's name is followed by its version");
            out.push(Protocol { name, version, requests: Vec::new(), events: Vec::new() });
        } else if let Some(last) = out.last_mut() {
            let list = messages(&line[1..]);
            if line.starts_with('>') { last.requests = list } else { last.events = list }
        }
    }
    out
}

/// `name signature,name signature`
fn messages(list: &'static str) -> Vec<Message> {
    list.split(',')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let (name, signature) = part.split_once(' ').unwrap_or((part, ""));
            Message { name, signature }
        })
        .collect()
}
