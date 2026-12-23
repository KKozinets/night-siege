# Временная правка для прогона: за игрока решает бот, ввод идёт обычной дорогой через клиента.
import sys,re
R=sys.argv[1]
def rep(f,o,n):
    raw=open(R+f,'rb').read().decode('utf8'); c='\r\n' in raw; t=raw.replace('\r\n','\n'); assert t.count(o)==1,(f,o,t.count(o)); t=t.replace(o,n); open(R+f,'wb').write((t.replace('\n','\r\n') if c else t).encode('utf8'))
rep('crates/net/src/lib.rs','mod client;','/// Ввод бота.\npub static PILOT: std::sync::Mutex<Option<Input>> = std::sync::Mutex::new(None);\nmod client;')
rep('crates/net/src/server.rs','        let alone = !self.slots.iter().any(Slot::live);','''        if std::env::var("NS_BOT").is_ok() {
            thread_local!(static BOT: std::cell::RefCell<sim::bot::Bot> = std::cell::RefCell::new(sim::bot::Bot::careful()));
            use sim::bot::Drive;
            let i = BOT.with(|b| loop {
                match b.borrow_mut().drive(&p.game, 0, DT) {
                    Drive::Step(i) => break i,
                    Drive::Lift(i) => {
                        if let Some(n) = p.game.nav.snap(world::cell(p.game.players[0].p)) { p.game.players[0].p = world::mid(p.game.nav.cells[n as usize]); }
                        break i;
                    }
                    Drive::Skip => {}
                }
            });
            let mut slot = crate::PILOT.lock().unwrap();
            let old = slot.take().unwrap_or_default();
            *slot = Some(Input { press: i.press | old.press, attack: i.attack | old.attack, jump: i.jump | old.jump, item: i.item.or(old.item), ..i });
            if std::env::var("NS_GOD").is_ok() { let m = &mut p.game.players[0]; m.hp = 100.0; m.health = Default::default(); }
        }
        let alone = !self.slots.iter().any(Slot::live);''')
rep('src/lobby.rs','    let i = c.take(dt);\n','''    let mut i = c.take(dt);
    if let Some(b) = net::PILOT.lock().unwrap().as_mut() {
        i = Input { light: (s.now().clock - 12.0).abs() > 7.0, ..*b };
        (c.yaw, c.pitch) = (b.yaw, b.pitch);
        (b.press, b.attack, b.jump, b.item) = (false, false, false, None);
    }
''')
