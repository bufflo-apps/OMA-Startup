use omastartup_core as core;

const SAMPLE: &str = "[Desktop Entry]\nType=Application\nName=My App\nName[ko]=내 앱\nComment=Does things\nExec=/usr/bin/myapp --flag\nIcon=myapp\nX-GNOME-Autostart-Delay=5\n\n[Desktop Action quit]\nName=Quit\nExec=/usr/bin/myapp --quit\n";

#[test]
fn parses_desktop_entry_group_only() {
    let d = core::parse_desktop(SAMPLE);
    assert_eq!(d.name, "My App");
    assert_eq!(d.comment, "Does things");
    assert_eq!(d.exec_cmd, "/usr/bin/myapp --flag");
    assert!(d.is_enabled());
}

#[test]
fn hidden_and_gnome_flag_mean_off() {
    assert!(!core::parse_desktop("[Desktop Entry]\nName=A\nHidden=true\n").is_enabled());
    assert!(
        !core::parse_desktop("[Desktop Entry]\nName=A\nX-GNOME-Autostart-enabled=false\n")
            .is_enabled()
    );
    assert!(core::parse_desktop("[Desktop Entry]\nName=A\nHidden=false\n").is_enabled());
}

#[test]
fn toggle_off_then_on_keeps_other_lines() {
    let off = core::set_enabled_in_desktop(SAMPLE, false);
    assert!(off.contains("Hidden=true"));
    assert!(off.contains("X-GNOME-Autostart-enabled=false"));
    assert!(off.contains("Exec=/usr/bin/myapp --flag"));
    assert!(off.contains("X-GNOME-Autostart-Delay=5"));
    // keys inserted inside [Desktop Entry], not in the action group
    let entry_part = off.split("[Desktop Action").next().unwrap();
    assert!(entry_part.contains("Hidden=true"));
    assert!(!core::parse_desktop(&off).is_enabled());

    let on = core::set_enabled_in_desktop(&off, true);
    assert!(on.contains("Hidden=false"));
    assert!(core::parse_desktop(&on).is_enabled());
    // toggling twice does not duplicate keys
    assert_eq!(on.matches("Hidden=").count(), 1);
    assert_eq!(on.matches("X-GNOME-Autostart-enabled=").count(), 1);
}

#[test]
fn toggle_without_desktop_entry_group() {
    let out = core::set_enabled_in_desktop("# just a comment\n", false);
    assert!(out.contains("[Desktop Entry]"));
    assert!(!core::parse_desktop(&out).is_enabled());
}

#[test]
fn merge_user_shadows_system() {
    let user = vec![core::RawDesktop {
        file_name: "foo.desktop".into(),
        path: "/home/u/.config/autostart/foo.desktop".into(),
        content: "[Desktop Entry]\nName=Foo\nExec=/usr/bin/foo\nHidden=true\n".into(),
    }];
    let system = vec![
        core::RawDesktop {
            file_name: "foo.desktop".into(),
            path: "/etc/xdg/autostart/foo.desktop".into(),
            content: "[Desktop Entry]\nName=Foo\nExec=/usr/bin/foo\n".into(),
        },
        core::RawDesktop {
            file_name: "bar.desktop".into(),
            path: "/etc/xdg/autostart/bar.desktop".into(),
            content: "[Desktop Entry]\nName=Bar\nExec=/usr/bin/bar\n".into(),
        },
    ];
    let entries = core::merge_autostart(&user, &system);
    assert_eq!(entries.len(), 2);
    let foo = entries
        .iter()
        .find(|e| e.file_name == "foo.desktop")
        .unwrap();
    assert_eq!(foo.origin, "override");
    assert!(!foo.enabled);
    assert!(foo.deletable);
    assert_eq!(foo.system_path, "/etc/xdg/autostart/foo.desktop");
    let bar = entries
        .iter()
        .find(|e| e.file_name == "bar.desktop")
        .unwrap();
    assert_eq!(bar.origin, "system");
    assert!(bar.read_only);
    assert!(!bar.deletable);
    assert!(bar.enabled);
}

#[test]
fn slug_and_unique_names() {
    assert_eq!(core::slugify("My Cool App!"), "my-cool-app");
    assert_eq!(core::slugify("한국어 앱"), "startup-entry");
    let existing = vec!["my-app.desktop".to_string(), "my-app-2.desktop".to_string()];
    assert_eq!(
        core::unique_file_name("My App", &existing),
        "my-app-3.desktop"
    );
    assert_eq!(core::unique_file_name("Other", &existing), "other.desktop");
}

#[test]
fn new_entry_validation_and_content() {
    assert!(core::validate_new_entry("", "foo").is_err());
    assert!(core::validate_new_entry("Foo", "  ").is_err());
    assert!(core::validate_new_entry("Foo", "a\nb").is_err());
    assert!(core::validate_new_entry("Foo", "/usr/bin/foo").is_ok());
    let text = core::make_desktop("Foo", "/usr/bin/foo --x", "hi");
    let d = core::parse_desktop(&text);
    assert_eq!(d.name, "Foo");
    assert_eq!(d.exec_cmd, "/usr/bin/foo --x");
    assert!(d.is_enabled());
}

#[test]
fn protection_rules() {
    assert_eq!(core::protection_for("pipewire.service").0, "core-service");
    assert_eq!(
        core::protection_for("xdg-desktop-portal.service").0,
        "core-service"
    );
    assert_eq!(
        core::protection_for("gnome-keyring-pkcs11.desktop").0,
        "core-service"
    );
    assert_eq!(core::protection_for("dbus.service").0, "core-service");
    assert_eq!(core::protection_for("ibus-daemon.service").1, "important");
    assert_eq!(
        core::protection_for("my-notes.desktop"),
        (String::new(), String::new())
    );
}

#[test]
fn parses_unit_files_and_skips_static() {
    let out = "pipewire.service enabled enabled\n\
               myapp.service disabled disabled\n\
               dbus.service static -\n\
               masked-one.service masked masked\n\
               some.timer enabled enabled\n";
    let units = core::parse_unit_files(out);
    assert_eq!(units.len(), 4); // v4: timer included
    assert_eq!(units[0].unit, "pipewire.service");
    assert_eq!(units[2].state, "masked");
}

#[test]
fn parses_unit_show_blocks() {
    let out = "Id=pipewire.service\nDescription=PipeWire Multimedia Service\n\
               ExecStart={ path=/usr/bin/pipewire ; argv[]=/usr/bin/pipewire --config x ; ignore_errors=no ; }\n\
               FragmentPath=/usr/lib/systemd/user/pipewire.service\n\
               \n\
               Id=myapp.service\nDescription=\nExecStart={ path=/opt/myapp ; argv[]=/opt/myapp ; }\nFragmentPath=/home/u/.config/systemd/user/myapp.service\n";
    let shows = core::parse_unit_show(out);
    assert_eq!(shows.len(), 2);
    assert_eq!(shows[0].description, "PipeWire Multimedia Service");
    assert_eq!(shows[0].exec_cmd, "/usr/bin/pipewire --config x");
    assert_eq!(shows[1].exec_cmd, "/opt/myapp");
}

#[test]
fn systemd_entries_enabled_and_protected() {
    let units = core::parse_unit_files(
        "pipewire.service enabled enabled\nmyapp.service disabled disabled\n",
    );
    let entries = core::systemd_entries(&units, &[]);
    let pw = entries
        .iter()
        .find(|e| e.file_name == "pipewire.service")
        .unwrap();
    assert!(pw.enabled);
    assert_eq!(pw.protected_reason, "core-service");
    assert!(!pw.deletable);
    let my = entries
        .iter()
        .find(|e| e.file_name == "myapp.service")
        .unwrap();
    assert!(!my.enabled);
    assert_eq!(
        core::systemd_toggle_command("myapp.service", true),
        vec!["systemctl", "--user", "enable", "myapp.service"]
    );
}

#[test]
fn trash_helpers() {
    let info = core::trash_info(
        "/home/u/.config/autostart/a%b.desktop",
        "2026-12-23T14:00:00",
    );
    assert!(info.contains("Path=/home/u/.config/autostart/a%25b.desktop"));
    assert!(info.contains("DeletionDate=2026-12-23T14:00:00"));
    let existing = vec!["a.desktop".to_string(), "a.desktop.2".to_string()];
    assert_eq!(
        core::unique_trash_name("a.desktop", &existing),
        "a.desktop.3"
    );
    assert_eq!(core::unique_trash_name("b.desktop", &existing), "b.desktop");
}

#[test]
fn v4_edit_delay_and_exec_parsing() {
    let edited = core::edit_desktop(SAMPLE, "New Name", "hi", "/usr/bin/x --flag %f", 30);
    let d = core::parse_desktop(&edited);
    assert_eq!(d.name, "New Name");
    assert_eq!(d.delay_secs, 30);
    assert!(edited.contains("[Desktop Action quit]"));
    assert_eq!(core::parse_exec_tokens("/usr/bin/x \"a b\" %f %% --y='z'"),
        vec!["/usr/bin/x", "a b", "%", "--y='z'"]);
    assert_eq!(core::exec_program("env FOO=1 /usr/bin/x --a"), "/usr/bin/x");
    assert_eq!(core::exec_program("\"/opt/my app/run\" %U"), "/opt/my app/run");
}
#[test]
fn v4_timer_cron_blame_wrapper() {
    assert!(core::systemd_timer_unit("a.service", 60).contains("OnBootSec=60s"));
    let cron = core::parse_crontab("*/5 * * * * /usr/bin/job\n# comment\n@reboot /bin/x\n", "crontab");
    assert_eq!(cron.len(), 2);
    assert_eq!(core::parse_blame("1.5s a.service\n200ms b.service\n"),
        vec![(1500, "a.service".into()), (200, "b.service".into())]);
    assert!(core::conditional_wrapper("ac", "/usr/bin/x").contains("exec /usr/bin/x"));
    assert!(core::broken_reason("/nope", false, true, true).contains("실행 파일 없음"));
    // timer/socket units are listed in v4
    let units = core::parse_unit_files("a.timer enabled enabled\nb.socket disabled disabled\n");
    assert_eq!(units.len(), 2);
}
