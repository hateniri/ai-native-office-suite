use super::*;

#[test]
fn disconnected_allocators_cannot_mix_two_devices_claiming_the_same_slot() {
    let dir = tempfile::tempdir().unwrap();
    let base = device(1, 1);
    let (mut left, mut a) = Room::jmd(SEED, &[base]).unwrap();
    let (mut right, mut b) = copies(&left, &mut a, dir.path());
    let (x, y) = (device(2, 2), device(3, 3));
    left.enroll(&mut a, x, &dir.path().join("left")).unwrap();
    right.enroll(&mut b, y, &dir.path().join("right")).unwrap();
    assert_eq!(a[1].writer().slot, b[1].writer().slot);
    let id = seed_blocks()[0].id;
    a[1].edit_jmd(&attr(id, "actor", "甲")).unwrap();
    b[1].edit_jmd(&attr(id, "actor", "乙")).unwrap();
    let forbidden = packet(&b, 1, 0);
    let old = a[1].snapshot().unwrap();
    let cursor = a[1].cursor().unwrap();
    assert!(
        a[1].receive(&forbidden)
            .unwrap_err()
            .to_string()
            .contains("actor slot")
    );
    assert!(a[1].delta_for(&b[1].cursor().unwrap()).is_err());
    assert_eq!(a[1].snapshot().unwrap(), old);
    assert_eq!(a[1].cursor().unwrap(), cursor);
    assert!(a[1].inbox().is_empty());
    // Relaying as the common first writer also fails the epoch check.
    send(&mut b, 1, 0);
    assert!(a[0].receive(&packet(&b, 0, 1)).is_err());
    settle(&mut a);
    left.enroll(&mut a, y, &dir.path().join("resolved"))
        .unwrap();
    assert_eq!(left.assignment(2).unwrap().device, x);
    assert_eq!(left.assignment(3).unwrap().device, y);
    a[2].edit_jmd(&attr(id, "actor", "乙")).unwrap();
    settle(&mut a);
    canonical(&a);
    let hist = a[0].versions(id, "actor");
    assert_eq!(
        hist.iter()
            .map(|v| (v.at.actor, v.value.as_str()))
            .collect::<Vec<_>>(),
        [(2, "甲"), (3, "乙")]
    );
}

#[test]
fn a_fork_of_the_same_device_checkpoint_is_detected_even_through_a_relay() {
    let dir = tempfile::tempdir().unwrap();
    let (mut room, mut p) = Room::jmd(SEED, &endpoints()).unwrap();
    let file = dir.path().join("fork-point");
    p[0].checkpoint(&file).unwrap();
    let mut fork = room.resume(endpoints()[0], &file).unwrap();
    let baseline = p[1].cursor().unwrap();
    let id = seed_blocks()[0].id;
    p[0].edit_jmd(&attr(id, "版", "甲")).unwrap();
    fork.edit_jmd(&attr(id, "版", "乙")).unwrap();
    send(&mut p, 0, 1);
    assert!(
        fork.delta_for(&p[1].cursor().unwrap())
            .unwrap_err()
            .to_string()
            .contains("conflicting revisions")
    );
    let bad = fork.delta_for(&p[2].cursor().unwrap()).unwrap();
    p[2].receive(&bad).unwrap();
    p[2].edit_jmd(&attr(id, "中継", "未検証")).unwrap();
    fork.edit_jmd(&attr(id, "追加", "枝")).unwrap();
    let second = fork.delta_for(&p[2].cursor().unwrap()).unwrap();
    p[2].receive(&second).unwrap();
    let before = p[1].snapshot().unwrap();
    let cursor = p[1].cursor().unwrap();
    let relayed = p[2].delta_for(&baseline).unwrap();
    assert!(
        p[1].receive(&relayed)
            .unwrap_err()
            .to_string()
            .contains("conflicting revisions")
    );
    assert_eq!(p[1].cursor().unwrap(), cursor);
    assert_eq!(p[1].snapshot().unwrap(), before);
    assert!(p[1].versions(id, "中継").is_empty());
    assert!(room.compact(&mut p, &dir.path().join("bad")).is_err());
    assert!(!dir.path().join("bad").exists());
}

#[test]
fn handoff_keeps_earlier_authorship_and_unread_mail_with_its_principal() {
    let dir = tempfile::tempdir().unwrap();
    let (mut room, mut p) = Room::jmd(SEED, &endpoints()).unwrap();
    let id = seed_blocks()[1].id;
    p[0].edit_jmd(&attr(id, "担当", "旧")).unwrap();
    p[0].edit_jmd(&Op::Delete { id }).unwrap();
    p[1].edit_jmd(&splice(id, 0, 0, "復")).unwrap();
    settle(&mut p);
    let historical = p[0].writer();
    let notice = p[0].inbox()[0].id;
    let old = p[0].activity(id, 1);
    let delay = packet(&p, 0, 1);
    let retired = dir.path().join("old-device");
    p[0].checkpoint(&retired).unwrap();
    // The very same hardware is now operated by somebody else.
    let replacement = Device {
        principal: device(9, 9).principal,
        installation: historical.device.installation,
    };
    let group = dir.path().join("group");
    room.handoff(&mut p, 1, replacement, &group).unwrap();
    assert_eq!(room.assignment(1), Some(historical));
    assert!(room.resume(historical.device, &retired).is_err());
    assert!(p[0].receive(&delay).is_err());
    assert_eq!(p[2].writer().slot, 4);
    assert!(p[2].dispatch().is_empty());
    assert!(p[2].mark_read(notice).is_err());
    assert_eq!(p[1].inbox()[0].principal, historical.device.principal);
    assert!(!p[1].inbox()[0].read);
    p[2].edit_jmd(&attr(id, "担当", "新")).unwrap();
    p[1].mark_read(notice).unwrap();
    settle(&mut p);
    assert_eq!(p[0].activity(id, 1), old);
    let hist = p[0].versions(id, "担当");
    assert_eq!(
        hist.iter()
            .map(|v| (v.at.actor, v.value.as_str()))
            .collect::<Vec<_>>(),
        [(1, "旧"), (4, "新")]
    );
    room.handoff(&mut p, 3, device(1, 10), &group).unwrap();
    assert_eq!(p[2].writer().slot, 5);
    let new_delivery = p[2].dispatch();
    assert_eq!(new_delivery.len(), 1);
    assert_eq!((new_delivery[0].id, new_delivery[0].read), (notice, true));
    canonical(&p);
}

#[test]
fn wrong_room_device_corrupt_checkpoint_and_slot_exhaustion_fail_before_writing() {
    let dir = tempfile::tempdir().unwrap();
    let devices = endpoints();
    assert_ne!(
        Device::new(devices[0].principal).unwrap(),
        Device::new(devices[0].principal).unwrap()
    );
    assert!(
        Room::jmd(
            SEED,
            &[
                devices[0],
                Device {
                    principal: devices[1].principal,
                    ..devices[0]
                }
            ]
        )
        .is_err()
    );
    let (room, mut p) = Room::jmd(SEED, &devices).unwrap();
    let file = dir.path().join("local");
    p[0].checkpoint(&file).unwrap();
    assert!(room.resume(devices[1], &file).is_err());
    let (_, other) = Room::jmd(SEED, &devices).unwrap();
    assert!(p[0].receive(&packet(&other, 1, 0)).is_err());
    let mut bytes = fs::read(&file).unwrap();
    let n = bytes.len();
    bytes[n - 1] ^= 1;
    fs::write(&file, bytes).unwrap();
    assert!(room.resume(devices[0], &file).is_err());

    let owners: Vec<_> = (1..=50).map(|i| device(i, i)).collect();
    let (mut full, mut writers) = Room::jmd(SEED, &owners).unwrap();
    let before = writers[0].cursor().unwrap();
    assert!(
        full.handoff(&mut writers, 1, device(51, 51), &file)
            .unwrap_err()
            .to_string()
            .contains("exhausted")
    );
    assert_eq!(writers[0].cursor().unwrap(), before);
    assert_eq!(writers.len(), 50);
}

#[test]
fn the_only_device_can_retire_without_giving_its_unread_notice_to_its_successor() {
    let dir = tempfile::tempdir().unwrap();
    let group = dir.path().join("group");
    let (mut room, mut p) = Room::jmd(SEED, &[device(1, 1), device(2, 2)]).unwrap();
    let id = seed_blocks()[0].id;
    p[0].edit_jmd(&Op::Delete { id }).unwrap();
    p[1].edit_jmd(&splice(id, 0, 0, "復")).unwrap();
    settle(&mut p);
    let old = p[0].inbox()[0];
    room.handoff(&mut p, 1, device(3, 3), &group).unwrap();
    assert!(p[1].dispatch().is_empty());
    assert!(p[1].mark_read(old.id).is_err());
    room.compact(&mut p, &group).unwrap();
    // The owner currently has no live device. Re-enrollment later delivers
    // the original deletion, including its old slot, exactly once.
    room.enroll(&mut p, device(1, 4), &group).unwrap();
    let (restored, mut members) = Room::restore_group(&group).unwrap();
    assert_eq!(restored.assignment(1).unwrap().device, device(1, 1));
    assert_eq!(members[2].dispatch(), [old]);
    assert!(members[2].dispatch().is_empty());
    members[2].mark_read(old.id).unwrap();
    settle(&mut members);
    assert!(members[2].inbox()[0].read);
    assert!(members[1].inbox().is_empty());
}

#[test]
fn reenrolling_the_same_installation_only_dispatches_what_it_missed() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("group");
    let (mut room, mut p) = Room::jmd(SEED, &endpoints()).unwrap();
    let (one, two) = (seed_blocks()[0].id, seed_blocks()[1].id);
    p[0].edit_jmd(&Op::Delete { id: one }).unwrap();
    p[1].edit_jmd(&splice(one, 0, 0, "復")).unwrap();
    settle(&mut p);
    let delivered = p[0].inbox()[0].id;
    room.handoff(&mut p, 1, device(4, 4), &file).unwrap();
    p[1].mark_read(delivered).unwrap();
    p[1].edit_jmd(&Op::Delete { id: two }).unwrap();
    p[0].edit_jmd(&splice(two, 0, 0, "再")).unwrap();
    settle(&mut p);
    room.compact(&mut p, &file).unwrap();
    let (mut room, mut p) = Room::restore_group(&file).unwrap();
    room.enroll(&mut p, endpoints()[0], &file).unwrap();
    let back = p.last_mut().unwrap();
    assert_eq!(back.inbox().len(), 1);
    assert_eq!(back.inbox()[0].id, delivered);
    assert!(back.inbox()[0].read);
    let missed = back.dispatch();
    assert_eq!(missed.len(), 1);
    assert_eq!(missed[0].id.block, two);
    assert!(!missed[0].read);
    assert!(back.dispatch().is_empty());
}
