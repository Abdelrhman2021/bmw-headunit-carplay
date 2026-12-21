// Fake car behind the fake head unit's diagnostic service (our own code). It answers the UDS requests MAX Cockpit's car
// link sends through TASU as a car's control units would: the fault memory (19 02) of every unit, and the ambient
// light records and colour writes of the body module (BDC 0x40, its two LIN buses). It keeps every write it got, so
// tests can check exactly what reached the "car".
//
// It proves our requests, our parsing and our screens. It cannot prove a real car's answers: testers in real cars do.

const BDC = 0x40;
const ALL = 0xDF;
const BUSES = [{ read: [0xda, 0x5f], write: [0xda, 0x5e] }, { read: [0xe3, 0xd1], write: [0xe3, 0xd1] }];

/** A G20 with three faults in two units and 14 ambient lights on two buses. */
export function defaultCar() {
  return {
    units: {
      0x12: { faults: [[0x80, 0x1c, 0x20, 0x2f], [0x48, 0x01, 0x30, 0x08]] },   // engine (DME)
      0x40: { faults: [[0xa7, 0x10, 0x55, 0x09]] },                           // body module (BDC)
      0x60: { faults: [] },                                                    // instrument cluster
      0x29: { faults: [] },                                                    // DSC
    },
    lights: [
      [0x01, 0x03, 0x05, 0x06, 0x0c, 0x0d, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18],
      [0x1d, 0x1e],
    ],
  };
}

export class FakeCar {
  constructor(spec = defaultCar()) {
    this.spec = spec;
    this.writes = [];          // [{ bus, nad, on, bright, rgb, seconds }]
    this.requests = [];        // [{ target, sid, data }]
    this.silent = new Set(spec.silent ?? []);   // units that never answer
    this.lightBusy = !!spec.lightBusy;          // the body module answers the light read "busy" (some G21/G22)
  }

  /** The answers to one request: [[unit, uds bytes], ...] (several for a request to every unit). */
  answer(target, sid, data) {
    this.requests.push({ target, sid, data: data.slice() });
    const units = Object.keys(this.spec.units).map(Number).filter((u) => !this.silent.has(u));
    const to = target === ALL ? units : units.filter((u) => u === target);
    const out = [];
    for (const unit of to) {
      const r = this.one(unit, sid, data);
      if (r) out.push([unit, r]);
    }
    return out;
  }

  one(unit, sid, data) {
    if (sid === 0x19 && data[0] === 0x02) {
      const mask = data[1] ?? 0xff;
      const recs = [];
      for (const f of this.spec.units[unit].faults) if (f[3] & mask) recs.push(f[0], f[1], f[2], f[3]);
      return [0x59, 0x02, 0xff, ...recs];
    }
    if (sid === 0x22 && unit === BDC) {
      const bus = BUSES.findIndex((b) => b.read[0] === data[0] && b.read[1] === data[1]);
      if (bus < 0) return [0x7f, 0x22, 0x31];
      if (this.lightBusy) return [0x7f, 0x22, 0x21];
      const recs = [];
      for (let i = 0; i < 26; i++) {
        const loc = this.spec.lights[bus][i];
        recs.push(...(loc === undefined ? [0xff, 0, 0, 0, 0, 0, 0, 0, 0, 0] : [loc, 0x20, 0x80, 0xff, 60, 0, 0, 0, 0, 0]));
      }
      return [0x62, data[0], data[1], ...recs];
    }
    if (sid === 0x2e && unit === BDC) {
      const bus = BUSES.findIndex((b) => b.write[0] === data[0] && b.write[1] === data[1]);
      if (bus < 0 || data.length !== 9) return [0x7f, 0x2e, 0x13];
      const [nad, on, bright, r, g, b, seconds] = data.slice(2);
      this.writes.push({ bus, nad, on, bright, rgb: [r, g, b], seconds });
      return [0x6e, data[0], data[1]];
    }
    if (sid === 0x22) return [0x7f, 0x22, 0x31];
    return [0x7f, sid, 0x11];
  }
}
