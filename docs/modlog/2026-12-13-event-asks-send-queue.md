## Event actor asks and the send queue (2026-12-13)

- Seen in game, zone 258 event 0x161 (the scene after the Seekers of Adoulin 2-7-1 fight): three of the event's
  actors (indices 0x180..0x182) stood as the server's placeholder (race 1, face 1, no gear) with arms and heads
  stretched. The client's log: 12 actors asked for at once 0.17 s after the zone-in, three of those sends refused
  (the send queue held 21) and again at 2.23 s; asked a third time at 4.29 s and a fourth at 6.35 s, before the
  third's answer came (6.9 s). The event started on the first answer; the second answer, with the same look, came
  0.7 s into the event and the three models were made again from it. Inferred, the client does not log op 0xb6:
  the event had dressed them in between (their stand motion had three regions before the second answer and two
  after, and the screenshots show the placeholder). The fourth actor the event dressed (index 0x17f) got no second
  0x00E and kept its look. The scene's motion files are named by the script (bank 0, op 0x5b), so they are the
  costume's skeleton's, not the placeholder's.
- Retail, build 30261204_0: op 0xb6 (FUN_100b1240) writes an event's look into the entity's own look fields (the
  race code +0xef, the parts +0xfc..+0x10a, each change marked in +0xf4 or +0x120 bit 0) and sets +0x130 bit 17. The
  0x00E handler's look (FUN_1009b0d0 for kinds 1 and 7, the model word +0xfc inline for kind 0) compares each part
  with those same fields and writes the ones that differ. Nothing there tests +0x130 bit 17; the handler returns
  before the look only for an actor op 0xac 2 reserved (+0x138 bit 31). So a 0x00E that comes after op 0xb6 puts the
  server's look back, part by part, whether or not the server's look changed.The client puts it back too (each 0x00E
  carrying a look is queued for the model loader, `client/mod.rs`), and keeps doing so: the change is in the asking,
  so that no such late answer is asked for.
- The send queue, build 30261204_0: FUN_100ddb50 (the room test) gives a slot while the ring's free count is at
  least the kept count, or to a registered id; FUN_100fde30 (the datagram builder) is where a slot the server's
  acknowledgement has reached is released. So slots come free when the next datagram is built, not when the
  acknowledgement arrives, and after a 20-packet datagram at the 2000 ms connect interval the queue refuses
  ordinary sends for two seconds. Ours matches both (`queue_room`, `MapSession::pending`).
- Ours, with the asks at once (retail asks for the first missing actor and waits for it): an event asks for as many
  missing actors, in block order, as the send queue has room for, by the count the net thread last published
  (`net::queue_free`, from `NetStats::waiting`), less six slots for the game's own sends and less its own asks of
  this and the last datagram, which that count may not hold yet (`event::next_asks`, unit test
  `asks_fit_the_queue_room`). With none of those and the room short of the spare, one ask still goes while two slots
  are free, so a queue that stays nearly full does not stall the event, and the last slot stays the game's. From an
  idle queue all of up to 14 missing actors are asked at once, as before; at a zone-in, after its 11 packets and the
  position's, three. Retail's repeat (an ask forgotten after 120 ticks, so asked again) is kept per ask, each with
  its own time (`repeat_asks`, unit test `each_ask_repeats_on_its_own`), and also waits for three of the send
  timer's datagrams from the first that ask can leave in (`ASK_ROUNDS`, `NetStats::rounds`, bumped once per timer
  datagram that leaves no sub-packet for a later one, so an ask held back by the size limit counts from the datagram
  that carries it; a mod's injected batch is not one, and a batch the mods hold counts when it goes): at the 2000 ms
  interval after a zone-in the repeat otherwise went before the first answer could come, and the repeat's answer
  came after the event had begun. At the settled 400 ms interval the three datagrams take less than the 120 ticks,
  so the period is retail's. Past four periods (480 ticks) an ask goes again whatever the datagram count says, so an
  ask the server ignored is still asked again while it stands still (a datagram the size limit keeps leaving packets
  out of, one the coder cannot pack, a batch a mod empties). Before (upstream), every missing actor was asked for at
  once (events.md "Event actors": one at a time froze the San d'Oria opening's 29 actors for 12 s on LandSandBoat;
  all at once it was ready after 3.6 s); in the case above 12 asks on top of the zone-in's 11 packets overflowed the
  20 slots, the three that did not fit (and a c2s 0x01A after them) were dropped unsent, and their repeats brought
  the late answers. Not covered, as the main thread only estimates the queue: a sender other than the event's in the
  same frame beyond the six spare slots, the batch a mod hooking outgoing packets holds (outside the count for every
  send), a new event queued while the last one's asks are still in the channel; an ask can then still be refused,
  and is asked again at its repeat. An answer after the event has begun still undoes a costume, as it would on the
  retail client; a server slower than three datagrams still gets a repeat.
- Tried and dropped (2026-12-13 to 2026-12-17): (1) the asks held by the net thread and queued only with room
  (`ActorAsk`), dropped when the event begins. Six reviews in a row each found another case where the two threads
  had to agree (held and queued asks surviving the event's start, the repeat's datagram count, injected batches
  counted as datagrams, two atomics read out of order on a weakly ordered CPU). (2) A fixed cap of five asks out
  (retail's method with five in place of one): it still only estimates when slots come free, and it slows events
  with many missing actors, worst right after a login, while the send interval comes down from 2000 ms (the San
  d'Oria opening's 29 actors, 3.6 s all at once, estimated 9 to 11 s). The queue-room asks above hold back only when
  the queue is busy, which is when the overflow happened.
- Seen in game with the form above (c1833631, 2026-12-18): the zone-in to Mog Garden (zone 280 event 0x3e8, 91
  actors bound, more missing than one batch) starts and plays its event, ready after 12.3 s with eight batches (3,
  then 14 a batch about every 0.8 s as slots came free, then 9) (the first form, e411ed52, took 13.8 s; upstream
  does not start it); on LandSandBoat (mod-dev-utils' `//cs play 258 353`), zone 258 event 0x161 played with its
  actors in costume, with the 12 asks at once, none refused, the event at 0.63 s and one 0x00E to each of its
  actors. That replay starts the event 8 s after the zone-in with the queue idle, so it does not recreate the full
  queue of the case above. Not seen in game: a login straight into an event with many missing actors (the San d'Oria
  opening), where the send interval is still coming down from 2000 ms. Not answerable from the client's code:
  whether the retail client meets the packet order above (it asks for one actor at a time); a capture of the same
  scene on the retail client would show it.
